//! Expressions.

use std::collections::BTreeMap;

use super::shapes::{Kind, Scope, Shape, declaring_type, holder_types, narrowed, type_shape};
use super::{BUILTIN_ATTRIBUTES, Checker, is_block_root};
use crate::diag::{Diagnostic, Span, closest, unknown_help};
use crate::expr::{BinaryOp, Expr, ExprKind, TemplatePart, UnaryOp};
use crate::load::is_root_name;
use crate::model::{BlockKind, GameDefinition, ORIGIN, ORIGIN_KINDS, ParamType};

/// What the engine keeps on every instance of a status (see Expressions in docs/dsl/expressions.md).
pub(super) const INSTANCE_FIELDS: &[&str] = &[
    "target",
    "source",
    "use",
    "left",
    "stacks",
    "charges",
    "condition",
    "stops_acting",
    "status",
    "origin",
    "name",
    "description",
];

impl Checker<'_> {
    /// Checks a condition, which must be true or false.
    pub(super) fn condition(&mut self, e: &Expr, scope: &Scope, what: &str) {
        let shape = self.expr(e, scope);
        self.check_bool(e, &shape, what);
        self.warn_if_empty(e, scope, what);
    }

    /// Warns of `e` used where `null` is an error in play, as arithmetic, an
    /// order or a condition, when it may be `null` and nothing has shown it
    /// is not (see Null in docs/dsl/language-rules.md).
    pub(super) fn warn_if_empty(&mut self, e: &Expr, scope: &Scope, what: &str) {
        let Some(cause) = self.empty_cause(e, scope) else {
            return;
        };
        let shown = self.shown(e);
        let message = if cause == shown {
            format!(
                "`{shown}` can be nothing, and {what} cannot take nothing, so this fails in play then"
            )
        } else {
            format!(
                "`{shown}` is nothing when `{cause}` is, and {what} cannot take nothing, so this fails in play then"
            )
        };
        let fallback =
            if what.contains("arithmetic") || what.contains("comparison") || what == "`-`" {
                "0"
            } else {
                "false"
            };
        let help = match &e.kind {
            // Nothing is no distance: 0 would put what is off the map in reach
            ExprKind::Call(f, args) if f == "distance" && args.len() == 2 => {
                let (a, b) = (self.shown(&args[0]), self.shown(&args[1]));
                format!(
                    "it is nothing when the two are not on one map; to ask whether they are near, `in_range({a}, {b}, 30)` is false then, or check first, e.g. `{cause} != null && ...`"
                )
            }
            ExprKind::Call(f, _) if f == "direction" => format!(
                "it is nothing when the two are not on one map, or are on one point: check first, e.g. `{cause} != null && ...`"
            ),
            _ => format!(
                "say what nothing means, e.g. `default({shown}, {fallback})`, or check first, e.g. `{cause} != null && ...`"
            ),
        };
        let warning = Diagnostic::new(e.span, message).with_help(help);
        if !self.warnings.contains(&warning) {
            self.warnings.push(warning);
        }
    }

    /// What may make `e` `null`, written as in the source: an empty slot,
    /// e.g. `self.hand`, or a function which gives `null` for nothing found.
    /// `None` where it cannot be `null`, or is shown not to be.
    fn empty_cause(&mut self, e: &Expr, scope: &Scope) -> Option<String> {
        if self.known_not_null(e) {
            return None;
        }
        match &e.kind {
            ExprKind::GetAttr(inner, attr) => {
                if let Some(cause) = self.empty_cause(inner, scope) {
                    return Some(cause);
                }
                // What it is read on, without saying again what is wrong
                // with it, which was said as it was checked
                let (diags, warnings) = (self.diags.len(), self.warnings.len());
                let owner = self.expr(inner, scope);
                self.diags.truncate(diags);
                self.warnings.truncate(warnings);
                match owner {
                    Shape::Entity(t) if self.game.slot_of(&t, attr).is_some() => {
                        Some(self.shown(e))
                    }
                    _ => None,
                }
            }
            ExprKind::Call(f, _) if NOTHING_FOUND.contains(&f.as_str()) => Some(self.shown(e)),
            _ => None,
        }
    }

    /// Whether what is known here shows `e` is not `null`: it, or something
    /// read through it, was shown not to be.
    fn known_not_null(&self, e: &Expr) -> bool {
        let Some(path) = path_text(e).or_else(|| call_text(e)) else {
            return false;
        };
        self.not_null.iter().any(|p| {
            p == &path
                || p.strip_prefix(path.as_str())
                    .is_some_and(|rest| rest.starts_with('.'))
        })
    }

    /// `e` as it is written, for a message.
    fn shown(&self, e: &Expr) -> String {
        e.span
            .and_then(|s| self.game.sources.text(s))
            .map(str::to_string)
            .unwrap_or_else(|| written(e))
    }

    /// Checks `then` knowing what `cond` shows when it is `holds`, as the
    /// right of `&&` knows its left is true.
    pub(super) fn knowing<R>(
        &mut self,
        cond: &Expr,
        holds: bool,
        then: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let mark = self.not_null.len();
        null_facts(self.game, cond, holds, &mut self.not_null);
        let out = then(self);
        self.not_null.truncate(mark);
        out
    }

    /// `==` and `!=` between a reference to a block and anything else,
    /// which is never equal: a reference is not its name as text (see
    /// References to blocks in docs/dsl/language-rules.md).
    pub(super) fn check_same_kind(&mut self, span: Option<Span>, a: &Shape, b: &Shape) {
        let reference = |s: &Shape| {
            matches!(
                s,
                Shape::Block(_) | Shape::Definition(_) | Shape::Listed(_) | Shape::Grade(_)
            )
        };
        let (r, other) = if reference(a) {
            (a, b)
        } else if reference(b) {
            (b, a)
        } else {
            self.check_same_value_kind(span, a, b);
            return;
        };
        let same = match (r, other) {
            (_, Shape::Unknown) => true,
            (Shape::Block(x), Shape::Block(y)) => x == y,
            (Shape::Definition(_) | Shape::Listed(_), Shape::Definition(_) | Shape::Listed(_)) => {
                true
            }
            (Shape::Grade(x), Shape::Grade(y)) => match (x, y) {
                (Some(x), Some(y)) => x == y,
                _ => true,
            },
            _ => false,
        };
        if same {
            return;
        }
        let root = match r {
            Shape::Block(k) => k.root(),
            Shape::Grade(_) => "outcome.<outcome>",
            _ => "definition",
        };
        self.diags.push(
            Diagnostic::new(
                span,
                format!(
                    "this compares {} with {}, which are never equal",
                    r.describe(),
                    other.describe()
                ),
            )
            .with_help(format!(
                "a reference is not its name as text: compare it with another, e.g. `{root}.<name>`"
            )),
        );
    }

    /// `kind` of an origin compared with text which is not one of its
    /// kinds, e.g. `trigger.origin.kind == "attack"`, which is never true
    /// (see Origins in docs/dsl/rules.md).
    fn check_origin_kind(&mut self, a: &Expr, b: &Expr) {
        let is_kind = |e: &Expr| {
            // `trigger.origin.kind`, or a roll modifier's `origin.kind`
            matches!(&e.kind, ExprKind::GetAttr(owner, attr)
                if attr == "kind" && matches!(&owner.kind,
                    ExprKind::GetAttr(_, o) | ExprKind::Var(o) if o == ORIGIN))
        };
        let text = match (&a.kind, &b.kind) {
            (ExprKind::String(s), _) if is_kind(b) => Some((s, a.span)),
            (_, ExprKind::String(s)) if is_kind(a) => Some((s, b.span)),
            _ => None,
        };
        if let Some((kind, span)) = text
            && !ORIGIN_KINDS.contains(&kind.as_str())
        {
            let kinds: Vec<String> = ORIGIN_KINDS.iter().map(|k| format!("\"{k}\"")).collect();
            self.diags.push(
                Diagnostic::new(span, format!("an origin is never of kind `{kind}`"))
                    .with_help(format!("its kinds are {}", kinds.join(", "))),
            );
        }
    }

    /// `==` and `!=` between values of different kinds, e.g. a set and text,
    /// which are never equal: a fifth edition game's Wild Shape compared a monster's
    /// `KIND`, a set, with "beast".
    fn check_same_value_kind(&mut self, span: Option<Span>, a: &Shape, b: &Shape) {
        let (Some(x), Some(y)) = (value_kind(a), value_kind(b)) else {
            return;
        };
        if x == y {
            return;
        }
        let mut d = Diagnostic::new(
            span,
            format!(
                "this compares {} with {}, which are never equal",
                a.describe(),
                b.describe()
            ),
        );
        if x == "list" || y == "list" {
            d = d.with_help(
                "to ask whether a list holds a value, write `contains(<list>, <value>)`",
            );
        }
        self.diags.push(d);
    }

    /// `<`, `<=`, `>` and `>=` with a grade: grades of one outcome compare
    /// in its order, lowest first, and nothing else compares with a grade
    /// (see Outcomes in docs/dsl/rolls.md).
    fn check_grade_order(&mut self, span: Option<Span>, a: &Shape, b: &Shape) {
        let message = match (a, b) {
            (Shape::Grade(Some(x)), Shape::Grade(Some(y))) if x != y => format!(
                "this compares grades of outcome `{x}` and outcome `{y}`, which have no order between them"
            ),
            (Shape::Grade(_), Shape::Grade(_) | Shape::Unknown)
            | (Shape::Unknown, Shape::Grade(_)) => return,
            (Shape::Grade(_), other) | (other, Shape::Grade(_)) => format!(
                "this compares a grade with {}, which has no order with it",
                other.describe()
            ),
            _ => return,
        };
        self.diags.push(
            Diagnostic::new(span, message)
                .with_help("grades compare only with grades of the same outcome, e.g. `roll.check.grade >= outcome.skill.success`"),
        );
    }

    pub(super) fn check_bool(&mut self, e: &Expr, shape: &Shape, what: &str) {
        let wrong = is_not_of_kind(shape, Kind::Bool);
        if wrong {
            self.diags.push(
                Diagnostic::new(
                    e.span,
                    format!(
                        "{what} must be true or false, but this is {}",
                        shape.describe()
                    ),
                )
                .with_help(
                    "compare it with something, e.g. `self.<ATTRIBUTE> <= 0` or `self.<slot> != null`",
                ),
            );
        }
    }

    pub(super) fn expr(&mut self, e: &Expr, scope: &Scope) -> Shape {
        self.expr_for(e, scope, None)
    }

    /// Checks an expression and works out its shape. `derived` is the
    /// derived attribute this expression calculates, if any, so its reads of
    /// other derived attributes can be recorded for cycle detection.
    pub(super) fn expr_for(
        &mut self,
        e: &Expr,
        scope: &Scope,
        derived: Option<&(String, String)>,
    ) -> Shape {
        self.shorter(e);
        match &e.kind {
            ExprKind::Null => Shape::Unknown,
            ExprKind::Bool(_) => Shape::Value(Kind::Bool),
            ExprKind::Number(_) => Shape::Value(Kind::Number),
            ExprKind::String(_) => Shape::Value(Kind::Text),
            ExprKind::Template(parts) => {
                self.parts(parts, scope, derived);
                Shape::Value(Kind::Text)
            }
            ExprKind::Array(items) => {
                let shapes: Vec<Shape> = items
                    .iter()
                    .map(|i| self.expr_for(i, scope, derived))
                    .collect();
                match shapes.first() {
                    Some(Shape::Entity(t)) if shapes.iter().all(|s| s == &shapes[0]) => {
                        Shape::Entities(t.clone())
                    }
                    Some(Shape::Unknown) | Some(Shape::AnyOf(_)) => Shape::Unknown,
                    _ => Shape::Value(Kind::List),
                }
            }
            ExprKind::Object(fields) => {
                for (_, f) in fields {
                    self.expr_for(f, scope, derived);
                }
                Shape::Unknown
            }
            ExprKind::Var(name) => match scope.get(name) {
                Some(shape) => shape.clone(),
                None => {
                    self.unknown_name(e.span, name, scope);
                    Shape::Unknown
                }
            },
            ExprKind::GetAttr(inner, attr) => self.attribute_of(e, inner, attr, scope, derived),
            ExprKind::Index(a, b) if table_name(a, scope).is_some() => {
                self.expr_for(b, scope, derived);
                let name = table_name(a, scope).unwrap_or_default();
                self.table_row(a.span, name, b)
            }
            ExprKind::Index(a, b) => {
                let list = self.expr_for(a, scope, derived);
                self.expr_for(b, scope, derived);
                match list {
                    Shape::Instances => Shape::Instance(None),
                    Shape::Records(fields) => Shape::Fields(fields),
                    _ => Shape::Unknown,
                }
            }
            ExprKind::Unary(op, inner) => {
                let shape = self.expr_for(inner, scope, derived);
                match op {
                    UnaryOp::Not => {
                        self.check_bool(inner, &shape, "`!`");
                        self.warn_if_empty(inner, scope, "`!`");
                        Shape::Value(Kind::Bool)
                    }
                    UnaryOp::Neg => {
                        self.check_number(inner, &shape, "`-`");
                        self.warn_if_empty(inner, scope, "`-`");
                        Shape::Value(Kind::Number)
                    }
                }
            }
            ExprKind::Binary(op, a, b) => self.binary(e, *op, a, b, scope, derived),
            ExprKind::Cond(c, a, b) => {
                let sc = self.expr_for(c, scope, derived);
                self.check_bool(c, &sc, "the condition before `?`");
                self.warn_if_empty(c, scope, "the condition before `?`");
                let a = self.knowing(c, true, |k| {
                    k.expr_for(a, &narrowed(scope, Some(c)), derived)
                });
                let b = self.knowing(c, false, |k| k.expr_for(b, scope, derived));
                if a == b { a } else { Shape::Unknown }
            }
            ExprKind::Call(name, args) => self.call(e.span, name, args, scope, derived),
            ExprKind::For {
                var,
                collection,
                value,
                cond,
                index,
            } => {
                let coll = self.expr_for(collection, scope, derived);
                let mut inner = scope.clone();
                if let Some(index) = index {
                    inner.insert(index.clone(), Shape::Value(Kind::Number));
                }
                inner.insert(
                    var.clone(),
                    match coll {
                        Shape::Entities(t) => Shape::Entity(t),
                        Shape::Definitions(Some(t)) => Shape::Listed(t),
                        Shape::Definitions(None) => Shape::Unknown,
                        Shape::Instances => Shape::Instance(None),
                        Shape::Records(fields) => Shape::Fields(fields),
                        _ => Shape::Unknown,
                    },
                );
                if let Some(c) = cond {
                    self.expr_for(c, &inner, derived);
                }
                // What the `if` proves of the entry, as an effect's `when`
                // does: `[for i in self.pack : i.DAMAGE if is_a(i,
                // entity_type.weapon)]` reads a weapon's attributes.
                let inner = narrowed(&inner, cond.as_deref());
                let shape = match cond {
                    Some(c) => self.knowing(c, true, |k| k.expr_for(value, &inner, derived)),
                    None => self.expr_for(value, &inner, derived),
                };
                match shape {
                    Shape::Entity(t) => Shape::Entities(t),
                    Shape::Listed(t) | Shape::Definition(Some(t)) => Shape::Definitions(Some(t)),
                    Shape::Instance(_) => Shape::Instances,
                    _ => Shape::Unknown,
                }
            }
        }
    }

    /// Checks the read of an attribute, `inner.attr`, and works out its shape: a block, `time` or a table, or an entity's attribute.
    fn attribute_of(
        &mut self,
        e: &Expr,
        inner: &Expr,
        attr: &str,
        scope: &Scope,
        derived: Option<&(String, String)>,
    ) -> Shape {
        if let ExprKind::Var(root) = &inner.kind
            && !scope.contains_key(root)
            && is_root_name(root)
        {
            if is_block_root(root) {
                return self.block_reference(e.span, root, attr);
            }
            if root == "time" {
                return self.time_reference(e.span, attr, scope);
            }
            if root == "table" {
                // Its rows, each with its columns, as in a `for`.
                let game = self.game;
                if self.table(e.span, attr)
                    && let Some(t) = game.table(attr)
                    && let Shape::Fields(columns) = row_shape(t)
                {
                    return Shape::Records(columns);
                }
                return Shape::Value(Kind::List);
            }
            self.unknown_name(inner.span, root, scope);
            return Shape::Unknown;
        }
        if let Some(table) = row_of(inner, scope).and_then(|t| self.game.table(t))
            && table.columns.iter().any(|c| c.template && c.name == *attr)
        {
            self.diags.push(
                Diagnostic::new(e.span, format!("column `{attr}` of table `{}` is a template, which is worked out only in a block made from its row", table.name))
                    .with_help("a template's `self` is the entity made from the row; read it there, e.g. `definition.<key>` or an entity's `description`"),
            );
            return Shape::Unknown;
        }
        // A `let` value, or a call's result, which needs a roll
        let after = match inner.path().as_ref().map(|(r, x)| (*r, x.as_slice())) {
            Some(("let", [])) => self.after_rolls.get(attr),
            Some(("call", [])) => self.results_after.get(attr),
            Some(("call", [call])) => self.results_after.get(&format!("{call}.{attr}")),
            _ => None,
        }
        .cloned();
        let owner = self.expr_for(inner, scope, derived);
        self.get_attr(e.span, owner, attr, after, derived)
    }

    /// Checks an operation on two expressions and works out its shape.
    fn binary(
        &mut self,
        e: &Expr,
        op: BinaryOp,
        a: &Expr,
        b: &Expr,
        scope: &Scope,
        derived: Option<&(String, String)>,
    ) -> Shape {
        let sa = self.expr_for(a, scope, derived);
        // The right of `&&` is worked out only when the left is true,
        // and of `||` only when it is false.
        let what = match op {
            BinaryOp::And => Some("`&&`"),
            BinaryOp::Or => Some("`||`"),
            BinaryOp::Less | BinaryOp::LessEq | BinaryOp::Greater | BinaryOp::GreaterEq
                if !matches!(sa, Shape::Grade(_)) =>
            {
                Some("a comparison")
            }
            BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Mod => {
                Some("arithmetic")
            }
            _ => None,
        };
        let sb = match op {
            BinaryOp::And | BinaryOp::Or => self.knowing(a, op == BinaryOp::And, |c| {
                // The right of `&&` knows what `is_a` on its left
                // showed, as a `when` does (see Types in DSL.md)
                let scope = if op == BinaryOp::And {
                    &narrowed(scope, Some(a))
                } else {
                    scope
                };
                let sb = c.expr_for(b, scope, derived);
                c.warn_if_empty(b, scope, if op == BinaryOp::And { "`&&`" } else { "`||`" });
                sb
            }),
            _ => {
                let sb = self.expr_for(b, scope, derived);
                if let Some(what) = what {
                    self.warn_if_empty(b, scope, what);
                }
                sb
            }
        };
        if let Some(what) = what {
            self.warn_if_empty(a, scope, what);
        }
        match op {
            BinaryOp::Eq | BinaryOp::NotEq => {
                self.check_same_kind(e.span, &sa, &sb);
                self.check_place_name(a, b, scope);
                self.check_previous_ending(a, b);
                self.check_origin_kind(a, b);
                Shape::Value(Kind::Bool)
            }
            BinaryOp::And | BinaryOp::Or => {
                self.check_bool(a, &sa, "both sides of `&&` and `||`");
                self.check_bool(b, &sb, "both sides of `&&` and `||`");
                Shape::Value(Kind::Bool)
            }
            BinaryOp::Less | BinaryOp::LessEq | BinaryOp::Greater | BinaryOp::GreaterEq
                if matches!(sa, Shape::Grade(_)) || matches!(sb, Shape::Grade(_)) =>
            {
                self.check_grade_order(e.span, &sa, &sb);
                Shape::Value(Kind::Bool)
            }
            BinaryOp::Less | BinaryOp::LessEq | BinaryOp::Greater | BinaryOp::GreaterEq => {
                self.check_number(a, &sa, "a comparison");
                self.check_number(b, &sb, "a comparison");
                Shape::Value(Kind::Bool)
            }
            BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Mod => {
                self.check_number(a, &sa, "arithmetic");
                self.check_number(b, &sb, "arithmetic");
                Shape::Value(Kind::Number)
            }
        }
    }

    pub(super) fn parts(
        &mut self,
        parts: &[TemplatePart],
        scope: &Scope,
        derived: Option<&(String, String)>,
    ) {
        for p in parts {
            match p {
                TemplatePart::Literal(_) => {}
                // `${for_gm("...")}`: its words are read by the GM alone (see
                // Log messages in docs/dsl/text-templates.md)
                TemplatePart::Interp(e) if matches!(&e.kind, ExprKind::Call(f, a) if f == "for_gm" && a.len() == 1) => {
                    if let ExprKind::Call(_, args) = &e.kind {
                        let shape = self.expr_for(&args[0], scope, derived);
                        self.text(&args[0], &shape, "`for_gm`");
                    }
                }
                TemplatePart::Interp(e) => {
                    self.expr_for(e, scope, derived);
                }
                TemplatePart::If {
                    cond,
                    then,
                    otherwise,
                } => {
                    let shape = self.expr_for(cond, scope, derived);
                    self.check_bool(cond, &shape, "the condition of `%{ if }`");
                    self.parts(then, scope, derived);
                    self.parts(otherwise, scope, derived);
                }
                TemplatePart::For {
                    var,
                    collection,
                    body,
                } => {
                    self.expr_for(collection, scope, derived);
                    let mut inner = scope.clone();
                    inner.insert(var.clone(), Shape::Unknown);
                    self.parts(body, &inner, derived);
                }
            }
        }
    }

    /// Whether there is a table named `name`, reporting it if not.
    pub(super) fn table(&mut self, span: Option<Span>, name: &str) -> bool {
        let game = self.game;
        if game.table(name).is_some() {
            return true;
        }
        let mut d = Diagnostic::new(span, format!("unknown table `{name}`"));
        if let Some(c) = closest(name, game.tables.iter().map(|t| t.name.as_str())) {
            d = d.with_help(format!("did you mean `{c}`?"));
        }
        self.diags.push(d);
        false
    }

    /// `table.<name>[<key>]`: a row, whose key, if it is written here, is
    /// one of the table's.
    fn table_row(&mut self, span: Option<Span>, name: &str, key: &Expr) -> Shape {
        let game = self.game;
        let Some(t) = game.table(name) else {
            self.table(span, name);
            return Shape::Unknown;
        };
        if t.ranged {
            self.diags.push(
                Diagnostic::new(
                    span,
                    format!(
                        "table `{name}` is keyed by ranges, so a number finds its row with `lookup`"
                    ),
                )
                .with_help(format!("write `lookup(table.{name}, <number>)`")),
            );
            return row_shape(t);
        }
        let written = match &key.kind {
            ExprKind::String(s) => Some(s.clone()),
            _ => key.number().map(|n| n.to_string()),
        };
        if let Some(k) = written {
            let keys: Vec<String> = t
                .keys()
                .map(|e| match &e.kind {
                    ExprKind::String(s) => s.clone(),
                    _ => e.number().map(|n| n.to_string()).unwrap_or_default(),
                })
                .collect();
            if !keys.contains(&k) {
                let mut d = Diagnostic::new(key.span, format!("table `{name}` has no row `{k}`"));
                if let Some(c) = closest(&k, keys.iter().map(String::as_str)) {
                    d = d.with_help(format!("did you mean `{c}`?"));
                }
                self.diags.push(d);
            }
        }
        row_shape(t)
    }

    /// `entity.rabbit`, `entity_type.item`, `event.bonked` and so on.
    pub(super) fn block_reference(&mut self, span: Option<Span>, kind: &str, name: &str) -> Shape {
        let game = self.game;
        // Found, without listing every name of its kind, which is for
        // suggesting one when it is not
        let found = match kind {
            "entity_type" => game.entity_type(name).is_some(),
            "event" => game.event(name).is_some(),
            "action" => game.action(name).is_some(),
            "status" => game.status(name).is_some(),
            "panel" => game.panel(name).is_some(),
            "view" => game.view(name).is_some(),
            _ => false,
        };
        if found && let Some(k) = BlockKind::named(kind) {
            return Shape::Block(k);
        }
        let (exists, candidates): (bool, Vec<&str>) = match kind {
            "entity" => {
                if let Some(e) = game.entities.iter().find(|e| e.key == name) {
                    return Shape::Entity(e.entity_type.clone());
                }
                if self.broken.contains(name) {
                    return Shape::Unknown;
                }
                (
                    false,
                    game.entities.iter().map(|e| e.key.as_str()).collect(),
                )
            }
            "entity_type" => (
                game.entity_type(name).is_some(),
                game.entity_types.iter().map(|t| t.name.as_str()).collect(),
            ),
            "definition" => {
                if let Some(d) = game.definition(name) {
                    return Shape::Definition(Some(d.entity_type.clone()));
                }
                (
                    false,
                    game.definitions.iter().map(|d| d.name.as_str()).collect(),
                )
            }
            "event" => (
                game.event(name).is_some(),
                game.events.iter().map(|e| e.name.as_str()).collect(),
            ),
            "action" => (
                game.action(name).is_some(),
                game.actions.iter().map(|a| a.name.as_str()).collect(),
            ),
            "status" => (
                game.status(name).is_some(),
                game.statuses.iter().map(|o| o.name.as_str()).collect(),
            ),
            "panel" => (
                game.panel(name).is_some(),
                game.panels.iter().map(|c| c.name.as_str()).collect(),
            ),
            "view" => (
                game.view(name).is_some(),
                game.views.iter().map(|v| v.name.as_str()).collect(),
            ),
            "roll_tag" => {
                if game.roll_tag(name).is_some() {
                    return Shape::Block(BlockKind::RollTag);
                }
                (
                    false,
                    game.roll_tags.iter().map(|t| t.name.as_str()).collect(),
                )
            }
            "recovery" => {
                if game.recovery(name).is_some() {
                    return Shape::Block(BlockKind::Recovery);
                }
                (
                    false,
                    game.recoveries.iter().map(|r| r.name.as_str()).collect(),
                )
            }
            "sustain" => {
                if game.sustain(name).is_some() {
                    return Shape::Block(BlockKind::Sustain);
                }
                (
                    false,
                    game.sustains.iter().map(|s| s.name.as_str()).collect(),
                )
            }
            "outcome" => {
                if let Some(o) = game.outcome(name) {
                    return Shape::Fields(
                        o.grades
                            .iter()
                            .map(|g| (g.name.clone(), Shape::Grade(Some(o.name.clone()))))
                            .collect(),
                    );
                }
                (
                    false,
                    game.outcomes.iter().map(|o| o.name.as_str()).collect(),
                )
            }
            // A game system checked alone has no maps, so any region may
            // be one its scenarios declare
            "clock" => {
                if game.clock(name).is_some() {
                    return Shape::Value(Kind::Number);
                }
                (false, game.clocks.iter().map(|c| c.name.as_str()).collect())
            }
            "region" => {
                let names = game.region_names();
                if names.is_empty() || names.contains(&name) {
                    return Shape::Block(BlockKind::Region);
                }
                (false, names)
            }
            "encounter" => {
                if game.encounter(name).is_some() {
                    return Shape::Block(BlockKind::Encounter);
                }
                (
                    false,
                    game.encounters.iter().map(|e| e.name.as_str()).collect(),
                )
            }
            "ending" => {
                if game.ending(name).is_some() {
                    return Shape::Block(BlockKind::Ending);
                }
                (
                    false,
                    game.endings.iter().map(|e| e.name.as_str()).collect(),
                )
            }
            "roll_flag" => {
                if game.roll_flag(name).is_some() {
                    return Shape::Block(BlockKind::RollFlag);
                }
                (
                    false,
                    game.roll_flags.iter().map(|f| f.name.as_str()).collect(),
                )
            }
            _ => {
                self.unknown_name(span, kind, &Scope::new());
                return Shape::Unknown;
            }
        };
        if exists && let Some(k) = BlockKind::named(kind) {
            return Shape::Block(k);
        }
        if !exists {
            let noun = kind.replace('_', " ");
            let mut d = Diagnostic::new(span, format!("unknown {noun} `{name}`"));
            if let Some(c) = closest(name, candidates) {
                d = d.with_help(format!("did you mean `{kind}.{c}`?"));
            }
            self.diags.push(d);
        }
        Shape::Unknown
    }

    pub(super) fn get_attr(
        &mut self,
        span: Option<Span>,
        owner: Shape,
        attr: &str,
        after: Option<String>,
        derived: Option<&(String, String)>,
    ) -> Shape {
        let game = self.game;
        match owner {
            Shape::Fields(fields) => match fields.get(attr) {
                Some(s) => s.clone(),
                None if after.is_some() => {
                    let what = after.unwrap_or_default();
                    self.diags.push(
                        Diagnostic::new(span, format!("`{attr}` uses {what}, so it is only worked out after the roll"))
                            .with_help("values used in `label`, `require` or a roll block must not need a roll; and a `let` value which needs a roll is worked out straight after the rolls, or after the last call it reads, so only calls after that can use it"),
                    );
                    Shape::Unknown
                }
                None if fields.len() == 1 && fields.contains_key("flags") => {
                    self.diags.push(
                        Diagnostic::new(span, format!("`{attr}` is not known before the roll"))
                            .with_help("before a roll is made, in its own `dice` and in `label` and `require`, only a roll's `flags` are known; its total and outcome are known once it is rolled"),
                    );
                    Shape::Unknown
                }
                None => {
                    let names: Vec<&str> = fields.keys().map(String::as_str).collect();
                    let mut d = Diagnostic::new(span, format!("unknown name `{attr}`"));
                    if let Some(c) = closest(attr, names.iter().copied()) {
                        d = d.with_help(format!("did you mean `{c}`?"));
                    } else if !names.is_empty() {
                        d = d.with_help(format!("available here: {}", names.join(", ")));
                    }
                    self.diags.push(d);
                    Shape::Unknown
                }
            },
            Shape::Entity(t) => {
                match attr {
                    "name" | "description" => return Shape::Value(Kind::Text),
                    "type" => return Shape::Block(BlockKind::EntityType),
                    "location" => return Shape::AnyOf(holder_types(game, &t)),
                    "definition" => return Shape::Definition(Some(t)),
                    _ => {}
                }
                if let Some(a) = game.attribute(&t, attr) {
                    return type_shape(&a.ty);
                }
                match attr {
                    "position" => return Shape::Value(Kind::Point),
                    "facing" => return Shape::Value(Kind::Number),
                    "map" => return Shape::Unknown,
                    _ => {}
                }
                if let Some(d) = game.derived(&t, attr) {
                    if let Some(from) = derived {
                        let declaring = declaring_type(game, &t, &d.name);
                        self.derived_reads
                            .push((from.clone(), (declaring, d.name.clone()), span));
                    }
                    return Shape::Unknown;
                }
                if let Some(s) = game.slot_of(&t, attr) {
                    return Shape::Entity(s.holds.clone());
                }
                if let Some(c) = game.container_of(&t, attr) {
                    return Shape::Entities(c.holds.clone());
                }
                self.unknown_attribute(span, &t, attr);
                Shape::Unknown
            }
            Shape::Entities(t) => {
                self.error(
                    span,
                    format!(
                        "this is a list of {t} entities, not a single entity, so it has no `{attr}`"
                    ),
                );
                Shape::Unknown
            }
            Shape::Definitions(_) => {
                self.error(
                    span,
                    format!("this is a list of definitions, so it has no `{attr}`; each of it has, e.g. `[for d in definitions(entity_type.x) : d.{attr}]`"),
                );
                Shape::Unknown
            }
            Shape::Records(_) => {
                self.error(
                    span,
                    format!("this is a list, so it has no `{attr}`; each of it has, e.g. `[for a in answers : a.{attr}]`"),
                );
                Shape::Unknown
            }
            // The entity could be one of several types, e.g. whatever holds it:
            // record reads of derived attributes on any of them, so cycles
            // through `location` are found.
            Shape::AnyOf(types) => {
                for t in &types {
                    if let Some(d) = game.derived(t, attr)
                        && let Some(from) = derived
                    {
                        let declaring = declaring_type(game, t, &d.name);
                        self.derived_reads
                            .push((from.clone(), (declaring, d.name.clone()), span));
                    }
                }
                Shape::Unknown
            }
            Shape::Value(Kind::Point) if attr == "x" || attr == "y" => Shape::Value(Kind::Number),
            Shape::Value(Kind::Point) => {
                self.diags.push(
                    Diagnostic::new(span, format!("a point has no `{attr}`"))
                        .with_help("a point has `x` and `y`"),
                );
                Shape::Unknown
            }
            // A form drawn of a definition reads it as an entity made from
            // it would be read, but for where it is (see Forms in docs/dsl/sheets.md)
            Shape::Specimen(t) => match attr {
                "name" | "description" => Shape::Value(Kind::Text),
                "type" => Shape::Block(BlockKind::EntityType),
                _ if let Some(a) = game.attribute(&t, attr) => type_shape(&a.ty),
                _ if let Some(d) = game.derived(&t, attr) => {
                    if let Some(from) = derived {
                        let declaring = declaring_type(game, &t, &d.name);
                        self.derived_reads
                            .push((from.clone(), (declaring, d.name.clone()), span));
                    }
                    Shape::Unknown
                }
                _ => {
                    self.diags.push(
                        Diagnostic::new(span, format!("this is a definition, not an entity, so it has no `{attr}`"))
                            .with_help("a card drawn in the place `\"option\"` shows a definition: it has a name, a description and the attributes of a thing made from it, and no place, holder or slot; guard what an entity has with `place.name != \"option\"`"),
                    );
                    Shape::Unknown
                }
            },
            // What is made from it is called, as the engine reads it
            Shape::Definition(_) if attr == "name" => Shape::Value(Kind::Text),
            // A definition of a list `definitions(...)` gives reads what it
            // was written with, or its type's default: not what is worked
            // out for an entity (see Expressions in docs/dsl/expressions.md)
            Shape::Listed(t) => match attr {
                "name" => Shape::Value(Kind::Text),
                _ if let Some(a) = game.attribute(&t, attr) => type_shape(&a.ty),
                _ => {
                    self.diags.push(
                        Diagnostic::new(span, format!("a definition has no `{attr}`, or only an entity has it"))
                            .with_help(format!("a definition of a {t} gives the attributes written for it, or its type's defaults, not those worked out for an entity, such as derived ones")),
                    );
                    Shape::Unknown
                }
            },
            Shape::Definition(_) => {
                self.error(
                    span,
                    format!("this is a definition, not an entity, so it has no `{attr}`"),
                );
                Shape::Unknown
            }
            // What the engine keeps on every instance, and what its status
            // stores (see Expressions in docs/dsl/expressions.md).
            Shape::Instance(status) => self.instance_attr(span, status, attr),
            Shape::Instances => {
                self.error(
                    span,
                    format!("this is a list of statuses, not a single one, so it has no `{attr}`"),
                );
                Shape::Unknown
            }
            // A status's label, as the page calls it (see Statuses as
            // values in docs/dsl/statuses.md)
            Shape::Block(BlockKind::Status) if attr == "label" => Shape::Value(Kind::Text),
            Shape::Value(_) | Shape::Block(_) | Shape::Grade(_) => {
                self.error(
                    span,
                    format!(
                        "this is {}, not an entity, so it has no `{attr}`",
                        owner.describe()
                    ),
                );
                Shape::Unknown
            }
            Shape::Unknown => Shape::Unknown,
        }
    }

    /// What a status instance has: what the engine keeps on every instance, and what its status stores.
    fn instance_attr(&mut self, span: Option<Span>, status: Option<String>, attr: &str) -> Shape {
        let game = self.game;
        let known = status.as_deref().and_then(|s| game.status(s));
        match attr {
            "target" => {
                return known.map_or(Shape::Unknown, |o| Shape::Entity(o.applies_to.clone()));
            }
            "condition" | "stops_acting" => return Shape::Value(Kind::Bool),
            "status" => return Shape::Block(BlockKind::Status),
            ORIGIN => return super::shapes::origin_shape(),
            "left" | "stacks" | "charges" => return Shape::Value(Kind::Number),
            "name" | "description" => return Shape::Value(Kind::Text),
            "source" | "use" => return Shape::Unknown,
            _ => {}
        }
        match known {
            Some(o) => match game.attribute(&o.name, attr) {
                Some(a) => type_shape(&a.ty),
                // What the effect which started it gave (see A status's own
                // params in docs/dsl/statuses.md)
                None if o.params.iter().any(|p| p.name == attr) => o
                    .params
                    .iter()
                    .find(|p| p.name == attr)
                    .and_then(|p| match &p.ty {
                        Some(ParamType::Value(ty) | ParamType::Attribute(ty)) => {
                            Some(type_shape(ty))
                        }
                        None => None,
                    })
                    .unwrap_or(Shape::Unknown),
                None => {
                    let stored: Vec<&str> = game
                        .attributes_of(&o.name)
                        .iter()
                        .map(|a| a.name.as_str())
                        .collect();
                    self.no_such_field(span, attr, &format!("a `{}` status", o.name), &stored);
                    Shape::Unknown
                }
            },
            // Any status's: what some status stores may be read.
            None if game.statuses.iter().any(|o| {
                game.attribute(&o.name, attr).is_some() || o.params.iter().any(|p| p.name == attr)
            }) =>
            {
                Shape::Unknown
            }
            None => {
                self.no_such_field(span, attr, "a status", &[]);
                Shape::Unknown
            }
        }
    }

    /// Works out `e` and holds it to be a number, as `condition` does for a
    /// truth.
    pub(super) fn number(&mut self, e: &Expr, scope: &Scope, what: &str) {
        let shape = self.expr(e, scope);
        self.check_number(e, &shape, what);
    }

    pub(super) fn check_number(&mut self, e: &Expr, shape: &Shape, what: &str) {
        let wrong = is_not_of_kind(shape, Kind::Number);
        if wrong {
            self.error(
                e.span,
                format!("{what} needs numbers, but this is {}", shape.describe()),
            );
        }
    }

    /// A field an instance does not have, e.g. `s.level` of a status which
    /// stores no `level`.
    fn no_such_field(&mut self, span: Option<Span>, attr: &str, what: &str, stored: &[&str]) {
        let mut names = INSTANCE_FIELDS.to_vec();
        names.extend(stored);
        let mut d = Diagnostic::new(span, format!("{what} has no `{attr}`"));
        d = match closest(attr, names.iter().copied()) {
            Some(c) => d.with_help(format!("did you mean `{c}`?")),
            None => d.with_help(format!(
                "an instance has {}, and what its status `stores`",
                INSTANCE_FIELDS.join(", ")
            )),
        };
        self.diags.push(d);
    }

    pub(super) fn unknown_attribute(&mut self, span: Option<Span>, type_name: &str, attr: &str) {
        let game = self.game;
        let mut names: Vec<&str> = BUILTIN_ATTRIBUTES.to_vec();
        names.extend(
            game.attributes_of(type_name)
                .iter()
                .map(|a| a.name.as_str()),
        );
        names.extend(game.derived_of(type_name).iter().map(|a| a.name.as_str()));
        for t in game.type_chain(type_name) {
            names.extend(t.slots.iter().map(|s| s.name.as_str()));
            names.extend(t.containers.iter().map(|s| s.name.as_str()));
        }
        let mut d = Diagnostic::new(
            span,
            format!("unknown attribute `{attr}` on entity type `{type_name}`"),
        );
        d = d.with_help(unknown_help(
            attr,
            names,
            &format!("attributes of a {type_name}"),
        ));
        self.diags.push(d);
    }

    pub(super) fn unknown_name(&mut self, span: Option<Span>, name: &str, scope: &Scope) {
        let game = self.game;
        let mut d = Diagnostic::new(span, format!("unknown name `{name}`"));
        let block_kind = if game.entities.iter().any(|e| e.key == name) {
            Some("entity")
        } else if game.entity_type(name).is_some() {
            Some("entity_type")
        } else if game.event(name).is_some() {
            Some("event")
        } else {
            None
        };
        if name == "self" && scope.contains_key("under") {
            d = d
                .with_help("`self` would ask this status again; use `under`, the next status down");
        } else if name == "under" {
            d = d.with_help("`under` is only available in a status's `values` and `stores`");
        } else if name == "instance" {
            d = d.with_help("`instance` is only available in a status's `on_start` and `on_end`");
        } else if name == "param" {
            d = d.with_help("`param` is only available inside functions and procedures");
        } else if name == "answers" {
            d = d.with_help("`answers` is only available in an ask's `together`, once everyone asked has answered");
        } else if name == "call" {
            d = d.with_help("`call` is only available after a named call to a procedure, e.g. `effect \"<procedure>\" \"<name>\" { ... }`, as `call.<name>`");
        } else if scope.len() == 1 && scope.contains_key("param") {
            d = d.with_help(
                "a function can only use its parameters; pass anything else in as an argument",
            );
        } else if name == "roll" {
            d = d.with_help("rolls are made once an action is chosen, so they can be used in `let`, `message` and effects, but not in `when`; `label` and `require` know only their `flags`");
        } else if let Some(kind) = block_kind {
            d = d.with_help(format!("inside expressions, write `{kind}.{name}`"));
        } else if let Some(c) = closest(name, scope.keys().map(String::as_str)) {
            d = d.with_help(format!("did you mean `{c}`?"));
        } else if !scope.is_empty() {
            let names: Vec<&str> = scope.keys().map(String::as_str).collect();
            d = d.with_help(format!("names available here: {}", names.join(", ")));
        }
        self.diags.push(d);
    }
}

