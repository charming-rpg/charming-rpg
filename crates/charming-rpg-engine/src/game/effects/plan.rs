//! Planning effects: working out each one's arguments against the world as it
//! is, before any applies.

use super::*;
use crate::actor::Actor;

impl<'g> TickRun<'g> {
    /// Evaluates every effect's arguments against the world as it is now,
    /// putting the planned effects of calls, already worked out, in their
    /// places, so all apply in order.
    pub(in crate::game) fn plan(
        &mut self,
        effects: &[EffectDef],
        scope: &Scope,
        actor: &Actor,
        cause: u64,
        mut inner: BTreeMap<usize, Vec<Step>>,
    ) -> Result<Vec<Step>, Halt> {
        let mut plan = Vec::new();
        let mut conditions = Vec::new();
        let errors;
        {
            let eval = Eval::new(self.game, &self.world);
            for (index, effect) in effects.iter().enumerate() {
                if matches!(effect.kind, EffectKind::Call { .. }) {
                    plan.extend(inner.remove(&index).unwrap_or_default());
                    continue;
                }
                // Once for each item of its `for_each`, as `each`, or once
                let scopes = match &effect.for_each {
                    None => vec![scope.clone()],
                    Some(list) => match eval.eval(list, scope)? {
                        Value::List(items) => items
                            .into_iter()
                            .map(|item| scope.clone().with("each", item))
                            .collect(),
                        Value::Null => Vec::new(),
                        other => {
                            return Err(Halt::Error(EvalError {
                                message: format!(
                                    "`for_each` needs a list, but this is {}",
                                    other.type_name()
                                ),
                                span: list.span,
                            }));
                        }
                    },
                };
                for at in &scopes {
                    if let Some(when) = &effect.when {
                        let value = eval.condition(when, at)?;
                        conditions.push((
                            format!("effect {} ({})", index + 1, effect_kind(&effect.kind)),
                            value,
                        ));
                        if !value {
                            continue;
                        }
                    }
                    let Some(planned) = self.plan_effect(&eval, effect, at)? else {
                        continue;
                    };
                    plan.push(Step {
                        planned,
                        span: effect.span,
                        actor: actor.clone(),
                        cause,
                    });
                }
            }
            errors = eval.take_message_errors();
        }
        self.message_errors(errors, cause, None);
        for (effect, value) in conditions {
            self.push(
                actor,
                Some(cause),
                None,
                EntryKind::Condition { effect, value },
            );
        }
        Ok(plan)
    }

