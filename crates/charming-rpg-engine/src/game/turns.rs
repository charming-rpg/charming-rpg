//! Turns: slots, Initiative and Encounters (see Turns and Encounters in docs/engine/turns.md).

use crate::actor::Actor;
use std::collections::BTreeMap;

use charming_rpg_dsl::decimal::Decimal;

use charming_rpg_dsl::model::{
    ENCOUNTER_ENDED, GameDefinition, GmMode, Rolled, RuleTrigger, TURN_ENDED, TURN_STARTED,
    TurnMode,
};

use super::effects::Planned;
use super::tick::{Halt, TickRun};
use super::{Game, GameError, Outcome};
use crate::eval::{Eval, EvalError, Scope};
use crate::storage::Storage;
use crate::timeline::{Answerer, EntryKind, Message, RollRecord, Segment, TimeAnswer, TurnEntry};
use crate::world::{EntityId, Location, Slot, TickStart, TurnCommand, Turns, Value, World};

/// Who may fill the current slot: those on its side who can act and have not
/// acted this round, or whoever has already taken it. A mistake in the turn
/// system's `acts` is given back, as then nobody can say whose turn it is.
pub(crate) fn eligible(
    game: &GameDefinition,
    world: &World,
    turns: &Turns,
) -> Result<Vec<EntityId>, EvalError> {
    if let Some(filler) = turns.filler
        && turns.slots.get(turns.current).is_some()
    {
        return Ok(vec![filler]);
    }
    eligible_at(game, world, turns, turns.current, true)
}

/// Who may fill slot `at`, as `eligible` says for the current one: those on
/// its side who can act, and, when `unacted`, have not acted this round.
fn eligible_at(
    game: &GameDefinition,
    world: &World,
    turns: &Turns,
    at: usize,
    unacted: bool,
) -> Result<Vec<EntityId>, EvalError> {
    let Some(slot) = turns.slots.get(at) else {
        return Ok(Vec::new());
    };
    let eval = Eval::new(game, world);
    let acts = game.system.turns.as_ref().and_then(|t| t.acts.as_ref());
    let mut who = Vec::new();
    for (id, side) in &turns.participants {
        if *side != slot.side || (unacted && turns.acted.contains(id)) {
            continue;
        }
        if let Some(acts) = acts
            && !eval.condition(acts, &Scope::of_self(Some(*id)))?
        {
            continue;
        }
        who.push(*id);
    }
    Ok(who)
}

/// The slot which comes next after the current one, skipping those nobody can
/// take, as one whose creature is dead (see `begin_slot`): the next of this
/// round, or else the first of the next, where those who have acted act
/// again. `None` if no one in the order could act.
pub(crate) fn next_up(game: &GameDefinition, world: &World, turns: &Turns) -> Option<usize> {
    let count = turns.slots.len();
    let current = turns.current;
    let mut later = current.saturating_add(1)..count;
    let again = 0..count.min(current.saturating_add(1));
    let usable = |i: usize, unacted: bool| {
        i != current && eligible_at(game, world, turns, i, unacted).is_ok_and(|w| !w.is_empty())
    };
    later
        .find(|i| usable(*i, true))
        .or_else(|| again.into_iter().find(|i| usable(*i, false)))
}

/// What an effect asked of the Encounter, settled once the rules in hand
/// are done (see The GM in docs/engine/gm.md).
pub(crate) enum EncounterAsk {
    /// Start, with `with` taking part, or those of `from` on the same map as
    /// one of `near`.
    Start {
        with: Option<Vec<EntityId>>,
        near: Vec<EntityId>,
    },
    /// A prepared encounter starts, with `with` beside its creatures, or
    /// those of `from` on the same map as them (see The `encounter` block in
    /// MVP44.md).
    Prepared {
        name: String,
        with: Option<Vec<EntityId>>,
        leave_out: Vec<String>,
    },
    End,
    /// Someone joins, by their own roll, or straight after another.
    Join(EntityId, Option<EntityId>),
    Leave(EntityId),
}

/// Those who take part in an Encounter which starts now: `with`, or those of
/// `from` in the same place or on the same map as one of `near`, or every one
/// of them if none of `near` is anywhere. In entity order, each once.
pub(crate) fn taking_part(
    game: &GameDefinition,
    world: &World,
    with: Option<&[EntityId]>,
    near: &[EntityId],
) -> Vec<EntityId> {
    let Some(def) = &game.system.turns else {
        return Vec::new();
    };
    let maps: Vec<EntityId> = near.iter().filter_map(|id| place_of(world, *id)).collect();
    world
        .entities
        .iter()
        .filter(|e| !e.is_instance() && game.is_a(&e.entity_type, &def.from))
        .map(|e| e.id)
        .filter(|id| match with {
            Some(with) => with.contains(id),
            None => maps.is_empty() || place_of(world, *id).is_some_and(|m| maps.contains(&m)),
        })
        .collect()
}

/// Of those who could take part, those who do unless the GM says otherwise:
/// all, or those for whom the turns' `joins` holds. One it cannot be worked
/// out for takes part.
pub(crate) fn joining(game: &GameDefinition, world: &World, ids: Vec<EntityId>) -> Vec<EntityId> {
    let Some(joins) = game.system.turns.as_ref().and_then(|t| t.joins.as_ref()) else {
        return ids;
    };
    let eval = Eval::new(game, world);
    ids.into_iter()
        .filter(|id| {
            eval.condition(joins, &Scope::of_self(Some(*id)))
                .unwrap_or(true)
        })
        .collect()
}

/// Of those ticked to take part, those who can act now, as the turns' `acts`
/// says: a creature which is down, dead or fled is not ticked again for the
/// next fight, though the GM may tick it. One it cannot be worked out for is
/// kept.
fn acting(game: &GameDefinition, world: &World, ids: Vec<EntityId>) -> Vec<EntityId> {
    let Some(acts) = game.system.turns.as_ref().and_then(|t| t.acts.as_ref()) else {
        return ids;
    };
    let eval = Eval::new(game, world);
    ids.into_iter()
        .filter(|id| {
            eval.condition(acts, &Scope::of_self(Some(*id)))
                .unwrap_or(true)
        })
        .collect()
}

/// The map something is on, or the place outermost of what holds it. `None`
/// for something in no place.
fn place_of(world: &World, id: EntityId) -> Option<EntityId> {
    let mut current = id;
    for _ in 0..=world.entities.len() {
        match &world.entity(current)?.location {
            Some(Location::Map { map, .. }) => return Some(*map),
            Some(Location::Held { parent, .. }) => current = *parent,
            Some(Location::On { target }) => current = *target,
            None if current == id => return None,
            None => return Some(current),
        }
    }
    None
}

