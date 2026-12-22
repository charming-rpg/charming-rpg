//! Where something came from: the act an event, a rule and what they do
//! were done for, read as `trigger.origin` and `instance.origin` (see
//! Origins in docs/dsl/rules.md and ENGINE.md).

use std::collections::BTreeMap;

use charming_rpg_dsl::model::{
    CHAPTER_STARTED, ENCOUNTER_ENDED, GameDefinition, ORIGIN, SOURCE, TURN_ENDED, TURN_STARTED,
    WORLD_STARTED,
};

use super::tick::{TickRun, trigger_value};
use crate::timeline::{Entry, EntryKind};
use crate::world::{EntityId, Input, Location, Origin, Value};

/// Who the Timeline says sent an event for the turns, e.g. the event of a
/// turn the rules take.
const TURNS: &str = "turns";

/// How far up what holds an entity rule 4 looks for its holder, as far as
/// a location can nest.
const HOLDERS: usize = 64;

/// Events the engine sends of its own accord, which no act set off: a
/// turn starting or ending, Game Time passing, and the world or a chapter
/// starting. They have no origin, whatever led to them.
fn sent_by_no_one(game: &GameDefinition, event: &str) -> bool {
    // An event heard as others is sent by no one if any of them is
    game.heard_with(event)
        .into_iter()
        .any(|e| sent_by_no_one_itself(game, e))
        || sent_by_no_one_itself(game, event)
}

fn sent_by_no_one_itself(game: &GameDefinition, event: &str) -> bool {
    event == TURN_STARTED
        || event == TURN_ENDED
        || event == ENCOUNTER_ENDED
        || event == WORLD_STARTED
        || event == CHAPTER_STARTED
        || game.system.time.as_ref().is_some_and(|t| t.event == event)
}

