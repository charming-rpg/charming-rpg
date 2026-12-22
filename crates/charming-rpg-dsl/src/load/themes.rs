//! Reading `theme` blocks, and the stylesheets and pictures they name (see
//! Themes in docs/dsl/sheets.md). A theme lives in a folder: a shared one in
//! `content/themes/<name>`, named by any game system, or a game system's
//! own, in its `theme` folder. Only the themes a sheet names, and what they
//! extend, are kept.

use std::collections::BTreeMap;
use std::path::Path;

use hcl_edit::structure::Block;

use super::reader::{Reader, label_text};
use super::{Blocks, Loader};
use crate::diag::{Diagnostic, Span};
use crate::expr::ExprKind;
use crate::model::{
    SheetDef, ThemeDef, ThemeHome, ThemeMark, ThemePicture, ThemeShape, ThemeSource,
};
use crate::shapes;
use crate::themes::{css_problem, is_theme_file, svg_ids, svg_problem, svg_view_box};

/// A theme as written, before what it extends is folded in.
struct Written {
    name: String,
    extends: Option<(String, Option<Span>)>,
    css: Option<(String, Option<Span>)>,
    shapes: Vec<ThemeShape>,
    marks: Vec<ThemeMark>,
    sources: Vec<(ThemeSource, Option<Span>)>,
    /// The folder it is in, as its file's path names it.
    dir: String,
    /// It is a game system's own, in its `theme` folder.
    own: bool,
    span: Option<Span>,
}

impl Loader {
    pub(super) fn read_themes(&mut self, blocks: &Blocks, sheets: &[SheetDef]) -> Vec<ThemeDef> {
        let mut written: BTreeMap<String, Written> = BTreeMap::new();
        for (file, block) in blocks {
            let Some(theme) = self.read_theme(*file, block) else {
                continue;
            };
            if let Some(first) = written.get(&theme.name) {
                self.defined_twice("theme", &theme.name, theme.span, first.span);
                continue;
            }
            written.insert(theme.name.clone(), theme);
        }
        let mut named: Vec<(String, Option<Span>)> = Vec::new();
        for s in sheets {
            if let Some(t) = &s.theme
                && !named.iter().any(|(n, _)| n == t)
            {
                named.push((t.clone(), s.span));
            }
        }
        named
            .into_iter()
            .filter_map(|(name, span)| self.fold_theme(&written, &name, span))
            .collect()
    }