/// Why `id` cannot take part in turns, if it cannot.
pub(crate) fn cannot_take_part(
    game: &GameDefinition,
    world: &World,
    id: EntityId,
) -> Option<String> {
    let def = game.system.turns.as_ref()?;
    let Some(entity) = world.entity(id) else {
        return Some("There is no such entity.".into());
    };
    if entity.is_instance() || !game.is_a(&entity.entity_type, &def.from) {
        let name = Eval::new(game, world).name_or_error(id);
        return Some(format!(
            "Only a {} can take part in turns, and {name} is a {}.",
            def.from, entity.entity_type
        ));
    }
    None
}

/// The GM's mode now: the world's, if the GM has switched it, or the
/// scenario's (see The GM's hands free in docs/engine/gm.md).
pub fn gm_mode(game: &GameDefinition, world: &World) -> GmMode {
    world.gm.unwrap_or(game.scenario.gm)
}

/// Whether the rules take a slot `who` may fill: everyone in it is played by
/// the rules, or nobody plays them and the GM is automatic (see The GM's hands free in docs/engine/gm.md).
/// A commanded entity is its commander's seat's, and the rules' if its
/// commander is (see Commanded entities in docs/dsl/maps.md).
pub(crate) fn rules_take(game: &GameDefinition, world: &World, who: &[EntityId]) -> bool {
    let seats = crate::commanders::controlled(game, world);
    let auto = gm_mode(game, world) == GmMode::Auto;
    let by_rules = |id: &EntityId| {
        world.rules_play.contains(id)
            || crate::commanders::played_commander(game, world, *id)
                .is_some_and(|c| world.rules_play.contains(&c))
    };
    !who.is_empty()
        && who
            .iter()
            .all(|id| by_rules(id) || (auto && !seats.contains(id)))
}

/// How an action counts in its turn: a free one is not counted, and one
/// which ends the turn does.
#[derive(Clone, Copy)]
pub(super) struct Counted {
    pub(super) free: bool,
    pub(super) ends_turn: bool,
}

impl Counted {
    /// An action which counts, and does not end the turn.
    pub(super) const ONE: Counted = Counted {
        free: false,
        ends_turn: false,
    };
}

impl<'g> TickRun<'g> {
    /// Does what effects asked of the Encounter, in order.
    pub(super) fn settle_encounter(&mut self, cause: u64) -> Result<(), Halt> {
        for ask in std::mem::take(&mut self.encounter) {
            match ask {
                EncounterAsk::Start { with, near } => {
                    self.start_turns(with.as_deref(), &near, None, cause)?
                }
                EncounterAsk::Prepared {
                    name,
                    with,
                    leave_out,
                } => self.start_prepared(
                    &name,
                    with,
                    &leave_out,
                    &std::collections::BTreeMap::new(),
                    false,
                    cause,
                )?,
                EncounterAsk::End => {
                    self.end_holds(None, cause);
                    if let Some(turns) = self.world.time.turns.take() {
                        self.world.last_encounter = turns.prepared.clone();
                        self.push_turn(cause, TurnEntry::Finished);
                        self.drop_round_request();
                        for (id, _) in &turns.participants {
                            self.emit_turn_event(ENCOUNTER_ENDED, *id, cause)?;
                        }
                    }
                }
                EncounterAsk::Join(id, after) => self.join_turns(id, after, cause)?,
                EncounterAsk::Leave(id) => self.leave_turns(id, cause)?,
            }
        }
        Ok(())
    }

    /// As an encounter ends, the request for the round which ended with it,
    /// if it is still waiting and nothing else asked for time, is answered
    /// as held by the engine, and goes (see Turns and Encounters in
    /// docs/engine/turns.md).
    fn drop_round_request(&mut self) {
        if !self.world.time.request.as_ref().is_some_and(|r| r.round) {
            return;
        }
        if let Some(request) = self.world.time.request.take() {
            self.push(
                &Actor::Engine,
                Some(request.cause),
                None,
                EntryKind::TimeAnswered {
                    answer: TimeAnswer::Held,
                    amount: request.amount,
                },
            );
        }
    }

    pub(super) fn push_turn(&mut self, cause: u64, what: TurnEntry) -> u64 {
        self.push(&Actor::Turns, Some(cause), None, EntryKind::Turn { what })
    }

    /// Rolls Initiative for one participant: its slot.
    fn roll_slot(&mut self, id: EntityId, cause: u64) -> Result<Slot, Halt> {
        let game = self.game;
        let Some(def) = &game.system.turns else {
            return Err(Halt::Error(EvalError {
                message: "this game system has no turns".into(),
                span: None,
            }));
        };
        let scope = Scope::of_self(Some(id));
        // One whose `when` is false does not roll: nothing is thrown, and
        // nothing is recorded of a roll, and `this` in its rank is a roll not
        // made (a total of 0, `made` false, no outcome)
        let rolls = match &def.roll.when {
            Some(when) => Eval::new(game, &self.world).condition(when, &scope)?,
            None => true,
        };
        let (total, this) = if rolls {
            let record = self.roll(&def.roll, &scope, &Actor::Turns, cause, Some(id))?;
            (
                record.total,
                super::roll::record_value(&record, &Value::Null),
            )
        } else {
            (Decimal::ZERO, RollRecord::not_made(def.roll.tags.clone()))
        };
        let mut slot = self.slot_of(id, total, None)?;
        slot.rolled = rolls;
        if let Some(rank) = &def.rank {
            let eval = Eval::new(game, &self.world);
            let scope = scope.with("this", this);
            slot.rank = rank_of(&eval.eval(rank, &scope)?, rank.span)?;
            slot.ranked = match &def.rank_says {
                Some(says) => match eval.eval(says, &scope)? {
                    Value::String(text) => Some(text),
                    other => Some(eval.read_text(&other)),
                },
                None => None,
            };
            self.push_turn(
                cause,
                TurnEntry::Ranked {
                    who: id,
                    rank: slot.rank.clone(),
                    says: slot.ranked.clone(),
                },
            );
        }
        Ok(slot)
    }

    /// A participant's slot, with a total already rolled, and the rank and
    /// reason of the slot it shares its roll with, if it does.
    fn slot_of(&self, id: EntityId, total: Decimal, like: Option<&Slot>) -> Result<Slot, Halt> {
        let game = self.game;
        let eval = Eval::new(game, &self.world);
        let scope = Scope::of_self(Some(id));
        let side = match game.system.turns.as_ref().and_then(|t| t.fills.as_ref()) {
            Some(e) => eval.read_text(&eval.eval(e, &scope)?),
            None => eval.read_text(&Value::Entity(id)),
        };
        Ok(Slot {
            rolled_by: id,
            side,
            total,
            rank: like.map(|s| s.rank.clone()).unwrap_or_default(),
            ranked: like.and_then(|s| s.ranked.clone()),
            rolled: like.is_none_or(|s| s.rolled),
        })
    }

