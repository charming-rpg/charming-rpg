//! Reading the attributes and blocks of one block, and reporting what is left
//! over.

use hcl_edit::Span as _;
use hcl_edit::structure::{Attribute, Block, BlockLabel, Body, Structure};

use crate::diag::{Diagnostic, Span, closest};
use crate::expr::{Expr, ExprKind, TemplatePart, convert};
use crate::shapes::{Shape, Value};

thread_local! {
    /// What a load found wrong with marks in prose, and with marks in names,
    /// said where the field is written (see A few marks in prose in DSL.md).
    /// Warnings, which `run` takes when it has the game.
    static PROSE_WARNINGS: std::cell::RefCell<Vec<Diagnostic>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The warnings about prose noted since the last call, each once.
pub(super) fn take_prose_warnings() -> Vec<Diagnostic> {
    let all = PROSE_WARNINGS.with(|w| std::mem::take(&mut *w.borrow_mut()));
    let mut out: Vec<Diagnostic> = Vec::new();
    for d in all {
        if !out.contains(&d) {
            out.push(d);
        }
    }
    out
}

/// What a text says as written, with a stand-in for what a template works
/// out. Only literal text can be checked: anything else is `None`.
fn literal_text(e: &Expr) -> Option<String> {
    match &e.kind {
        ExprKind::String(s) => Some(s.clone()),
        ExprKind::Template(parts) => Some(
            parts
                .iter()
                .map(|p| match p {
                    TemplatePart::Literal(s) => s.as_str(),
                    _ => "x",
                })
                .collect(),
        ),
        _ => None,
    }
}

/// Notes what is wrong with the marks of `prose` (a field which takes prose),
/// or what looks like a mark in a `name` or a `label`, which is shown as written.
fn note_marks(file: u32, key: &str, prose: bool, value: &hcl_edit::expr::Expression) {
    let Ok(e) = convert(value, file) else {
        return;
    };
    let Some(text) = literal_text(&e) else {
        return;
    };
    let mut found = Vec::new();
    if prose {
        for w in crate::prose::warnings(&text) {
            found.push(
                Diagnostic::new(e.span, format!("{w} in `{key}`")).with_help(
                    "prose has `**strong**`, `*emphasis*`, lines starting `- `, and tables of `|` rows (see A few marks in prose in DSL.md); only its literal text is checked, not what a template works out",
                ),
            );
        }
    } else if crate::prose::has_marks(&text) {
        found.push(
            Diagnostic::new(
                e.span,
                format!("`{key}` has a `**`, or a line starting `- ` or `|`, which a `{key}` shows as written"),
            )
            .with_help("only prose, such as a `description` or `help`, has marks"),
        );
    }
    PROSE_WARNINGS.with(|w| w.borrow_mut().extend(found));
}

/// Reads the arguments and nested blocks of one block, and reports any it was
/// not asked for.
pub(super) struct Reader<'a> {
    pub(super) file: u32,
    pub(super) body: &'a Body,
    pub(super) what: String,
    pub(super) allowed: Vec<&'static str>,
    pub(super) used: Vec<bool>,
    /// The block's declared shape, and the type of the block it is in, if
    /// it has one: every key read must be one the shape has (see
    /// `crate::shapes`).
    shape: Option<(&'static Shape, Option<&'static str>)>,
}

impl<'a> Reader<'a> {
    pub(super) fn new(file: u32, body: &'a Body, what: impl Into<String>) -> Self {
        Reader {
            file,
            body,
            what: what.into(),
            allowed: Vec::new(),
            used: vec![false; body.len()],
            shape: None,
        }
    }

    /// A reader of a block with a declared shape, in a block of type
    /// `parent` if it is in one, e.g. a rule of a `status`.
    pub(super) fn shaped(mut self, shape: &'static Shape, parent: Option<&'static str>) -> Self {
        self.shape = Some((shape, parent));
        self
    }

    /// A key read which the shape does not declare is the loader's mistake,
    /// not the author's: the shape and the loader must agree, so the
    /// workshop's blocks offer what the loader takes.
    fn declared(&self, key: &str) {
        if let Some((shape, _)) = self.shape {
            debug_assert!(
                shape.has(key),
                "the loader reads `{key}` of {}, which its shape does not declare",
                self.what
            );
        }
    }

