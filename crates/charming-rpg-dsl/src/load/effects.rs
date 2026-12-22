//! Effects, and the `let`s and parameters which go with them.

use hcl_edit::structure::Block;

use super::reader::{Reader, label_text};
use super::{EFFECTS, Kind, Loader};
use crate::diag::{Diagnostic, closest};
use crate::expr::{Expr, ExprKind};
use crate::model::{
    CreateDef, EffectDef, EffectKind, ParamDef, ParamType, RerollKeep, StatusRef, WalkDef,
};
use crate::shapes;

/// The engine's own effects, by name, in one table: the list a procedure's
/// name cannot take, and the readers `read_effect` matches on with no
/// catch-all, so an effect named here and not read does not build.
macro_rules! effects {
    ($($variant:ident = $name:literal,)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub(super) enum Effect {
            $($variant,)*
        }

        impl Effect {
            pub(super) const NAMES: &'static [&'static str] = &[$($name,)*];

            fn named(name: &str) -> Option<Effect> {
                match name {
                    $($name => Some(Effect::$variant),)*
                    _ => None,
                }
            }
        }
    };
}

effects! {
    Set = "set",
    Change = "change",
    Reset = "reset",
    Move = "move",
    Emit = "emit",
    EndScenario = "end_scenario",
    RequestTime = "request_time",
    Remind = "remind",
    Schedule = "schedule",
    Unschedule = "unschedule",
    StartEncounter = "start_encounter",
    EndEncounter = "end_encounter",
    JoinEncounter = "join_encounter",
    LeaveEncounter = "leave_encounter",
    Reroll = "reroll",
    AddToRoll = "add_to_roll",
    ReplaceRoll = "replace_roll",
    SetOutcome = "set_outcome",
    Walk = "walk",
    StopWalk = "stop_walk",
    StopAct = "stop_act",
    Face = "face",
    Status = "status",
    EndStatus = "end_status",
    EndSustain = "end_sustain",
    Play = "play",
    EndPlay = "end_play",
    Shuffle = "shuffle",
    Draw = "draw",
    Create = "create",
    Remove = "remove",
    Learn = "learn",
    Forget = "forget",
    Use = "use",
    Prepare = "prepare",
    Recover = "recover",
}

impl Loader {
    pub(super) fn read_effects(&mut self, file: u32, blocks: &[&Block]) -> Vec<EffectDef> {
        let mut out = Vec::new();
        for b in blocks {
            let Some(kind) = self.effect_name(file, b) else {
                continue;
            };
            let what = format!("effect `{kind}`");
            let mut r = Reader::new(file, &b.body, what.clone());
            if Effect::named(&kind).is_some()
                && let Some(shape) = shapes::effect(&kind)
            {
                r = r.shaped(shape, None);
            }
            let when = r.attribute("when");
            let for_each = r.attribute("for_each");
            let effects = match Effect::named(&kind) {
                Some(effect) => self.read_effect(file, b, effect, r, &what),
                None => self.read_call(file, b, &kind, r).into_iter().collect(),
            };
            let when = self.expr(file, when);
            let for_each = self.expr(file, for_each);
            for kind in effects {
                out.push(EffectDef {
                    kind,
                    for_each: for_each.clone(),
                    when: when.clone(),
                    span: self.span(file, *b),
                });
            }
        }
        out
    }

    /// A `set` or `change`: of one attribute, or with a `values` block, of
    /// several attributes of one entity, which are worked out together, as
    /// any effects' arguments are (see Effects
    /// in docs/dsl/effects.md).
    fn read_set_or_change(
        &mut self,
        file: u32,
        b: &Block,
        effect: Effect,
        mut r: Reader<'_>,
        what: &str,
    ) -> Vec<EffectKind> {
        let attribute = r.attribute("attribute");
        let amount_key = if effect == Effect::Set { "value" } else { "by" };
        let amount = r.attribute(amount_key);
        let entity = r.attribute("entity");
        let values = r.blocks("values");
        r.finish(&mut self.diags);
        let make = |attribute, amount| {
            if effect == Effect::Set {
                EffectKind::Set {
                    attribute,
                    value: amount,
                }
            } else {
                EffectKind::Change {
                    attribute,
                    by: amount,
                }
            }
        };
        if values.is_empty() {
            if let Some(e) = entity {
                let span = self.span(file, e);
                self.error(
                    span,
                    "`entity` goes with a `values` block; with `attribute`, name the attribute in full, e.g. `self.READY`",
                );
            }
            let attribute = self.required_expr(file, attribute, b, "attribute", what);
            let amount = self.required_expr(file, amount, b, amount_key, what);
            return match (attribute, amount) {
                (Some(attribute), Some(amount)) => vec![make(attribute, amount)],
                _ => Vec::new(),
            };
        }
        for (key, a) in [("attribute", attribute), (amount_key, amount)] {
            if let Some(a) = a {
                let span = self.span(file, a);
                self.error(
                    span,
                    format!("{what} has a `values` block, so it has no `{key}`"),
                );
            }
        }
        if values.len() > 1 {
            let span = self.span(file, values[1]);
            self.error(span, format!("{what} has at most one `values` block"));
        }
        let entity = self
            .expr(file, entity)
            .unwrap_or_else(|| Expr::new(ExprKind::Var("self".into()), None));
        self.read_lets(file, &values, "a values block")
            .into_iter()
            .map(|(name, amount)| {
                let attribute = Expr {
                    span: amount.span,
                    kind: ExprKind::GetAttr(Box::new(entity.clone()), name),
                };
                make(attribute, amount)
            })
            .collect()
    }