    /// The group a participant shares its roll with, if any (see Group Initiative in docs/engine/turns.md). `null` is a group of one.
    fn group_of(&self, id: EntityId) -> Result<Option<Value>, Halt> {
        // A prepared encounter's creature with `group` shares one roll.
        if let Some(n) = self.shared_rolls.iter().position(|g| g.contains(&id)) {
            return Ok(Some(Value::String(format!("encounter group {n}"))));
        }
        let Some(group) = self
            .game
            .system
            .turns
            .as_ref()
            .and_then(|t| t.group.as_ref())
        else {
            return Ok(None);
        };
        let value = Eval::new(self.game, &self.world).eval(group, &Scope::of_self(Some(id)))?;
        Ok((value != Value::Null).then_some(value))
    }

    /// Rolls Initiative for each of `ids`, and gives the slots, highest
    /// first. A group rolls once, for its first, and its slots are together.
    /// Ties stay in entity order.
    fn roll_order(&mut self, ids: &[EntityId], cause: u64) -> Result<Vec<Slot>, Halt> {
        let mut slots = Vec::new();
        // Each group's value, its total, and where its first is.
        let mut groups: Vec<(Value, Slot, usize)> = Vec::new();
        for (at, id) in ids.iter().enumerate() {
            let group = self.group_of(*id)?;
            let shared = group
                .as_ref()
                .and_then(|g| groups.iter().find(|(v, ..)| v == g));
            let (slot, first) = match shared {
                Some((_, first_slot, first)) => {
                    let first = *first;
                    (
                        self.slot_of(*id, first_slot.total, Some(first_slot))?,
                        first,
                    )
                }
                None => {
                    let slot = self.roll_slot(*id, cause)?;
                    if let Some(g) = group {
                        groups.push((g, slot.clone(), at));
                    }
                    (slot, at)
                }
            };
            slots.push((slot, first));
        }
        // A stable sort, so a group stays together, and ties stay in entity
        // order.
        slots.sort_by_cached_key(|(s, first)| (std::cmp::Reverse(s.key()), *first));
        Ok(slots.into_iter().map(|(s, _)| s).collect())
    }

    /// Rolls Initiative for everyone taking part, and starts the first slot.
    pub(super) fn start_turns(
        &mut self,
        with: Option<&[EntityId]>,
        near: &[EntityId],
        label: Option<&str>,
        cause: u64,
    ) -> Result<(), Halt> {
        if self.game.system.turns.is_none() || self.world.time.turns.is_some() {
            return Ok(());
        }
        if let Some(with) = with
            && let Some(why) = with
                .iter()
                .find_map(|id| cannot_take_part(self.game, &self.world, *id))
        {
            return Err(Halt::Error(EvalError {
                message: why,
                span: None,
            }));
        }
        let mut taking_part = taking_part(self.game, &self.world, with, near);
        if with.is_none() {
            taking_part = joining(self.game, &self.world, taking_part);
        }
        // Not where everyone is always in turns, as nothing began. It comes
        // before the rolls for Initiative, which the Event Log says, so what
        // is read of the news first is that a fight began
        let says_begin = self
            .game
            .system
            .turns
            .as_ref()
            .is_some_and(|t| t.mode == TurnMode::Encounter);
        if says_begin {
            let said = format!(
                "{} begins.",
                label.map_or_else(|| "The encounter".to_string(), str::to_string)
            );
            self.push(
                &Actor::Turns,
                Some(cause),
                None,
                EntryKind::Message {
                    message: vec![Segment::Text(said)],
                },
            );
        }
        let slots = self.roll_order(&taking_part, cause)?;
        let participants = slots
            .iter()
            .map(|s| (s.rolled_by, s.side.clone()))
            .collect::<BTreeMap<_, _>>()
            .into_iter()
            .collect();
        let order = slots.iter().map(|s| s.rolled_by).collect();
        // The Event Log says the order the slots took
        let mut said = vec![Segment::Text("Initiative: ".to_string())];
        for (n, s) in slots.iter().enumerate() {
            let sep = if n == 0 { "" } else { ", " };
            said.push(Segment::Text(sep.to_string()));
            said.push(Segment::Entity(s.rolled_by));
            if s.rolled {
                said.push(Segment::Text(format!(" {}", s.total)));
            }
            if let Some(why) = &s.ranked {
                said.push(Segment::Text(format!(" ({why})")));
            }
        }
        said.push(Segment::Text(".".to_string()));
        *self.world.time.turns = Some(Turns {
            slots,
            participants,
            current: 0,
            acted: Vec::new(),
            filler: None,
            actions: 0,
            granted: Vec::new(),
            held: Vec::new(),
            prepared: Vec::new(),
        });
        if says_begin {
            self.push(
                &Actor::Turns,
                Some(cause),
                None,
                EntryKind::Message { message: said },
            );
        }
        self.push_turn(cause, TurnEntry::Order { slots: order });
        self.begin_slot(cause)
    }

    /// Someone joins part way through. Their slot goes in by its total, and
    /// one which lands before the current slot acts next round.
    pub(super) fn join_turns(
        &mut self,
        id: EntityId,
        after: Option<EntityId>,
        cause: u64,
    ) -> Result<(), Halt> {
        let Some(turns) = &*self.world.time.turns else {
            return Ok(());
        };
        if turns.participants.iter().any(|(p, _)| *p == id) {
            return Ok(());
        }
        if let Some(why) = cannot_take_part(self.game, &self.world, id) {
            return Err(Halt::Error(EvalError {
                message: why,
                span: None,
            }));
        }
        // One joining a group already here takes its total, after the last
        // of it.
        let group = self.group_of(id)?;
        let mut last_of_group = None;
        // One joining straight after another shares its total, after it and
        // whoever joined after it before (see Commanded entities in docs/dsl/maps.md).
        if let Some(a) = after
            && let Some(start) = turns.slots.iter().position(|s| s.rolled_by == a)
        {
            let key = turns.slots[start].key();
            let mut at = start;
            while turns.slots.get(at + 1).is_some_and(|s| s.key() == key) {
                at += 1;
            }
            last_of_group = Some((at, turns.slots[at].clone()));
        } else if let Some(g) = &group {
            for (at, s) in turns.slots.clone().iter().enumerate() {
                if self.group_of(s.rolled_by)?.as_ref() == Some(g) {
                    last_of_group = Some((at, s.clone()));
                }
            }
        }
        let slot = match &last_of_group {
            Some((_, like)) => self.slot_of(id, like.total, Some(like))?,
            None => self.roll_slot(id, cause)?,
        };
        let Some(turns) = &mut *self.world.time.turns else {
            return Ok(());
        };
        let len = turns.slots.len();
        let at = match last_of_group {
            Some((at, _)) => at + 1,
            None => turns
                .slots
                .iter()
                .position(|s| s.key() < slot.key())
                .unwrap_or(len),
        };
        if turns.current >= len {
            turns.current = len + 1;
        } else if at <= turns.current {
            turns.current += 1;
        }
        turns.participants.push((id, slot.side.clone()));
        turns.participants.sort_by_key(|(p, _)| *p);
        turns.slots.insert(at, slot);
        self.push_turn(cause, TurnEntry::Joined { who: id, slot: at });
        Ok(())
    }