    /// What one effect will do. `None` for a call, whose own effects are
    /// planned already.
    pub(in crate::game) fn plan_effect(
        &self,
        eval: &Eval,
        effect: &EffectDef,
        scope: &Scope,
    ) -> Result<Option<Planned>, Halt> {
        Ok(Some(match &effect.kind {
            EffectKind::Set { attribute, value } => Planned::Set {
                attribute: eval.reference(attribute, scope)?,
                value: eval.eval(value, scope)?,
            },
            EffectKind::Change { attribute, by } => Planned::Change {
                attribute: eval.reference(attribute, scope)?,
                by: number_for(eval.eval(by, scope)?, by.span, "`by` needs a number")?,
            },
            EffectKind::Reset { .. } | EffectKind::Move { .. } => {
                return self.plan_entity(eval, effect, scope);
            }
            EffectKind::StartStatus { .. }
            | EffectKind::EndStatus { .. }
            | EffectKind::EndSustain { .. }
            | EffectKind::EndUse { .. } => return self.plan_status(eval, effect, scope),
            EffectKind::Play {
                seat,
                entity,
                lasts,
            } => Planned::Play {
                seat: seat_named(eval, seat, scope)?,
                entity: match eval.eval(entity, scope)? {
                    Value::Null => None,
                    _ => Some(thing_to_move(eval, entity, scope, "play")?),
                },
                lasts: match lasts {
                    Some(l) => Some(whole_amount(&eval.eval(l, scope)?, l.span, "`lasts`", 1)?),
                    None => None,
                },
            },
            EffectKind::EndPlay { seat } => Planned::EndPlay {
                seat: seat_named(eval, seat, scope)?,
            },
            EffectKind::Walk(walk) => Planned::Walk(Box::new(plan_walk(eval, walk, scope)?)),
            EffectKind::StopWalk { entity } => Planned::StopWalk {
                entity: thing_to_move(eval, entity, scope, "stop_walk")?,
            },
            EffectKind::StopAct { act, refund } => Planned::StopAct {
                act: act_of(eval.eval(act, scope)?, act.span)?,
                refund: refund.clone(),
            },
            EffectKind::Face { entity, degrees } => Planned::Face {
                entity: thing_to_move(eval, entity, scope, "face")?,
                degrees: number_for(
                    eval.eval(degrees, scope)?,
                    degrees.span,
                    "`degrees` must be a number",
                )?,
            },
            EffectKind::Shuffle { container, gather } => Planned::Shuffle {
                container: eval.reference(container, scope)?,
                gather: gather
                    .iter()
                    .map(|g| eval.reference(g, scope))
                    .collect::<Result<_, _>>()?,
            },
            EffectKind::Draw {
                from,
                to,
                count,
                until,
                refill,
            } => Planned::Draw(Box::new(plan_draw(
                eval,
                from,
                to,
                count.as_ref(),
                until.as_ref(),
                refill.as_ref(),
                scope,
            )?)),
            EffectKind::Create(create) => {
                Planned::Create(Box::new(plan_create(eval, create, scope)?))
            }
            EffectKind::Remove { entity } => Planned::Remove {
                entity: thing_to_move(eval, entity, scope, "remove")?,
            },
            EffectKind::StartEncounter { .. }
            | EffectKind::EndEncounter
            | EffectKind::JoinEncounter { .. }
            | EffectKind::LeaveEncounter { .. } => return self.plan_encounter(eval, effect, scope),
            EffectKind::Emit { .. }
            | EffectKind::EndScenario { .. }
            | EffectKind::RequestTime { .. }
            | EffectKind::Remind { .. }
            | EffectKind::Schedule { .. }
            | EffectKind::Unschedule { .. } => return self.plan_scenario(eval, effect, scope),
            EffectKind::Reroll { .. }
            | EffectKind::AddToRoll { .. }
            | EffectKind::SetOutcome { .. }
            | EffectKind::ReplaceRoll { .. } => return self.plan_roll(eval, effect, scope),
            // The module knows no abilities (see What the module carries in docs/page/module.md).
            #[cfg(target_arch = "wasm32")]
            EffectKind::Learn { .. }
            | EffectKind::Forget { .. }
            | EffectKind::Use { .. }
            | EffectKind::RecoverUse { .. }
            | EffectKind::Prepare { .. }
            | EffectKind::Recover { .. } => return Ok(None),
            #[cfg(not(target_arch = "wasm32"))]
            EffectKind::Learn { .. }
            | EffectKind::Forget { .. }
            | EffectKind::Use { .. }
            | EffectKind::RecoverUse { .. }
            | EffectKind::Prepare { .. }
            | EffectKind::Recover { .. } => return self.plan_ability(eval, effect, scope),
            EffectKind::Call { .. } => return Ok(None),
        }))
    }