    /// Which effect a block is. A call to a procedure may have a second
    /// label, its name.
    fn effect_name(&mut self, file: u32, b: &Block) -> Option<String> {
        match b.labels.as_slice() {
            [kind] => Some(label_text(kind).to_string()),
            [kind, _] if self.procedures.contains(label_text(kind)) => {
                Some(label_text(kind).to_string())
            }
            [kind, name] => {
                let span = self.span(file, name);
                self.diags.push(
                    Diagnostic::new(
                        span,
                        format!(
                            "only a call to a procedure can be named, and `{}` is not a procedure",
                            label_text(kind)
                        ),
                    )
                    .with_help("remove the second name"),
                );
                None
            }
            _ => {
                let span = self.span(file, b);
                self.error(span, "`effect` blocks need one name, e.g. `effect \"set\" { ... }`, or a procedure and a name for the call, e.g. `effect \"<procedure>\" \"<name>\" { ... }`");
                None
            }
        }
    }

    fn read_effect(
        &mut self,
        file: u32,
        b: &Block,
        effect: Effect,
        r: Reader<'_>,
        what: &str,
    ) -> Vec<EffectKind> {
        match effect {
            // Of one attribute or several, so perhaps several effects
            Effect::Set | Effect::Change => self.read_set_or_change(file, b, effect, r, what),
            _ => self
                .read_one(file, b, effect, r, what)
                .into_iter()
                .collect(),
        }
    }