/// The table `e` names, if it is `table.<name>`.
pub(super) fn table_name<'e>(e: &'e Expr, scope: &Scope) -> Option<&'e str> {
    match &e.kind {
        ExprKind::GetAttr(inner, name) => match &inner.kind {
            ExprKind::Var(root) if root == "table" && !scope.contains_key(root) => {
                Some(name.as_str())
            }
            _ => None,
        },
        _ => None,
    }
}

/// The table whose row `e` is, if it is `table.<name>[<key>]` or
/// `lookup(table.<name>, <number>)`.
fn row_of<'e>(e: &'e Expr, scope: &Scope) -> Option<&'e str> {
    match &e.kind {
        ExprKind::Index(t, _) => table_name(t, scope),
        ExprKind::Call(f, args) if f == "lookup" => args.first().and_then(|t| table_name(t, scope)),
        _ => None,
    }
}

/// What a row of a table holds: its key, and a value for each column but
/// templates.
pub(super) fn row_shape(t: &crate::model::TableDef) -> Shape {
    let mut fields: BTreeMap<String, Shape> = t
        .columns
        .iter()
        .filter(|c| !c.template)
        .map(|c| (c.name.clone(), type_shape(&c.ty)))
        .collect();
    let key = t
        .columns
        .iter()
        .find(|c| c.name == t.key)
        .map_or(Shape::Unknown, |c| type_shape(&c.ty));
    fields.insert("key".into(), key);
    Shape::Fields(fields)
}