    /// Someone leaves. Their slot goes, and if it was their turn, or the
    /// turn of their slot, the turn ends. With nobody left, turns end.
    pub(super) fn leave_turns(&mut self, id: EntityId, cause: u64) -> Result<(), Halt> {
        let Some(turns) = &mut *self.world.time.turns else {
            return Ok(());
        };
        if !turns.participants.iter().any(|(p, _)| *p == id) {
            return Ok(());
        }
        self.end_holds(Some(id), cause);
        let Some(turns) = &mut *self.world.time.turns else {
            return Ok(());
        };
        turns.participants.retain(|(p, _)| *p != id);
        turns.acted.retain(|p| *p != id);
        let at = turns.slots.iter().position(|s| s.rolled_by == id);
        let slot_goes = at == Some(turns.current);
        let filling = turns.filler == Some(id);
        let filler = turns.filler;
        if let Some(at) = at {
            turns.slots.remove(at);
            if at < turns.current {
                turns.current -= 1;
            }
        }
        let nobody = turns.participants.is_empty();
        let prepared = turns.prepared.clone();
        self.push_turn(cause, TurnEntry::Left { who: id });
        if nobody {
            self.world.last_encounter = prepared;
            *self.world.time.turns = None;
            self.push_turn(cause, TurnEntry::Finished);
            self.drop_round_request();
            self.emit_turn_event(ENCOUNTER_ENDED, id, cause)?;
            return Ok(());
        }
        if !slot_goes && !filling {
            return Ok(());
        }
        self.push_turn(
            cause,
            TurnEntry::Ended {
                who: filler,
                by_rules: false,
            },
        );
        if let Some(f) = filler {
            self.send_turn_event(TURN_ENDED, f, cause)?;
        }
        if let Some(turns) = &mut *self.world.time.turns {
            turns.acted.extend(filler.filter(|f| *f != id));
            if !slot_goes {
                turns.current += 1;
            }
            turns.filler = None;
            turns.actions = 0;
        }
        self.begin_slot(cause)
    }

    /// The GM moves a slot to after another, or first. Whose turn it is
    /// does not change.
    fn move_slot(&mut self, slot: EntityId, after: Option<EntityId>, cause: u64) {
        let Some(turns) = &mut *self.world.time.turns else {
            return;
        };
        let Some(from) = turns.slots.iter().position(|s| s.rolled_by == slot) else {
            return;
        };
        let current = turns.slots.get(turns.current).map(|s| s.rolled_by);
        let moving = turns.slots.remove(from);
        let to = match after {
            None => 0,
            Some(a) => match turns.slots.iter().position(|s| s.rolled_by == a) {
                Some(i) => i + 1,
                None => {
                    turns.slots.insert(from, moving);
                    return;
                }
            },
        };
        turns.slots.insert(to, moving);
        turns.current = match current {
            Some(c) => turns
                .slots
                .iter()
                .position(|s| s.rolled_by == c)
                .unwrap_or(turns.current),
            None => turns.slots.len(),
        };
        let order = turns.slots.iter().map(|s| s.rolled_by).collect();
        self.push_turn(cause, TurnEntry::Order { slots: order });
    }

    /// A slot comes up now: it takes the current place, whoever was up
    /// comes straight after it, and its turn starts.
    fn now_slot(&mut self, slot: EntityId, cause: u64) -> Result<(), Halt> {
        let Some(turns) = &mut *self.world.time.turns else {
            return Ok(());
        };
        let Some(from) = turns.slots.iter().position(|s| s.rolled_by == slot) else {
            return Ok(());
        };
        if from == turns.current {
            return Ok(());
        }
        let moving = turns.slots.remove(from);
        let at = turns.current.min(turns.slots.len());
        turns.slots.insert(at, moving);
        turns.current = at;
        let order = turns.slots.iter().map(|s| s.rolled_by).collect();
        self.push_turn(cause, TurnEntry::Order { slots: order });
        self.begin_slot(cause)
    }

    /// The current slot moves to after a later one, for good, and the next
    /// slot comes up.
    fn delay_slot(&mut self, after: EntityId, cause: u64) -> Result<(), Halt> {
        let Some(turns) = &mut *self.world.time.turns else {
            return Ok(());
        };
        let current = turns.current;
        let later = turns
            .slots
            .iter()
            .position(|s| s.rolled_by == after)
            .filter(|i| *i > current);
        let Some(to) = later else {
            return Ok(());
        };
        let moving = turns.slots.remove(current);
        let who = moving.rolled_by;
        // `to` was counted with the slot still in place.
        turns.slots.insert(to, moving);
        turns.filler = None;
        turns.actions = 0;
        let order = turns.slots.iter().map(|s| s.rolled_by).collect();
        self.push_turn(cause, TurnEntry::Delayed { who });
        self.push_turn(cause, TurnEntry::Order { slots: order });
        self.begin_slot(cause)
    }

    /// A new round: everyone may act again, and with `rolled =
    /// "each_round"`, everyone rolls again for the order.
    pub(super) fn new_round(&mut self, cause: u64) -> Result<(), Halt> {
        self.next_round();
        let each_round = self
            .game
            .system
            .turns
            .as_ref()
            .is_some_and(|t| t.rolled == Rolled::EachRound);
        let Some(turns) = &*self.world.time.turns else {
            return Ok(());
        };
        if !each_round {
            return Ok(());
        }
        let ids: Vec<EntityId> = turns.participants.iter().map(|(id, _)| *id).collect();
        let slots = self.roll_order(&ids, cause)?;
        let order = slots.iter().map(|s| s.rolled_by).collect();
        if let Some(turns) = &mut *self.world.time.turns {
            turns.participants = slots
                .iter()
                .map(|s| (s.rolled_by, s.side.clone()))
                .collect();
            turns.participants.sort_by_key(|(p, _)| *p);
            turns.slots = slots;
        }
        self.push_turn(cause, TurnEntry::Order { slots: order });
        Ok(())
    }