    fn read_one(
        &mut self,
        file: u32,
        b: &Block,
        effect: Effect,
        mut r: Reader<'_>,
        what: &str,
    ) -> Option<EffectKind> {
        match effect {
            // Read by `read_effect`, as they may be several effects
            Effect::Set | Effect::Change => None,
            Effect::Reset => self.read_reset(file, b, r, what),
            Effect::Move => self.read_move(file, b, r, what),
            Effect::Walk => self.read_walk(file, b, r, what),
            Effect::StopWalk => {
                let entity = r.attribute("entity");
                r.finish(&mut self.diags);
                self.required_expr(file, entity, b, "entity", what)
                    .map(|entity| EffectKind::StopWalk { entity })
            }
            Effect::StopAct => self.read_stop_act(file, b, r, what),
            Effect::Face => {
                let entity = r.attribute("entity");
                let degrees = r.attribute("degrees");
                r.finish(&mut self.diags);
                let entity = self.required_expr(file, entity, b, "entity", what);
                let degrees = self.required_expr(file, degrees, b, "degrees", what);
                match (entity, degrees) {
                    (Some(entity), Some(degrees)) => Some(EffectKind::Face { entity, degrees }),
                    _ => None,
                }
            }
            Effect::EndSustain => self.read_end_sustain(file, b, r, what),
            Effect::Status | Effect::EndStatus => self.read_status_effect(file, b, effect, r, what),
            Effect::Play => self.read_play(file, b, r, what),
            Effect::EndPlay => {
                let seat = r.attribute("seat");
                r.finish(&mut self.diags);
                let seat = self.required_expr(file, seat, b, "seat", what)?;
                Some(EffectKind::EndPlay { seat })
            }
            Effect::Shuffle => self.read_shuffle(file, b, r, what),
            Effect::Draw => self.read_draw(file, b, r, what),
            Effect::Create => self.read_create(file, b, r, what),
            Effect::Learn | Effect::Forget | Effect::Use | Effect::Prepare | Effect::Recover => {
                self.read_ability_effect(file, b, r, effect, what)
            }
            Effect::Remove => {
                let entity = r.attribute("entity");
                r.finish(&mut self.diags);
                self.required_expr(file, entity, b, "entity", what)
                    .map(|entity| EffectKind::Remove { entity })
            }
            Effect::Emit => self.read_emit(file, b, r),
            Effect::EndScenario => self.read_end_scenario(file, b, r, what),
            Effect::StartEncounter => {
                let with = r.attribute("with");
                let encounter = r.attribute("encounter");
                r.finish(&mut self.diags);
                Some(EffectKind::StartEncounter {
                    with: self.expr(file, with),
                    encounter: self.expr(file, encounter),
                })
            }
            Effect::JoinEncounter | Effect::LeaveEncounter => {
                self.read_encounter_member(file, b, r, effect, what)
            }
            Effect::EndEncounter => {
                r.finish(&mut self.diags);
                Some(EffectKind::EndEncounter)
            }
            Effect::RequestTime => {
                let amount = r.attribute("amount");
                let reason = r.attribute("reason");
                let long = r.attribute("long");
                let key = r.attribute("key");
                r.finish(&mut self.diags);
                let amount = self.required_expr(file, amount, b, "amount", what);
                let reason = self.expr(file, reason);
                let long = self.expr(file, long);
                let key = self.expr(file, key);
                amount.map(|amount| EffectKind::RequestTime {
                    amount,
                    reason,
                    long,
                    key,
                })
            }
            Effect::Remind => {
                let note = r.attribute("note");
                let title = r.attribute("title");
                let entity = r.attribute("entity");
                let command = r.attribute("command");
                let label = r.attribute("label");
                let on = r.attribute("on");
                r.finish(&mut self.diags);
                let note = self.required_expr(file, note, b, "note", what);
                let command = self.string(file, command);
                if let (None, Some(extra)) = (&command, label.or(on)) {
                    let span = self.span(file, extra);
                    self.error(span, "`label` and `on` are for a `command` the note offers");
                }
                note.map(|note| EffectKind::Remind {
                    note,
                    title: self.expr(file, title),
                    entity: self.expr(file, entity),
                    command,
                    label: self.expr(file, label),
                    on: self.expr(file, on),
                })
            }
            Effect::Reroll => self.read_reroll(file, b, r, what),
            Effect::AddToRoll | Effect::ReplaceRoll => {
                self.read_roll_change(file, b, effect, r, what)
            }
            Effect::SetOutcome => self.read_set_outcome(file, b, r, what),
            Effect::Schedule => self.read_schedule(file, b, r, what),
            Effect::Unschedule => {
                let key = r.attribute("key");
                r.finish(&mut self.diags);
                self.required_expr(file, key, b, "key", what)
                    .map(|key| EffectKind::Unschedule { key })
            }
        }
    }

    /// Reads a `stop_act` effect: the act which is beginning, stopped, with
    /// what it paid on some attributes given back.
    fn read_stop_act(
        &mut self,
        file: u32,
        b: &Block,
        mut r: Reader<'_>,
        what: &str,
    ) -> Option<EffectKind> {
        let act = r.attribute("act");
        let refund = r.attribute("refund");
        r.finish(&mut self.diags);
        let act = self.required_expr(file, act, b, "act", what);
        let refund = match self.expr(file, refund) {
            None => Vec::new(),
            Some(names) => {
                let ExprKind::Array(items) = names.kind else {
                    self.error(
                        names.span,
                        "`refund` must be a list of attribute names, e.g. [SLOTS]",
                    );
                    return None;
                };
                let mut refund = Vec::new();
                for item in items {
                    match item.kind {
                        ExprKind::Var(name) => refund.push(name),
                        _ => self.error(item.span, "expected the name of an attribute, e.g. SLOTS"),
                    }
                }
                refund
            }
        };
        Some(EffectKind::StopAct { act: act?, refund })
    }

    /// Reads a `reset` effect: an entity's attributes put back to their defaults.
    fn read_reset(
        &mut self,
        file: u32,
        b: &Block,
        mut r: Reader<'_>,
        what: &str,
    ) -> Option<EffectKind> {
        let entity = r.attribute("entity");
        let attributes = r.attribute("attributes");
        r.finish(&mut self.diags);
        let entity = self
            .expr(file, entity)
            .unwrap_or_else(|| Expr::new(ExprKind::Var("self".into()), None));
        let names = self.required_expr(file, attributes, b, "attributes", what)?;
        let ExprKind::Array(items) = names.kind else {
            self.error(
                names.span,
                "`attributes` must be a list of attribute names, e.g. [READY, OUT]",
            );
            return None;
        };
        let mut attributes = Vec::new();
        for item in items {
            match item.kind {
                ExprKind::Var(name) => attributes.push(name),
                _ => self.error(item.span, "expected the name of an attribute, e.g. READY"),
            }
        }
        Some(EffectKind::Reset { entity, attributes })
    }

