//! The engine's own expression syntax tree, converted from `hcl-edit`'s, so
//! that definitions can be stored as JSON and evaluated by the engine.

use hcl_edit::Span as _;
use hcl_edit::expr::{
    BinaryOperator, Expression, ObjectKey, Traversal, TraversalOperator, UnaryOperator,
};
use hcl_edit::template::{Directive, Element, Template};
use serde::{Deserialize, Serialize};

use crate::decimal::Decimal;
use crate::diag::{Diagnostic, Span};
use crate::geometry::{Area, Point};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Expr {
    pub kind: ExprKind,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// How deep an expression may nest (see `Expr::nesting`). Content nests
/// about 13 deep at most. The checker, the engine and reading definitions
/// back from JSON each go down an expression one level at a time, so the
/// limit keeps them all within the stack, in the browser too.
pub const MAX_NESTING: usize = 64;
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ExprKind {
    Null,
    Bool(bool),
    Number(Decimal),
    String(String),
    Template(Vec<TemplatePart>),
    Array(Vec<Expr>),
    Object(Vec<(String, Expr)>),
    Var(String),
    GetAttr(Box<Expr>, String),
    Index(Box<Expr>, Box<Expr>),
    Unary(UnaryOp, Box<Expr>),
    Binary(BinaryOp, Box<Expr>, Box<Expr>),
    Cond(Box<Expr>, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
    For {
        var: String,
        collection: Box<Expr>,
        value: Box<Expr>,
        #[serde(skip_serializing_if = "Option::is_none")]
        cond: Option<Box<Expr>>,
        /// `i` in `[for i, e in list : ...]`: the place of each item, from 0
        /// (see `for i, e in` in MVP36.md).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        index: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TemplatePart {
    Literal(String),
    Interp(Expr),
    If {
        cond: Expr,
        then: Vec<TemplatePart>,
        otherwise: Vec<TemplatePart>,
    },
    For {
        var: String,
        collection: Expr,
        body: Vec<TemplatePart>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnaryOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinaryOp {
    Eq,
    NotEq,
    Less,
    LessEq,
    Greater,
    GreaterEq,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    And,
    Or,
}

impl Expr {
    pub fn new(kind: ExprKind, span: Option<Span>) -> Self {
        Expr { kind, span }
    }

    /// `kind.name`, e.g. `entity.rabbit`.
    pub fn qualified(kind: &str, name: &str, span: Option<Span>) -> Self {
        Expr::new(
            ExprKind::GetAttr(
                Box::new(Expr::new(ExprKind::Var(kind.to_string()), span)),
                name.to_string(),
            ),
            span,
        )
    }

    /// The text written here, if it is plain text in quotes and works nothing
    /// out, as `"The warden waits."` does.
    pub fn literal(&self) -> Option<&str> {
        match &self.kind {
            ExprKind::String(s) => Some(s),
            _ => None,
        }
    }

    /// The number written here, if it is a fixed one.
    pub fn number(&self) -> Option<Decimal> {
        match &self.kind {
            ExprKind::Number(n) => Some(*n),
            ExprKind::Unary(UnaryOp::Neg, inner) => inner.number()?.checked_neg(),
            _ => None,
        }
    }

    /// The point written here, if it is a fixed one, e.g. `point(2, 7)`.
    pub fn point(&self) -> Option<Point> {
        match &self.kind {
            ExprKind::Call(f, args) if f == "point" && args.len() == 2 => {
                Some(Point::new(args[0].number()?, args[1].number()?))
            }
            _ => None,
        }
    }

    /// The area written here, if it is a fixed one, e.g.
    /// `circle(point(2, 7), 10)`.
    pub fn area(&self) -> Option<Area> {
        let ExprKind::Call(f, args) = &self.kind else {
            return None;
        };
        match (f.as_str(), args.as_slice()) {
            ("circle", [centre, radius]) => Some(Area::Circle {
                centre: centre.point()?,
                radius: radius.number()?,
            }),
            ("ring", [centre, outer, inner]) => Some(Area::Ring {
                centre: centre.point()?,
                outer: outer.number()?,
                inner: inner.number()?,
            }),
            ("square", [centre, side]) => Some(Area::Square {
                centre: centre.point()?,
                side: side.number()?,
                start: None,
            }),
            ("square", [centre, side, start]) => Some(Area::Square {
                centre: centre.point()?,
                side: side.number()?,
                start: Some(start.point()?),
            }),
            ("line", [from, to, width]) => Some(Area::Line {
                from: from.point()?,
                to: to.point()?,
                width: width.number()?,
            }),
            ("cone", [from, towards, length, spread]) => Some(Area::Cone {
                from: from.point()?,
                towards: towards.point()?,
                length: length.number()?,
                spread: spread.number()?,
            }),
            _ => None,
        }
    }

    /// If this is a reference path such as `self.hand.BONK`, its root name and
    /// attribute names.
    pub fn path(&self) -> Option<(&str, Vec<&str>)> {
        match &self.kind {
            ExprKind::Var(name) => Some((name, Vec::new())),
            ExprKind::GetAttr(inner, attr) => {
                let (root, mut rest) = inner.path()?;
                rest.push(attr);
                Some((root, rest))
            }
            _ => None,
        }
    }

    /// Whether this expression reads `self`, anywhere in it.
    pub fn reads_self(&self) -> bool {
        let mut reads = false;
        self.walk(&mut |x| {
            if matches!(&x.kind, ExprKind::Var(name) if name == "self") {
                reads = true;
            }
        });
        reads
    }

    /// The longest reference paths in this expression, e.g. `roll.r.flags`
    /// rather than `roll` and `roll.r` as well.
    pub fn longest_paths(&self) -> Vec<&Expr> {
        let mut out = Vec::new();
        collect_paths(self, &mut out);
        out
    }

    /// Calls `f` on this expression and every expression inside it.
    pub fn walk(&self, f: &mut dyn FnMut(&Expr)) {
        f(self);
        match &self.kind {
            ExprKind::Null
            | ExprKind::Bool(_)
            | ExprKind::Number(_)
            | ExprKind::String(_)
            | ExprKind::Var(_) => {}
            ExprKind::Template(parts) => walk_parts(parts, f),
            ExprKind::Array(items) | ExprKind::Call(_, items) => {
                items.iter().for_each(|e| e.walk(f));
            }
            ExprKind::Object(fields) => fields.iter().for_each(|(_, e)| e.walk(f)),
            ExprKind::GetAttr(inner, _) | ExprKind::Unary(_, inner) => inner.walk(f),
            ExprKind::Index(a, b) | ExprKind::Binary(_, a, b) => {
                a.walk(f);
                b.walk(f);
            }
            ExprKind::Cond(a, b, c) => {
                a.walk(f);
                b.walk(f);
                c.walk(f);
            }
            ExprKind::For {
                collection,
                value,
                cond,
                ..
            } => {
                collection.walk(f);
                value.walk(f);
                if let Some(c) = cond {
                    c.walk(f);
                }
            }
        }
    }
}

impl Expr {
    /// Calls `f` on this expression and, while `f` returns true, on every
    /// expression inside it, so `f` can replace what it is given.
    pub fn walk_mut(&mut self, f: &mut dyn FnMut(&mut Expr) -> bool) {
        if !f(self) {
            return;
        }
        match &mut self.kind {
            ExprKind::Null
            | ExprKind::Bool(_)
            | ExprKind::Number(_)
            | ExprKind::String(_)
            | ExprKind::Var(_) => {}
            ExprKind::Template(parts) => walk_parts_mut(parts, f),
            ExprKind::Array(items) | ExprKind::Call(_, items) => {
                items.iter_mut().for_each(|e| e.walk_mut(f));
            }
            ExprKind::Object(fields) => fields.iter_mut().for_each(|(_, e)| e.walk_mut(f)),
            ExprKind::GetAttr(inner, _) | ExprKind::Unary(_, inner) => inner.walk_mut(f),
            ExprKind::Index(a, b) | ExprKind::Binary(_, a, b) => {
                a.walk_mut(f);
                b.walk_mut(f);
            }
            ExprKind::Cond(a, b, c) => {
                a.walk_mut(f);
                b.walk_mut(f);
                c.walk_mut(f);
            }
            ExprKind::For {
                collection,
                value,
                cond,
                ..
            } => {
                collection.walk_mut(f);
                value.walk_mut(f);
                if let Some(c) = cond {
                    c.walk_mut(f);
                }
            }
        }
    }

    /// How deep the expression nests: 1 for one with nothing inside it, and
    /// one more for each level, e.g. 3 for `a + b + c`, which is `(a + b) + c`.
    pub fn nesting(&self) -> usize {
        let inner = match &self.kind {
            ExprKind::Null
            | ExprKind::Bool(_)
            | ExprKind::Number(_)
            | ExprKind::String(_)
            | ExprKind::Var(_) => 0,
            ExprKind::Template(parts) => parts_nesting(parts),
            ExprKind::Array(items) | ExprKind::Call(_, items) => {
                items.iter().map(Expr::nesting).max().unwrap_or(0)
            }
            ExprKind::Object(fields) => fields.iter().map(|(_, e)| e.nesting()).max().unwrap_or(0),
            ExprKind::GetAttr(inner, _) | ExprKind::Unary(_, inner) => inner.nesting(),
            ExprKind::Index(a, b) | ExprKind::Binary(_, a, b) => a.nesting().max(b.nesting()),
            ExprKind::Cond(a, b, c) => a.nesting().max(b.nesting()).max(c.nesting()),
            ExprKind::For {
                collection,
                value,
                cond,
                ..
            } => collection
                .nesting()
                .max(value.nesting())
                .max(cond.as_ref().map_or(0, |c| c.nesting())),
        };
        1 + inner
    }

    /// Gives this expression, and every one inside it, the span `span`, e.g.
    /// for text read from a table's cell.
    pub fn respan(&mut self, span: Option<Span>) {
        self.walk_mut(&mut |e| {
            e.span = span;
            true
        });
    }
}

fn walk_parts_mut(parts: &mut [TemplatePart], f: &mut dyn FnMut(&mut Expr) -> bool) {
    for part in parts {
        match part {
            TemplatePart::Literal(_) => {}
            TemplatePart::Interp(e) => e.walk_mut(f),
            TemplatePart::If {
                cond,
                then,
                otherwise,
            } => {
                cond.walk_mut(f);
                walk_parts_mut(then, f);
                walk_parts_mut(otherwise, f);
            }
            TemplatePart::For {
                collection, body, ..
            } => {
                collection.walk_mut(f);
                walk_parts_mut(body, f);
            }
        }
    }
}

/// Text with `${...}` in it, e.g. a table's cell in a column with
/// `template = true`, as an expression. Every part of it has the span `span`.
pub fn template_from_text(text: &str, span: Option<Span>) -> Result<Expr, String> {
    let template = hcl_edit::parser::parse_template(text).map_err(|e| e.message().to_string())?;
    let parts =
        convert_template(&template, span.map_or(0, |s| s.file), 1).map_err(|d| d.message)?;
    let mut e = Expr::new(template_kind(parts), span);
    e.respan(span);
    Ok(e)
}

fn collect_paths<'e>(e: &'e Expr, out: &mut Vec<&'e Expr>) {
    if matches!(e.kind, ExprKind::GetAttr(..) | ExprKind::Var(_)) && e.path().is_some() {
        out.push(e);
        return;
    }
    match &e.kind {
        ExprKind::Null
        | ExprKind::Bool(_)
        | ExprKind::Number(_)
        | ExprKind::String(_)
        | ExprKind::Var(_) => {}
        ExprKind::Template(p) => collect_part_paths(p, out),
        ExprKind::Array(items) | ExprKind::Call(_, items) => {
            items.iter().for_each(|i| collect_paths(i, out))
        }
        ExprKind::Object(fields) => fields.iter().for_each(|(_, f)| collect_paths(f, out)),
        ExprKind::GetAttr(inner, _) | ExprKind::Unary(_, inner) => collect_paths(inner, out),
        ExprKind::Index(a, b) | ExprKind::Binary(_, a, b) => {
            collect_paths(a, out);
            collect_paths(b, out);
        }
        ExprKind::Cond(c, a, b) => {
            collect_paths(c, out);
            collect_paths(a, out);
            collect_paths(b, out);
        }
        ExprKind::For {
            collection,
            value,
            cond,
            ..
        } => {
            collect_paths(collection, out);
            collect_paths(value, out);
            if let Some(c) = cond {
                collect_paths(c, out);
            }
        }
    }
}

fn collect_part_paths<'e>(parts: &'e [TemplatePart], out: &mut Vec<&'e Expr>) {
    for p in parts {
        match p {
            TemplatePart::Literal(_) => {}
            TemplatePart::Interp(e) => collect_paths(e, out),
            TemplatePart::If {
                cond,
                then,
                otherwise,
            } => {
                collect_paths(cond, out);
                collect_part_paths(then, out);
                collect_part_paths(otherwise, out);
            }
            TemplatePart::For {
                collection, body, ..
            } => {
                collect_paths(collection, out);
                collect_part_paths(body, out);
            }
        }
    }
}

/// How deep a template's parts nest, an `%{ if }` or `%{ for }` being one
/// level.
fn parts_nesting(parts: &[TemplatePart]) -> usize {
    parts
        .iter()
        .map(|part| match part {
            TemplatePart::Literal(_) => 0,
            TemplatePart::Interp(e) => e.nesting(),
            TemplatePart::If {
                cond,
                then,
                otherwise,
            } => {
                1 + cond
                    .nesting()
                    .max(parts_nesting(then))
                    .max(parts_nesting(otherwise))
            }
            TemplatePart::For {
                collection, body, ..
            } => 1 + collection.nesting().max(parts_nesting(body)),
        })
        .max()
        .unwrap_or(0)
}

fn walk_parts(parts: &[TemplatePart], f: &mut dyn FnMut(&Expr)) {
    for part in parts {
        match part {
            TemplatePart::Literal(_) => {}
            TemplatePart::Interp(e) => e.walk(f),
            TemplatePart::If {
                cond,
                then,
                otherwise,
            } => {
                cond.walk(f);
                walk_parts(then, f);
                walk_parts(otherwise, f);
            }
            TemplatePart::For {
                collection, body, ..
            } => {
                collection.walk(f);
                walk_parts(body, f);
            }
        }
    }
}

/// Converts an `hcl-edit` expression from file `file`.
pub fn convert(expr: &Expression, file: u32) -> Result<Expr, Diagnostic> {
    convert_at(expr, file, 1)
}

/// How deep `convert` goes before it stops building. Twice what an
/// expression may nest, so the loader can still say how deep a modest
/// excess is, and no expression, however long, makes a tree deep enough to
/// overflow the stack of a thread that checks it.
const CONVERT_LIMIT: usize = 2 * MAX_NESTING;

/// `convert`, for an expression `depth` deep (1 for the outermost).
fn convert_at(expr: &Expression, file: u32, depth: usize) -> Result<Expr, Diagnostic> {
    let span = expr.span().map(|r| Span::new(file, r));
    if depth > CONVERT_LIMIT {
        return Err(too_deep(span));
    }
    let kind = match expr {
        Expression::Null(_) => ExprKind::Null,
        Expression::Bool(b) => ExprKind::Bool(*b.value()),
        Expression::Number(n) => {
            // The number's own text, so decimals are read exactly, never
            // through floating point.
            let text = n.as_repr().map(|r| (**r).to_string());
            let parsed = match (text, n.value().as_i64()) {
                (Some(t), _) => Decimal::parse(t.trim()),
                (None, Some(i)) => {
                    Decimal::from_int(i).ok_or_else(|| "number too large".to_string())
                }
                (None, None) => Err("numbers must be written as digits, e.g. 2 or 0.5".to_string()),
            };
            match parsed {
                Ok(d) => ExprKind::Number(d),
                Err(message) => {
                    return Err(Diagnostic::new(span, message).with_help(
                        "numbers can have up to 3 decimal places, e.g. 2, 0.5 or 35.125",
                    ));
                }
            }
        }
        Expression::String(s) => ExprKind::String(s.value().clone()),
        Expression::Array(items) => ExprKind::Array(
            items
                .iter()
                .map(|e| convert_at(e, file, depth + 1))
                .collect::<Result<_, _>>()?,
        ),
        Expression::Object(object) => {
            let mut fields = Vec::new();
            for (key, value) in object {
                let name = match key {
                    ObjectKey::Ident(ident) => ident.as_str().to_string(),
                    ObjectKey::Expression(Expression::String(s)) => s.value().clone(),
                    ObjectKey::Expression(other) => {
                        return Err(Diagnostic::new(
                            other.span().map(|r| Span::new(file, r)),
                            "object keys must be names or quoted text",
                        ));
                    }
                };
                fields.push((name, convert_at(value.expr(), file, depth + 1)?));
            }
            ExprKind::Object(fields)
        }
        Expression::StringTemplate(t) => template_kind(convert_template(t, file, depth + 1)?),
        Expression::HeredocTemplate(h) => {
            template_kind(convert_template(&h.template, file, depth + 1)?)
        }
        Expression::Parenthesis(p) => return convert_at(p.inner(), file, depth),
        Expression::Variable(v) => ExprKind::Var(v.as_str().to_string()),
        Expression::Conditional(c) => ExprKind::Cond(
            Box::new(convert_at(&c.cond_expr, file, depth + 1)?),
            Box::new(convert_at(&c.true_expr, file, depth + 1)?),
            Box::new(convert_at(&c.false_expr, file, depth + 1)?),
        ),
        Expression::FuncCall(call) => {
            if !call.name.namespace.is_empty() || call.args.expand_final() {
                return Err(Diagnostic::new(
                    span,
                    "namespaced function calls and `...` arguments are not supported",
                ));
            }
            ExprKind::Call(
                call.name.name.as_str().to_string(),
                call.args
                    .iter()
                    .map(|e| convert_at(e, file, depth + 1))
                    .collect::<Result<_, _>>()?,
            )
        }
        Expression::Traversal(t) => {
            return convert_traversal(t, file, depth, span);
        }
        Expression::UnaryOp(u) => ExprKind::Unary(
            match u.operator.value() {
                UnaryOperator::Neg => UnaryOp::Neg,
                UnaryOperator::Not => UnaryOp::Not,
            },
            Box::new(convert_at(&u.expr, file, depth + 1)?),
        ),
        Expression::BinaryOp(b) => ExprKind::Binary(
            match b.operator.value() {
                BinaryOperator::Eq => BinaryOp::Eq,
                BinaryOperator::NotEq => BinaryOp::NotEq,
                BinaryOperator::Less => BinaryOp::Less,
                BinaryOperator::LessEq => BinaryOp::LessEq,
                BinaryOperator::Greater => BinaryOp::Greater,
                BinaryOperator::GreaterEq => BinaryOp::GreaterEq,
                BinaryOperator::Plus => BinaryOp::Add,
                BinaryOperator::Minus => BinaryOp::Sub,
                BinaryOperator::Mul => BinaryOp::Mul,
                BinaryOperator::Div => BinaryOp::Div,
                BinaryOperator::Mod => BinaryOp::Mod,
                BinaryOperator::And => BinaryOp::And,
                BinaryOperator::Or => BinaryOp::Or,
            },
            Box::new(convert_at(&b.lhs_expr, file, depth + 1)?),
            Box::new(convert_at(&b.rhs_expr, file, depth + 1)?),
        ),
        Expression::ForExpr(f) => {
            if f.key_expr.is_some() || f.grouping {
                return Err(Diagnostic::new(
                    span,
                    "only list `for` expressions are supported, `[for x in list : value]` or `[for i, x in list : value]`",
                ));
            }
            ExprKind::For {
                index: f.intro.key_var.as_ref().map(|k| k.as_str().to_string()),
                var: f.intro.value_var.as_str().to_string(),
                collection: Box::new(convert_at(&f.intro.collection_expr, file, depth + 1)?),
                value: Box::new(convert_at(&f.value_expr, file, depth + 1)?),
                cond: match &f.cond {
                    Some(c) => Some(Box::new(convert_at(&c.expr, file, depth + 1)?)),
                    None => None,
                },
            }
        }
    };
    Ok(Expr::new(kind, span))
}

/// A traversal, `a.b[c]`, as a tree with a level for each operator.
fn convert_traversal(
    t: &Traversal,
    file: u32,
    depth: usize,
    span: Option<Span>,
) -> Result<Expr, Diagnostic> {
    // The operators are a flat list, but each is a level of the tree.
    if depth + t.operators.len() > CONVERT_LIMIT {
        return Err(too_deep(span));
    }
    let mut current = convert_at(&t.expr, file, depth + t.operators.len() + 1)?;
    for (at, op) in t.operators.iter().enumerate() {
        let op_span = op.span().map(|r| Span::new(file, r));
        let whole = match (current.span, op_span) {
            (Some(a), Some(b)) => Some(Span { end: b.end, ..a }),
            (a, _) => a,
        };
        current = match op.value() {
            TraversalOperator::GetAttr(ident) => Expr::new(
                ExprKind::GetAttr(Box::new(current), ident.as_str().to_string()),
                whole,
            ),
            TraversalOperator::Index(index) => Expr::new(
                ExprKind::Index(
                    Box::new(current),
                    Box::new(convert_at(index, file, depth + t.operators.len() - at + 1)?),
                ),
                whole,
            ),
            TraversalOperator::LegacyIndex(i) => {
                let Some(n) = i64::try_from(*i.value()).ok().and_then(Decimal::from_int) else {
                    return Err(Diagnostic::new(op_span, "number too large"));
                };
                Expr::new(
                    ExprKind::Index(
                        Box::new(current),
                        Box::new(Expr::new(ExprKind::Number(n), op_span)),
                    ),
                    whole,
                )
            }
            TraversalOperator::AttrSplat(_) | TraversalOperator::FullSplat(_) => {
                return Err(
                    Diagnostic::new(op_span, "`*` splat expressions are not supported")
                        .with_help("use a `for` expression instead"),
                );
            }
        };
    }
    Ok(Expr::new(current.kind, span))
}

fn too_deep(span: Option<Span>) -> Diagnostic {
    Diagnostic::new(
        span,
        format!("this nests more than {CONVERT_LIMIT} deep, more than the {MAX_NESTING} an expression may"),
    )
    .with_help("give part of it a name, with a `let` or a `function`")
}

/// A file of text, read as a template, `${...}` and `%{ if }` and all, for
/// `text.<name>` (see Text in files in MVP36.md). Its last line's end is
/// not part of it.
pub fn template_from_file(text: &str, file: u32) -> Result<Expr, Diagnostic> {
    let text = text.strip_suffix('\n').unwrap_or(text);
    let whole = Some(Span::new(file, 0..text.len()));
    let template = hcl_edit::parser::parse_template(text).map_err(|e| {
        Diagnostic::new(
            whole,
            format!("this text cannot be read as a template: {}", e.message()),
        )
    })?;
    Ok(Expr::new(
        template_kind(convert_template(&template, file, 1)?),
        whole,
    ))
}

/// A template with only literal text is just a string.
fn template_kind(parts: Vec<TemplatePart>) -> ExprKind {
    match parts.as_slice() {
        [] => ExprKind::String(String::new()),
        [TemplatePart::Literal(s)] => ExprKind::String(s.clone()),
        _ => ExprKind::Template(parts),
    }
}

fn convert_template(
    template: &Template,
    file: u32,
    depth: usize,
) -> Result<Vec<TemplatePart>, Diagnostic> {
    let mut parts = Vec::new();
    for element in template {
        match element {
            Element::Literal(s) => parts.push(TemplatePart::Literal(s.value().clone())),
            Element::Interpolation(i) => {
                parts.push(TemplatePart::Interp(convert_at(&i.expr, file, depth + 1)?))
            }
            Element::Directive(d) => match d.as_ref() {
                Directive::If(if_directive) => parts.push(TemplatePart::If {
                    cond: convert_at(&if_directive.if_expr.cond_expr, file, depth + 1)?,
                    then: convert_template(&if_directive.if_expr.template, file, depth + 1)?,
                    otherwise: match &if_directive.else_expr {
                        Some(e) => convert_template(&e.template, file, depth + 1)?,
                        None => Vec::new(),
                    },
                }),
                Directive::For(for_directive) => {
                    if for_directive.for_expr.key_var.is_some() {
                        return Err(Diagnostic::new(
                            d.span().map(|r| Span::new(file, r)),
                            "template `for` directives take one variable, e.g. `%{ for x in list }`",
                        ));
                    }
                    parts.push(TemplatePart::For {
                        var: for_directive.for_expr.value_var.as_str().to_string(),
                        collection: convert_at(
                            &for_directive.for_expr.collection_expr,
                            file,
                            depth + 1,
                        )?,
                        body: convert_template(&for_directive.for_expr.template, file, depth + 1)?,
                    });
                }
            },
        }
    }
    Ok(parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(source: &str) -> Expr {
        convert(&hcl_edit::parser::parse_expr(source).unwrap(), 0).unwrap()
    }

    #[test]
    fn converts_paths_and_calls() {
        let e = parse("self.STR + default(self.hand.WEAPON_BONK, 0)");
        let ExprKind::Binary(BinaryOp::Add, lhs, rhs) = e.kind else {
            panic!("expected addition")
        };
        assert_eq!(lhs.path(), Some(("self", vec!["STR"])));
        let ExprKind::Call(name, args) = rhs.kind else {
            panic!("expected call")
        };
        assert_eq!(name, "default");
        assert_eq!(args[0].path(), Some(("self", vec!["hand", "WEAPON_BONK"])));
    }

    #[test]
    fn converts_templates_with_conditionals() {
        let e = parse(r#""Small. ${self.BONKED ? "Not move." : "Nose twitch."}""#);
        let ExprKind::Template(parts) = e.kind else {
            panic!("expected template")
        };
        assert_eq!(parts[0], TemplatePart::Literal("Small. ".into()));
        assert!(matches!(
            &parts[1],
            TemplatePart::Interp(Expr {
                kind: ExprKind::Cond(..),
                ..
            })
        ));
    }

    #[test]
    fn plain_strings_are_not_templates() {
        assert_eq!(parse(r#""Stone""#).kind, ExprKind::String("Stone".into()));
    }

    #[test]
    fn reads_decimals_exactly() {
        assert_eq!(
            parse("0.1").kind,
            ExprKind::Number(Decimal::parse("0.1").unwrap())
        );
        assert_eq!(
            parse("35.125").kind,
            ExprKind::Number(Decimal::parse("35.125").unwrap())
        );
        let parsed = hcl_edit::parser::parse_expr("0.1234").unwrap();
        let err = convert(&parsed, 0).unwrap_err();
        assert!(
            err.message.contains("more than 3 decimal places"),
            "{}",
            err.message
        );
    }

    #[test]
    fn an_index_too_large_is_said_and_not_taken_as_0() {
        let parsed = hcl_edit::parser::parse_expr("list.10000000000000000").unwrap();
        let err = convert(&parsed, 0).unwrap_err();
        assert_eq!(err.message, "number too large");
        let parsed = hcl_edit::parser::parse_expr("list.2").unwrap();
        assert!(convert(&parsed, 0).is_ok());
    }
}
