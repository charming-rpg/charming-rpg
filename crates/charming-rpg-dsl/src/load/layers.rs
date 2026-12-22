//! Content Layers: a layer's `layer` block, and the patches of layers and
//! scenarios (see Content Layers in docs/dsl/content-layers.md).
//!
//! A patch of a block changes the text of the block it names, before
//! anything else is read, so everything after it, and every check, sees the
//! block as patched, where it was written, and rules and entities keep
//! their order. A patched file keeps its text as written, and where each
//! piece of its new text came from (`SourceFile::pieces`), so what is said
//! of it names the file and line it was written at. A table's row is
//! patched once the table is read, before blocks are made from it.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use hcl_edit::Span as _;
use hcl_edit::expr::{Expression, TraversalOperator};
use hcl_edit::structure::{Attribute, Block, Body, Structure};

use super::reader::{Reader, label_text};
use super::{Loader, top_level};
use crate::diag::{Diagnostic, Piece, Span, closest};
use crate::expr::{Expr, ExprKind};
use crate::model::{ContentLayerDef, GameDefinition, MinVersion, Patched};
use crate::shapes;

/// Where a file is in a game's stack: the game system, a layer under the
/// scenario, the scenario, or a layer over it, each layer by its place in
/// order. A patch changes only what is beneath it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    System,
    Under(usize),
    Scenario,
    Over(usize),
}

impl Place {
    fn is_layer(self) -> bool {
        matches!(self, Place::Under(_) | Place::Over(_))
    }
}

/// What a patch changes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Target {
    /// A block at the top of a file, by its kind and name.
    Block { kind: String, name: String },
    /// A table's row, by its key.
    Row { table: String, key: String },
}

impl Target {
    fn text(&self) -> String {
        match self {
            Target::Block { kind, name } => format!("{kind}.{name}"),
            Target::Row { table, key } => format!("table.{table}[\"{key}\"]"),
        }
    }
}

/// A patch, as read. Its parts are kept as written, so what it writes is
/// taken from its own file's text.
pub(super) struct Patch {
    name: String,
    file: u32,
    place: Place,
    /// Where it starts in its file, so patches of one file apply in order.
    at: usize,
    span: Option<Span>,
    target: Target,
    target_span: Option<Span>,
    optional: bool,
    remove: bool,
    set: Vec<Attribute>,
    add: Vec<Attribute>,
    take: Vec<Attribute>,
    add_blocks: Vec<Block>,
    replace_blocks: Vec<Block>,
    remove_blocks: Vec<(String, Option<Span>)>,
    replace: Option<Block>,
}

/// A layer's own block, as read.
pub(super) struct LayerBlock {
    def: ContentLayerDef,
    place: Place,
    file: u32,
    system: Option<(String, Option<Span>)>,
    min_system_version: Option<MinVersion>,
    scenario: Option<(String, Option<Span>)>,
    after: Vec<(String, Option<Span>)>,
    not_with: Vec<(String, Option<Span>)>,
}

/// What a patched file's text is made of, in order: pieces of files as
/// they were written, and what a patch adds of its own, such as a line
/// break.
#[derive(Debug, Clone)]
enum Seg {
    Written { file: u32, range: Range<usize> },
    Said { text: String, at: Span },
}

impl Seg {
    fn len(&self) -> usize {
        match self {
            Seg::Written { range, .. } => range.len(),
            Seg::Said { text, .. } => text.len(),
        }
    }

    /// The part of it from `from` to `to`, counted within it.
    fn part(&self, from: usize, to: usize) -> Seg {
        match self {
            Seg::Written { file, range } => Seg::Written {
                file: *file,
                range: range.start + from..range.start + to,
            },
            Seg::Said { text, at } => Seg::Said {
                text: text.get(from..to).unwrap_or_default().to_string(),
                at: *at,
            },
        }
    }
}

/// A file's text as patched, as pieces.
#[derive(Debug, Clone)]
pub(super) struct Rope {
    segs: Vec<Seg>,
}

impl Rope {
    fn whole(file: u32, len: usize) -> Self {
        Rope {
            segs: vec![Seg::Written {
                file,
                range: 0..len,
            }],
        }
    }

    fn text(&self, written: &[String]) -> String {
        let mut out = String::new();
        for seg in &self.segs {
            match seg {
                Seg::Written { file, range } => out.push_str(
                    written
                        .get(*file as usize)
                        .and_then(|t| t.get(range.clone()))
                        .unwrap_or_default(),
                ),
                Seg::Said { text, .. } => out.push_str(text),
            }
        }
        out
    }

    /// The pieces from `range.start` to `range.end` of the text.
    fn slice(&self, range: Range<usize>) -> Vec<Seg> {
        let mut out = Vec::new();
        let mut at = 0;
        for seg in &self.segs {
            let len = seg.len();
            let (from, to) = (range.start.max(at), range.end.min(at + len));
            if from < to {
                out.push(seg.part(from - at, to - at));
            }
            at += len;
        }
        out
    }

    fn len(&self) -> usize {
        self.segs.iter().map(Seg::len).sum()
    }

    /// `range` of the text replaced by `with`.
    fn splice(&mut self, range: Range<usize>, with: Vec<Seg>) {
        let mut segs = self.slice(0..range.start);
        segs.extend(with);
        segs.extend(self.slice(range.end..self.len()));
        self.segs = segs;
    }

    /// Where `offset` of `file` as written is in the text now, if it is.
    fn now(&self, file: u32, offset: usize) -> Option<usize> {
        let mut at = 0;
        for seg in &self.segs {
            if let Seg::Written { file: f, range } = seg
                && *f == file
                && range.contains(&offset)
            {
                return Some(at + offset - range.start);
            }
            at += seg.len();
        }
        None
    }

    /// Where each piece of the text was written.
    fn pieces(&self) -> Vec<Piece> {
        let mut out = Vec::new();
        let mut at = 0;
        for seg in &self.segs {
            let len = seg.len();
            let n = |x: usize| u32::try_from(x).unwrap_or(u32::MAX);
            out.push(match seg {
                Seg::Written { file, range } => Piece {
                    at: n(at),
                    len: n(len),
                    file: *file,
                    from: n(range.start),
                    said: false,
                },
                Seg::Said { at: span, .. } => Piece {
                    at: n(at),
                    len: n(len),
                    file: span.file,
                    from: span.start,
                    said: true,
                },
            });
            at += len;
        }
        out
    }
}

/// What a patch's ops change in a block's text: a range of it, and what
/// takes its place.
type Splice = (Range<usize>, Vec<Seg>);