    /// Reads a `move` effect: an entity put in a place, or at a position.
    fn read_move(
        &mut self,
        file: u32,
        b: &Block,
        mut r: Reader<'_>,
        what: &str,
    ) -> Option<EffectKind> {
        let entity = r.attribute("entity");
        let to = r.attribute("to");
        let at = r.attribute("at");
        r.finish(&mut self.diags);
        let entity = self.required_expr(file, entity, b, "entity", what);
        let (to, at) = if at.is_some() {
            (self.expr(file, to), self.expr(file, at))
        } else {
            (self.required_expr(file, to, b, "to", what), None)
        };
        let to_is_there = to.is_some() || at.is_some();
        match entity {
            Some(entity) if to_is_there => Some(EffectKind::Move { entity, to, at }),
            _ => None,
        }
    }

    /// Reads an `end_sustain` effect: one use ended, or every use of a sustain.
    fn read_end_sustain(
        &mut self,
        file: u32,
        b: &Block,
        mut r: Reader<'_>,
        what: &str,
    ) -> Option<EffectKind> {
        let sustain = r.attribute("sustain");
        let source = r.attribute("source");
        let of_use = r.attribute("use");
        r.finish(&mut self.diags);
        if of_use.is_some() == sustain.is_some() || (of_use.is_some() && source.is_some()) {
            let span = self.span(file, b);
            self.diags.push(
                Diagnostic::new(span, format!("{what} takes `sustain`, with `source` if it is not the one acting, or `use` alone"))
                    .with_help("e.g. `sustain = concentration` ends every use of it the source keeps up, and `use = instance.use` ends one"),
            );
            return None;
        }
        let sustain = match sustain {
            Some(s) => Some(self.declared(file, s, Kind::Sustain)?),
            None => None,
        };
        Some(EffectKind::EndSustain {
            sustain,
            source: self.expr(file, source),
            of_use: self.expr(file, of_use),
        })
    }

    /// Reads a `play` effect: a seat made to play as an entity.
    fn read_play(
        &mut self,
        file: u32,
        b: &Block,
        mut r: Reader<'_>,
        what: &str,
    ) -> Option<EffectKind> {
        let seat = r.attribute("seat");
        let entity = r.attribute("as");
        let lasts = r.attribute("lasts");
        r.finish(&mut self.diags);
        let seat = self.required_expr(file, seat, b, "seat", what);
        let entity = self.required_expr(file, entity, b, "as", what);
        let lasts = self.expr(file, lasts);
        match (seat, entity) {
            (Some(seat), Some(entity)) => Some(EffectKind::Play {
                seat,
                entity,
                lasts,
            }),
            _ => None,
        }
    }

    /// Reads a `shuffle` effect: a container's items put in a random order.
    fn read_shuffle(
        &mut self,
        file: u32,
        b: &Block,
        mut r: Reader<'_>,
        what: &str,
    ) -> Option<EffectKind> {
        let container = r.attribute("container");
        let gather = r.attribute("gather");
        r.finish(&mut self.diags);
        let container = self.required_expr(file, container, b, "container", what);
        let gather = match self.expr(file, gather) {
            Some(Expr {
                kind: ExprKind::Array(items),
                ..
            }) => items,
            Some(one) => vec![one],
            None => Vec::new(),
        };
        container.map(|container| EffectKind::Shuffle { container, gather })
    }

    /// Reads a `draw` effect: items moved from one container to another.
    fn read_draw(
        &mut self,
        file: u32,
        b: &Block,
        mut r: Reader<'_>,
        what: &str,
    ) -> Option<EffectKind> {
        let from = r.attribute("from");
        let to = r.attribute("to");
        let count = r.attribute("count");
        let until = r.attribute("until");
        let refill = r.attribute("refill");
        r.finish(&mut self.diags);
        let from = self.required_expr(file, from, b, "from", what);
        let to = self.required_expr(file, to, b, "to", what);
        let count = self.expr(file, count);
        let until = self.expr(file, until);
        let refill = self.expr(file, refill);
        if count.is_some() && until.is_some() {
            let span = self.span(file, b);
            self.error(
                span,
                "`draw` takes `count` or `until`, not both: `until` draws up to a number held",
            );
        }
        match (from, to) {
            (Some(from), Some(to)) => Some(EffectKind::Draw {
                from,
                to,
                count,
                until,
                refill,
            }),
            _ => None,
        }
    }

