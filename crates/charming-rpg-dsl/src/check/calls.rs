//! Calls to procedures in a body: their parameters and results, and what a body reports once.

use std::collections::{BTreeMap, BTreeSet};

use super::shapes::{Kind, Scope, Shape, fits_parameter, narrowed, type_shape};
use super::{Checker, Results};
use crate::diag::{Diagnostic, closest};
use crate::expr::Expr;
use crate::model::{AttrType, EffectDef, EffectKind, ParamDef, ParamType, ProcedureDef};

/// The `let` values of a body which need a roll or a call, each checked
/// where it is worked out (see `Body::let_stages`).
pub(super) struct Staged<'a> {
    pub(super) defs: &'a [(String, Expr)],
    pub(super) stages: BTreeMap<String, usize>,
    pub(super) lets: BTreeMap<String, Shape>,
    pub(super) requires: &'a [crate::model::RequireDef],
}

impl<'g> Checker<'g> {
    /// Checks the calls to procedures among `effects`, in order, adding the
    /// results of each named call to `call` in the scope. Gives the results
    /// known before the rolls, for labels and requirements.
    pub(super) fn calls(
        &mut self,
        effects: &[EffectDef],
        scope: &mut Scope,
        in_action: bool,
        mut staged: Option<&mut Staged<'_>>,
    ) -> BTreeMap<String, Shape> {
        let game = self.game;
        let mut before = BTreeMap::new();
        let mut after = BTreeMap::new();
        let mut names = BTreeSet::new();
        for (index, e) in effects.iter().enumerate() {
            let EffectKind::Call {
                procedure,
                name,
                args,
            } = &e.kind
            else {
                continue;
            };
            let Some(p) = game.procedure(procedure) else {
                continue;
            };
            // One for each of a list: its arguments read `each`, and its
            // results are a list, of those of each call made
            let each;
            let call_scope = match &e.for_each {
                Some(list) => {
                    // The list is checked with the effect, not twice
                    let mark = self.diags.len();
                    each = self.for_each_scope(list, scope);
                    self.diags.truncate(mark);
                    &each
                }
                None => &*scope,
            };
            if let Some(w) = &e.when {
                self.condition(w, call_scope, "`when`");
            }
            let arg_scope = narrowed(call_scope, e.when.as_ref());
            if let Some(n) = name
                && !names.insert(n.clone())
            {
                self.error(e.span, format!("there is already a call called `{n}` here"));
            }
            let params = match &e.when {
                Some(w) => self.knowing(w, true, |c| {
                    c.call_params(e, p, args, &arg_scope, in_action)
                }),
                None => self.call_params(e, p, args, &arg_scope, in_action),
            };
            let results = self.call_results(p, params, scope);
            if let Some(n) = name
                && e.for_each.is_some()
            {
                // How many are made, and so the list, is only known once
                // they are
                self.results_after
                    .entry(n.clone())
                    .or_insert_with(|| format!("call `{n}`, one for each of a list"));
                let one = match results.after {
                    Shape::Fields(fields) => Shape::Records(fields),
                    _ => Shape::Value(Kind::List),
                };
                after.insert(n.clone(), one);
                scope.insert("call".into(), Shape::Fields(after.clone()));
            } else if let Some(n) = name {
                for (result, what) in game.results_needing_rolls(procedure) {
                    self.results_after
                        .entry(format!("{n}.{result}"))
                        .or_insert(what);
                }
                before.insert(n.clone(), results.before);
                after.insert(n.clone(), results.after);
                scope.insert("call".into(), Shape::Fields(after.clone()));
            }
            if let Some(staged) = staged.as_deref_mut() {
                self.lets_at(staged, |s| s == index + 1, scope);
            }
        }
        before
    }

    /// Checks those of `staged`'s `let` values whose stage is wanted, each
    /// able to use any before it, and knowing what the requirements prove,
    /// as they are checked before anything is worked out.
    pub(super) fn lets_at(
        &mut self,
        staged: &mut Staged<'_>,
        wanted: impl Fn(usize) -> bool,
        scope: &mut Scope,
    ) {
        let mark = self.not_null.len();
        let mut known = scope.clone();
        for r in staged.requires {
            known = narrowed(&known, Some(&r.condition)).into_owned();
            super::exprs::null_facts(self.game, &r.condition, true, &mut self.not_null);
        }
        for (name, e) in staged.defs {
            if !staged.stages.get(name).is_some_and(|s| wanted(*s)) {
                continue;
            }
            known.insert("let".into(), Shape::Fields(staged.lets.clone()));
            let shape = self.expr(e, &known);
            staged.lets.insert(name.clone(), shape);
        }
        self.not_null.truncate(mark);
        scope.insert("let".into(), Shape::Fields(staged.lets.clone()));
    }