/// A patch changing a block's text: what it says, where it is, and the
/// splices and the text to insert before the block's end so far.
struct Edit<'a> {
    p: &'a Patch,
    block: &'a Block,
    text: &'a str,
    now: &'a Rope,
    mine: &'a str,
    what: String,
    target: &'a str,
    out: Vec<Splice>,
    inserted: Vec<Seg>,
}

impl Edit<'_> {
    /// Text the patch says itself, with its own place.
    fn said(&self, s: &str) -> Seg {
        Seg::Said {
            text: s.to_string(),
            at: self.p.span.unwrap_or(Span::new(self.p.file, 0..0)),
        }
    }

    /// A value a patch sets, in place where the block has it, and added
    /// where it does not.
    fn sets(&mut self) {
        let p = self.p;
        for a in &p.set {
            match self.block.body.get_attribute(a.key.as_str()) {
                Some(there) => {
                    let (Some(at), Some(value)) = (there.value.span(), a.value.span()) else {
                        continue;
                    };
                    self.out.push((at, vec![self.theirs(value)]));
                }
                None => {
                    let Some(range) = a.span() else { continue };
                    let segs = [self.said("\n"), self.theirs(range), self.said("\n")];
                    self.inserted.extend(segs);
                }
            }
        }
    }

    /// Text from the patch's own file.
    fn theirs(&self, range: Range<usize>) -> Seg {
        Seg::Written {
            file: self.p.file,
            range,
        }
    }
}

/// The text of a list's items, without the spaces around them, so an item
/// added twice is found.
fn item_text(text: &str, e: &Expression) -> String {
    e.span()
        .and_then(|r| text.get(r))
        .unwrap_or_default()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Where a block's `{` is, after its kind and labels.
fn open_brace(text: &str, block: &Block) -> Option<usize> {
    let from = block
        .labels
        .last()
        .and_then(|l| l.span())
        .or_else(|| block.ident.span())?
        .end;
    text.get(from..)?.find('{').map(|i| from + i)
}

/// Where a block's closing `}` is.
fn close_brace(text: &str, block: &Block) -> Option<usize> {
    let end = block.span()?.end;
    let close = end.checked_sub(1)?;
    (text.as_bytes().get(close) == Some(&b'}')).then_some(close)
}

/// The block of `path` inside `block`: its kind, and its name if it has one,
/// its last label, e.g. `effect.bonk` or `effect.throw` for
/// `effect "skill_check" "throw"`, or for a block with no name, its kind alone, if it
/// has one of that kind.
fn nested<'b>(block: &'b Block, kind: &str, name: Option<&str>) -> Result<&'b Block, String> {
    let of_kind: Vec<&Block> = block
        .body
        .iter()
        .filter_map(Structure::as_block)
        .filter(|b| b.ident.as_str() == kind)
        .collect();
    match name {
        Some(name) => of_kind
            .into_iter()
            .find(|b| b.labels.last().is_some_and(|l| label_text(l) == name))
            .ok_or_else(|| format!("it has no `{kind}` named `{name}`")),
        None => match of_kind.as_slice() {
            [one] => Ok(one),
            [] => Err(format!("it has no `{kind}` block")),
            _ => Err(format!(
                "it has more than one `{kind}` block, so a patch cannot say which; replace the whole block with `replace`"
            )),
        },
    }
}

/// A list of names, written as strings or bare, e.g. `after`.
fn names(e: &Expr) -> Option<Vec<(String, Option<Span>)>> {
    let ExprKind::Array(items) = &e.kind else {
        return None;
    };
    items
        .iter()
        .map(|i| match &i.kind {
            ExprKind::String(s) => Some((s.clone(), i.span)),
            ExprKind::Var(s) => Some((s.clone(), i.span)),
            _ => None,
        })
        .collect()
}

/// A name written as a string or bare, e.g. a layer's `system`.
fn name_of(e: &Expr) -> Option<String> {
    match &e.kind {
        ExprKind::String(s) | ExprKind::Var(s) => Some(s.clone()),
        _ => None,
    }
}

impl Loader {
    /// The place of a file in the stack: a scenario's base is the scenario's;
    /// otherwise the place given for the folder it is in, nearest first.
    pub(super) fn place_of(&self, file: u32) -> Place {
        if self.base_files.contains(&file) {
            return Place::Scenario;
        }
        let path = self
            .sources
            .file(file)
            .map(|f| f.path.replace('\\', "/"))
            .unwrap_or_default();
        self.places
            .iter()
            .filter(|(prefix, _)| path.starts_with(prefix.as_str()))
            .max_by_key(|(prefix, _)| prefix.len())
            .map_or(self.default_place, |(_, place)| *place)
    }

    /// What is said of a place, e.g. "layer `house_rules`".
    fn place_words(&self, place: Place) -> String {
        match place {
            Place::System => "the game system".into(),
            Place::Scenario => "the scenario".into(),
            Place::Under(_) | Place::Over(_) => match self.layer_ids.get(&place) {
                Some(id) => format!("layer `{id}`"),
                None => "a layer".into(),
            },
        }
    }