    /// Reads an `end_scenario` effect: the scenario ended with a message, or an ending.
    fn read_end_scenario(
        &mut self,
        file: u32,
        b: &Block,
        mut r: Reader<'_>,
        what: &str,
    ) -> Option<EffectKind> {
        let message = r.attribute("message");
        let ending = r.attribute("ending");
        r.finish(&mut self.diags);
        if message.is_none() && ending.is_none() {
            self.missing(
                file,
                b,
                "message",
                format!("{what} needs `message`, what the players are told, or `ending`, one of the scenario's endings, e.g. `ending = ending.escaped`"),
            );
            return None;
        }
        Some(EffectKind::EndScenario {
            message: self.expr(file, message),
            ending: self.expr(file, ending),
        })
    }

    /// Reads a `set_outcome` effect: whether a roll succeeded.
    fn read_set_outcome(
        &mut self,
        file: u32,
        b: &Block,
        mut r: Reader<'_>,
        what: &str,
    ) -> Option<EffectKind> {
        let roll = r.attribute("roll");
        let succeeded = r.attribute("succeeded");
        let source = r.attribute("source");
        r.finish(&mut self.diags);
        let roll = self.required_expr(file, roll, b, "roll", what);
        let succeeded = self.required_expr(file, succeeded, b, "succeeded", what);
        let source = self.expr(file, source);
        Some(EffectKind::SetOutcome {
            roll: roll?,
            succeeded: succeeded?,
            source,
        })
    }

    /// Reads a `join_encounter` or `leave_encounter` effect: an entity put into an encounter, or taken out.
    fn read_encounter_member(
        &mut self,
        file: u32,
        b: &Block,
        mut r: Reader<'_>,
        effect: Effect,
        what: &str,
    ) -> Option<EffectKind> {
        let entity = r.attribute("entity");
        let after = (effect == Effect::JoinEncounter)
            .then(|| r.attribute("after"))
            .flatten();
        r.finish(&mut self.diags);
        let entity = self.required_expr(file, entity, b, "entity", what)?;
        Some(if effect == Effect::JoinEncounter {
            EffectKind::JoinEncounter {
                entity,
                after: self.expr(file, after),
            }
        } else {
            EffectKind::LeaveEncounter { entity }
        })
    }

    /// Reads a `status` or `end_status` effect: a status started on a target, or ended on it, or every instance of one use ended.
    fn read_status_effect(
        &mut self,
        file: u32,
        b: &Block,
        effect: Effect,
        mut r: Reader<'_>,
        what: &str,
    ) -> Option<EffectKind> {
        let starting = effect == Effect::Status;
        let status = r.attribute("status");
        let target = r.attribute("target");
        let targets = starting.then(|| r.attribute("targets")).flatten();
        let source = r.attribute("source");
        let lasts = starting.then(|| r.attribute("lasts")).flatten();
        let sustain = starting.then(|| r.attribute("sustain")).flatten();
        let params = if starting {
            r.blocks("params")
        } else {
            Vec::new()
        };
        let stacks = (!starting).then(|| r.attribute("stacks")).flatten();
        let of_use = (!starting).then(|| r.attribute("use")).flatten();
        r.finish(&mut self.diags);
        if let Some(u) = of_use {
            // Every instance of one use, wherever they are (see Uses
            // in docs/engine/statuses.md).
            if status.is_some() || target.is_some() || stacks.is_some() {
                let span = self.span(file, b);
                self.diags.push(
                    Diagnostic::new(span, format!("{what} takes `use` alone"))
                        .with_help("`use` ends every instance of one use, whatever and wherever they are, e.g. `use = instance.use`"),
                );
                return None;
            }
            return self
                .expr(file, Some(u))
                .map(|of_use| EffectKind::EndUse { of_use });
        }
        if status.is_none() {
            self.missing(file, b, "status", format!("{what} needs `status`"));
        }
        // A status by name, `poisoned` or `status.poisoned`, or any
        // other expression which gives one (see Statuses in docs/dsl/statuses.md)
        let written = self.expr(file, status);
        let named = written.as_ref().is_some_and(|e| match e.path() {
            Some((_, rest)) if rest.is_empty() => true,
            Some(("status", rest)) => rest.len() == 1,
            _ => false,
        });
        let status = match written {
            Some(e) if named => self.resolve_expr(&e, &[Kind::Status]).map(StatusRef::Named),
            Some(e) => Some(StatusRef::Given(e)),
            None => None,
        };
        let many = targets.is_some();
        let target = match (target, targets) {
            (Some(_), Some(t)) => {
                let span = self.span(file, t);
                self.error(
                    span,
                    format!("{what} takes `target` or `targets`, not both"),
                );
                None
            }
            (None, Some(t)) => self.expr(file, Some(t)),
            (t, None) => self.required_expr(file, t, b, "target", what),
        };
        if params.len() > 1 {
            let span = self.span(file, params[1]);
            self.error(span, format!("{what} has at most one `params` block"));
        }
        match (status, target) {
            (Some(status), Some(target)) if starting => {
                let params = self.read_lets(file, &params, "a params block");
                let lasts = self.expr(file, lasts);
                let source = self.expr(file, source);
                let (sustain, sustain_when) = self.read_kept_by(file, sustain)?;
                Some(EffectKind::StartStatus {
                    status,
                    target,
                    many,
                    source,
                    lasts,
                    sustain,
                    sustain_when,
                    params,
                })
            }
            (Some(status), Some(target)) => {
                let source = self.expr(file, source);
                if let (Some(s), Some(_)) = (&source, stacks) {
                    self.error(
                        s.span,
                        format!("{what} takes `source` or `stacks`, not both"),
                    );
                    return None;
                }
                Some(EffectKind::EndStatus {
                    status,
                    target,
                    stacks: self.expr(file, stacks),
                    source,
                })
            }
            _ => None,
        }
    }

