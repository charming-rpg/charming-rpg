//! A seat playing something other than itself (see Swap and possession in docs/engine/seats.md).

use crate::actor::Actor;
use crate::words::possessive;
use std::collections::{BTreeMap, BTreeSet};

use charming_rpg_dsl::diag::Span;
use charming_rpg_dsl::model::CONTROL_CHANGED;

use super::tick::{Halt, TickRun};
use crate::eval::EvalError;
use crate::timeline::{EntryKind, StatusEnd};
use crate::world::{EntityId, Playing, Value};

/// One `play` of a list of effects, worked out and not yet applied.
#[derive(Debug, Clone)]
pub(super) struct PlannedPlay {
    pub(super) seat: EntityId,
    pub(super) entity: Option<EntityId>,
    pub(super) lasts: Option<u64>,
    pub(super) actor: Actor,
    pub(super) cause: u64,
    pub(super) span: Option<Span>,
}

impl TickRun<'_> {
    /// What every seat plays now, so a change can be told.
    pub(super) fn plays_now(&self) -> BTreeMap<EntityId, Option<EntityId>> {
        let seats = self.world.seats().into_iter();
        seats.map(|s| (s, self.world.playing(s))).collect()
    }

    /// Applies a list's `play` effects together. Whether something is taken
    /// is judged once they are all in, so two characters can exchange.
    pub(super) fn begin_plays(&mut self, plays: Vec<PlannedPlay>) -> Result<(), Halt> {
        let Some(first) = plays.first() else {
            return Ok(());
        };
        let (actor, cause, span) = (first.actor.clone(), first.cause, first.span);
        let fail = |e: EvalError| Halt::Error(e.or_at(span));
        let before = self.plays_now();
        let mut wanted = BTreeSet::new();
        for play in &plays {
            if let Some(entity) = play.entity
                && !wanted.insert(entity)
            {
                let name = self.name_of(entity);
                return Err(fail(format!("two seats cannot both play {name}").into()));
            }
        }
        let moving: BTreeSet<EntityId> = plays.iter().map(|p| p.seat).collect();
        for play in plays {
            self.add_play(play.seat, play.entity, play.lasts, &play.actor, play.cause);
        }
        for (seat, was) in &before {
            if let Some(entity) = *was
                && !moving.contains(seat)
                && self.world.playing(*seat) != *was
            {
                let (who, name) = (self.name_of(*seat), self.name_of(entity));
                return Err(fail(
                    format!("{} seat is playing {name} already", possessive(&who)).into(),
                ));
            }
        }
        self.tell_plays(&before, &actor, cause).map_err(fail)
    }

    /// Adds an instance, with no check and nothing set off.
    pub(super) fn add_play(
        &mut self,
        seat: EntityId,
        entity: Option<EntityId>,
        lasts: Option<u64>,
        actor: &Actor,
        cause: u64,
    ) {
        let due = lasts.map(|l| self.world.time.now.saturating_add(l));
        let kind = EntryKind::PlayStarted { seat, entity, due };
        let id = self.push(actor, Some(cause), Some(seat), kind);
        self.world.plays.push(Playing {
            id,
            seat,
            entity,
            due,
        });
    }

    /// Ends one instance, with nothing set off, if it is there.
    pub(super) fn drop_play(&mut self, id: u64, how: StatusEnd, actor: &Actor, cause: u64) -> bool {
        let Some(at) = self.world.plays.iter().position(|p| p.id == id) else {
            return false;
        };
        let play = self.world.plays.remove(at);
        let kind = EntryKind::PlayEnded {
            seat: play.seat,
            entity: play.entity,
            how,
        };
        self.push(actor, Some(cause), Some(play.seat), kind);
        true
    }

    /// Ends the latest instance of a seat, if it has one.
    pub(super) fn end_play(
        &mut self,
        seat: EntityId,
        how: StatusEnd,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let last = self.world.plays.iter().rev().find(|p| p.seat == seat);
        let Some(id) = last.map(|p| p.id) else {
            return Ok(());
        };
        self.end_plays(&[id], how, actor, cause)
    }

    /// Ends these instances, and tells of what changed.
    pub(super) fn end_plays(
        &mut self,
        ids: &[u64],
        how: StatusEnd,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let before = self.plays_now();
        for id in ids {
            self.drop_play(*id, how, actor, cause);
        }
        self.tell_plays(&before, actor, cause)
    }

    /// `engine.control_changed`, to each seat whose character changed.
    fn tell_plays(
        &mut self,
        before: &BTreeMap<EntityId, Option<EntityId>>,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let value = |e: Option<EntityId>| e.map_or(Value::Null, Value::Entity);
        for (seat, was) in before {
            let now = self.world.playing(*seat);
            if now == *was {
                continue;
            }
            let args = BTreeMap::from([
                ("seat".to_string(), Value::Entity(*seat)),
                ("was".to_string(), value(*was)),
                ("now".to_string(), value(now)),
            ]);
            self.apply_emit(CONTROL_CHANGED.into(), Some(*seat), args, actor, cause)?;
        }
        Ok(())
    }
}