    /// Reads every layer's block and every patch, applies the patches of
    /// blocks to their text, and takes both out of what is read after, as
    /// they are no blocks of the game. A patch of a row waits for its table.
    pub(super) fn patch_blocks(&mut self, bodies: &mut [(u32, Body)]) {
        let mut patches = Vec::new();
        for (file, body) in bodies.iter() {
            for b in body.iter().filter_map(Structure::as_block) {
                if b.ident.as_str() == "patch" && b.labels.len() == 1 {
                    if let Some(p) = self.read_patch(*file, b) {
                        patches.push(p);
                    }
                } else if b.ident.as_str() == "patch" {
                    let span = self.span(*file, b);
                    self.error(
                        span,
                        "`patch` blocks need one name, e.g. `patch \"harder_stones\" { ... }`",
                    );
                }
            }
        }
        patches.sort_by_key(|p| (p.place, p.file, p.at));
        // Each layer's id, for what is said of its patches
        for (file, body) in bodies.iter() {
            let place = self.place_of(*file);
            for b in body.iter().filter_map(Structure::as_block) {
                if b.ident.as_str() == "layer"
                    && let Some(l) = b.labels.first()
                {
                    self.layer_ids
                        .entry(place)
                        .or_insert_with(|| label_text(l).to_string());
                }
            }
        }
        // The blocks at the top of each file, by kind and name, for "did
        // you mean" and to tell a block not written from one made from a row
        for (_, body) in bodies.iter() {
            for b in body.iter().filter_map(Structure::as_block) {
                if let Some(l) = b.labels.first() {
                    self.written_names
                        .insert((b.ident.as_str().to_string(), label_text(l).to_string()));
                }
            }
        }
        let written: Vec<String> = self.sources.files.iter().map(|f| f.text.clone()).collect();
        for patch in patches {
            match patch.target {
                Target::Row { .. } => self.row_patches.push(patch),
                Target::Block { .. } => self.patch_block(bodies, patch, &written),
            }
        }
        // What was said of patched files, and patches in them, counted in
        // their text as written, is moved to where it is now
        if !self.rewritten.is_empty() {
            let mut diags = std::mem::take(&mut self.diags);
            for d in &mut diags {
                d.span = d.span.map(|s| self.now(s));
            }
            self.diags = diags;
            for (file, rope) in &self.rewritten {
                if let Some(f) = self.sources.files.get_mut(*file as usize) {
                    f.written = Some(written[*file as usize].clone());
                    f.pieces = rope.pieces();
                }
            }
        }
        // A layer's own block is read as the file is now
        for (file, body) in bodies.iter() {
            for b in body.iter().filter_map(Structure::as_block) {
                if b.ident.as_str() == "layer" {
                    self.read_content_layer(*file, b);
                }
            }
        }
        for (_, body) in bodies.iter_mut() {
            let mut i = 0;
            while i < body.len() {
                let ours = body
                    .get(i)
                    .and_then(Structure::as_block)
                    .is_some_and(|b| matches!(b.ident.as_str(), "patch" | "layer"));
                if ours {
                    body.remove(i);
                } else {
                    i += 1;
                }
            }
        }
    }

    /// Where a span counted in a file's text as written is now, for a file a
    /// patch changed.
    pub(super) fn now(&self, span: Span) -> Span {
        let Some(rope) = self.rewritten.get(&span.file) else {
            return span;
        };
        let at = |x: u32| rope.now(span.file, x as usize);
        match (at(span.start), at(span.end.saturating_sub(1))) {
            (Some(start), Some(last)) => Span::new(span.file, start..last + 1),
            (Some(start), None) => Span::new(span.file, start..start + 1),
            _ => span,
        }
    }

