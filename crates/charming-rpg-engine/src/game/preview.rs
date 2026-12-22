//! Working out what an action would do before it is taken: the modifiers
//! which apply, and what its rolls and calls would be (see Before the roll: roll modifiers in docs/dsl/rolls.md).

use std::collections::BTreeMap;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::diag::Span;
use charming_rpg_dsl::expr::Expr;
use charming_rpg_dsl::model::{
    BlockKind, Combine, EffectDef, EffectKind, GameDefinition, Holder, ModifierEffect, ORIGIN,
    ParamType, ProcedureDef, RequireDef, RollDef, RollModifierDef,
};

use crate::eval::{ABILITIES, Eval, EvalError, Ref, Scope};
use crate::timeline::Message;
use crate::world::{EntityId, Value, World};

/// Every flag the game system's roll modifiers use, each at 0, so a roll
/// block can read any flag whether or not anything sets it.
pub(super) fn no_flags(game: &GameDefinition) -> BTreeMap<String, u32> {
    game.roll_flags
        .iter()
        .map(|f| (f.name.clone(), 0))
        .collect()
}

/// The roll modifiers which apply to a roll with these tags, with the entity
/// which has each, in a defined order (see Before the roll: roll modifiers in docs/dsl/rolls.md).
/// Finding them never rolls dice, so it is also done when actions are listed,
/// to show which flags a roll will have.
pub(super) fn active_modifiers<'g>(
    game: &'g GameDefinition,
    world: &World,
    tags: &[String],
    roller: Option<EntityId>,
    target: Option<EntityId>,
    origin: &Value,
) -> Result<Vec<(&'g RollModifierDef, EntityId)>, EvalError> {
    let eval = Eval::new(game, world);
    // An entity, everything it carries directly, and the abilities it has
    // ready, in creation order (see Abilities in docs/engine/abilities.md).
    let carried = |who: Option<EntityId>| -> Vec<EntityId> {
        let Some(id) = who else {
            return Vec::new();
        };
        let ready = world
            .abilities_of(id)
            .filter(|k| ABILITIES && k.ready)
            .map(|k| k.id);
        let mut out: Vec<EntityId> = std::iter::once(id)
            .chain(
                world
                    .contents(id)
                    .filter(|e| !eval.put_away(e))
                    .map(|e| e.id),
            )
            .chain(ready)
            .collect();
        out.sort();
        out
    };
    let rollers = carried(roller);
    let targets = carried(target);
    let mut applied = Vec::new();
    for m in &game.roll_modifiers {
        if !m.rolls.iter().any(|t| tags.contains(t)) {
            continue;
        }
        let holders = match m.holder {
            Holder::Rolling => &rollers,
            Holder::RolledAgainst => &targets,
        };
        for holder in holders {
            if !world
                .entity(*holder)
                .is_some_and(|e| game.is_a(&e.entity_type, &m.applies_to))
            {
                continue;
            }
            if let Some(when) = &m.when
                && !eval.condition(
                    when,
                    &modifier_scope(world, *holder, roller, target, origin),
                )?
            {
                continue;
            }
            applied.push((m, *holder));
        }
    }
    // A status's own count for its target while it lasts: their holder is
    // the instance (see A status's own roll modifiers and charges in docs/dsl/statuses.md).
    for (side, who) in [(Holder::Rolling, roller), (Holder::RolledAgainst, target)] {
        let Some(who) = who else {
            continue;
        };
        let on = world.instances_on(who);
        for (instance, def) in on.filter_map(|l| Some((l, game.status(&l.status)?))) {
            for m in def.roll_modifiers.iter().filter(|m| m.holder == side) {
                if !m.rolls.iter().any(|t| tags.contains(t)) {
                    continue;
                }
                if m.rolls_by_source && (roller.is_none() || instance.source != roller) {
                    continue;
                }
                if let Some(when) = &m.when
                    && !eval.condition(
                        when,
                        &modifier_scope(world, instance.id, roller, target, origin),
                    )?
                {
                    continue;
                }
                applied.push((m, instance.id));
            }
        }
    }
    Ok(stacked(game, applied))
}

