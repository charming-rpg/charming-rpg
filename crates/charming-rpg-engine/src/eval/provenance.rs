//! How a value was worked out, stage by stage, for Explain (see Explain in docs/engine/explain.md):
//! where it started, what that read, and each status's part in it. Nothing
//! here changes a value; it works each out as reading it does, and notes
//! what it took.

use charming_rpg_dsl::builtins::Builtin;
use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::expr::{BinaryOp, Expr, ExprKind, UnaryOp};
use charming_rpg_dsl::model::{Combine, StackingDef};

use super::{BonusPart, Eval, Result, STATUSES_RUN, Scope, WatchedRead};
use crate::world::{EntityId, Value};

/// Where a value starts, before any status's bonus.
#[derive(Debug, Clone, PartialEq)]
pub enum Start {
    /// The entity holds it.
    Stored,
    /// Worked out from its formula, with what that read.
    Derived {
        formula: Expr,
        reads: Vec<WatchedRead>,
        /// What the formula names, for the GM's note (see Explain in docs/engine/explain.md).
        named: Vec<Named>,
        /// What it adds up from, if it is a sum: each term with what it
        /// read. Empty if it is not, or the terms do not add up to it.
        terms: Vec<Term>,
        /// If it is the largest or smallest of several, which, and each of
        /// them with what it read (see `picks`).
        picks: Option<Picks>,
    },
    /// A status's form gives it, in place of what is beneath.
    Form { instance: EntityId },
    /// Something the engine keeps, e.g. a name, or what a slot holds.
    Kept,
}

/// An attribute a formula names, found from its paths: the entity it is
/// of, if its owner is one, and the path as written.
#[derive(Debug, Clone, PartialEq)]
pub struct Named {
    pub entity: Option<EntityId>,
    pub attribute: String,
    pub path: String,
}

/// How a value was worked out.
#[derive(Debug, Clone, PartialEq)]
pub struct Worked {
    pub start: Start,
    /// The value it started with, before any bonus.
    pub base: Value,
    /// Each bonus and final, in the order the instances started.
    pub parts: Vec<BonusPart>,
    /// The value, as reading it gives.
    pub value: Value,
    /// The `max` or `min` it was held to, and whether it was its most, if
    /// it was (see An attribute's `max` and `min` in MVP36.md).
    pub held: Option<(Decimal, bool)>,
}

/// One term of a sum: what it adds, negative if it takes away, and what
/// working it out read, or what chose its branch of a `? :` if it read
/// nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct Term {
    pub by: Decimal,
    pub reads: Vec<WatchedRead>,
}

/// The values a `max` or `min` chose among: whether it took the largest,
/// and each value with what it read, in order. The one taken is the one
/// equal to the value; the rest gave way to it.
#[derive(Debug, Clone, PartialEq)]
pub struct Picks {
    pub largest: bool,
    pub among: Vec<Term>,
}

/// What the engine keeps of an entity, which no formula works out.
const KEPT: &[&str] = &["name", "description", "location", "type", "definition"];