    /// Checks the arguments of a call to `p`. Gives the shape of each of its
    /// parameters.
    fn call_params(
        &mut self,
        e: &EffectDef,
        p: &'g ProcedureDef,
        args: &[(String, Expr)],
        arg_scope: &Scope,
        in_action: bool,
    ) -> BTreeMap<String, Shape> {
        let game = self.game;
        let procedure = &p.name;
        let mut params = BTreeMap::new();
        for (arg, value) in args {
            let Some(param) = p.params.iter().find(|x| &x.name == arg) else {
                let mut d = Diagnostic::new(
                    value.span,
                    format!("procedure `{procedure}` has no parameter `{arg}`"),
                );
                let known: Vec<&str> = p.params.iter().map(|x| x.name.as_str()).collect();
                if let Some(c) = closest(arg, known.iter().copied()) {
                    d = d.with_help(format!("did you mean `{c}`?"));
                } else if !known.is_empty() {
                    d = d.with_help(format!("its parameters are {}", known.join(", ")));
                }
                self.diags.push(d);
                self.expr(value, arg_scope);
                continue;
            };
            let shape = match &param.ty {
                Some(ParamType::Attribute(ty)) => {
                    self.attribute_argument(value, arg_scope, arg, ty);
                    type_shape(ty)
                }
                Some(ParamType::Value(ty)) => {
                    let shape = self.expr(value, arg_scope);
                    if fits_parameter(game, &shape, ty) {
                        shape
                    } else {
                        // Said once, here; the body has what it declared.
                        self.error(
                            value.span,
                            format!(
                                "parameter `{arg}` of `{procedure}` is {}, but this is {}",
                                ty.describe(),
                                shape.describe()
                            ),
                        );
                        type_shape(ty)
                    }
                }
                None => self.expr(value, arg_scope),
            };
            params.insert(arg.clone(), shape);
            if in_action
                && self.has_requirements(procedure, 0)
                && let Some(what) = game.needs_roll(value, &self.after_rolls, &BTreeMap::new())
            {
                self.diags.push(
                    Diagnostic::new(value.span, format!("this uses {what}, but `{procedure}` has requirements, which are checked before the roll"))
                        .with_help("arguments to a procedure with requirements must be known when actions are listed"),
                );
            }
        }
        for param in &p.params {
            if param.default.is_none() && !args.iter().any(|(a, _)| a == &param.name) {
                self.error(
                    e.span,
                    format!("procedure `{procedure}` needs `{}`", param.name),
                );
            }
            if !params.contains_key(&param.name) {
                params.insert(
                    param.name.clone(),
                    param.ty.as_ref().map_or(Shape::Unknown, |t| match t {
                        ParamType::Value(ty) | ParamType::Attribute(ty) => type_shape(ty),
                    }),
                );
            }
        }
        params
    }

    /// What a call to `p` gives, from its body, with its parameters' shapes.
    fn call_results(
        &mut self,
        p: &'g ProcedureDef,
        params: BTreeMap<String, Shape>,
        scope: &Scope,
    ) -> Results {
        let procedure = &p.name;
        if self.recursive.contains(procedure) || self.expanding.contains(procedure) {
            Results {
                before: Shape::Unknown,
                after: Shape::Unknown,
            }
        } else {
            let mut inner = Scope::new();
            inner.insert(
                "self".into(),
                scope.get("self").cloned().unwrap_or(Shape::Unknown),
            );
            inner.insert("param".into(), Shape::Fields(params));
            self.expanding.push(procedure.clone());
            let mark = self.diags.len();
            let results = self.procedure_body(p, inner, false);
            self.keep_new_diagnostics(mark);
            self.expanding.pop();
            results
        }
    }

    /// An argument for a parameter which is an attribute must name one.
    pub(super) fn attribute_argument(
        &mut self,
        value: &Expr,
        scope: &Scope,
        arg: &str,
        ty: &AttrType,
    ) {
        if let Some(("param", [name])) = value.path().as_ref().map(|(r, x)| (*r, x.as_slice()))
            && self.attr_params.contains(*name)
        {
            return;
        }
        if let Some((name, found)) = self.target_attribute(value, scope, "a procedure")
            && &found != ty
        {
            self.error(
                value.span,
                format!(
                    "parameter `{arg}` is an attribute which is {}, but `{name}` is {}",
                    ty.describe(),
                    found.describe()
                ),
            );
        }
    }

    /// Whether a procedure, or one it uses, has requirements.
    pub(super) fn has_requirements(&self, procedure: &str, depth: u32) -> bool {
        let Some(p) = self.game.procedure(procedure).filter(|_| depth < 32) else {
            return false;
        };
        !p.requires.is_empty()
            || p.effects.iter().any(|e| {
                matches!(&e.kind, EffectKind::Call { procedure, .. } if self.has_requirements(procedure, depth + 1))
            })
    }

    /// Keeps the diagnostics added since `mark` which were not already
    /// reported, so a mistake inside a function or procedure is reported
    /// once, however often it is used.
    pub(super) fn keep_new_diagnostics(&mut self, mark: usize) {
        let added: Vec<Diagnostic> = self.diags.drain(mark..).collect();
        for d in added {
            if !self.diags.contains(&d) {
                self.diags.push(d);
            }
        }
    }

    /// The shapes of parameters, from their declared types.
    pub(super) fn param_shapes(params: &[ParamDef]) -> Shape {
        Shape::Fields(
            params
                .iter()
                .map(|p| {
                    let shape = match &p.ty {
                        Some(ParamType::Value(ty) | ParamType::Attribute(ty)) => type_shape(ty),
                        None => Shape::Unknown,
                    };
                    (p.name.clone(), shape)
                })
                .collect(),
        )
    }
}