/// What counts of the modifiers found, by their `stacking`, in the order
/// found (see A status's own roll modifiers and charges in docs/dsl/statuses.md). "first" keeps the first; "highest"
/// keeps one flag, and the highest and lowest of the numbers added; "sum"
/// keeps them all, as no `stacking` does.
fn stacked<'g>(
    game: &GameDefinition,
    applied: Vec<(&'g RollModifierDef, EntityId)>,
) -> Vec<(&'g RollModifierDef, EntityId)> {
    let combine = |m: &RollModifierDef| {
        m.stacking
            .as_ref()
            .and_then(|s| game.stacking(s))
            .map(|s| s.combine)
    };
    let number = |m: &RollModifierDef| match &m.effect {
        ModifierEffect::Add(e) => e.number(),
        ModifierEffect::Flag(_) | ModifierEffect::Adjust | ModifierEffect::Maximise => None,
    };
    let mut kept = Vec::new();
    for (i, (m, holder)) in applied.iter().enumerate() {
        let same = |o: &RollModifierDef| o.stacking == m.stacking;
        let earlier = || applied[..i].iter().map(|(o, _)| *o).filter(|o| same(o));
        let counts = match combine(m) {
            None | Some(Combine::Sum) => true,
            Some(Combine::First) => earlier().next().is_none(),
            Some(Combine::Highest) => match number(m) {
                None => earlier().all(|o| number(o).is_some()),
                Some(n) => {
                    let others = applied.iter().map(|(o, _)| *o).filter(|o| same(o));
                    let rivals: Vec<_> = others.filter_map(number).collect();
                    let best = if n > Decimal::ZERO {
                        rivals.iter().copied().filter(|r| *r > Decimal::ZERO).max()
                    } else {
                        rivals.iter().copied().filter(|r| *r < Decimal::ZERO).min()
                    };
                    let first = applied[..i]
                        .iter()
                        .filter(|(o, _)| same(o))
                        .all(|(o, _)| number(o) != Some(n));
                    best == Some(n) && first
                }
            },
        };
        if counts {
            kept.push((*m, *holder));
        }
    }
    kept
}

/// What a roll modifier reads: `self` its holder, or for a status's own,
/// `self` the instance's target and `instance` the instance (see Statuses in docs/dsl/statuses.md),
/// beside `roller`, `target` and the roll's `origin` (see Origins in docs/dsl/rules.md).
pub(super) fn modifier_scope(
    world: &World,
    holder: EntityId,
    roller: Option<EntityId>,
    target: Option<EntityId>,
    origin: &Value,
) -> Scope {
    let scope = match world.instance(holder) {
        Some(i) => Scope::of_self(Some(i.target)).with("instance", Value::Entity(holder)),
        None => Scope::of_self(Some(holder)),
    };
    scope
        .with("roller", roller.map_or(Value::Null, Value::Entity))
        .with("target", target.map_or(Value::Null, Value::Entity))
        .with(ORIGIN, origin.clone())
}

/// The flags which roll modifiers would set on each of an action's rolls, as
/// `roll.<name>.flags`, for use in labels and requirements before rolling.
pub(super) fn roll_previews(
    game: &GameDefinition,
    world: &World,
    roll_defs: &[RollDef],
    scope: &Scope,
    roller: Option<EntityId>,
) -> Result<Value, EvalError> {
    let eval = Eval::new(game, world);
    let mut rolls = BTreeMap::new();
    for r in roll_defs {
        let target = match &r.against {
            Some(e) => match eval.eval(e, scope)? {
                Value::Entity(id) => Some(id),
                _ => None,
            },
            None => None,
        };
        let tags = roll_tags(&eval, r, scope)?;
        let mut flags = no_flags(game);
        // Before the act, there is no origin yet.
        for (m, _) in active_modifiers(game, world, &tags, roller, target, &Value::Null)? {
            if let ModifierEffect::Flag(flag) = &m.effect {
                *flags.entry(flag.clone()).or_insert(0) += 1;
            }
        }
        let flags = Value::Object(
            flags
                .into_iter()
                .map(|(k, v)| (k, Value::whole(i64::from(v))))
                .collect(),
        );
        rolls.insert(
            r.name.clone(),
            Value::Object(BTreeMap::from([("flags".to_string(), flags)])),
        );
    }
    Ok(Value::Object(rolls))
}

/// A roll's tags: as written, or worked out (see Rolls in procedures in
/// DSL.md).
pub(super) fn roll_tags(
    eval: &Eval<'_>,
    r: &RollDef,
    scope: &Scope,
) -> Result<Vec<String>, EvalError> {
    let mut tags = tags_of(eval, &r.tags, r.tags_expr.as_ref(), scope)?;
    // A roll's tags include its terms', so a modifier, rule or reaction for
    // fire finds a roll with a fire term (see A roll's parts in docs/dsl/rolls.md).
    for t in &r.terms {
        for tag in tags_of(eval, &t.tags, t.tags_expr.as_ref(), scope)? {
            if !tags.contains(&tag) {
                tags.push(tag);
            }
        }
    }
    Ok(tags)
}