    /// Moves to the next slot someone can use. A slot a player can fill
    /// waits for them, and a slot only the GM can waits for a manual GM. An
    /// automatic GM has the rules take it, and moves on.
    pub(super) fn begin_slot(&mut self, cause: u64) -> Result<(), Halt> {
        let game = self.game;
        let Some(def) = &game.system.turns else {
            return Ok(());
        };
        let mut rounds = 0;
        loop {
            self.settle_encounter(cause)?;
            if self.world.ended.is_some() {
                return Ok(());
            }
            let Some(turns) = (*self.world.time.turns).clone() else {
                return Ok(());
            };
            let Some(slot) = turns.slots.get(turns.current) else {
                self.push_turn(cause, TurnEntry::RoundOver);
                if game.system.time.is_some() {
                    // The round is asked for by those whose turns made it
                    self.request_time(1, None, false, None, &turns.acted, &Actor::Turns, cause);
                    return Ok(());
                }
                // With no time, a round where nobody can act would never end.
                rounds += 1;
                if rounds > 1 {
                    return Ok(());
                }
                self.new_round(cause)?;
                continue;
            };
            let who = eligible(game, &self.world, &turns)?;
            if who.is_empty() {
                let rolled_by = slot.rolled_by;
                self.push_turn(cause, TurnEntry::Skipped { rolled_by });
                self.next_slot(None);
                continue;
            }
            self.new_turn_counts();
            self.push_turn(cause, TurnEntry::Started { who: who.clone() });
            // A hold lasts until its holder's next turn.
            for id in &who {
                self.end_holds(Some(*id), cause);
            }
            for id in &who {
                self.send_turn_event(TURN_STARTED, *id, cause)?;
                self.turn_started(*id, cause)?;
            }
            if !rules_take(game, &self.world, &who) {
                return Ok(());
            }
            self.rules_take_turn(who[0], def.event.as_deref(), cause)?;
        }
    }

    /// The rules act for a character, whose turn is then done.
    pub(super) fn rules_take_turn(
        &mut self,
        id: EntityId,
        event: Option<&str>,
        cause: u64,
    ) -> Result<(), Halt> {
        if let Some(event) = event {
            let emit = Planned::Emit {
                event: event.to_string(),
                target: Some(id),
                args: BTreeMap::new(),
            };
            self.apply(emit, &Actor::Turns, cause)?;
            self.process()?;
        }
        self.push_turn(
            cause,
            TurnEntry::Ended {
                who: Some(id),
                by_rules: true,
            },
        );
        self.send_turn_event(TURN_ENDED, id, cause)?;
        self.next_slot(Some(id));
        Ok(())
    }

    /// Sends `engine.turn_started` or `engine.turn_ended`, if a rule is on
    /// it, and runs what it sets off. With none, nothing is recorded, so
    /// games which do not use them are recorded as before.
    fn send_turn_event(&mut self, event: &str, id: EntityId, cause: u64) -> Result<(), Halt> {
        self.emit_turn_event(event, id, cause)?;
        // A turn ending where a trigger or zone watches for it (see
        // Zones in docs/dsl/maps.md), whose effects run before the next turn starts.
        if event == TURN_ENDED {
            self.turn_ended(id, cause)?;
            if !self.queue.is_empty() {
                self.process()?;
            }
        }
        Ok(())
    }

    fn emit_turn_event(&mut self, event: &str, id: EntityId, cause: u64) -> Result<(), Halt> {
        // The event itself, and the events sent with it
        let heard: Vec<&str> = std::iter::once(event)
            .chain(self.game.heard_as(event))
            .collect();
        let listened = heard.iter().any(|&event| {
            let on = RuleTrigger::On(event.to_string());
            let ends =
                |o: &charming_rpg_dsl::model::StatusDef| o.ends_on.iter().any(|e| e.event == event);
            // What the GM gave an instance to end with is heard too
            let given =
                (self.world.instances.iter()).any(|i| i.ends.iter().any(|e| e.event == event));
            let waits = self.game.ready.iter().any(|r| r.on == event);
            let recharges = self
                .game
                .definitions
                .iter()
                .any(|d| d.recharge.iter().any(|r| r.on.as_deref() == Some(event)));
            let reacts = self.game.reactions.iter().any(|r| r.on == event);
            // A budget which fills again as a turn starts, e.g. an action a turn
            let refills = self.game.entity_types.iter().any(|t| {
                t.attributes.iter().any(|a| {
                    a.refill
                        .as_ref()
                        .is_some_and(|r| r.on.iter().any(|o| o == event))
                })
            });
            self.game.rules.iter().any(|r| r.trigger == on)
                || self.game.statuses.iter().any(ends)
                || given
                || waits
                || recharges
                || reacts
                || refills
        });
        if !listened {
            return Ok(());
        }
        let current = self.world.time.turns.as_ref().map_or(0, |t| t.current);
        let slot = i64::try_from(current).map_or(0, |c| c + 1);
        let args = BTreeMap::from([("slot".to_string(), Value::whole(slot))]);
        self.apply_emit(event.to_string(), Some(id), args, &Actor::Turns, cause)?;
        let ending = (event == TURN_ENDED).then_some(id);
        let before = std::mem::replace(&mut self.nested.ending_turn, ending);
        let done = self.process();
        self.nested.ending_turn = before;
        done
    }

    pub(super) fn next_slot(&mut self, filled_by: Option<EntityId>) {
        if let Some(turns) = &mut *self.world.time.turns {
            turns.acted.extend(filled_by);
            turns.current += 1;
            turns.filler = None;
            turns.actions = 0;
        }
    }

    pub(super) fn next_round(&mut self) {
        if let Some(turns) = &mut *self.world.time.turns {
            turns.current = 0;
            turns.acted.clear();
            turns.filler = None;
            turns.actions = 0;
        }
    }

    /// The current slot is done with.
    pub(super) fn end_slot(&mut self, cause: u64) -> Result<(), Halt> {
        let Some(who) = self.world.time.turns.as_ref().map(|t| t.filler) else {
            return Ok(());
        };
        self.push_turn(
            cause,
            TurnEntry::Ended {
                who,
                by_rules: false,
            },
        );
        if let Some(id) = who {
            self.send_turn_event(TURN_ENDED, id, cause)?;
        }
        self.next_slot(who);
        self.begin_slot(cause)
    }

    /// Counts an action taken in its turn, which may end the turn.
    pub(super) fn count_action(
        &mut self,
        player: Option<EntityId>,
        counted: Counted,
        cause: u64,
    ) -> Result<(), Halt> {
        let Counted { free, ends_turn } = counted;
        let limit = self.game.system.turns.as_ref().map_or(0, |t| t.actions);
        let Some(turns) = &mut *self.world.time.turns else {
            return Ok(());
        };
        turns.filler = player;
        if !free {
            turns.actions += 1;
        }
        if ends_turn || (limit > 0 && turns.actions >= limit) {
            return self.end_slot(cause);
        }
        Ok(())
    }