    /// Reset and Move.
    fn plan_entity(
        &self,
        eval: &Eval,
        effect: &EffectDef,
        scope: &Scope,
    ) -> Result<Option<Planned>, Halt> {
        Ok(Some(match &effect.kind {
            EffectKind::Reset { entity, attributes } => {
                let id = entity_to_move(eval, entity, scope, "reset")?;
                let ty = self
                    .world
                    .entity(id)
                    .map(|e| e.entity_type.clone())
                    .unwrap_or_default();
                let mut values = Vec::new();
                for name in attributes {
                    let default = self.game.default_of(&ty, name).ok_or_else(|| EvalError {
                        message: format!("a {ty} has no `{name}` with a default to put back"),
                        span: entity.span,
                    })?;
                    let value = eval.eval(default, &Scope::new())?;
                    values.push((Ref::Attribute(id, name.clone()), value));
                }
                Planned::Reset { values }
            }
            EffectKind::Move { entity, to, at } => Planned::Move {
                entity: thing_to_move(eval, entity, scope, "move")?,
                to: to.as_ref().map(|t| eval.reference(t, scope)).transpose()?,
                at: match at {
                    Some(e) => match eval.eval(e, scope)? {
                        Value::Null => None,
                        Value::Point(p) => Some(p),
                        other => {
                            return Err(Halt::Error(EvalError {
                                message: format!(
                                    "`at` needs a point, but this is {}",
                                    other.type_name()
                                ),
                                span: e.span,
                            }));
                        }
                    },
                    None => None,
                },
                by: MovedBy::Rules,
            },
            _ => return Err(misrouted(effect)),
        }))
    }

    /// Statuses started and ended, and sustains and uses ended.
    fn plan_status(
        &self,
        eval: &Eval,
        effect: &EffectDef,
        scope: &Scope,
    ) -> Result<Option<Planned>, Halt> {
        Ok(Some(match &effect.kind {
            EffectKind::StartStatus {
                status,
                target,
                many,
                source,
                lasts,
                sustain,
                sustain_when,
                params,
            } => Planned::StartStatus {
                ends: Vec::new(),
                params: Some(
                    params
                        .iter()
                        .map(|(name, e)| Ok((name.clone(), eval.eval(e, scope)?)))
                        .collect::<Result<Vec<_>, Halt>>()?,
                ),
                sustain: kept_by(eval, sustain.as_ref(), sustain_when.as_ref(), scope)?,
                status: status_named(eval, status, scope)?,
                entities: if *many {
                    entities_in(eval, target, scope, "status")?
                } else {
                    vec![entity_to_move(eval, target, scope, "status")?]
                },
                source: match source {
                    // A `source` which is written must be an entity: taken as
                    // nothing, a mistake would quietly leave the instance with
                    // no source, and nothing to end or sustain it by.
                    Some(s) => match eval.eval(s, scope)? {
                        Value::Entity(id) => Some(id),
                        // A status's own `source = source` passes on what it
                        // has, and nothing where it has none: the GM started
                        // it by hand, or its source has gone
                        Value::Null
                            if scope.get("instance").is_some()
                                && matches!(&s.kind, ExprKind::Var(v) if v == "source") =>
                        {
                            None
                        }
                        other => {
                            return Err(EvalError {
                                message: format!(
                                    "`source` must be an entity, but this is {}",
                                    other.type_name()
                                ),
                                span: s.span,
                            }
                            .into());
                        }
                    },
                    None => match scope.get("self") {
                        Some(Value::Entity(id)) => Some(*id),
                        _ => None,
                    },
                },
                lasts: how_long(eval, lasts.as_ref(), scope)?,
            },
            EffectKind::EndStatus {
                status,
                target,
                stacks,
                source,
            } => Planned::EndStatus {
                from: match source {
                    None => None,
                    Some(s) => Some(match eval.eval(s, scope)? {
                        Value::Entity(id) => Some(id),
                        Value::Null => None,
                        other => {
                            return Err(Halt::Error(EvalError {
                                message: format!(
                                    "`source` must be an entity, or nothing, but this is {}",
                                    other.type_name()
                                ),
                                span: s.span,
                            }));
                        }
                    }),
                },
                status: status_named(eval, status, scope)?,
                entity: entity_to_move(eval, target, scope, "end_status")?,
                stacks: match stacks {
                    Some(n) => Some(whole_amount(&eval.eval(n, scope)?, n.span, "`stacks`", 1)?),
                    None => None,
                },
            },
            EffectKind::EndSustain {
                sustain,
                source,
                of_use,
            } => Planned::EndSustain {
                uses: match (of_use, sustain) {
                    (Some(u), _) => {
                        let id = use_named(eval, u, scope, "end_sustain")?;
                        let sustained = eval
                            .world
                            .instances
                            .iter()
                            .any(|i| i.use_id == id && i.sustain.is_some());
                        if sustained { vec![id] } else { Vec::new() }
                    }
                    (None, Some(sustain)) => {
                        let source = match source {
                            Some(s) => entity_to_move(eval, s, scope, "end_sustain")?,
                            None => match scope.get("self") {
                                Some(Value::Entity(id)) => *id,
                                _ => {
                                    return Err(Halt::Error(EvalError {
                                        message: "`end_sustain` needs a `source` here, as nothing is acting".into(),
                                        span: effect.span,
                                    }));
                                }
                            },
                        };
                        uses_of(eval.world, source, sustain)
                    }
                    (None, None) => Vec::new(),
                },
            },
            EffectKind::EndUse { of_use } => Planned::EndUse {
                use_id: use_named(eval, of_use, scope, "end_status")?,
            },
            _ => return Err(misrouted(effect)),
        }))
    }