    fn read_patch(&mut self, file: u32, block: &Block) -> Option<Patch> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("patch `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::PATCH, None);
        let target = r.attribute("target");
        let remove = r.attribute("remove");
        let remove_block = r.attribute("remove_block");
        let optional = r.attribute("optional");
        let set = r.blocks("set");
        let add = r.blocks("add");
        let take = r.blocks("take");
        let add_blocks = r.blocks("add_block");
        let replace_blocks = r.blocks("replace_block");
        let replace = r.blocks("replace");
        r.finish(&mut self.diags);
        let place = self.place_of(file);
        let span = self.span(file, &block.labels[0]);
        if place == Place::System {
            self.diags.push(
                Diagnostic::new(span, format!("{what} is in the game system, which cannot patch itself"))
                    .with_help("a patch goes in a layer, or in a scenario, to change the game system beneath it (see Content Layers in docs/dsl/content-layers.md)"),
            );
        }
        let target_expr = self.required_expr(file, target, block, "target", &what)?;
        let target_span = target_expr.span;
        let target = match target.and_then(|a| Self::target_of(&a.value)) {
            Some(t) => t,
            None => {
                self.diags.push(
                    Diagnostic::new(target_span, format!("{what}'s `target` is no block or row"))
                        .with_help("name a block, e.g. `definition.stone`, or a table's row by its key, e.g. `table.items[\"stone\"]`"),
                );
                return None;
            }
        };
        let values =
            |this: &mut Self, blocks: Vec<&Block>, shape: &'static shapes::Shape, word: &str| {
                let mut out = Vec::new();
                for b in blocks {
                    let mut r = Reader::new(file, &b.body, format!("`{word}` of {what}"))
                        .shaped(shape, Some("patch"));
                    out.extend(r.remaining_attributes().into_iter().cloned());
                    r.finish(&mut this.diags);
                }
                out
            };
        let set = values(self, set, &shapes::PATCH_SET, "set");
        let add = values(self, add, &shapes::PATCH_ADD, "add");
        let take = values(self, take, &shapes::PATCH_TAKE, "take");
        let inside = |this: &mut Self,
                      blocks: Vec<&Block>,
                      shape: &'static shapes::Shape,
                      word: &str| {
            let mut out = Vec::new();
            for b in blocks {
                // What it holds is its kind's own, read when it is loaded
                let mut r = Reader::new(file, &b.body, format!("`{word}` of {what}"))
                    .shaped(shape, Some("patch"));
                r.remaining_attributes();
                r.remaining_blocks();
                r.finish(&mut this.diags);
                if b.labels.is_empty() || b.labels.len() > 3 {
                    let span = this.span(file, b);
                    this.error(
                        span,
                        format!("`{word}` names the block's kind, and its name if it has one, e.g. `{word} \"effect\" \"bonk\" {{ ... }}`"),
                    );
                    continue;
                }
                out.push(b.clone());
            }
            out
        };
        let add_blocks = inside(self, add_blocks, &shapes::PATCH_ADD_BLOCK, "add_block");
        let replace_blocks = inside(
            self,
            replace_blocks,
            &shapes::PATCH_REPLACE_BLOCK,
            "replace_block",
        );
        if replace.len() > 1 {
            let span = self.span(file, replace[1]);
            self.error(span, format!("{what} has more than one `replace`"));
        }
        let replace = replace.first().map(|b| {
            let mut r = Reader::new(file, &b.body, format!("`replace` of {what}"))
                .shaped(&shapes::PATCH_REPLACE, Some("patch"));
            r.remaining_attributes();
            r.remaining_blocks();
            r.finish(&mut self.diags);
            (*b).clone()
        });
        let remove_blocks = match self.expr(file, remove_block) {
            None => Vec::new(),
            Some(e) => match names(&e) {
                Some(n) => n,
                None => {
                    self.error(
                        e.span,
                        "`remove_block` is a list of blocks inside the target, by kind and name, e.g. `[\"require.too_far\"]`",
                    );
                    Vec::new()
                }
            },
        };
        let patch = Patch {
            name,
            file,
            place,
            at: block.span().map_or(0, |r| r.start),
            span,
            target,
            target_span,
            optional: self.bool(file, optional),
            remove: self.bool(file, remove),
            set,
            add,
            take,
            add_blocks,
            replace_blocks,
            remove_blocks,
            replace,
        };
        self.check_ops(&patch, &what);
        Some(patch)
    }

    /// A patch does one thing, or several which go together.
    fn check_ops(&mut self, p: &Patch, what: &str) {
        // What changes a target's shape, beyond setting its values
        let reshapes = !p.add.is_empty()
            || !p.take.is_empty()
            || !p.add_blocks.is_empty()
            || !p.replace_blocks.is_empty()
            || !p.remove_blocks.is_empty();
        let others = !p.set.is_empty() || reshapes;
        if !others && !p.remove && p.replace.is_none() {
            self.diags.push(
                Diagnostic::new(p.span, format!("{what} changes nothing"))
                    .with_help("give it what it does: `set`, `add`, `take`, `add_block`, `remove_block`, `replace_block`, `replace` or `remove = true`"),
            );
        }
        if p.remove && (others || p.replace.is_some()) {
            self.error(
                p.span,
                format!("{what} removes its target, and changes it too; it does one or the other"),
            );
        }
        if p.replace.is_some() && others {
            self.error(
                p.span,
                format!("{what} replaces all its target holds, and changes it too; say the rest in `replace`"),
            );
        }
        if matches!(p.target, Target::Row { .. }) && (reshapes || p.replace.is_some()) {
            self.diags.push(
                Diagnostic::new(
                    p.span,
                    format!("{what} changes a table's row, which takes only `set` and `remove`"),
                )
                .with_help("a row's cells are set by their columns, e.g. `set { BONK = 2 }`"),
            );
        }
    }

    /// What `target` names: `definition.stone`, or `table.items["stone"]`.
    fn target_of(e: &Expression) -> Option<Target> {
        let Expression::Traversal(t) = e else {
            return None;
        };
        let Expression::Variable(root) = &t.expr else {
            return None;
        };
        let root = root.as_str();
        let ops: Vec<&TraversalOperator> = t.operators.iter().map(|o| &**o).collect();
        match (root, ops.as_slice()) {
            (
                "table",
                [
                    TraversalOperator::GetAttr(table),
                    TraversalOperator::Index(key),
                ],
            ) => {
                let key = match key {
                    Expression::String(s) => s.value().clone(),
                    Expression::Number(n) => n.value().to_string(),
                    _ => return None,
                };
                Some(Target::Row {
                    table: table.as_str().to_string(),
                    key,
                })
            }
            (kind, [TraversalOperator::GetAttr(name)])
                if top_level().any(|w| w == kind)
                    && !matches!(kind, "layer" | "patch" | "table") =>
            {
                Some(Target::Block {
                    kind: kind.to_string(),
                    name: name.as_str().to_string(),
                })
            }
            _ => None,
        }
    }

    /// The file and the block a patch of a block names, as the files are now.
    fn find_block(bodies: &[(u32, Body)], kind: &str, name: &str) -> Option<(usize, usize)> {
        for (i, (_, body)) in bodies.iter().enumerate() {
            for (j, s) in body.iter().enumerate() {
                let Some(b) = s.as_block() else { continue };
                let ident = b.ident.as_str();
                let kind_fits = ident == kind || (kind == "entity" && ident == "map");
                if kind_fits && b.labels.first().is_some_and(|l| label_text(l) == name) {
                    return Some((i, j));
                }
            }
        }
        None
    }

    fn patch_block(&mut self, bodies: &mut [(u32, Body)], patch: Patch, written: &[String]) {
        let Target::Block { kind, name } = &patch.target else {
            return;
        };
        let Some((i, j)) = Self::find_block(bodies, kind, name) else {
            // Perhaps made from a table's row, which is known only once the
            // tables are read
            self.unfound.push(patch);
            return;
        };
        let file = bodies[i].0;
        let target_place = self.place_of(file);
        if target_place >= patch.place {
            let d = Diagnostic::new(
                patch.target_span,
                format!(
                    "patch `{}` changes `{}`, which is in {}, not beneath it",
                    patch.name,
                    patch.target.text(),
                    self.place_words(target_place)
                ),
            )
            .with_help("a patch changes only what is beneath it: a layer under the scenario changes the game system and the layers under it before it; a scenario, its game system and the layers under it; a layer over it, all of those and the scenario");
            self.diags.push(d);
            return;
        }
        let text = self
            .sources
            .file(file)
            .map(|f| f.text.clone())
            .unwrap_or_default();
        let Some(block) = bodies[i].1.get(j).and_then(Structure::as_block) else {
            return;
        };
        let now = self
            .rewritten
            .get(&file)
            .cloned()
            .unwrap_or_else(|| Rope::whole(file, written[file as usize].len()));
        let splices = match self.edits(&patch, block, &text, &now, written) {
            Some(s) => s,
            None => return,
        };
        self.note_sets(&patch);
        let records = self.records(&patch, block, &text, written);
        let rope = self
            .rewritten
            .entry(file)
            .or_insert_with(|| Rope::whole(file, written[file as usize].len()));
        let mut splices: Vec<(usize, Splice)> = splices.into_iter().enumerate().collect();
        // From the end, so each range is where it was; the last of several
        // at one place first, so they stay in the order the patch says
        splices.sort_by(|(a, x), (b, y)| (y.0.start, b).cmp(&(x.0.start, a)));
        for (_, (range, with)) in splices {
            rope.splice(range, with);
        }
        let patched = rope.text(written);
        match hcl_edit::parser::parse_body(&patched) {
            Ok(body) => {
                bodies[i].1 = body;
                if let Some(f) = self.sources.files.get_mut(file as usize) {
                    f.text = patched;
                }
                self.patched.extend(records);
            }
            Err(e) => self.error(
                patch.span,
                format!(
                    "patch `{}` leaves `{}` unreadable: {}",
                    patch.name,
                    patch.target.text(),
                    e.message()
                ),
            ),
        }
    }

    /// What a patch changes in a block's text, `text` being its file's text
    /// now, and `now` its pieces, or `None` if it cannot.
    fn edits(
        &mut self,
        p: &Patch,
        block: &Block,
        text: &str,
        now: &Rope,
        written: &[String],
    ) -> Option<Vec<Splice>> {
        let whole = block.span()?;
        if p.remove {
            // The line it ends, too
            let end = text
                .get(whole.end..)
                .and_then(|t| t.find('\n'))
                .map_or(whole.end, |i| whole.end + i + 1);
            return Some(vec![(whole.start..end, Vec::new())]);
        }
        let target = p.target.text();
        let Some(close) = close_brace(text, block) else {
            self.error(
                p.target_span,
                format!("patch `{}` cannot find the end of `{target}`", p.name),
            );
            return None;
        };
        let mine = written.get(p.file as usize).map_or("", String::as_str);
        if let Some(r) = &p.replace {
            let (Some(open), Some(target_open), Some(end)) = (
                open_brace(mine, r),
                open_brace(text, block),
                close_brace(mine, r),
            ) else {
                return None;
            };
            let seg = Seg::Written {
                file: p.file,
                range: open + 1..end,
            };
            return Some(vec![(target_open + 1..close, vec![seg])]);
        }
        let mut e = Edit {
            p,
            block,
            text,
            now,
            mine,
            what: format!("patch `{}`", p.name),
            target: &target,
            out: Vec::new(),
            inserted: Vec::new(),
        };
        e.sets();
        self.edit_lists(&mut e);
        self.edit_added_blocks(&mut e);
        self.edit_replaced_blocks(&mut e);
        self.edit_removed_blocks(&mut e);
        if !e.inserted.is_empty() {
            e.out.push((close..close, e.inserted));
        }
        Some(e.out)
    }

    /// The lists a patch adds to and takes from, each key once, with what
    /// it adds and what it takes.
    fn edit_lists(&mut self, e: &mut Edit) {
        let p = e.p;
        let mut keys: Vec<&str> = Vec::new();
        for a in p.add.iter().chain(&p.take) {
            if !keys.contains(&a.key.as_str()) {
                keys.push(a.key.as_str());
            }
        }
        for key in keys {
            let adds = p.add.iter().find(|a| a.key.as_str() == key);
            let takes = p.take.iter().find(|a| a.key.as_str() == key);
            self.edit_list(e, key, adds, takes);
        }
    }

    /// The items a patch gives for one key, `add` or `take` by its `word`.
    fn given_items<'a>(
        &mut self,
        e: &Edit,
        word: &str,
        key: &str,
        given: Option<&'a Attribute>,
    ) -> Vec<&'a Expression> {
        let Some(a) = given else {
            return Vec::new();
        };
        match &a.value {
            Expression::Array(given) => given.iter().collect(),
            _ => {
                self.diags.push(
                    Diagnostic::new(
                        a.value.span().map(|r| Span::new(e.p.file, r)),
                        format!("{}'s `{word}` of `{key}` is not a list", e.what),
                    )
                    .with_help(format!(
                        "write what it {word}s as a list, e.g. `{key} = [\"wet\"]`"
                    )),
                );
                Vec::new()
            }
        }
    }

    /// One list a patch changes: the items it keeps as they are now, then
    /// those it adds.
    fn edit_list(
        &mut self,
        e: &mut Edit,
        key: &str,
        adds: Option<&Attribute>,
        takes: Option<&Attribute>,
    ) {
        let (p, what, target) = (e.p, e.what.clone(), e.target);
        let added = self.given_items(e, "add", key, adds);
        let taken = self.given_items(e, "take", key, takes);
        let at = adds
            .or(takes)
            .and_then(|a| a.span())
            .map(|r| Span::new(p.file, r));
        let there = e.block.body.get_attribute(key);
        let items: Vec<&Expression> = match there.map(|t| &t.value) {
            Some(Expression::Array(items)) => items.iter().collect(),
            Some(_) => {
                self.diags.push(
                    Diagnostic::new(
                        at,
                        format!("{what} changes items of `{key}` of `{target}`, which is not written as a list"),
                    )
                    .with_help(format!("`add` and `take` change a list written as `[...]`; `set` gives `{key}` a value of its own")),
                );
                return;
            }
            None => Vec::new(),
        };
        let texts: Vec<String> = items.iter().map(|x| item_text(e.text, x)).collect();
        let gone: BTreeSet<String> = taken.iter().map(|g| item_text(e.mine, g)).collect();
        for g in &taken {
            let t = item_text(e.mine, g);
            if !texts.contains(&t) && !p.optional {
                self.diags.push(
                    Diagnostic::new(
                        g.span().map(|r| Span::new(p.file, r)),
                        format!(
                            "{what} takes `{t}` from `{key}` of `{target}`, which does not hold it"
                        ),
                    )
                    .with_help("take only what it holds, or mark the patch `optional = true`"),
                );
            }
        }
        let mut segs: Vec<Seg> = Vec::new();
        let push = |segs: &mut Vec<Seg>, item: Vec<Seg>| {
            if !segs.is_empty() {
                segs.push(e.said(", "));
            }
            segs.extend(item);
        };
        for (x, t) in items.iter().zip(&texts) {
            if gone.contains(t) {
                continue;
            }
            let Some(range) = x.span() else { continue };
            push(&mut segs, e.now.slice(range));
        }
        for g in &added {
            let t = item_text(e.mine, g);
            if texts.contains(&t) && !gone.contains(&t) {
                continue;
            }
            let Some(range) = g.span() else { continue };
            push(&mut segs, vec![e.theirs(range)]);
        }
        let mut list = vec![e.said("[")];
        list.extend(segs);
        list.push(e.said("]"));
        match there.and_then(|t| t.value.span()) {
            Some(at) => e.out.push((at, list)),
            None if !added.is_empty() => {
                let said = e.said(&format!("\n{key} = "));
                e.inserted.push(said);
                e.inserted.extend(list);
                let said = e.said("\n");
                e.inserted.push(said);
            }
            None if !p.optional => self.error(
                at,
                format!("{what} takes from `{key}` of `{target}`, which has none"),
            ),
            None => {}
        }
    }

    /// A block a patch adds, which the block does not have already.
    fn edit_added_blocks(&mut self, e: &mut Edit) {
        let (p, what, target) = (e.p, e.what.clone(), e.target);
        for b in &p.add_blocks {
            let kind = label_text(&b.labels[0]);
            let name = b.labels.get(1..).and_then(<[_]>::last).map(label_text);
            if nested(e.block, kind, name).is_ok() && (name.is_some() || kind_unique(e.block, kind))
            {
                let span = self.span(p.file, b);
                self.diags.push(
                    Diagnostic::new(
                        span,
                        format!(
                            "{what} adds {} to `{target}`, which has it already",
                            block_words(kind, name)
                        ),
                    )
                    .with_help("`replace_block` changes one it has"),
                );
                continue;
            }
            let Some(segs) = written_block(e.mine, b, p.file) else {
                continue;
            };
            let said = e.said("\n");
            e.inserted.push(said);
            e.inserted.extend(segs);
            let said = e.said("\n");
            e.inserted.push(said);
        }
    }

    /// A block a patch replaces, which the block has.
    fn edit_replaced_blocks(&mut self, e: &mut Edit) {
        let (p, what, target) = (e.p, e.what.clone(), e.target);
        for b in &p.replace_blocks {
            let kind = label_text(&b.labels[0]);
            let name = b.labels.get(1..).and_then(<[_]>::last).map(label_text);
            match nested(e.block, kind, name) {
                Ok(there) => {
                    let (Some(at), Some(segs)) = (there.span(), written_block(e.mine, b, p.file))
                    else {
                        continue;
                    };
                    e.out.push((at, segs));
                }
                Err(why) if !p.optional => {
                    let span = self.span(p.file, b);
                    self.error(
                        span,
                        format!(
                            "{what} replaces {} of `{target}`, but {why}",
                            block_words(kind, name)
                        ),
                    );
                }
                Err(_) => {}
            }
        }
    }

    /// A block a patch removes, which the block has.
    fn edit_removed_blocks(&mut self, e: &mut Edit) {
        let (p, what, target) = (e.p, e.what.clone(), e.target);
        for (path, span) in &p.remove_blocks {
            let (kind, name) = match path.split_once('.') {
                Some((k, n)) => (k, Some(n)),
                None => (path.as_str(), None),
            };
            match nested(e.block, kind, name) {
                Ok(there) => {
                    if let Some(at) = there.span() {
                        e.out.push((at, Vec::new()));
                    }
                }
                Err(why) if !p.optional => self.error(
                    *span,
                    format!("{what} removes `{path}` from `{target}`, but {why}"),
                ),
                Err(_) => {}
            }
        }
    }

    /// What a patch of a block did, for the game to keep: each value it
    /// set, with what it was, each list it changed, and each block.
    fn records(&self, p: &Patch, block: &Block, text: &str, written: &[String]) -> Vec<Patched> {
        let mine = written.get(p.file as usize).map_or("", String::as_str);
        let words = |r: Option<Range<usize>>, from: &str| {
            r.and_then(|r| from.get(r))
                .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        };
        let record = |did: &str,
                      key: Option<String>,
                      was: Option<String>,
                      now: Option<String>,
                      at: Option<Range<usize>>| Patched {
            layer: self.layer_ids.get(&p.place).cloned(),
            patch: p.name.clone(),
            target: p.target.text(),
            did: did.to_string(),
            key,
            was,
            now,
            at: at.map(|r| Span::new(p.file, r)),
        };
        let mut out = Vec::new();
        if p.remove {
            out.push(record("remove", None, None, None, None));
        }
        if p.replace.is_some() {
            out.push(record("replace", None, None, None, None));
        }
        for a in &p.set {
            let key = a.key.as_str();
            let was = block
                .body
                .get_attribute(key)
                .and_then(|there| words(there.value.span(), text));
            out.push(record(
                "set",
                Some(key.into()),
                was,
                words(a.value.span(), mine),
                a.value.span(),
            ));
        }
        for (did, attrs) in [("add", &p.add), ("take", &p.take)] {
            for a in attrs {
                out.push(record(
                    did,
                    Some(a.key.as_str().into()),
                    None,
                    words(a.value.span(), mine),
                    a.value.span(),
                ));
            }
        }
        for (did, blocks) in [
            ("add_block", &p.add_blocks),
            ("replace_block", &p.replace_blocks),
        ] {
            for b in blocks {
                let key = b
                    .labels
                    .iter()
                    .map(label_text)
                    .collect::<Vec<_>>()
                    .join(".");
                out.push(record(did, Some(key), None, None, b.span()));
            }
        }
        for (path, _) in &p.remove_blocks {
            out.push(record("remove_block", Some(path.clone()), None, None, None));
        }
        out
    }

    /// The values a patch sets, by its target, so two layers setting one
    /// are told of.
    fn note_sets(&mut self, p: &Patch) {
        let layer = self.place_words(p.place);
        for a in &p.set {
            let key = (p.target.text(), a.key.as_str().to_string());
            match self.set_by.get(&key) {
                Some((place, earlier, by)) if *place != p.place => {
                    let d = Diagnostic::new(
                        p.span,
                        format!(
                            "patch `{}` in {layer} sets `{}` of `{}`, which patch `{earlier}` in {by} set already; the later one wins",
                            p.name, key.1, key.0
                        ),
                    );
                    self.layer_warnings.push(d);
                }
                _ => {}
            }
            self.set_by
                .insert(key, (p.place, p.name.clone(), layer.clone()));
        }
    }

    /// Patches of a block which was not written, now the tables are read: a
    /// block made from a row is changed through its row.
    pub(super) fn say_unfound(&mut self) {
        for p in std::mem::take(&mut self.unfound) {
            let Target::Block { kind, name } = &p.target else {
                continue;
            };
            let span = p.target_span.map(|s| self.now(s));
            if let Some((_, table)) = self.generated.get(&(kind.clone(), name.clone())) {
                let table = table.clone().unwrap_or_default();
                self.diags.push(
                    Diagnostic::new(
                        span,
                        format!("`{kind}.{name}` is made from a row of table `{table}`, so a patch changes it through its row"),
                    )
                    .with_help(format!("`target = table.{table}[\"{name}\"]`, with `set` of its columns, or `remove = true`")),
                );
                continue;
            }
            if p.optional {
                continue;
            }
            let mut d = Diagnostic::new(
                span,
                format!(
                    "patch `{}` changes `{kind}.{name}`, which there is not",
                    p.name
                ),
            );
            let same_kind: Vec<&str> = self
                .written_names
                .iter()
                .chain(self.generated.keys())
                .filter(|(k, _)| k == kind)
                .map(|(_, n)| n.as_str())
                .collect();
            if let Some(c) = closest(name, same_kind) {
                d = d.with_help(format!("did you mean `{kind}.{c}`?"));
            } else {
                d = d.with_help("name a block written beneath it, or mark the patch `optional = true` if another layer may add it");
            }
            self.diags.push(d);
        }
    }

    /// Patches of tables' rows, once the tables are read and before blocks
    /// are made from them.
    pub(super) fn patch_rows(&mut self) {
        let mut patches = std::mem::take(&mut self.row_patches);
        patches.sort_by_key(|p| (p.place, p.file, p.at));
        for p in patches {
            let Target::Row { table, key } = &p.target else {
                continue;
            };
            let what = format!("patch `{}`", p.name);
            let target_span = p.target_span.map(|s| self.now(s));
            let Some(t) = self.tables.iter().position(|x| x.name == *table) else {
                let mut d = Diagnostic::new(
                    target_span,
                    format!("{what} changes a row of table `{table}`, which there is not"),
                );
                if let Some(c) = closest(table, self.tables.iter().map(|x| x.name.as_str())) {
                    d = d.with_help(format!("did you mean `table.{c}`?"));
                }
                self.diags.push(d);
                continue;
            };
            if self.tables[t].ranged {
                self.diags.push(
                    Diagnostic::new(target_span, format!("{what} changes a row of table `{table}`, whose keys are ranges"))
                        .with_help("a ranged table is changed whole: replace the `table` block, or the file it reads"),
                );
                continue;
            }
            let key_column = self.tables[t].column(&self.tables[t].key).unwrap_or(0);
            let keys: Vec<String> = self.tables[t]
                .rows
                .iter()
                .map(|r| {
                    r.cells
                        .get(key_column)
                        .map(super::tables::key_text)
                        .unwrap_or_default()
                })
                .collect();
            let Some(row) = keys.iter().position(|k| k == key) else {
                if !p.optional {
                    let mut d = Diagnostic::new(
                        target_span,
                        format!(
                            "{what} changes row `{key}` of table `{table}`, which there is not"
                        ),
                    );
                    if let Some(c) = closest(key, keys.iter().map(String::as_str)) {
                        d = d.with_help(format!("did you mean `table.{table}[\"{c}\"]`?"));
                    }
                    self.diags.push(d);
                }
                continue;
            };
            let place = self.tables[t].rows[row]
                .cells
                .get(key_column)
                .and_then(|c| c.span)
                .map_or(Place::System, |s| self.place_of(s.file));
            if place >= p.place {
                self.diags.push(
                    Diagnostic::new(
                        target_span,
                        format!("{what} changes row `{key}` of table `{table}`, which {} adds, not beneath it", self.place_words(place)),
                    )
                    .with_help("a patch changes only what is beneath it"),
                );
                continue;
            }
            let layer = self.layer_ids.get(&p.place).cloned();
            let record = |did: &str,
                          key: Option<String>,
                          was: Option<String>,
                          now: Option<String>,
                          at: Option<Span>| Patched {
                layer: layer.clone(),
                patch: p.name.clone(),
                target: p.target.text(),
                did: did.to_string(),
                key,
                was,
                now,
                at,
            };
            if p.remove {
                let gone = record("remove", None, None, None, None);
                self.patched.push(gone);
                self.tables[t].rows.remove(row);
                continue;
            }
            self.note_sets(&p);
            for a in &p.set {
                let name = a.key.as_str();
                let at = a.span().map(|r| self.now(Span::new(p.file, r)));
                if name == self.tables[t].key {
                    self.diags.push(
                        Diagnostic::new(at, format!("{what} sets `{name}`, the key which names row `{key}`"))
                            .with_help("a row's key stays: remove the row, and add one of another key with `adds_to`"),
                    );
                    continue;
                }
                let Some(c) = self.tables[t].column(name) else {
                    let mut d = Diagnostic::new(
                        at,
                        format!("{what} sets `{name}`, which is no column of table `{table}`"),
                    );
                    if let Some(c) =
                        closest(name, self.tables[t].columns.iter().map(|c| c.name.as_str()))
                    {
                        d = d.with_help(format!("did you mean `{c}`?"));
                    }
                    self.diags.push(d);
                    continue;
                };
                let Some(mut e) = self.expr(p.file, Some(a)) else {
                    continue;
                };
                e.walk_mut(&mut |x| {
                    x.span = x.span.map(|s| self.now(s));
                    true
                });
                let column = self.tables[t].columns[c].clone();
                // A cell's span is its column's name, so it is said by its value
                let was = self.tables[t].rows[row].cells.get(c).and_then(cell_words);
                let now = e
                    .span
                    .and_then(|s| self.sources.text(s))
                    .map(str::to_string);
                if let Some(cell) = self.patched_cell(&column, &e)
                    && let Some(slot) = self.tables[t].rows[row].cells.get_mut(c)
                {
                    *slot = cell;
                    // Where the patch wrote it, as written
                    let at = a.value.span().map(|r| Span::new(p.file, r));
                    let set = record("set", Some(name.to_string()), was, now, at);
                    self.patched.push(set);
                }
            }
        }
    }

    /// A layer's own block.
    fn read_content_layer(&mut self, file: u32, block: &Block) {
        let Some(label) = block.labels.first() else {
            let span = self.span(file, block);
            self.error(
                span,
                "`layer` blocks need one id, e.g. `layer \"house_rules\" { ... }`",
            );
            return;
        };
        let id = label_text(label).to_string();
        let what = format!("layer `{id}`");
        let mut r =
            Reader::new(file, &block.body, what.clone()).shaped(&shapes::CONTENT_LAYER, None);
        let name = r.attribute("name");
        let version = r.attribute("version");
        let description = r.attribute("description");
        let system = r.attribute("system");
        let min_system_version = r.attribute("min_system_version");
        let scenario = r.attribute("scenario");
        let after = r.attribute("after");
        let not_with = r.attribute("not_with");
        r.finish(&mut self.diags);
        let place = self.place_of(file);
        let span = self.span(file, label);
        let system = self
            .required_expr(file, system, block, "system", &what)
            .and_then(|e| name_of(&e).map(|n| (n, e.span)));
        let scenario = self.expr(file, scenario).and_then(|e| match name_of(&e) {
            Some(n) => Some((n, e.span)),
            None => {
                self.error(
                    e.span,
                    "`scenario` is the id of the scenario the layer is for",
                );
                None
            }
        });
        let list =
            |this: &mut Self, attr: Option<&Attribute>, word: &str| match this.expr(file, attr) {
                None => Vec::new(),
                Some(e) => names(&e).unwrap_or_else(|| {
                    this.error(
                        e.span,
                        format!("`{word}` is a list of layers' ids, e.g. `[\"basics\"]`"),
                    );
                    Vec::new()
                }),
            };
        let after = list(self, after, "after");
        let not_with = list(self, not_with, "not_with");
        let def = ContentLayerDef {
            name: self.string(file, name).unwrap_or_else(|| id.clone()),
            version: self.string(file, version).unwrap_or_default(),
            description: self.string(file, description),
            over: matches!(place, Place::Over(_)),
            folder: String::new(),
            hash: String::new(),
            span,
            id,
        };
        let min_system_version = self.min_version(file, min_system_version);
        self.layer_blocks.push(LayerBlock {
            def,
            place,
            file,
            system,
            min_system_version,
            scenario,
            after,
            not_with,
        });
    }

    /// The layers a game is loaded with, held to what each says of itself,
    /// once the game system and the scenario are known.
    pub(super) fn check_content_layers(&mut self, game: &mut GameDefinition) {
        let blocks = std::mem::take(&mut self.layer_blocks);
        for l in &blocks {
            if !l.place.is_layer() {
                let path = self
                    .sources
                    .file(l.file)
                    .map(|f| f.path.clone())
                    .unwrap_or_default();
                self.diags.push(
                    Diagnostic::new(l.def.span, format!("layer `{}` is in {path}, which is not loaded as a layer", l.def.id))
                        .with_help("a layer is a folder of its own, given under or over a scenario, e.g. `charming-rpg check <system> <scenario> --under <layer>`"),
                );
            }
        }
        // Each folder given as a layer has one layer block
        let places: Vec<(String, Place)> = self
            .places
            .iter()
            .filter(|(_, p)| p.is_layer())
            .cloned()
            .collect();
        for (dir, place) in &places {
            let here: Vec<&LayerBlock> = blocks.iter().filter(|l| l.place == *place).collect();
            match here.as_slice() {
                [] => self.diags.push(
                    Diagnostic::new(None, format!("{dir} is given as a layer, but holds no `layer` block"))
                        .with_help("a layer's folder has one `layer` block, by convention in layer.charmrpg, saying its id and the game system it is over (see Content Layers in docs/dsl/content-layers.md)"),
                ),
                [_] => {}
                [_, second, ..] => self.error(
                    second.def.span,
                    format!("{dir} holds more than one `layer` block; a layer's folder has one"),
                ),
            }
        }
        let mut seen: BTreeMap<String, Place> = BTreeMap::new();
        for l in blocks.iter().filter(|l| l.place.is_layer()) {
            let id = &l.def.id;
            if seen.insert(id.clone(), l.place).is_some() {
                let first = blocks
                    .iter()
                    .find(|x| x.place.is_layer() && x.def.id == *id)
                    .and_then(|x| x.def.span);
                self.defined_twice("layer", id, l.def.span, first);
            }
            if let Some((system, span)) = &l.system
                && !game.system.id.is_empty()
                && *system != game.system.id
            {
                self.error(
                    *span,
                    format!(
                        "layer `{id}` is for game system `{system}`, but the game system is `{}`",
                        game.system.id
                    ),
                );
            }
            if let Some(min) = &l.min_system_version {
                self.diags.extend(crate::check::needs_version(
                    &format!("layer `{id}`"),
                    min,
                    &game.system,
                ));
            }
            if let Some((scenario, span)) = &l.scenario {
                if matches!(l.place, Place::Under(_)) {
                    self.diags.push(
                        Diagnostic::new(*span, format!("layer `{id}` is for scenario `{scenario}`, so it goes over it, not under it"))
                            .with_help("give it over the scenario, e.g. with `--over`"),
                    );
                } else if game.scenario.id != *scenario {
                    let loaded = if game.scenario.id.is_empty() {
                        "no scenario is loaded".to_string()
                    } else {
                        format!("the scenario is `{}`", game.scenario.id)
                    };
                    self.error(
                        *span,
                        format!("layer `{id}` is for scenario `{scenario}`, but {loaded}"),
                    );
                }
            }
        }
        for l in blocks.iter().filter(|l| l.place.is_layer()) {
            for (other, span) in &l.after {
                if let Some(place) = seen.get(other)
                    && *place > l.place
                {
                    self.error(
                        *span,
                        format!(
                            "layer `{}` must come after `{other}`, which comes after it here",
                            l.def.id
                        ),
                    );
                }
            }
            for (other, span) in &l.not_with {
                if seen.contains_key(other) {
                    self.error(
                        *span,
                        format!(
                            "layer `{}` cannot be used with `{other}`, which is used here too",
                            l.def.id
                        ),
                    );
                }
            }
        }
        let mut layers: Vec<&LayerBlock> = blocks.iter().filter(|l| l.place.is_layer()).collect();
        layers.sort_by_key(|l| l.place);
        game.layers = layers
            .into_iter()
            .map(|l| {
                let mut def = l.def.clone();
                def.folder = self
                    .places
                    .iter()
                    .find(|(_, p)| *p == l.place)
                    .map(|(f, _)| f.clone())
                    .unwrap_or_default();
                def.hash = self.layer_hash(l.place, &def.folder);
                def
            })
            .collect();
    }
}