impl Eval<'_> {
    /// Works out an attribute of an entity as reading it does, noting how.
    pub fn worked_out(&self, id: EntityId, attr: &str) -> Result<Worked> {
        let entity = self.world.entity(id);
        let derived = entity.and_then(|e| self.game.derived(&e.entity_type, attr));
        let form = self.giving_form(id, attr);
        let stored = entity.is_some_and(|e| e.stored.contains_key(attr));
        let (base, reads) = self.watching(|| self.formed(None, id, attr));
        let base = base?;
        let start = if KEPT.contains(&attr) || entity.is_some_and(|e| e.is_instance()) {
            Start::Kept
        } else if let Some(instance) = form {
            Start::Form { instance }
        } else if stored {
            Start::Stored
        } else if let Some(d) = derived {
            Start::Derived {
                formula: d.value.clone(),
                reads,
                named: self.names_in(&d.value, id),
                terms: self.terms(&d.value, &Scope::of_self(Some(id)), &base),
                picks: self.picks(&d.value, &Scope::of_self(Some(id))),
            }
        } else {
            Start::Kept
        };
        let (value, parts) = match &base {
            Value::Number(n) if STATUSES_RUN && !self.world.instances.is_empty() => {
                let (total, parts) = self.bonus_parts(None, id, attr, *n)?;
                (Value::Number(total), parts)
            }
            other => (other.clone(), Vec::new()),
        };
        // Held to its `max` and `min` last, as reading it is
        let (value, held) = match value {
            Value::Number(n) => match self.held(id, attr, n)? {
                (to, Some(limit)) => (Value::Number(to), Some((limit, n > limit))),
                (n, None) => (Value::Number(n), None),
            },
            other => (other, None),
        };
        Ok(Worked {
            start,
            base,
            parts,
            value,
            held,
        })
    }

    /// The terms a formula adds up from: its `+` and `-`, through the branch
    /// of each `? :` it takes, so `a + (b ? c + d : 0)` is `a`, `c` and `d`
    /// when `b` holds. A term which is the number 0 adds nothing, and is
    /// left out. None if it is one term, or they do not add up to `value`.
    pub fn terms(&self, formula: &Expr, scope: &Scope, value: &Value) -> Vec<Term> {
        let mut out = Vec::new();
        if self.split(formula, scope, false, &[], &mut out).is_err() || out.len() < 2 {
            return Vec::new();
        }
        let total = out
            .iter()
            .try_fold(Decimal::ZERO, |sum, t| sum.checked_add(t.by));
        match (total, value) {
            (Some(total), Value::Number(n)) if total == *n => out,
            _ => Vec::new(),
        }
    }

    /// The values a formula chose the largest or smallest of, if it is a
    /// `max` or `min` of numbers: through the branch of each `? :` it takes
    /// and the game's own functions, with `max(max(a, b), c)` as one choice
    /// of three. So darkvision of 120 says it is a drow's, over an elf's 60.
    /// None for any other formula, or for one given a list.
    pub fn picks(&self, formula: &Expr, scope: &Scope) -> Option<Picks> {
        match &formula.kind {
            ExprKind::Cond(c, a, b) => {
                let holds = self.condition(c, scope).ok()?;
                self.picks(if holds { a } else { b }, scope)
            }
            ExprKind::Call(name, args) if chooses(self.game, name).is_some() => {
                let builtin = chooses(self.game, name)?;
                let chosen = self.branch(formula.span, builtin, args, scope).ok()?;
                self.picks(chosen, scope)
            }
            ExprKind::Call(name, args) if self.game.function(name).is_some() => {
                let f = self.game.function(name)?;
                let at = self.function_scope(f, args, scope).ok()?;
                self.picks(&f.value, &at)
            }
            ExprKind::Call(name, args) if args.len() > 1 => {
                let builtin =
                    Builtin::named(name).filter(|b| matches!(b, Builtin::Max | Builtin::Min))?;
                let mut among = Vec::new();
                self.candidates(builtin, args, scope, &mut among)?;
                Some(Picks {
                    largest: builtin == Builtin::Max,
                    among,
                })
            }
            _ => None,
        }
    }

    /// Each argument of a `max` or `min`, and of one of the same nested in
    /// it, as one term: its value, and what working it out read.
    fn candidates(
        &self,
        builtin: Builtin,
        args: &[Expr],
        scope: &Scope,
        out: &mut Vec<Term>,
    ) -> Option<()> {
        for a in args {
            if let ExprKind::Call(inner, more) = &a.kind
                && Builtin::named(inner) == Some(builtin)
            {
                self.candidates(builtin, more, scope, out)?;
                continue;
            }
            let mut parts = Vec::new();
            if let ExprKind::Number(n) = &a.kind {
                out.push(Term {
                    by: *n,
                    reads: Vec::new(),
                });
                continue;
            }
            self.split(a, scope, false, &[], &mut parts).ok()?;
            let by = parts
                .iter()
                .try_fold(Decimal::ZERO, |sum, t| sum.checked_add(t.by))?;
            out.push(Term {
                by,
                reads: parts.into_iter().flat_map(|t| t.reads).collect(),
            });
        }
        Some(())
    }

    fn split(
        &self,
        e: &Expr,
        scope: &Scope,
        negative: bool,
        because: &[WatchedRead],
        out: &mut Vec<Term>,
    ) -> Result<()> {
        match &e.kind {
            ExprKind::Binary(op @ (BinaryOp::Add | BinaryOp::Sub), a, b) => {
                self.split(a, scope, negative, because, out)?;
                let flip = negative != (*op == BinaryOp::Sub);
                self.split(b, scope, flip, because, out)
            }
            ExprKind::Unary(UnaryOp::Neg, a) => self.split(a, scope, !negative, because, out),
            ExprKind::Cond(c, a, b) => {
                let (holds, reads) = self.watching(|| self.condition(c, scope));
                let mut why = because.to_vec();
                why.extend(reads);
                self.split(if holds? { a } else { b }, scope, negative, &why, out)
            }
            // The same for the branch `switch` or `threshold` takes, told by
            // what chose it
            ExprKind::Call(name, args) if chooses(self.game, name).is_some() => {
                let Some(builtin) = chooses(self.game, name) else {
                    return Ok(());
                };
                let (chosen, reads) = self.watching(|| self.branch(e.span, builtin, args, scope));
                let mut why = because.to_vec();
                why.extend(reads);
                self.split(chosen?, scope, negative, &why, out)
            }
            ExprKind::Number(n) if *n == Decimal::ZERO => Ok(()),
            // A function of the game's own is split through its body, so
            // `spell_dc(...)`, 8 + the proficiency bonus + a modifier, says
            // each part, not only that it was called. Its arguments are
            // worked out as the call would; functions call no others in a
            // cycle, so this ends
            ExprKind::Call(name, args) if self.game.function(name).is_some() => {
                let Some(f) = self.game.function(name) else {
                    return Ok(());
                };
                let at = self.function_scope(f, args, scope)?;
                self.split(&f.value, &at, negative, because, out)
            }
            _ => {
                let (value, reads) = self.watching(|| self.eval(e, scope));
                let Value::Number(n) = value? else {
                    return Err(super::EvalError {
                        message: "not a number".into(),
                        span: e.span,
                    });
                };
                let by = if negative {
                    n.checked_neg().ok_or_else(|| super::EvalError {
                        message: super::TOO_LARGE.into(),
                        span: e.span,
                    })?
                } else {
                    n
                };
                // A term which reads nothing, such as a shield's 2, is
                // told by what chose its branch.
                let reads = if reads.is_empty() {
                    because.to_vec()
                } else {
                    // A slot read on the way to what it holds says nothing
                    // the read of that adds: "Shield's Bonus", not "shield".
                    let through = |r: &WatchedRead| match &r.value {
                        Some(Value::Entity(held)) => reads.iter().any(|o| o.entity == *held),
                        _ => false,
                    };
                    reads.iter().filter(|r| !through(r)).cloned().collect()
                };
                out.push(Term { by, reads });
                Ok(())
            }
        }
    }

    /// The instance whose form gives an attribute, if one does, as
    /// `status_value` finds it: the latest which stores or sets it.
    fn giving_form(&self, id: EntityId, attr: &str) -> Option<EntityId> {
        if !STATUSES_RUN {
            return None;
        }
        self.instances(id).iter().rev().find_map(|(instance, def)| {
            let stores = def.keeps(attr)
                && self
                    .world
                    .entity(instance.id)
                    .is_some_and(|e| e.stored.contains_key(attr));
            (stores || def.values.iter().any(|(n, _)| n == attr)).then_some(instance.id)
        })
    }

    /// Each attribute a formula names, along each of its paths: for
    /// `self.armour.GUARD`, the armour slot of `self`, then the Guard of
    /// what is in it.
    fn names_in(&self, formula: &Expr, id: EntityId) -> Vec<Named> {
        let scope = Scope::of_self(Some(id));
        let mut out: Vec<Named> = Vec::new();
        for path in formula.longest_paths() {
            let mut steps = Vec::new();
            let mut at = path;
            while let ExprKind::GetAttr(owner, attr) = &at.kind {
                steps.push((owner.as_ref(), attr.as_str(), at));
                at = owner;
            }
            for (owner, attr, whole) in steps.into_iter().rev() {
                let entity = match self.eval(owner, &scope) {
                    Ok(Value::Entity(e)) => Some(e),
                    Ok(_) => None,
                    // A loop's own name, e.g. `item` in a `for`, is not
                    // known outside it.
                    Err(_) => break,
                };
                let path = whole
                    .path()
                    .map(|(root, rest)| {
                        std::iter::once(root)
                            .chain(rest)
                            .collect::<Vec<_>>()
                            .join(".")
                    })
                    .unwrap_or_default();
                let named = Named {
                    entity,
                    attribute: attr.to_string(),
                    path,
                };
                if !out.contains(&named) {
                    out.push(named);
                }
            }
        }
        out
    }

    /// Why a bonus under `stacking` did not count, from how it combines.
    pub fn not_counted(&self, stacking: &StackingDef, id: EntityId) -> String {
        match stacking.combine {
            Combine::Highest => "only the highest bonus and the worst penalty count".into(),
            Combine::First => "only the first counts".into(),
            Combine::Sum => match stacking
                .cap
                .as_ref()
                .and_then(|c| self.eval(c, &Scope::of_self(Some(id))).ok())
            {
                Some(Value::Number(cap)) => format!("at most {cap} in all"),
                _ => "it is capped".into(),
            },
        }
    }
}

/// `switch` or `threshold`, which give the value of one of their arguments,
/// unless the game has a function of the same name.
fn chooses(game: &charming_rpg_dsl::model::GameDefinition, name: &str) -> Option<Builtin> {
    if game.function(name).is_some() {
        return None;
    }
    Builtin::named(name).filter(|b| matches!(b, Builtin::Switch | Builtin::Threshold))
}