    /// What was asked of the order of turns.
    pub(super) fn run_turn_command(
        &mut self,
        command: TurnCommand,
        character: Option<EntityId>,
        cause: u64,
    ) -> Result<(), Halt> {
        match command {
            TurnCommand::Start { with } => {
                // In `mode = "always"` everyone takes part (see The GM in docs/engine/gm.md).
                let always = self
                    .game
                    .system
                    .turns
                    .as_ref()
                    .is_some_and(|t| t.mode == TurnMode::Always);
                let near = if with.is_some() || always {
                    Vec::new()
                } else {
                    self.world.played()
                };
                self.start_turns(with.as_deref(), &near, None, cause)
            }
            TurnCommand::Stop => {
                self.encounter.push(EncounterAsk::End);
                self.settle_encounter(cause)
            }
            // The GM's Start, which joins an Encounter that runs
            TurnCommand::StartPrepared {
                encounter,
                with,
                leave_out,
                counts,
            } => self.start_prepared(&encounter, with, &leave_out, &counts, true, cause),
            TurnCommand::Join { who } => self.join_turns(who, None, cause),
            TurnCommand::Leave { who } => self.leave_turns(who, cause),
            TurnCommand::Move { slot, after } => {
                self.move_slot(slot, after, cause);
                Ok(())
            }
            TurnCommand::Delay { after } => self.delay_slot(after, cause),
            TurnCommand::Now { slot } => self.now_slot(slot, cause),
            TurnCommand::Give { who } => {
                if let Some(turns) = &mut *self.world.time.turns
                    && !turns.granted.contains(&who)
                {
                    turns.granted.push(who);
                    self.push_turn(cause, TurnEntry::Given { who });
                }
                Ok(())
            }
            TurnCommand::TakeBack { who } => {
                if let Some(turns) = &mut *self.world.time.turns
                    && turns.granted.contains(&who)
                {
                    turns.granted.retain(|g| *g != who);
                    self.push_turn(cause, TurnEntry::TakenBack { who });
                }
                Ok(())
            }
            TurnCommand::Refuse { who, action } => {
                self.push_turn(cause, TurnEntry::Refused { who, action });
                Ok(())
            }
            TurnCommand::Ready {
                who,
                action,
                inputs,
                ready,
            } => self.hold_action(
                crate::world::Held {
                    who,
                    action,
                    inputs,
                    ready,
                },
                cause,
            ),
            TurnCommand::Fire { who } => {
                let held = self
                    .world
                    .time
                    .turns
                    .as_ref()
                    .and_then(|t| t.held.iter().find(|h| h.who == who).cloned());
                match held {
                    Some(held) => self.take_held(&held, cause),
                    None => Ok(()),
                }
            }
            TurnCommand::End => {
                if let Some(turns) = &mut *self.world.time.turns {
                    turns.filler = turns.filler.or(character);
                }
                self.end_slot(cause)
            }
            // The slot handed to comes next, then the turn ends as any does
            TurnCommand::HandOn { next } => {
                if let Some(turns) = &mut *self.world.time.turns {
                    turns.filler = turns.filler.or(character);
                    let current = turns.current;
                    if let Some(at) = turns
                        .slots
                        .iter()
                        .position(|s| s.rolled_by == next)
                        .filter(|i| *i > current + 1)
                    {
                        let moving = turns.slots.remove(at);
                        turns.slots.insert(current + 1, moving);
                        let order = turns.slots.iter().map(|s| s.rolled_by).collect();
                        self.push_turn(cause, TurnEntry::Order { slots: order });
                    }
                }
                self.end_slot(cause)
            }
            TurnCommand::Rules => {
                let game = self.game;
                let who = self
                    .world
                    .time
                    .turns
                    .as_ref()
                    .map_or_else(|| Ok(Vec::new()), |t| eligible(game, &self.world, t))?;
                let event = game.system.turns.as_ref().and_then(|t| t.event.as_deref());
                if let Some(id) = who.first() {
                    self.rules_take_turn(*id, event, cause)?;
                }
                self.begin_slot(cause)
            }
        }
    }
}

