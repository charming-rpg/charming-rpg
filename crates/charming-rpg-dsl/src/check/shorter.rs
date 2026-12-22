//! Warnings of what is written the long way where the language has a form
//! for it: `[for x in l : x if ...]` for `filter(l, ...)`, and a rule which
//! tests what is always true of the events it hears (see What charming
//! check holds content to in docs/dsl/load-time-checks.md).

use super::Checker;
use crate::decimal::Decimal;
use crate::diag::{Diagnostic, Span};
use crate::expr::{BinaryOp, Expr, ExprKind};
use crate::model::{ROLL_EVENTS, RuleDef, RuleTrigger, Whose};

/// The longest form shown in full, in characters; a longer one is described.
const LONGEST_SHOWN: usize = 110;

/// `[for var in list : value if cond]`, with no place named.
struct Each<'e> {
    var: &'e str,
    list: &'e Expr,
    value: &'e Expr,
    cond: Option<&'e Expr>,
}

impl<'e> Each<'e> {
    fn of(e: &'e Expr) -> Option<Self> {
        match &e.kind {
            ExprKind::For {
                var,
                collection,
                value,
                cond,
                index: None,
            } => Some(Each {
                var,
                list: collection,
                value,
                cond: cond.as_deref(),
            }),
            _ => None,
        }
    }

    /// Whether what is gathered is each item as it is.
    fn as_it_is(&self) -> bool {
        is_var(self.value, self.var)
    }
}