impl Loader {
    /// A SHA-256 of a layer's files as written, each its path within the
    /// layer and its text, in path order.
    fn layer_hash(&self, place: Place, folder: &str) -> String {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        for (i, f) in self.sources.files.iter().enumerate() {
            let Ok(id) = u32::try_from(i) else { continue };
            if self.place_of(id) != place {
                continue;
            }
            let path = f.path.replace('\\', "/");
            hasher.update(path.strip_prefix(folder).unwrap_or(&path).as_bytes());
            hasher.update(b"\n");
            hasher.update(f.as_written().as_bytes());
            hasher.update(b"\n");
        }
        hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }
}

/// A cell's value in words, as a row of its table would write it, e.g.
/// `1`, `Stone` or `lucky;small`.
fn cell_words(e: &Expr) -> Option<String> {
    match &e.kind {
        ExprKind::Null => Some(String::new()),
        ExprKind::Bool(b) => Some(b.to_string()),
        ExprKind::Number(n) => Some(n.to_string()),
        ExprKind::String(s) => Some(s.clone()),
        ExprKind::Array(items) => items
            .iter()
            .map(cell_words)
            .collect::<Option<Vec<_>>>()
            .map(|v| v.join(";")),
        _ => e.path().map(|(_, names)| names.join(".")),
    }
}

/// Whether a block has no more than one block of `kind`.
fn kind_unique(block: &Block, kind: &str) -> bool {
    block
        .body
        .iter()
        .filter_map(Structure::as_block)
        .filter(|b| b.ident.as_str() == kind)
        .count()
        <= 1
}

/// What a nested block is called in messages.
fn block_words(kind: &str, name: Option<&str>) -> String {
    match name {
        Some(n) => format!("`{kind}` `{n}`"),
        None => format!("a `{kind}` block"),
    }
}

/// The block an `add_block` or `replace_block` writes, as pieces of the
/// patch's own text: its kind, then its name and what it holds as written.
fn written_block(text: &str, b: &Block, file: u32) -> Option<Vec<Seg>> {
    let kind = label_text(&b.labels[0]);
    let from = match b.labels.get(1) {
        Some(name) => name.span()?.start,
        None => open_brace(text, b)?,
    };
    let end = b.span()?.end;
    Some(vec![
        Seg::Said {
            text: format!("{kind} "),
            at: Span::new(file, from..from),
        },
        Seg::Written {
            file,
            range: from..end,
        },
    ])
}