    /// A call of one of the game's procedures, or an effect nobody knows.
    fn read_call(
        &mut self,
        file: u32,
        b: &Block,
        kind: &str,
        mut r: Reader<'_>,
    ) -> Option<EffectKind> {
        if !self.procedures.contains(kind) {
            self.unknown_effect(file, b, kind);
            return None;
        }
        let mut args = Vec::new();
        for a in r.remaining_attributes() {
            if let Some(e) = self.expr(file, Some(a)) {
                args.push((a.key.as_str().to_string(), e));
            }
        }
        r.finish(&mut self.diags);
        Some(EffectKind::Call {
            procedure: kind.to_string(),
            name: b.labels.get(1).map(|l| label_text(l).to_string()),
            args,
        })
    }

    fn read_walk(
        &mut self,
        file: u32,
        b: &Block,
        mut r: Reader<'_>,
        what: &str,
    ) -> Option<EffectKind> {
        let entity = r.attribute("entity");
        let path = r.attribute("path");
        let forced = r.attribute("forced");
        let spends = r.attribute("spends");
        let cost = r.attribute("cost");
        let then = r.attribute("then");
        let with = r.attribute("with");
        r.finish(&mut self.diags);
        let entity = self.required_expr(file, entity, b, "entity", what);
        let path = self.required_expr(file, path, b, "path", what);
        let then = match then {
            Some(_) => Some(self.reference(file, then, &[Kind::Event])?),
            None => None,
        };
        let walk = WalkDef {
            entity: entity?,
            path: path?,
            forced: self.expr(file, forced),
            spends: self.expr(file, spends),
            cost: self.expr(file, cost),
            then,
            with: self.expr(file, with),
        };
        Some(EffectKind::Walk(Box::new(walk)))
    }

    /// The `sustain` of what is started or made: one by its name, or one
    /// where a condition holds, `row.HELD ? concentration : null`, so which
    /// it is stays known as the game loads, and only whether it is kept up
    /// is worked out in play. `None` where it is neither, which is reported.
    fn read_kept_by(
        &mut self,
        file: u32,
        sustain: Option<&super::Attribute>,
    ) -> Option<(Option<String>, Option<Expr>)> {
        let Some(e) = self.expr(file, sustain) else {
            return Some((None, None));
        };
        let null = |e: &Expr| matches!(e.kind, ExprKind::Null);
        match &e.kind {
            ExprKind::Null => Some((None, None)),
            ExprKind::Cond(cond, kept, not) if null(not) && !null(kept) => {
                let name = self.declared_expr(kept, Kind::Sustain)?;
                Some((Some(name), Some((**cond).clone())))
            }
            ExprKind::Cond(_, _, _) => {
                self.diags.push(
                    Diagnostic::new(
                        e.span,
                        "a `sustain` with a condition is one sustain, or nothing",
                    )
                    .with_help("e.g. `sustain = row.HELD ? concentration : null`; for one sustain or another, write an effect for each"),
                );
                None
            }
            _ => Some((Some(self.declared_expr(&e, Kind::Sustain)?), None)),
        }
    }