    /// Encounters started, ended, joined and left.
    fn plan_encounter(
        &self,
        eval: &Eval,
        effect: &EffectDef,
        scope: &Scope,
    ) -> Result<Option<Planned>, Halt> {
        Ok(Some(match &effect.kind {
            EffectKind::StartEncounter {
                encounter: Some(e), ..
            } => match eval.eval(e, scope)? {
                Value::Block {
                    kind: BlockKind::Encounter,
                    name,
                } => Planned::Encounter(EncounterAsk::Prepared {
                    name,
                    with: None,
                    leave_out: Vec::new(),
                }),
                // None, e.g. a row of a table of wandering creatures where
                // nothing comes, starts none (see Random tables in docs/dsl/tables.md)
                Value::Null => return Ok(None),
                other => {
                    return Err(Halt::Error(EvalError {
                        message: format!(
                            "`encounter` needs a prepared encounter, but this is {}",
                            other.type_name()
                        ),
                        span: e.span,
                    }));
                }
            },
            EffectKind::StartEncounter { with, .. } => Planned::Encounter(EncounterAsk::Start {
                with: match with {
                    Some(w) => Some(entity_list(eval.eval(w, scope)?, w.span, "with")?),
                    None => None,
                },
                near: match scope.get("self") {
                    Some(Value::Entity(id)) => vec![*id],
                    _ => Vec::new(),
                },
            }),
            EffectKind::EndEncounter => Planned::Encounter(EncounterAsk::End),
            EffectKind::JoinEncounter { entity, after } => Planned::Encounter(EncounterAsk::Join(
                thing_to_move(eval, entity, scope, "join_encounter")?,
                match after {
                    Some(a) => match eval.eval(a, scope)? {
                        Value::Entity(id) => Some(id),
                        _ => None,
                    },
                    None => None,
                },
            )),
            EffectKind::LeaveEncounter { entity } => Planned::Encounter(EncounterAsk::Leave(
                thing_to_move(eval, entity, scope, "leave_encounter")?,
            )),
            _ => return Err(misrouted(effect)),
        }))
    }