/// What kind of value a shape is, for `==`, where it is known: values of
/// different kinds are never equal.
fn value_kind(shape: &Shape) -> Option<&'static str> {
    Some(match shape {
        Shape::Value(Kind::Number) => "number",
        Shape::Value(Kind::Text) => "text",
        Shape::Value(Kind::Bool) => "bool",
        Shape::Value(Kind::Point) => "point",
        Shape::Value(Kind::List) | Shape::Entities(_) | Shape::Instances | Shape::Records(_) => {
            "list"
        }
        Shape::Entity(_) | Shape::Instance(_) => "entity",
        _ => return None,
    })
}

/// Functions which give `null` for nothing found (see Expressions in
/// DSL.md).
const NOTHING_FOUND: &[&str] = &[
    "first",
    "min_by",
    "max_by",
    "index_of",
    "played_by",
    "seat_playing",
    "commanded_by",
    "ability_source",
    "distance",
    "direction",
    "to_number",
];

/// `e` written out, where its source has no span: paths, values and calls,
/// and "this" for the rest.
fn written(e: &Expr) -> String {
    match &e.kind {
        ExprKind::Null => "null".to_string(),
        ExprKind::Bool(b) => b.to_string(),
        ExprKind::Number(n) => n.to_string(),
        ExprKind::String(t) => format!("{t:?}"),
        ExprKind::Call(f, args) => {
            let args: Vec<String> = args.iter().map(written).collect();
            format!("{f}({})", args.join(", "))
        }
        _ => path_text(e).unwrap_or_else(|| "this".to_string()),
    }
}