    fn read_create(
        &mut self,
        file: u32,
        b: &Block,
        mut r: Reader<'_>,
        what: &str,
    ) -> Option<EffectKind> {
        let definition = r.attribute("definition");
        let to = r.attribute("to");
        let at = r.attribute("at");
        let then = r.attribute("then");
        let sustain = r.attribute("sustain");
        let lasts = r.attribute("lasts");
        let source = r.attribute("source");
        let values = r.blocks("values");
        let args = r.blocks("args");
        r.finish(&mut self.diags);
        for (name, blocks) in [("values", &values), ("args", &args)] {
            if blocks.len() > 1 {
                let span = self.span(file, blocks[1]);
                self.error(span, format!("a `create` has at most one `{name}` block"));
            }
        }
        if then.is_none()
            && let Some(block) = args.first()
        {
            let span = self.span(file, *block);
            self.error(
                span,
                "`args` are for the event in `then`, and there is none",
            );
        }
        let values = self.read_lets(file, &values, "a values block");
        let args = self.read_lets(file, &args, "an args block");
        let definition = self.required_expr(file, definition, b, "definition", what);
        let to = self.required_expr(file, to, b, "to", what);
        let at = self.expr(file, at);
        let then = match then {
            Some(_) => Some(self.reference(file, then, &[Kind::Event])?),
            None => None,
        };
        let (sustain, sustain_when) = self.read_kept_by(file, sustain)?;
        Some(EffectKind::Create(Box::new(CreateDef {
            definition: definition?,
            to: to?,
            at,
            values,
            then,
            args,
            sustain,
            sustain_when,
            lasts: self.expr(file, lasts),
            source: self.expr(file, source),
        })))
    }

    fn read_emit(&mut self, file: u32, b: &Block, mut r: Reader<'_>) -> Option<EffectKind> {
        let event = r.attribute("event");
        let target = r.attribute("target");
        let targets = r.attribute("targets");
        let args = r.blocks("args");
        r.finish(&mut self.diags);
        if args.len() > 1 {
            let span = self.span(file, args[1]);
            self.error(span, "an `emit` has at most one `args` block");
        }
        if target.is_some() && targets.is_some() {
            let span = self.span(file, b);
            self.error(span, "an `emit` takes `target` or `targets`, not both");
        }
        let args = self.read_lets(file, &args, "an args block");
        if event.is_none() {
            self.missing(file, b, "event", "effect `emit` needs `event`".into());
        }
        let event = self.reference(file, event, &[Kind::Event]);
        let target = self.expr(file, target);
        let targets = self.expr(file, targets);
        event.map(|event| EffectKind::Emit {
            event,
            target,
            targets,
            args,
        })
    }

    fn read_schedule(
        &mut self,
        file: u32,
        b: &Block,
        mut r: Reader<'_>,
        what: &str,
    ) -> Option<EffectKind> {
        let event = r.attribute("event");
        let target = r.attribute("target");
        let after = r.attribute("after");
        let args = r.blocks("args");
        let key = r.attribute("key");
        r.finish(&mut self.diags);
        if args.len() > 1 {
            let span = self.span(file, args[1]);
            self.error(span, "a `schedule` has at most one `args` block");
        }
        let args = self.read_lets(file, &args, "an args block");
        if event.is_none() {
            self.missing(file, b, "event", "effect `schedule` needs `event`".into());
        }
        let event = self.reference(file, event, &[Kind::Event]);
        let target = self.expr(file, target);
        let after = self.required_expr(file, after, b, "after", what);
        let key = self.expr(file, key);
        match (event, after) {
            (Some(event), Some(after)) => Some(EffectKind::Schedule {
                event,
                target,
                after,
                args,
                key,
            }),
            _ => None,
        }
    }

    fn read_reroll(
        &mut self,
        file: u32,
        b: &Block,
        mut r: Reader<'_>,
        what: &str,
    ) -> Option<EffectKind> {
        let roll = r.attribute("roll");
        let dice = r.attribute("dice");
        let keep = r.attribute("keep");
        r.finish(&mut self.diags);
        let roll = self.required_expr(file, roll, b, "roll", what);
        let dice = self.expr(file, dice);
        let words = [
            ("new", RerollKeep::New),
            ("higher", RerollKeep::Higher),
            ("lower", RerollKeep::Lower),
        ];
        let help = "\"choice\", letting the player choose, is not part of MVP 4";
        let keep = match keep {
            None => Some(RerollKeep::New),
            Some(_) => self.keyword_helped(file, keep, "keep", &words, Some(help)),
        };
        match (roll, keep) {
            (Some(roll), Some(keep)) => Some(EffectKind::Reroll { roll, dice, keep }),
            _ => None,
        }
    }