    /// Events emitted and scheduled, the scenario ended and time requested.
    fn plan_scenario(
        &self,
        eval: &Eval,
        effect: &EffectDef,
        scope: &Scope,
    ) -> Result<Option<Planned>, Halt> {
        Ok(Some(match &effect.kind {
            EffectKind::Emit {
                event,
                targets: Some(targets),
                args,
                ..
            } => Planned::EmitEach {
                args: event_args(eval, event, args, scope)?,
                event: event.clone(),
                targets: entity_list(eval.eval(targets, scope)?, targets.span, "targets")?,
            },
            EffectKind::Emit {
                event,
                target,
                args,
                ..
            } => Planned::Emit {
                args: event_args(eval, event, args, scope)?,
                event: event.clone(),
                target: optional_entity(eval, target.as_ref(), scope)?,
            },
            EffectKind::EndScenario { message, ending } => Planned::EndScenario {
                message: message.as_ref().map(|m| eval.message(m, scope)),
                ending: match ending {
                    Some(e) => match eval.eval(e, scope)? {
                        Value::Block {
                            kind: BlockKind::Ending,
                            name,
                        } => Some(name),
                        other => {
                            return Err(EvalError::new(
                                e.span,
                                format!("`ending` must be one of the scenario's endings, but this is {}", other.type_name()),
                            )
                            .into());
                        }
                    },
                    None => None,
                },
            },
            EffectKind::Remind {
                note,
                title,
                entity,
                command,
                label,
                on,
            } => {
                let entity = optional_entity(eval, entity.as_ref(), scope)?;
                let on = match on {
                    Some(on) => entity_list(eval.eval(on, scope)?, on.span, "on")?,
                    None => entity.into_iter().collect(),
                };
                // As an ending's words are, with what went wrong told to the GM
                let mut errors = Vec::new();
                let mut said = |e: &Expr| {
                    let (text, wrong) = eval.shown(e, scope, false);
                    errors.extend(wrong);
                    text
                };
                let note = said(note);
                let title = title.as_ref().map(&mut said);
                let label = label.as_ref().map(&mut said);
                Planned::Remind {
                    note,
                    title,
                    entity,
                    command: command.as_ref().map(|name| (name.clone(), label, on)),
                    errors,
                }
            }
            EffectKind::RequestTime {
                amount,
                reason,
                long,
                key,
            } => {
                let long = match long {
                    Some(l) => eval.condition(l, scope)?,
                    None => false,
                };
                Planned::RequestTime {
                    key: match key {
                        Some(k) => Some(eval.eval(k, scope)?),
                        None => None,
                    },
                    amount: requested_time(
                        &eval.eval(amount, scope)?,
                        amount.span,
                        "`amount`",
                        long,
                    )?,
                    reason: reason.as_ref().map(|r| eval.message(r, scope)),
                    long,
                    by: match scope.get("self") {
                        Some(Value::Entity(id)) => Some(*id),
                        _ => None,
                    },
                }
            }
            EffectKind::Schedule {
                event,
                target,
                after,
                args,
                key,
            } => Planned::Schedule {
                key: match key {
                    Some(k) => Some(eval.eval(k, scope)?),
                    None => None,
                },
                args: event_args(eval, event, args, scope)?,
                event: event.clone(),
                target: optional_entity(eval, target.as_ref(), scope)?,
                after: whole_amount(&eval.eval(after, scope)?, after.span, "`after`", 1)?,
            },
            EffectKind::Unschedule { key } => Planned::Unschedule {
                key: eval.eval(key, scope)?,
            },
            _ => return Err(misrouted(effect)),
        }))
    }

    /// What changes the roll being made.
    fn plan_roll(
        &self,
        eval: &Eval,
        effect: &EffectDef,
        scope: &Scope,
    ) -> Result<Option<Planned>, Halt> {
        Ok(Some(match &effect.kind {
            EffectKind::Reroll { dice, keep, .. } => Planned::Reroll {
                dice: self.reroll_mask(eval, dice.as_ref(), effect.span, scope)?,
                keep: *keep,
            },
            EffectKind::AddToRoll {
                add, source, tags, ..
            } => {
                if self.rolling.is_empty() {
                    return Err(not_rolling(effect.span));
                }
                Planned::AddToRoll {
                    add: eval.eval(add, scope)?,
                    source: optional_entity(eval, source.as_ref(), scope)?,
                    tags: match tags {
                        Some(t) => Some(crate::game::preview::tag_names(
                            eval.eval(t, scope)?,
                            t.span,
                        )?),
                        None => None,
                    },
                }
            }
            EffectKind::SetOutcome {
                succeeded, source, ..
            } => {
                if self.rolling.is_empty() {
                    return Err(not_rolling(effect.span));
                }
                Planned::SetOutcome {
                    succeeded: eval.condition(succeeded, scope)?,
                    source: optional_entity(eval, source.as_ref(), scope)?,
                }
            }
            EffectKind::ReplaceRoll { value, source, .. } => {
                if self.rolling.is_empty() {
                    return Err(not_rolling(effect.span));
                }
                Planned::ReplaceRoll {
                    value: number_for(
                        eval.eval(value, scope)?,
                        value.span,
                        "`value` must be a number",
                    )?,
                    source: optional_entity(eval, source.as_ref(), scope)?,
                }
            }
            _ => return Err(misrouted(effect)),
        }))
    }

