//! An action's start: the event an action which announces sends as it
//! begins, and the effect which stops it (see An action's start in
//! docs/engine/rolls.md).

use crate::actor::Actor;
use std::collections::BTreeMap;

use charming_rpg_dsl::model::{ACTION_STARTED, ActionDef, RuleTrigger, WITH};

use super::tick::{Halt, TickRun};
use crate::eval::EvalError;
use crate::timeline::EntryKind;
use crate::world::{EntityId, Value};

/// An act which has announced its start and may be stopped.
pub(super) struct Beginning {
    /// The cause its costs were paid with, which the refund looks for.
    pub(super) cause: u64,
    /// Who acted, whose attributes a refund puts back.
    pub(super) actor: Option<EntityId>,
    pub(super) stopped: bool,
}

impl<'g> TickRun<'g> {
    /// Whether the action sends `engine.action_started`: it says so itself,
    /// or its ability's kind does.
    fn announces(&self, action: &ActionDef) -> bool {
        action.announces
            || action
                .ability
                .as_deref()
                .and_then(|a| self.game.ability_kind_named(a))
                .and_then(|kind| self.game.ability_of(kind))
                .is_some_and(|kind| kind.announces)
    }

    /// Whether any rule or reaction is on the event.
    fn heard(&self, event: &str) -> bool {
        self.game.reactions.iter().any(|r| r.on == event)
            || self
                .game
                .rules
                .iter()
                .any(|r| r.trigger == RuleTrigger::On(event.to_string()))
    }

    /// Sends `engine.action_started` for an action which announces, if
    /// anything is on it, and runs all it sets off. Gives whether the act
    /// was stopped (see `stop_act`).
    pub(super) fn announce_start(
        &mut self,
        action: &ActionDef,
        actor: Option<EntityId>,
        input: Value,
        label: &Actor,
        cause: u64,
    ) -> Result<bool, Halt> {
        if !self.announces(action) {
            return Ok(false);
        }
        self.announce(actor, input, label, cause)
    }

    /// Sends `engine.action_started` for the act `cause` began, with the
    /// inputs it chose, as `trigger.input`, if anything is on it, and runs
    /// all it sets off, and only that: what was already waiting, the next
    /// Pass's events and a walk part way, waits for the act (see An action's
    /// start in docs/engine/rolls.md). Gives whether the act was stopped.
    pub(super) fn announce(
        &mut self,
        actor: Option<EntityId>,
        mut input: Value,
        label: &Actor,
        cause: u64,
    ) -> Result<bool, Halt> {
        if !self.heard(ACTION_STARTED) {
            return Ok(false);
        }
        let Some(origin) = self.origin_of(cause) else {
            return Ok(false);
        };
        // `trigger.input.with` is null for an act with no modifiers; a
        // reaction's own input of that name stands
        if let Value::Object(input) = &mut input {
            input.entry(WITH.to_string()).or_insert(Value::Null);
        }
        self.beginning.insert(
            origin.id,
            Beginning {
                cause,
                actor,
                stopped: false,
            },
        );
        let waiting = std::mem::take(&mut self.queue);
        let walks = std::mem::take(&mut self.walking.walks);
        let sent = self
            .apply_emit(
                ACTION_STARTED.to_string(),
                actor,
                BTreeMap::from([("input".to_string(), input)]),
                label,
                cause,
            )
            .map_err(Halt::Error);
        let done = sent.and_then(|()| self.process());
        self.queue.extend(waiting);
        self.walking.walks.splice(0..0, walks);
        let beginning = self.beginning.remove(&origin.id);
        done?;
        Ok(beginning.is_some_and(|b| b.stopped))
    }

    /// `stop_act`: the act `act`, which is beginning, does nothing more, and
    /// what it paid on `refund`'s attributes is given back. Stopping an act
    /// twice does nothing the second time.
    pub(in crate::game) fn stop_act(
        &mut self,
        act: u64,
        refund: Vec<String>,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let Some(beginning) = self.beginning.get_mut(&act) else {
            return Err(EvalError {
                message: "`stop_act` can only stop an act which is beginning, by a rule or reaction on `engine.action_started`, or on an event one sets off".into(),
                span: None,
            });
        };
        if beginning.stopped {
            return Ok(());
        }
        beginning.stopped = true;
        let (paid, who) = (beginning.cause, beginning.actor);
        // What the act's own payment changed, the first change of each
        let mut before: BTreeMap<String, Value> = BTreeMap::new();
        for e in &self.written.entries {
            if e.cause == Some(paid)
                && e.target == who
                && let EntryKind::AttributeChanged {
                    attribute,
                    before: was,
                    ..
                } = &e.kind
                && refund.contains(attribute)
            {
                before
                    .entry(attribute.clone())
                    .or_insert_with(|| was.clone());
            }
        }
        let given: Vec<String> = refund
            .iter()
            .filter(|a| before.contains_key(*a))
            .cloned()
            .collect();
        let id = self.push(
            actor,
            Some(cause),
            who,
            EntryKind::ActStopped {
                act,
                refunded: given,
            },
        );
        if let Some(who) = who {
            for (attribute, value) in before {
                let target = self.change_target(who, &attribute)?;
                self.change_attribute(who, &attribute, target, value, actor, id);
                self.rework_bonuses(target.unwrap_or(who))?;
            }
        }
        Ok(())
    }
}