    fn read_theme(&mut self, file: u32, block: &Block) -> Option<Written> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("theme `{name}`");
        let path = self.sources.files.get(file as usize)?.path.clone();
        let dir = Path::new(&path)
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let own = Path::new(&dir).file_name().is_some_and(|f| f == "theme");
        let span = self.span(file, block);
        if !own
            && Path::new(&dir)
                .file_name()
                .is_some_and(|f| f != name.as_str())
        {
            self.diags.push(
                Diagnostic::new(span, format!("{what} is in a folder of another name")).with_help(
                    format!(
                        "a shared theme lives in `themes/{name}`, so it can be found by its name"
                    ),
                ),
            );
        }
        let mut r = Reader::new(file, &block.body, what).shaped(&shapes::THEME, None);
        let extends = r.attribute("extends");
        let css = r.attribute("css");
        let shapes = r.blocks("shape");
        let marks = r.blocks("mark");
        let sources = r.blocks("source");
        r.finish(&mut self.diags);
        let at = |this: &Self, a: Option<&hcl_edit::structure::Attribute>| {
            a.and_then(|a| this.span(file, a))
        };
        let extends_span = at(self, extends);
        let css_span = at(self, css);
        let mut out = Written {
            extends: self.string(file, extends).map(|e| (e, extends_span)),
            css: self.string(file, css).map(|c| (c, css_span)),
            shapes: Vec::new(),
            marks: Vec::new(),
            sources: Vec::new(),
            dir,
            own,
            span,
            name,
        };
        for b in shapes {
            let Some(name) = self.nested_name(file, b) else {
                continue;
            };
            let mut r = Reader::new(file, &b.body, format!("shape `{name}`"))
                .shaped(&shapes::THEME_SHAPE, None);
            let image = r.attribute("image");
            r.finish(&mut self.diags);
            if let Some(image) =
                self.required_string(file, image, b, "image", &format!("shape `{name}`"))
            {
                out.shapes.push(ThemeShape { name, image });
            }
        }
        for b in marks {
            let Some(name) = self.nested_name(file, b) else {
                continue;
            };
            let mut r = Reader::new(file, &b.body, format!("mark `{name}`"))
                .shaped(&shapes::THEME_MARK, None);
            let label = r.attribute("label");
            let symbol = r.attribute("symbol");
            r.finish(&mut self.diags);
            let what = format!("mark `{name}`");
            if let Some(label) = self.required_string(file, label, b, "label", &what) {
                out.marks.push(ThemeMark {
                    label,
                    symbol: self.string(file, symbol),
                    name,
                });
            }
        }
        for b in sources {
            let Some(name) = self.nested_name(file, b) else {
                continue;
            };
            let what = format!("source `{name}`");
            let mut r =
                Reader::new(file, &b.body, what.clone()).shaped(&shapes::THEME_SOURCE, None);
            let ty = r.attribute("type");
            let label = r.attribute("label");
            r.finish(&mut self.diags);
            let span = self.span(file, b);
            // A shared theme names types of games it does not know, so the
            // type is a name, checked against a game system only where it
            // has a sheet with this theme.
            let entity_type = match self.expr(file, ty) {
                Some(e) => match &e.kind {
                    ExprKind::Var(t) | ExprKind::String(t) => Some(t.clone()),
                    _ => {
                        self.error(
                            e.span,
                            "`type` is the name of an entity type, e.g. `type = race`",
                        );
                        None
                    }
                },
                None => {
                    self.missing(
                        file,
                        b,
                        "type",
                        format!("{what} needs `type`, the entity type it colours"),
                    );
                    None
                }
            };
            let label = self.required_string(file, label, b, "label", &what);
            if let (Some(entity_type), Some(label)) = (entity_type, label) {
                out.sources.push((
                    ThemeSource {
                        name,
                        entity_type,
                        label,
                    },
                    span,
                ));
            }
        }
        Some(out)
    }

    pub(super) fn required_string(
        &mut self,
        file: u32,
        attr: Option<&hcl_edit::structure::Attribute>,
        block: &Block,
        key: &str,
        what: &str,
    ) -> Option<String> {
        if attr.is_none() {
            self.missing(file, block, key, format!("{what} needs `{key}`"));
        }
        self.string(file, attr)
    }

    /// A theme, with what it extends folded in: the furthest first, so a
    /// nearer theme's shapes, marks, sources and pictures replace those of
    /// the same name.
    fn fold_theme(
        &mut self,
        written: &BTreeMap<String, Written>,
        name: &str,
        named_at: Option<Span>,
    ) -> Option<ThemeDef> {
        let mut chain: Vec<&Written> = Vec::new();
        let mut at = name.to_string();
        let mut span = named_at;
        loop {
            let Some(theme) = written.get(&at) else {
                let mut d = Diagnostic::new(span, format!("there is no theme `{at}`"));
                d = d.with_help("a theme is a `theme.charmrpg` in `content/themes/<name>`, or in the game system's `theme` folder");
                self.diags.push(d);
                return None;
            };
            if chain.iter().any(|t| t.name == theme.name) {
                self.error(theme.span, format!("theme `{}` extends itself", theme.name));
                return None;
            }
            chain.push(theme);
            match &theme.extends {
                Some((next, s)) => {
                    at = next.clone();
                    span = *s;
                }
                None => break,
            }
        }
        chain.reverse();
        let mut def = ThemeDef {
            name: name.to_string(),
            chain: Vec::new(),
            shapes: Vec::new(),
            marks: Vec::new(),
            sources: Vec::new(),
            pictures: Vec::new(),
            span: chain.last().and_then(|t| t.span),
        };
        for theme in chain {
            let system = theme.own.then(|| self.own_system.clone()).flatten();
            if let Some((css, span)) = &theme.css
                && let Some(text) = self.theme_file(&theme.dir, css, *span)
                && let Some(problem) = css_problem(&text)
            {
                self.diags.push(
                    Diagnostic::new(*span, format!("stylesheet `{css}` cannot be used: {problem}"))
                        .with_help("a theme's stylesheet styles the sheet's components, and is served inside the sheet's selector (see Themes in docs/dsl/sheets.md)"),
                );
            }
            def.chain.push(ThemeHome {
                theme: theme.name.clone(),
                system: system.clone(),
                css: theme.css.as_ref().map(|(c, _)| c.clone()),
            });
            for picture in self.theme_pictures(&theme.dir, theme.span) {
                let (file, ids, view_box) = picture;
                def.pictures.retain(|p| p.file != file);
                def.pictures.push(ThemePicture {
                    file,
                    theme: theme.name.clone(),
                    system: system.clone(),
                    ids,
                    view_box,
                });
            }
            for s in &theme.shapes {
                def.shapes.retain(|x| x.name != s.name);
                def.shapes.push(s.clone());
            }
            for m in &theme.marks {
                def.marks.retain(|x| x.name != m.name);
                def.marks.push(m.clone());
            }
            for (s, span) in &theme.sources {
                let known = self
                    .names
                    .get(&super::Kind::EntityType)
                    .is_some_and(|t| t.contains_key(&s.entity_type));
                if !known {
                    // A shared theme colours types of other games too.
                    if theme.own {
                        self.error(*span, format!("unknown entity type `{}`", s.entity_type));
                    }
                    continue;
                }
                def.sources.retain(|x| x.name != s.name);
                def.sources.push(s.clone());
            }
        }
        let pictures: Vec<String> = def.pictures.iter().map(|p| p.file.clone()).collect();
        let has = |file: &str| {
            pictures
                .iter()
                .any(|p| p == file.split('#').next().unwrap_or(file))
        };
        let span = def.span;
        for s in &def.shapes {
            if !has(&s.image) {
                self.error(
                    span,
                    format!(
                        "shape `{}` names `{}`, which is not an SVG file of the theme",
                        s.name, s.image
                    ),
                );
            }
        }
        for m in &def.marks {
            if let Some(symbol) = &m.symbol
                && !has(symbol)
            {
                self.error(
                    span,
                    format!(
                        "mark `{}` names `{symbol}`, which is not an SVG file of the theme",
                        m.name
                    ),
                );
            }
        }
        Some(def)
    }

    /// The SVG files in a theme's folder, by name, each checked, with the
    /// ids of its elements.
    fn theme_pictures(
        &mut self,
        dir: &str,
        span: Option<Span>,
    ) -> Vec<(String, Vec<String>, Option<String>)> {
        let mut names: Vec<String> = if self.from_disk {
            std::fs::read_dir(dir)
                .map(|entries| {
                    entries
                        .flatten()
                        .filter_map(|e| e.file_name().to_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default()
        } else {
            let prefix = format!("{dir}/");
            self.theme_texts
                .keys()
                .filter_map(|p| p.strip_prefix(&prefix).map(String::from))
                .collect()
        };
        names.retain(|n| n.ends_with(".svg") && is_theme_file(n));
        names.sort();
        let mut out = Vec::new();
        for name in names {
            let Some(text) = self.theme_file(dir, &name, span) else {
                continue;
            };
            if let Some(problem) = svg_problem(&text) {
                self.diags.push(
                    Diagnostic::new(
                        span,
                        format!("picture `{name}` of the theme cannot be used: {problem}"),
                    )
                    .with_help(
                        "a theme's SVG is a picture, never code (see Themes in docs/dsl/sheets.md)",
                    ),
                );
                continue;
            }
            out.push((name, svg_ids(&text), svg_view_box(&text)));
        }
        out
    }

    /// The text of a theme's file, from disk, or from the files given with
    /// the sources.
    fn theme_file(&mut self, dir: &str, name: &str, span: Option<Span>) -> Option<String> {
        if !is_theme_file(name) {
            self.diags.push(
                Diagnostic::new(span, format!("`{name}` cannot be a theme's file"))
                    .with_help("a theme's file is a `.css` or `.svg` file in its own folder, named with letters, digits, `-`, `_` and `.`"),
            );
            return None;
        }
        let path = format!("{dir}/{name}");
        if !self.from_disk {
            let text = self.theme_texts.get(&path).cloned();
            if text.is_none() {
                self.error(span, format!("the theme has no file `{name}`"));
            }
            return text;
        }
        match std::fs::read_to_string(Path::new(dir).join(name)) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.error(span, format!("the theme has no file `{name}`"));
                None
            }
            // There, but not to be read, e.g. a folder, or not the server's to read
            Err(e) => {
                self.error(
                    span,
                    format!("the theme's file `{name}` cannot be read: {e}"),
                );
                None
            }
        }
    }
}