/// Tags named in a list, or worked out from an expression.
pub(super) fn tags_of(
    eval: &Eval<'_>,
    named: &[String],
    e: Option<&Expr>,
    scope: &Scope,
) -> Result<Vec<String>, EvalError> {
    let Some(e) = e else {
        return Ok(named.to_vec());
    };
    tag_names(eval.eval(e, scope)?, e.span)
}

/// A list of roll tags as their names. Text, or anything else which is not
/// a roll tag, would match no modifier and say nothing, so is refused.
pub(super) fn tag_names(value: Value, span: Option<Span>) -> Result<Vec<String>, EvalError> {
    let not_tags = |what: &str| EvalError {
        message: format!("`tags` must be a list of roll tags, but {what}"),
        span,
    };
    match value {
        Value::List(items) => items
            .into_iter()
            .map(|v| match v {
                Value::Block {
                    kind: BlockKind::RollTag,
                    name,
                } => Ok(name),
                other => Err(not_tags(&format!("it has {}", other.type_name()))),
            })
            .collect(),
        other => Err(not_tags(&format!("this is {}", other.type_name()))),
    }
}

/// The scope a procedure is worked out in: the caller's `self`, and its
/// parameters from the arguments or their defaults. With `shown`, also
/// gives each argument in words, for the Timeline; listing actions needs
/// none, and working out what each read is costly.
pub(super) fn call_scope(
    eval: &Eval<'_>,
    p: &ProcedureDef,
    args: &[(String, Expr)],
    caller: &Scope,
    mut shown: Option<&mut Vec<String>>,
) -> Result<Scope, EvalError> {
    let mut scope = Scope::new().with("self", caller.get("self").cloned().unwrap_or(Value::Null));
    let mut params = BTreeMap::new();
    for param in &p.params {
        let arg = args.iter().find(|(n, _)| n == &param.name).map(|(_, e)| e);
        let value = match (arg, &param.ty, &param.default) {
            (Some(e), Some(ParamType::Attribute(_)), _) => match eval.reference(e, caller)? {
                Ref::Attribute(id, attr) => {
                    let value = eval.attribute(e.span, id, &attr)?;
                    if let Some(shown) = shown.as_mut() {
                        shown.push(format!(
                            "{} = {attr} of {} = {}",
                            param.name,
                            eval.name_or_error(id),
                            eval.read_text(&value)
                        ));
                    }
                    scope.set_ref(&param.name, Ref::Attribute(id, attr));
                    params.insert(param.name.clone(), value);
                    continue;
                }
                _ => {
                    return Err(EvalError {
                        message: format!(
                            "`{}` must name an attribute, e.g. `self.<ATTRIBUTE>`",
                            param.name
                        ),
                        span: e.span,
                    });
                }
            },
            (Some(e), _, _) => {
                let value = eval.eval(e, caller)?;
                if let Some(shown) = shown.as_mut() {
                    let reads = eval.reads(e, caller);
                    let text = format!("{} = {}", param.name, eval.read_text(&value));
                    // A name passed on, e.g. `target = input.target`, needs
                    // no explanation.
                    if reads.is_empty() || e.path().is_some() {
                        shown.push(text);
                    } else {
                        shown.push(format!("{text} from {}", reads.join(", ")));
                    }
                }
                value
            }
            (None, _, Some(d)) => {
                let value = eval.eval(d, &Scope::new())?;
                if let Some(shown) = shown.as_mut() {
                    shown.push(format!(
                        "{} = {} (default)",
                        param.name,
                        eval.read_text(&value)
                    ));
                }
                value
            }
            (None, _, None) => {
                return Err(EvalError {
                    message: format!("procedure `{}` needs `{}`", p.name, param.name),
                    span: p.span,
                });
            }
        };
        params.insert(param.name.clone(), value);
    }
    scope.set("param", Value::Object(params));
    Ok(scope)
}

/// The first requirement which fails, with its reason.
pub(super) fn first_failing(
    eval: &Eval<'_>,
    requires: &[RequireDef],
    scope: &Scope,
) -> Result<Option<Message>, EvalError> {
    for r in requires {
        if !eval.condition(&r.condition, scope)? {
            return Ok(Some(eval.message(&r.reason, scope)));
        }
    }
    Ok(None)
}