/// `e` as a call of paths and values, e.g. `distance(self, e)`, if it is
/// one, so a check that it is not `null` is known where it is used again.
fn call_text(e: &Expr) -> Option<String> {
    let ExprKind::Call(f, args) = &e.kind else {
        return None;
    };
    let args = args
        .iter()
        .map(|a| match &a.kind {
            ExprKind::Null | ExprKind::Bool(_) | ExprKind::Number(_) | ExprKind::String(_) => {
                Some(written(a))
            }
            _ => path_text(a).or_else(|| call_text(a)),
        })
        .collect::<Option<Vec<_>>>()?;
    Some(format!("{f}({})", args.join(", ")))
}

/// `e` as a path, e.g. `self.hand.BONK`, if it is one.
fn path_text(e: &Expr) -> Option<String> {
    let (root, rest) = e.path()?;
    Some(
        std::iter::once(root)
            .chain(rest)
            .collect::<Vec<_>>()
            .join("."),
    )
}

/// The paths `e` being `holds` shows are not `null`: `x != null`, `is_a(x,
/// ...)` and the like true, `x == null` false, each side of `&&` true or of
/// `||` false, and a function's value, with its arguments put in.
pub(super) fn null_facts(game: &GameDefinition, e: &Expr, holds: bool, out: &mut Vec<String>) {
    facts_of(game, e, holds, &BTreeMap::new(), 0, out);
}