impl TickRun<'_> {
    /// `trigger` for the rules, reactions and held actions on `event`, and
    /// its message: its target, its arguments, and its origin, from the
    /// entry which sent it.
    pub(super) fn trigger_of(
        &self,
        event: &str,
        target: Option<EntityId>,
        args: &BTreeMap<String, Value>,
        cause: u64,
    ) -> Value {
        let origin = if sent_by_no_one(self.game, event) {
            Value::Null
        } else {
            self.origin_value(cause)
        };
        let mut trigger = trigger_value(target, args);
        if let Value::Object(fields) = &mut trigger {
            fields.insert(ORIGIN.into(), origin);
        }
        trigger
    }

    /// The origin of whatever `cause` led to, as content reads it.
    pub(super) fn origin_value(&self, cause: u64) -> Value {
        self.origin_of(cause)
            .map_or(Value::Null, |o| o.value(&self.world))
    }

    /// The origin of whatever `cause` led to: what an entry on its chain of
    /// causes was pinned to, or else the nearest act on it in this tick, or
    /// none if nobody acted. An event no act sent ends the chain, so a rule
    /// on Game Time passing acts for nobody, though the time was asked for
    /// by an action.
    pub(super) fn origin_of(&self, cause: u64) -> Option<Origin> {
        let first = self.written.entries.first().map_or(u64::MAX, |e| e.id);
        let mut at = Some(cause);
        while let Some(id) = at {
            if let Some(pinned) = self.written.pinned.get(&id) {
                return pinned.clone();
            }
            let entry = id
                .checked_sub(first)
                .and_then(|i| usize::try_from(i).ok())
                .and_then(|i| self.written.entries.get(i))?;
            if let Some(origin) = self.act(entry) {
                return Some(origin);
            }
            if let EntryKind::Event { event, .. } = &entry.kind
                && sent_by_no_one(self.game, event)
            {
                return None;
            }
            at = entry.cause;
        }
        None
    }

    /// Records on each event, rule run and roll of the run the act it was
    /// done for, as the entry number of the act, once every pin is known
    /// (see Entries in docs/engine/timeline.md). Nothing else reads it in
    /// the run, which works origins out from the chain of causes.
    pub(super) fn record_origins(&mut self) {
        let found: Vec<Option<u64>> = self
            .written
            .entries
            .iter()
            .map(|e| match e.kind {
                EntryKind::Event { .. } | EntryKind::RuleRun { .. } | EntryKind::Roll { .. } => {
                    self.origin_of(e.id).map(|o| o.id)
                }
                _ => None,
            })
            .collect();
        for (entry, found) in self.written.entries.iter_mut().zip(found) {
            if let EntryKind::Event { origin, .. }
            | EntryKind::RuleRun { origin, .. }
            | EntryKind::Roll { origin, .. } = &mut entry.kind
            {
                *origin = found;
            }
        }
    }

    /// From now, what `entry` led to has `origin`, whatever its chain of
    /// causes says: a scheduled event as it is emitted, and what a lasting
    /// thing does (see `lasting_acts_for`).
    pub(super) fn pin(&mut self, entry: u64, origin: Option<Origin>) {
        self.written.pinned.insert(entry, origin);
    }

    /// What a lasting thing does acts for (rule 4 of Origins in docs/engine/timeline.md): the act
    /// which woke it, if that was by `target`, what the status is on or
    /// what bears the zone, or by whatever holds it, as its holder's own
    /// acts stay theirs; otherwise what made it, `made_by`.
    pub(super) fn lasting_acts_for(
        &self,
        target: EntityId,
        made_by: Option<Origin>,
        woken_by: Option<Origin>,
    ) -> Option<Origin> {
        match woken_by {
            Some(act) if act.actor.is_some_and(|a| self.holds(a, target)) => Some(act),
            _ => made_by,
        }
    }

    /// Whether `who` is `what`, or holds it in a slot or container, at any
    /// depth.
    fn holds(&self, who: EntityId, what: EntityId) -> bool {
        let mut at = Some(what);
        for _ in 0..HOLDERS {
            let Some(id) = at else {
                return false;
            };
            if id == who {
                return true;
            }
            at = match self.world.entity(id).and_then(|e| e.location.as_ref()) {
                Some(Location::Held { parent, .. }) => Some(*parent),
                _ => None,
            };
        }
        false
    }

    /// The origin an entry starts, if it is an act: an action, a held
    /// action as it fires, a reaction taken, a GM's command (one act, for
    /// all it runs on), an ask's answer and its `together`, and a turn the
    /// rules take, by the `turns` block's event.
    fn act(&self, entry: &Entry) -> Option<Origin> {
        let origin = |kind: &str, actor: Option<EntityId>| Origin {
            id: entry.id,
            kind: kind.to_string(),
            actor,
            action: None,
            source: None,
        };
        Some(match &entry.kind {
            EntryKind::Action { action, inputs } => Origin {
                action: Some(action.clone()),
                source: match inputs.get(SOURCE) {
                    Some(Input::Entity(s)) => Some(*s),
                    _ => None,
                },
                ..origin("action", entry.target)
            },
            EntryKind::Reaction {
                reaction,
                yes: true,
                inputs,
                ..
            } if self.game.reactions.iter().any(|r| r.name == *reaction) => Origin {
                source: match inputs.get(SOURCE) {
                    Some(Input::Entity(s)) => Some(*s),
                    _ => None,
                },
                ..origin("reaction", entry.target)
            },
            EntryKind::Command { .. } => origin("command", None),
            EntryKind::AskAnswered { .. } => origin("ask", entry.target),
            EntryKind::Together { .. } => origin("ask", None),
            EntryKind::Event { event, .. }
                if entry.actor == TURNS
                    && self
                        .game
                        .system
                        .turns
                        .as_ref()
                        .and_then(|t| t.event.as_deref())
                        == Some(event.as_str()) =>
            {
                origin("turn", entry.target)
            }
            _ => return None,
        })
    }
}