impl<S: Storage> Game<S> {
    /// Why a player cannot act now, if they cannot (see Out of turn in
    /// docs/engine/turns.md). The GM always can.
    pub(super) fn out_of_turn(&self, character: Option<EntityId>, by: Answerer) -> Option<Message> {
        let turns = self
            .world
            .time
            .turns
            .as_ref()
            .filter(|_| by == Answerer::Player)?;
        let who = match eligible(&self.game, &self.world, turns) {
            Ok(who) => who,
            Err(e) => {
                return Some(vec![Segment::Text(format!(
                    "Whose turn it is could not be worked out: {}",
                    self.error_text(&e)
                ))]);
            }
        };
        if character.is_some_and(|c| who.contains(&c) || turns.granted.contains(&c)) {
            return None;
        }
        let Some(first) = who.first() else {
            return Some(vec![Segment::Text(
                "The round is over. Waiting for the GM to move time on.".into(),
            )]);
        };
        Some(vec![
            Segment::Text("It is not your turn. It is ".into()),
            Segment::Entity(*first),
            Segment::Text("'s.".into()),
        ])
    }
    /// Whose turn it is: everyone who may fill the current slot. Nobody, if
    /// that cannot be worked out: a tick in the Encounter halts on it, and
    /// says why, and so does taking an action (see `out_of_turn`).
    pub fn turn_of(&self) -> Vec<EntityId> {
        self.world
            .time
            .turns
            .as_ref()
            .and_then(|t| eligible(&self.game, &self.world, t).ok())
            .unwrap_or_default()
    }
    /// Starts an Encounter, with `with` taking part or as the rules choose,
    /// or ends one, for the GM.
    pub fn set_encounter(
        &mut self,
        start: bool,
        with: Option<Vec<EntityId>>,
    ) -> Result<Outcome, GameError> {
        if self.game.system.turns.is_none() {
            return Ok(Outcome::Rejected {
                reason: "This game system has no turns.".into(),
            });
        }
        if start == self.world.time.turns.is_some() {
            return Ok(Outcome::Rejected {
                reason: if start {
                    "An Encounter has already started."
                } else {
                    "There is no Encounter to end."
                }
                .into(),
            });
        }
        if let Some(why) = with
            .iter()
            .flatten()
            .find_map(|id| self.cannot_take_part(*id))
        {
            return Ok(Outcome::Rejected { reason: why });
        }
        let command = if start {
            TurnCommand::Start { with }
        } else {
            TurnCommand::Stop
        };
        self.turn_tick(command, None, Answerer::Gm)
    }
    fn cannot_take_part(&self, id: EntityId) -> Option<String> {
        cannot_take_part(&self.game, &self.world, id)
    }
    /// Who could take part in an Encounter the GM starts now, and who would
    /// unless the GM says otherwise (see The GM in docs/engine/gm.md).
    pub fn could_take_part(&self) -> (Vec<EntityId>, Vec<EntityId>) {
        let everyone = taking_part(&self.game, &self.world, None, &[]);
        let near = self.world.played();
        let ticked = taking_part(&self.game, &self.world, None, &near);
        (
            everyone,
            acting(
                &self.game,
                &self.world,
                joining(&self.game, &self.world, ticked),
            ),
        )
    }
    /// Who could take part beside a prepared encounter, and who is ticked:
    /// its own creatures are listed by themselves, so only the seats'
    /// characters are, not everyone standing by, and not those already in
    /// the running fight (see Prepared encounters in ENGINE.md).
    pub fn could_take_part_prepared(&self) -> (Vec<EntityId>, Vec<EntityId>) {
        // Those already in the running fight are not offered again
        let everyone: Vec<EntityId> = taking_part(&self.game, &self.world, None, &[])
            .into_iter()
            .filter(|e| !self.is_participant(*e))
            .collect();
        let played = self.world.played();
        let ticked = everyone
            .iter()
            .copied()
            .filter(|e| played.contains(e))
            .collect();
        (
            everyone,
            acting(
                &self.game,
                &self.world,
                joining(&self.game, &self.world, ticked),
            ),
        )
    }
    /// The GM adds someone to the Encounter part way through.
    pub fn join_encounter(&mut self, who: EntityId) -> Result<Outcome, GameError> {
        if let Some(why) = self.cannot_take_part(who) {
            return Ok(Outcome::Rejected { reason: why });
        }
        if self.is_participant(who) {
            return Ok(Outcome::Rejected {
                reason: format!("{} is already taking part.", self.name(who)),
            });
        }
        self.turn_tick(TurnCommand::Join { who }, None, Answerer::Gm)
    }
    /// The GM takes someone out of the Encounter.
    pub fn leave_encounter(&mut self, who: EntityId) -> Result<Outcome, GameError> {
        if self.world.time.turns.is_some() && !self.is_participant(who) {
            return Ok(Outcome::Rejected {
                reason: format!("{} is not taking part.", self.name(who)),
            });
        }
        self.turn_tick(TurnCommand::Leave { who }, None, Answerer::Gm)
    }
    pub(super) fn is_participant(&self, id: EntityId) -> bool {
        self.world
            .time
            .turns
            .as_ref()
            .is_some_and(|t| t.participants.iter().any(|(p, _)| *p == id))
    }
    fn has_slot(&self, id: EntityId) -> bool {
        self.world
            .time
            .turns
            .as_ref()
            .is_some_and(|t| t.slots.iter().any(|s| s.rolled_by == id))
    }
    /// The GM moves the slot `slot` rolled to after another's, or first.
    pub fn move_slot(
        &mut self,
        slot: EntityId,
        after: Option<EntityId>,
    ) -> Result<Outcome, GameError> {
        if self.world.time.turns.is_some()
            && let Some(id) = [Some(slot), after]
                .into_iter()
                .flatten()
                .find(|id| !self.has_slot(*id))
        {
            return Ok(Outcome::Rejected {
                reason: format!("{} has no slot in the order.", self.name(id)),
            });
        }
        if after == Some(slot) {
            return Ok(Outcome::Rejected {
                reason: "A slot cannot go after itself.".into(),
            });
        }
        self.turn_tick(TurnCommand::Move { slot, after }, None, Answerer::Gm)
    }
    /// The GM brings `slot` up now, whoever's turn it was, who comes
    /// straight after it: a hidden character opening a fight (see The order
    /// of turns in docs/engine/turns.md).
    pub fn turn_now(&mut self, slot: EntityId) -> Result<Outcome, GameError> {
        if self.world.time.turns.is_some() && !self.has_slot(slot) {
            return Ok(Outcome::Rejected {
                reason: format!("{} has no slot in the order.", self.name(slot)),
            });
        }
        self.turn_tick(TurnCommand::Now { slot }, None, Answerer::Gm)
    }
    /// The GM gives someone an action, whoever's turn it is, which their
    /// player takes (see Accommodating players in docs/engine/gm.md).
    pub fn give_action(&mut self, who: EntityId) -> Result<Outcome, GameError> {
        if self
            .world
            .time
            .turns
            .as_ref()
            .is_some_and(|t| t.granted.contains(&who))
        {
            return Ok(Outcome::Rejected {
                reason: format!("{} already has an action to take.", self.name(who)),
            });
        }
        self.turn_tick(TurnCommand::Give { who }, None, Answerer::Gm)
    }
    /// The GM takes back an action given and not yet taken.
    pub fn take_back_action(&mut self, who: EntityId) -> Result<Outcome, GameError> {
        if !self
            .world
            .time
            .turns
            .as_ref()
            .is_some_and(|t| t.granted.contains(&who))
        {
            return Ok(Outcome::Rejected {
                reason: format!("{} has no action given to take back.", self.name(who)),
            });
        }
        self.turn_tick(TurnCommand::TakeBack { who }, None, Answerer::Gm)
    }
    /// Actions refused only for being out of turn, which the GM can allow:
    /// for each character, the last, if nothing has happened to them since.
    pub fn refused_out_of_turn(&self) -> Vec<u64> {
        let mut seen = Vec::new();
        let mut out = Vec::new();
        for e in self.timeline.back(&self.storage).map_while(Result::ok) {
            if matches!(
                e.kind,
                EntryKind::Lifecycle { .. } | EntryKind::Undone { .. }
            ) {
                break;
            }
            // The turn it was asked in is over, or the GM has answered it.
            match &e.kind {
                EntryKind::Turn {
                    what:
                        TurnEntry::Started { .. }
                        | TurnEntry::Ended { .. }
                        | TurnEntry::RoundOver
                        | TurnEntry::Finished,
                } => break,
                EntryKind::Turn {
                    what: TurnEntry::Refused { who, .. },
                } => {
                    seen.push(*who);
                    continue;
                }
                _ => {}
            }
            let Some(who) = e.target else { continue };
            if seen.contains(&who) {
                continue;
            }
            match &e.kind {
                EntryKind::RejectedAction {
                    out_of_turn: true, ..
                } => {
                    seen.push(who);
                    out.push(e.id);
                }
                EntryKind::Action { .. } | EntryKind::RejectedAction { .. } => seen.push(who),
                _ => {}
            }
        }
        if self.world.time.turns.is_none() {
            out.clear();
        }
        out.reverse();
        out
    }
    /// An action refused for being out of turn, in words for the GM: its
    /// label and who asked, e.g. "Poke, by Bob".
    pub fn refused_words(&self, entry: u64) -> String {
        let Ok(Some(e)) = self.timeline.get(entry, &self.storage) else {
            return String::new();
        };
        let EntryKind::RejectedAction { action, .. } = &e.kind else {
            return String::new();
        };
        let label = self
            .game
            .action(action)
            .map_or_else(|| action.clone(), |a| self.action_label(a, e.target));
        match e.target {
            Some(who) => format!("{label}, by {}", self.name(who)),
            None => label,
        }
    }
    /// The GM allows an action refused for being out of turn: it is played as
    /// it was asked, by its player, and counts against nobody's turn.
    pub fn allow(&mut self, entry: u64) -> Result<Outcome, GameError> {
        let found = self
            .timeline
            .get(entry, &self.storage)?
            .and_then(|e| match &e.kind {
                EntryKind::RejectedAction { action, inputs, .. } => {
                    Some((action.clone(), inputs.clone(), e.target))
                }
                _ => None,
            });
        let (Some((action, inputs, Some(who))), true) =
            (found, self.refused_out_of_turn().contains(&entry))
        else {
            return Ok(Outcome::Rejected {
                reason: "That action can no longer be allowed.".into(),
            });
        };
        let given = self.give_action(who)?;
        if !matches!(given, Outcome::Accepted { .. }) {
            return Ok(given);
        }
        let outcome = self.submit_as(Some(who), &action, &inputs, Answerer::Player)?;
        if !matches!(outcome, Outcome::Accepted { .. } | Outcome::Passing { .. }) {
            self.take_back_action(who)?;
        }
        Ok(outcome)
    }
    /// The GM refuses an action asked out of turn, so it is no longer offered
    /// to them; the Log tells its player.
    pub fn refuse(&mut self, entry: u64) -> Result<Outcome, GameError> {
        let found = self
            .timeline
            .get(entry, &self.storage)?
            .and_then(|e| match &e.kind {
                EntryKind::RejectedAction { action, .. } => Some((action.clone(), e.target)),
                _ => None,
            });
        let (Some((action, Some(who))), true) =
            (found, self.refused_out_of_turn().contains(&entry))
        else {
            return Ok(Outcome::Rejected {
                reason: "That action can no longer be refused.".into(),
            });
        };
        self.turn_tick(TurnCommand::Refuse { who, action }, None, Answerer::Gm)
    }
    /// The slot just before `before`'s, leaving `slot` out: where `slot`
    /// goes to be before it, `Some(None)` being first. `None` if `before`
    /// has no slot.
    pub fn slot_before(&self, slot: EntityId, before: EntityId) -> Option<Option<EntityId>> {
        let turns = self.world.time.turns.as_ref()?;
        let order: Vec<EntityId> = turns
            .slots
            .iter()
            .map(|s| s.rolled_by)
            .filter(|id| *id != slot)
            .collect();
        let at = order.iter().position(|id| *id == before)?;
        Some(at.checked_sub(1).map(|i| order[i]))
    }
    /// The current slot goes after a later one: its player, or the GM.
    pub fn delay_turn(
        &mut self,
        character: Option<EntityId>,
        by: Answerer,
        after: EntityId,
    ) -> Result<Outcome, GameError> {
        if let Some(reason) = self.out_of_turn(character, by) {
            return Ok(Outcome::Rejected {
                reason: self.render_for(&reason, Self::chooser(character, by)),
            });
        }
        let Some(turns) = &*self.world.time.turns else {
            return Ok(Outcome::Rejected {
                reason: "There are no turns just now.".into(),
            });
        };
        if turns.filler.is_some() && turns.actions > 0 {
            return Ok(Outcome::Rejected {
                reason: "This turn has already been used, so it cannot be delayed.".into(),
            });
        }
        let later = turns
            .slots
            .iter()
            .position(|s| s.rolled_by == after)
            .is_some_and(|i| i > turns.current && turns.current < turns.slots.len());
        if !later {
            return Ok(Outcome::Rejected {
                reason: format!(
                    "{} has no slot later in this round to go after.",
                    self.name(after)
                ),
            });
        }
        self.turn_tick(TurnCommand::Delay { after }, character, by)
    }
    /// Ends the current turn: for a character who could take it, or the GM.
    pub fn end_turn(
        &mut self,
        character: Option<EntityId>,
        by: Answerer,
    ) -> Result<Outcome, GameError> {
        if let Some(reason) = self.out_of_turn(character, by) {
            return Ok(Outcome::Rejected {
                reason: self.render_for(&reason, Self::chooser(character, by)),
            });
        }
        let filling = character.filter(|c| self.turn_of().contains(c));
        self.turn_tick(TurnCommand::End, filling, by)
    }
    /// Ends the current turn, handing it on to one yet to act this round,
    /// in a game whose turns are handed on (see Turns handed on in
    /// MVP36.md).
    pub fn hand_on_turn(
        &mut self,
        character: Option<EntityId>,
        by: Answerer,
        next: EntityId,
    ) -> Result<Outcome, GameError> {
        if let Some(reason) = self.out_of_turn(character, by) {
            return Ok(Outcome::Rejected {
                reason: self.render_for(&reason, Self::chooser(character, by)),
            });
        }
        if !self.game.system.turns.as_ref().is_some_and(|t| t.handed_on) {
            return Ok(Outcome::Rejected {
                reason: "This game's turns go in their order; they are not handed on.".into(),
            });
        }
        let yet_to_act = self.world.time.turns.as_ref().is_some_and(|t| {
            t.slots
                .iter()
                .position(|s| s.rolled_by == next)
                .is_some_and(|i| i > t.current)
        });
        if !yet_to_act {
            return Ok(Outcome::Rejected {
                reason: format!(
                    "{} has no turn left in this round to hand on to.",
                    self.name(next)
                ),
            });
        }
        let filling = character.filter(|c| self.turn_of().contains(c));
        self.turn_tick(TurnCommand::HandOn { next }, filling, by)
    }
    /// The GM has the rules take the current turn.
    pub fn rules_take_turn(&mut self) -> Result<Outcome, GameError> {
        self.turn_tick(TurnCommand::Rules, None, Answerer::Gm)
    }
    pub(super) fn turn_tick(
        &mut self,
        command: TurnCommand,
        character: Option<EntityId>,
        by: Answerer,
    ) -> Result<Outcome, GameError> {
        if let Some(reason) = self.tick_refusal() {
            return Ok(Outcome::Rejected { reason });
        }
        // A player takes no turn between sessions; the GM may (see Sessions in docs/engine/seats.md)
        if by == Answerer::Player && self.world.between_sessions() {
            return Ok(Outcome::Rejected {
                reason: "Between sessions, only downtime.".into(),
            });
        }
        if !matches!(
            command,
            TurnCommand::Start { .. } | TurnCommand::StartPrepared { .. }
        ) && self.world.time.turns.is_none()
        {
            return Ok(Outcome::Rejected {
                reason: "There are no turns just now.".into(),
            });
        }
        let start = TickStart::Turns {
            command,
            character,
            by,
        };
        let outcome = self.run_tick(&start, Vec::new(), "", 0)?;
        self.after_tick(outcome)
    }
}

/// What a `rank` worked out to: a list of numbers, or true and false, as
/// 1 and 0, or one of them alone (see What orders the slots in
/// docs/engine/turns.md).
fn rank_of(
    value: &Value,
    span: Option<charming_rpg_dsl::diag::Span>,
) -> Result<Vec<Decimal>, EvalError> {
    let one = |v: &Value| match v {
        Value::Number(n) => Some(*n),
        Value::Bool(b) => Decimal::from_int(i64::from(*b)),
        _ => None,
    };
    let ranked = match value {
        Value::List(items) => items.iter().map(one).collect::<Option<Vec<_>>>(),
        v => one(v).map(|n| vec![n]),
    };
    ranked.filter(|r| !r.is_empty()).ok_or_else(|| EvalError {
        message: "`rank` must be a list of numbers, or of true and false, e.g. `[this.succeeded, this.total]`".into(),
        span,
    })
}