/// When actions are listed: works out what each named call gives before its
/// rolls, as `call.<name>`, without rolling, and gives the first failing
/// requirement of the procedures used. A call's `when` is not used here, so
/// its requirements always count (see Results in docs/dsl/procedures.md).
pub(super) fn preview_calls(
    game: &GameDefinition,
    world: &World,
    effects: &[EffectDef],
    scope: &mut Scope,
    roller: Option<EntityId>,
    lets_after: &BTreeMap<String, String>,
    pending: &std::collections::BTreeSet<String>,
) -> Result<Option<Message>, EvalError> {
    let eval = Eval::new(game, world);
    let no_lets = std::collections::BTreeSet::new();
    let mut results = BTreeMap::new();
    let mut calls = BTreeMap::new();
    let mut reason = None;
    for e in effects {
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
        // A call whose arguments need a roll is only known once it is made,
        // and one for each of a list is not shown
        let known = e.for_each.is_none()
            && args.iter().all(|(_, a)| {
                game.needs_roll(a, lets_after, &calls).is_none()
                    && !charming_rpg_dsl::model::reads_pending(a, pending, &no_lets)
            });
        if let Some(n) = name {
            calls.insert(n.clone(), procedure.clone());
        }
        if !known {
            continue;
        }
        let inner = call_scope(&eval, p, args, scope, None)?;
        let (value, failed) = preview_procedure(game, world, p, inner, roller)?;
        if reason.is_none() {
            reason = failed;
        }
        if let Some(n) = name {
            results.insert(n.clone(), value);
            scope.set("call", Value::Object(results.clone()));
        }
    }
    scope.set("call", Value::Object(results));
    Ok(reason)
}

/// What a procedure gives before its rolls, and its first failing
/// requirement, or that of a procedure it uses.
pub(super) fn preview_procedure(
    game: &GameDefinition,
    world: &World,
    p: &ProcedureDef,
    mut scope: Scope,
    roller: Option<EntityId>,
) -> Result<(Value, Option<Message>), EvalError> {
    let eval = Eval::new(game, world);
    let body = p.body();
    let needs = body.lets_needing_rolls();
    let mut lets = BTreeMap::new();
    for (n, e) in body.lets.iter().filter(|(n, _)| !needs.contains_key(n)) {
        let v = eval.eval(e, &scope.clone().with("let", Value::Object(lets.clone())))?;
        lets.insert(n.clone(), v);
    }
    scope.set("let", Value::Object(lets));
    let previews = roll_previews(game, world, body.rolls, &scope, roller)?;
    scope.set("roll", previews.clone());
    let nested = preview_calls(
        game,
        world,
        body.effects,
        &mut scope,
        roller,
        &needs,
        &std::collections::BTreeSet::new(),
    )?;
    let reason = match first_failing(&eval, body.requires, &scope)? {
        Some(r) => Some(r),
        None => nested,
    };
    let after = game.results_needing_rolls(&p.name);
    let mut results = BTreeMap::new();
    for (n, e) in p.results.iter().filter(|(n, _)| !after.contains_key(n)) {
        results.insert(n.clone(), eval.eval(e, &scope)?);
    }
    results.insert("roll".into(), previews);
    Ok((Value::Object(results), reason))
}

/// `input`, with the inputs given, and `source`, the ability an action is
/// for, which comes with them (see Abilities in docs/dsl/abilities.md).
pub(super) fn with_inputs(scope: Scope, inputs: &BTreeMap<String, Value>) -> Scope {
    if !crate::eval::ABILITIES {
        return scope.with("input", Value::Object(inputs.clone()));
    }
    let mut inputs = inputs.clone();
    let scope = match inputs.remove(charming_rpg_dsl::model::SOURCE) {
        Some(source) => scope.with(charming_rpg_dsl::model::SOURCE, source),
        None => scope,
    };
    // An action's settings, and the modifiers it is taken with, which only
    // an action with settings has, are not inputs (see Action modifiers in
    // DSL.md). An ask's input may be called `with`
    let scope = match inputs.remove(charming_rpg_dsl::model::SETTING) {
        Some(settings) => {
            inputs.remove(charming_rpg_dsl::model::WITH);
            scope.with(charming_rpg_dsl::model::SETTING, settings)
        }
        None => scope,
    };
    scope.with("input", Value::Object(inputs))
}