    pub(super) fn attribute(&mut self, key: &'static str) -> Option<&'a Attribute> {
        self.declared(key);
        self.allowed.push(key);
        for (i, s) in self.body.iter().enumerate() {
            if let Structure::Attribute(a) = s
                && a.key.as_str() == key
            {
                self.used[i] = true;
                #[cfg(debug_assertions)]
                if let (Some((shape, _)), Some(range)) = (self.shape, a.value.span()) {
                    crate::shapes::note_value((shape.id, key), Span::new(self.file, range));
                }
                self.note_marks(key, a);
                return Some(a);
            }
        }
        None
    }

    /// Notes the marks of a prose field, or of a `name` or a `label`.
    fn note_marks(&self, key: &str, a: &Attribute) {
        let Some((shape, _)) = self.shape else {
            return;
        };
        let Some(field) = shape.fields.iter().find(|f| f.key == key) else {
            return;
        };
        match field.value {
            Value::Prose => note_marks(self.file, key, true, &a.value),
            Value::Text if matches!(key, "name" | "label") => {
                note_marks(self.file, key, false, &a.value)
            }
            _ => {}
        }
    }

    pub(super) fn blocks(&mut self, ident: &'static str) -> Vec<&'a Block> {
        self.declared(ident);
        self.allowed.push(ident);
        let mut found = Vec::new();
        for (i, s) in self.body.iter().enumerate() {
            if let Structure::Block(b) = s
                && b.ident.as_str() == ident
            {
                self.used[i] = true;
                found.push(b);
            }
        }
        found
    }

    /// Attributes not yet read, e.g. the attribute values of an entity.
    pub(super) fn remaining_attributes(&mut self) -> Vec<&'a Attribute> {
        let mut found = Vec::new();
        for (i, s) in self.body.iter().enumerate() {
            if let Structure::Attribute(a) = s
                && !self.used[i]
            {
                self.used[i] = true;
                found.push(a);
            }
        }
        found
    }

    /// Blocks not yet read, as the blocks of a `make` are, which are its
    /// kind's own and read when it is answered.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(super) fn remaining_blocks(&mut self) -> Vec<&'a Block> {
        let mut found = Vec::new();
        for (i, s) in self.body.iter().enumerate() {
            if let Structure::Block(b) = s
                && !self.used[i]
            {
                self.used[i] = true;
                found.push(b);
            }
        }
        found
    }

    pub(super) fn finish(self, diags: &mut Vec<Diagnostic>) {
        // What a shaped block was asked for, for the tests which hold each
        // shape to the loader (see `crate::shapes::asked`)
        #[cfg(debug_assertions)]
        if let Some((shape, parent)) = self.shape {
            crate::shapes::note((shape.id, parent), &self.allowed);
        }
        for (i, s) in self.body.iter().enumerate() {
            if self.used[i] {
                continue;
            }
            let (name, span, noun) = match s {
                Structure::Attribute(a) => (a.key.as_str(), a.span(), "argument"),
                Structure::Block(b) => (b.ident.as_str(), b.span(), "block"),
            };
            let mut d = Diagnostic::new(
                span.map(|r| Span::new(self.file, r)),
                format!("unknown {noun} `{name}` in {}", self.what),
            );
            // A shaped block suggests only what it may hold where it is
            let suggested = match self.shape {
                Some((shape, parent)) => closest(name, shape.allowed(parent)),
                None => closest(name, self.allowed.iter().copied()),
            };
            if let Some(c) = suggested {
                d = d.with_help(format!("did you mean `{c}`?"));
            }
            diags.push(d);
        }
    }
}

/// Notes the marks of a prose value which a reader cannot know is prose,
/// such as a sheet's `text` part.
pub(super) fn note_prose(file: u32, key: &str, a: &Attribute) {
    note_marks(file, key, true, &a.value);
}

pub(super) fn label_text(label: &BlockLabel) -> &str {
    match label {
        BlockLabel::Ident(i) => i.as_str(),
        BlockLabel::String(s) => s.value(),
    }
}