fn facts_of(
    game: &GameDefinition,
    e: &Expr,
    holds: bool,
    args: &BTreeMap<String, String>,
    depth: usize,
    out: &mut Vec<String>,
) {
    // In a function, `param.x` is the path its argument gives.
    let path = |x: &Expr| {
        let text = path_text(x)?;
        if args.is_empty() {
            return Some(text);
        }
        let rest = text.strip_prefix("param.")?;
        let (name, more) = rest.split_once('.').map_or((rest, ""), |(n, m)| (n, m));
        let given = args.get(name)?;
        Some(if more.is_empty() {
            given.clone()
        } else {
            format!("{given}.{more}")
        })
    };
    // A call, e.g. `distance(a, b) != null`, is the same call wherever it is
    // written in one expression, as reading the world changes nothing. In a
    // function, its arguments are the function's, so only outside one.
    let mut push = |x: &Expr| {
        out.extend(path(x).or_else(|| args.is_empty().then(|| call_text(x)).flatten()));
    };
    match (&e.kind, holds) {
        (ExprKind::Binary(BinaryOp::And, a, b), true)
        | (ExprKind::Binary(BinaryOp::Or, a, b), false) => {
            facts_of(game, a, holds, args, depth, out);
            facts_of(game, b, holds, args, depth, out);
        }
        (ExprKind::Unary(UnaryOp::Not, x), _) => facts_of(game, x, !holds, args, depth, out),
        (ExprKind::Binary(BinaryOp::NotEq, a, b), true)
        | (ExprKind::Binary(BinaryOp::Eq, a, b), false) => match (&a.kind, &b.kind) {
            (_, ExprKind::Null) => push(a),
            (ExprKind::Null, _) => push(b),
            _ => {}
        },
        // Equal to something which is not `null`
        (ExprKind::Binary(BinaryOp::Eq, a, b), true) => {
            let something = |x: &Expr| {
                matches!(
                    x.kind,
                    ExprKind::Number(_) | ExprKind::String(_) | ExprKind::Bool(_)
                )
            };
            if something(b) {
                push(a);
            }
            if something(a) {
                push(b);
            }
        }
        // An order holds only between numbers
        (
            ExprKind::Binary(
                BinaryOp::Less | BinaryOp::LessEq | BinaryOp::Greater | BinaryOp::GreaterEq,
                a,
                b,
            ),
            true,
        ) => {
            push(a);
            push(b);
        }
        // These are false of `null`
        (ExprKind::Call(f, call_args), true)
            if matches!(
                f.as_str(),
                "is_a" | "has_status" | "immune_to" | "contains" | "in_encounter" | "has_turn"
            ) =>
        {
            if let Some(first) = call_args.first() {
                push(first);
            }
        }
        // Functions cannot use themselves, so this ends; the depth is only
        // a guard.
        (ExprKind::Call(f, call_args), _) if depth < 16 => {
            let Some(function) = game.function(f) else {
                return;
            };
            let given = function
                .params
                .iter()
                .zip(call_args)
                .filter_map(|(p, a)| Some((p.name.clone(), path(a)?)))
                .collect();
            facts_of(game, &function.value, holds, &given, depth + 1, out);
        }
        // A condition read straight from a path holds only if it is there
        (_, true) => push(e),
        _ => {}
    }
}

/// Whether a shape is known not to be a value of this kind.
pub(super) fn is_not_of_kind(shape: &Shape, kind: Kind) -> bool {
    match shape {
        Shape::Value(k) => *k != kind,
        Shape::Entity(_)
        | Shape::Entities(_)
        | Shape::Fields(_)
        | Shape::Records(_)
        | Shape::AnyOf(_)
        | Shape::Definition(_)
        | Shape::Definitions(_)
        | Shape::Listed(_)
        | Shape::Specimen(_)
        | Shape::Instance(_)
        | Shape::Instances
        | Shape::Block(_)
        | Shape::Grade(_) => true,
        Shape::Unknown => false,
    }
}