    /// Abilities learnt, forgotten, used, prepared and recovered.
    #[cfg(not(target_arch = "wasm32"))]
    fn plan_ability(
        &self,
        eval: &Eval,
        effect: &EffectDef,
        scope: &Scope,
    ) -> Result<Option<Planned>, Halt> {
        Ok(Some(match &effect.kind {
            EffectKind::Learn {
                ability,
                target,
                source,
            } => Planned::Learn {
                ability: match eval.eval(ability, scope)? {
                    Value::Block {
                        kind: BlockKind::Definition,
                        name,
                    } => name,
                    other => {
                        return Err(Halt::Error(EvalError {
                            message: format!(
                                "`ability` needs an ability's definition, but this is {}",
                                other.type_name()
                            ),
                            span: ability.span,
                        }));
                    }
                },
                holder: match target {
                    Some(t) => entity_to_move(eval, t, scope, "learn")?,
                    None => match scope.get("self") {
                        Some(Value::Entity(id)) => *id,
                        _ => {
                            return Err(Halt::Error(EvalError {
                                message: "`learn` needs a `target` here, as nothing is acting"
                                    .into(),
                                span: effect.span,
                            }));
                        }
                    },
                },
                source: optional_entity(eval, source.as_ref(), scope)?,
            },
            EffectKind::Forget { ability } => Planned::Forget {
                ability: entity_to_move(eval, ability, scope, "forget")?,
            },
            EffectKind::Use { ability } => Planned::Use {
                ability: entity_to_move(eval, ability, scope, "use")?,
            },
            EffectKind::RecoverUse { ability } => Planned::RecoverUse {
                ability: entity_to_move(eval, ability, scope, "recover")?,
            },
            EffectKind::Prepare { ability, ready } => Planned::Prepare {
                ability: entity_to_move(eval, ability, scope, "prepare")?,
                ready: eval.condition(ready, scope)?,
            },
            EffectKind::Recover { recovery, targets } => Planned::Recover {
                recovery: recovery.clone(),
                targets: entities_in(eval, targets, scope, "recover")?,
            },
            _ => return Err(misrouted(effect)),
        }))
    }

    /// Which of the roll's own dice a `reroll` takes: all of them, or those
    /// its condition is true of, as `each`.
    pub(in crate::game) fn reroll_mask(
        &self,
        eval: &Eval,
        dice: Option<&Expr>,
        span: Option<Span>,
        scope: &Scope,
    ) -> Result<Vec<bool>, Halt> {
        let Some(Rolling { record, .. }) = self.rolling.last() else {
            return Err(not_rolling(span));
        };
        let mut mask = Vec::new();
        for (place, die) in record.dice.iter().filter(|d| d.own()).enumerate() {
            mask.push(match dice {
                Some(cond) => {
                    eval.condition(cond, &scope.clone().with("each", die.to_value(place)))?
                }
                None => true,
            });
        }
        Ok(mask)
    }
}

/// An effect sent to a planner which does not plan its kind: a mistake in
/// `plan_effect`, said as an error rather than the effect doing nothing.
fn misrouted(effect: &EffectDef) -> Halt {
    Halt::Error(EvalError::new(
        effect.span,
        "Charming sent this effect to the wrong part of itself to plan, which is a bug in Charming: please report it",
    ))
}