impl Checker<'_> {
    /// Warns of `e` written the long way, if it is. What is inside it is
    /// looked at as the checker comes to it.
    pub(super) fn shorter(&mut self, e: &Expr) {
        // A `let` of a function is put in where it is read, so what is inside
        // may be written elsewhere, and is said there
        let mut together = true;
        e.walk(&mut |x| together &= within(x.span, e.span));
        if !together {
            return;
        }
        let Some((long, short)) = self.shorter_form(e) else {
            return;
        };
        self.warn_once(
            Diagnostic::new(e.span, format!("{long} has a shorter form")).with_help(short),
        );
    }

    /// What `e` is written as, and what to write in its place.
    fn shorter_form(&self, e: &Expr) -> Option<(&'static str, String)> {
        match &e.kind {
            ExprKind::For { .. } => {
                let each = Each::of(e).filter(Each::as_it_is)?;
                match each.cond {
                    Some(cond) => Some((
                        "`[for x in list : x if ...]`",
                        self.reading_each("filter", &each, cond)?,
                    )),
                    None => Some((
                        "`[for x in list : x]`, the list as it is,",
                        self.write(&self.as_written(each.list)?, "`list` itself"),
                    )),
                }
            }
            ExprKind::Call(f, args) => self.shorter_call(f, args),
            _ => None,
        }
    }

    fn shorter_call(&self, f: &str, args: &[Expr]) -> Option<(&'static str, String)> {
        match (f, args) {
            ("length", [list]) => {
                if let ExprKind::Call(inner, items) = &list.kind
                    && inner == "filter"
                    && let [items, cond] = items.as_slice()
                {
                    let text = format!(
                        "count({}, {})",
                        self.as_written(items)?,
                        self.as_written(cond)?
                    );
                    return Some((
                        "`length(filter(list, ...))`",
                        self.write(&text, "`count(list, ...)`"),
                    ));
                }
                let each = Each::of(list)?;
                Some((
                    "`length([for x in list : ... if ...])`",
                    self.reading_each("count", &each, each.cond?)?,
                ))
            }
            ("any" | "all", [list]) => {
                let each = Each::of(list).filter(|e| e.cond.is_none())?;
                Some(if f == "any" {
                    (
                        "`any([for x in list : ...])`",
                        self.reading_each("any", &each, each.value)?,
                    )
                } else {
                    (
                        "`all([for x in list : ...])`",
                        self.reading_each("all", &each, each.value)?,
                    )
                })
            }
            ("sum", [list]) => {
                let each = Each::of(list).filter(|e| e.cond.is_none())?;
                let ExprKind::Cond(cond, one, none) = &each.value.kind else {
                    return None;
                };
                if one.number() != Decimal::from_int(1) || none.number() != Some(Decimal::ZERO) {
                    return None;
                }
                Some((
                    "`sum([for x in list : ... ? 1 : 0])`",
                    self.reading_each("count", &each, cond)?,
                ))
            }
            ("try", [tried, other]) => {
                let ExprKind::Index(of, at) = &tried.kind else {
                    return None;
                };
                if matches!(of.kind, ExprKind::Object(_)) {
                    let text = format!(
                        "switch({}, {}, {})",
                        self.as_written(at)?,
                        self.as_written(of)?,
                        self.as_written(other)?
                    );
                    return Some((
                        "`try({ ... }[x], other)`",
                        self.write(&text, "`switch(x, { ... }, other)`"),
                    ));
                }
                if at.number() == Some(Decimal::ZERO) && matches!(other.kind, ExprKind::Null) {
                    let text = format!("first({})", self.as_written(of)?);
                    return Some(("`try(list[0], null)`", self.write(&text, "`first(list)`")));
                }
                None
            }
            _ => None,
        }
    }

    /// `f(list, cond)` with `cond` reading each item as `each`, or `None`
    /// where it cannot: it, or a function inside it, has an `each` of its
    /// own, which would hide the item.
    fn reading_each(&self, f: &str, of: &Each<'_>, cond: &Expr) -> Option<String> {
        let mut places: Vec<Span> = Vec::new();
        let mut hidden = false;
        cond.walk(&mut |e| match &e.kind {
            ExprKind::Var(name) if name == "each" => hidden = true,
            ExprKind::Var(name) if name == of.var => match e.span {
                Some(span) => places.push(span),
                None => hidden = true,
            },
            ExprKind::For { var, index, .. }
                if var == of.var || index.as_deref() == Some(of.var) =>
            {
                hidden = true;
            }
            _ => {}
        });
        if hidden {
            return None;
        }
        let text = format!(
            "{f}({}, {})",
            self.as_written(of.list)?,
            self.put_each(cond, places)?
        );
        Some(self.write(
            &text,
            &format!("`{f}(list, ...)`, reading each item as `each`"),
        ))
    }

    /// `e` as it is written, with `each` at every one of `places`.
    fn put_each(&self, e: &Expr, mut places: Vec<Span>) -> Option<String> {
        let whole = e.span?;
        places.sort_by_key(|s| s.start);
        let mut out = String::new();
        let mut from = whole.start;
        for p in places {
            let before = Span {
                file: whole.file,
                start: from,
                end: p.start,
            };
            out.push_str(self.game.sources.text(before)?);
            out.push_str("each");
            from = p.end;
        }
        let rest = Span {
            start: from,
            ..whole
        };
        out.push_str(self.game.sources.text(rest)?);
        Some(out)
    }

    fn as_written(&self, e: &Expr) -> Option<String> {
        self.game.sources.text(e.span?).map(str::to_string)
    }

    /// "write ...": the form itself on one line, or what it is where it is
    /// long.
    fn write(&self, text: &str, otherwise: &str) -> String {
        let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.chars().count() > LONGEST_SHOWN {
            format!("write {otherwise}")
        } else {
            format!("write `{line}`")
        }
    }

    /// Warns of a rule with `applies_to` whose `when` asks for what is
    /// always so: a roll event is the roller's, and an event the game
    /// declares reaches only whom it is sent to (see Rules and watchers in
    /// docs/dsl/rules.md).
    pub(super) fn always_true(&mut self, r: &RuleDef) {
        let (Some(when), RuleTrigger::On(event)) = (&r.when, &r.trigger) else {
            return;
        };
        // A status's rule of its source hears what the target's does not
        if r.applies_to.is_none() || r.status.as_ref().is_some_and(|s| s.of != Whose::Target) {
            return;
        }
        let on_roll = ROLL_EVENTS.contains(&event.as_str());
        if !on_roll && event.starts_with("engine.") {
            return;
        }
        let mut parts = Vec::new();
        conjuncts(when, &mut parts);
        for part in parts {
            let ExprKind::Binary(BinaryOp::Eq, a, b) = &part.kind else {
                continue;
            };
            let other = if is_var(a, "self") {
                b
            } else if is_var(b, "self") {
                a
            } else {
                continue;
            };
            let (what, why) = match other.path() {
                Some(("trigger", rest)) if on_roll && rest == ["roll", "roller"] => (
                    "trigger.roll.roller == self",
                    "a rule with `applies_to` runs on the roller",
                ),
                Some(("trigger", rest)) if rest == ["target"] => (
                    "trigger.target == self",
                    "a rule with `applies_to` runs on the one the event is sent to",
                ),
                _ => continue,
            };
            self.warn_once(
                Diagnostic::new(
                    part.span,
                    format!("`{what}` is always true here: {why}"),
                )
                .with_help("leave it out; only a reaction, offered whoever the event is sent to, needs to ask"),
            );
        }
    }
}

/// Whether `inner` is in `outer`, where both are written.
fn within(inner: Option<Span>, outer: Option<Span>) -> bool {
    match (inner, outer) {
        (Some(i), Some(o)) => i.file == o.file && i.start >= o.start && i.end <= o.end,
        _ => false,
    }
}

fn is_var(e: &Expr, name: &str) -> bool {
    matches!(&e.kind, ExprKind::Var(n) if n == name)
}

/// The parts of `a && b && c`, each of which must be true.
fn conjuncts<'e>(e: &'e Expr, out: &mut Vec<&'e Expr>) {
    match &e.kind {
        ExprKind::Binary(BinaryOp::And, a, b) => {
            conjuncts(a, out);
            conjuncts(b, out);
        }
        _ => out.push(e),
    }
}