    /// `add_to_roll` or `replace_roll`.
    fn read_roll_change(
        &mut self,
        file: u32,
        b: &Block,
        effect: Effect,
        mut r: Reader<'_>,
        what: &str,
    ) -> Option<EffectKind> {
        let roll = r.attribute("roll");
        let amount_key = if effect == Effect::AddToRoll {
            "add"
        } else {
            "value"
        };
        let amount = r.attribute(amount_key);
        let source = r.attribute("source");
        let tags = if effect == Effect::AddToRoll {
            r.attribute("tags")
        } else {
            None
        };
        r.finish(&mut self.diags);
        let roll = self.required_expr(file, roll, b, "roll", what);
        let amount = self.required_expr(file, amount, b, amount_key, what);
        let source = self.expr(file, source);
        // The tags of the part it adds, bare names or worked out in play
        // (see A roll's parts in docs/dsl/rolls.md).
        let tags = self.expr(file, tags).map(|mut e| {
            self.name_roll_tags(&mut e);
            e
        });
        match (roll, amount) {
            (Some(roll), Some(add)) if effect == Effect::AddToRoll => Some(EffectKind::AddToRoll {
                roll,
                add,
                source,
                tags,
            }),
            (Some(roll), Some(value)) => Some(EffectKind::ReplaceRoll {
                roll,
                value,
                source,
            }),
            _ => None,
        }
    }

    fn unknown_effect(&mut self, file: u32, b: &Block, name: &str) {
        let span = self.span(file, &b.labels[0]);
        let mut kinds: Vec<&str> = EFFECTS.to_vec();
        kinds.extend(self.procedures.iter().map(String::as_str));
        let mut d = Diagnostic::new(span, format!("unknown effect `{name}`"));
        if let Some(c) = closest(name, kinds.iter().copied()) {
            d = d.with_help(format!("did you mean `{c}`?"));
        } else {
            d = d.with_help(format!("effects are {}", kinds.join(", ")));
        }
        self.diags.push(d);
    }

    /// `let` blocks, in written order.
    pub(super) fn read_lets(
        &mut self,
        file: u32,
        blocks: &[&Block],
        what: &str,
    ) -> Vec<(String, Expr)> {
        let mut out: Vec<(String, Expr)> = Vec::new();
        for b in blocks {
            let mut r = Reader::new(file, &b.body, what.to_string());
            // A `let` has a shape; the other blocks of values by name, such
            // as an `args`, are their parent's, with none of their own
            if what == "a let block" {
                r = r.shaped(&shapes::LET, None);
            }
            for a in r.remaining_attributes() {
                if let Some(e) = self.expr(file, Some(a)) {
                    out.push((a.key.as_str().to_string(), e));
                }
            }
            r.finish(&mut self.diags);
        }
        out
    }

    /// Parameters, and for those the GM is asked for, what the GM is
    /// asked: `label` and `options`. `asked` is `"command"` for a command's
    /// and an ask's, and `"event"` for an event's, for a trigger to send
    /// (see Commands in docs/engine/gm.md, and Events in docs/dsl/events.md).
    pub(super) fn read_params_for(
        &mut self,
        file: u32,
        blocks: &[&Block],
        asked: Option<&'static str>,
    ) -> Vec<ParamDef> {
        let mut out: Vec<ParamDef> = Vec::new();
        for b in blocks {
            let Some(name) = self.nested_name(file, b) else {
                continue;
            };
            let mut r = Reader::new(file, &b.body, format!("parameter `{name}`"))
                .shaped(&shapes::PARAM, asked);
            let ty = r.attribute("type");
            let default = r.attribute("default");
            let (label, options, option_label, share) = if asked.is_some() {
                (
                    r.attribute("label"),
                    r.attribute("options"),
                    r.attribute("option_label"),
                    r.attribute("share"),
                )
            } else {
                (None, None, None, None)
            };
            r.finish(&mut self.diags);
            if asked == Some("function") && option_label.is_some() {
                let span = self.span(file, *b);
                self.error(
                    span,
                    format!("parameter `{name}` of a function has `option_label`, but no GM is asked for a function's parameter"),
                );
            }
            if out.iter().any(|p| p.name == name) {
                let span = self.span(file, *b);
                self.error(
                    span,
                    format!("there is already a parameter called `{name}`"),
                );
            }
            let ty = match self.expr(file, ty) {
                Some(Expr {
                    kind: ExprKind::Call(f, args),
                    ..
                }) if f == "attribute" && args.len() == 1 => {
                    self.type_expr(&args[0]).map(ParamType::Attribute)
                }
                Some(e) => self.type_expr(&e).map(ParamType::Value),
                None => None,
            };
            out.push(ParamDef {
                ty,
                default: self.expr(file, default),
                label: self.string(file, label),
                options: self.expr(file, options),
                option_label: self.expr(file, option_label),
                share: self.bool(file, share),
                span: self.span(file, *b),
                name,
            });
        }
        out
    }
}
