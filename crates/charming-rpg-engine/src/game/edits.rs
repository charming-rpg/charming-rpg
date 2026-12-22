//! The GM changing the world directly (see GM edits in docs/engine/gm.md).

use crate::actor::Actor;
use crate::words::possessive;
use std::collections::BTreeMap;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::expr::{Expr, ExprKind};
use charming_rpg_dsl::geometry::Point;
use charming_rpg_dsl::model::{
    AttributeDef, DefinitionDef, EndsOnDef, GmMode, TURN_ENDED, TURN_STARTED, Whose,
};

use super::actions::everything_standing;
use super::effects::{MovedBy, Planned, value_problem};
use super::setup::becomes_states;
use super::tick::{Halt, TickRun};
use super::triggers::{Firing, Inside};
use super::turns::{eligible, gm_mode, rules_take};
use super::{Game, GameError, Outcome};
use crate::eval::{Eval, EvalError, Ref, Scope};
use crate::storage::Storage;
use crate::timeline::{EntryKind, StatusEnd, SustainEnd};
use crate::world::{
    Attending, Edit, Entity, EntityId, Instance, Location, Reminder, Scheduled, Seat, SeatChange,
    Until, Value,
};

/// Whether a value is or holds a reference to an entity.
pub(super) fn refers_to(value: &Value, id: EntityId) -> bool {
    match value {
        Value::Entity(e) => *e == id,
        Value::List(items) => items.iter().any(|v| refers_to(v, id)),
        Value::Object(fields) => fields.values().any(|v| refers_to(v, id)),
        _ => false,
    }
}

/// What the GM says of an entity they are making.
pub(super) struct NewEntity {
    pub(super) key: Option<String>,
    /// With none, its definition's.
    pub(super) name: Option<String>,
    /// What is seen there, in words; with none, its definition's.
    pub(super) description: Option<String>,
    pub(super) entity_type: Option<String>,
    pub(super) definition: Option<String>,
    pub(super) location: Option<EntityId>,
    pub(super) values: BTreeMap<String, Value>,
}

/// What the GM says of a status they start, beside what it is.
struct StartedByHand {
    lasts: Option<u64>,
    until: Option<Until>,
    source: Option<EntityId>,
}

impl<'g> TickRun<'g> {
    /// Takes every `becomes` condition to be as it now is, so that a change
    /// the GM made does not count as one becoming true.
    pub(super) fn accept_as_it_is(&mut self) -> Result<(), Halt> {
        for condition in becomes_states(self.game, &self.world)? {
            self.world.becomes.insert(condition.key, condition.value);
        }
        // A status whose `until` now holds ends with the edit, not at the
        // next Pass (see How one ends in docs/dsl/statuses.md)
        self.check_until()?;
        // What a slot grants follows what is in it, which sets nothing off
        // (see Abilities in docs/dsl/abilities.md).
        self.check_grants()?;
        self.check_status_grants()
    }

    pub(super) fn apply_edit(&mut self, edit: Edit, cause: u64) -> Result<(), EvalError> {
        self.refuse_instance_edit(&edit)?;
        match edit {
            Edit::Clock { clock, value } => self.edit_clock(clock, value, cause),
            Edit::Set {
                entity,
                attribute,
                value,
            } => self.edit_set(entity, attribute, value, cause),
            Edit::Move { entity, to, holder } => self.edit_move(entity, to, holder, false, cause),
            Edit::MoveAnyway { entity, to, holder } => {
                self.edit_move(entity, to, holder, true, cause)
            }
            Edit::Create {
                key,
                name,
                description,
                entity_type,
                definition,
                location,
                holder,
                values,
            } => {
                let made = NewEntity {
                    key,
                    name: Some(name),
                    description,
                    entity_type,
                    definition,
                    // One made in a slot or container goes into it as
                    // anything moved there does, so what it may hold, and
                    // how much, are kept to (see GM edits in docs/engine/gm.md)
                    location: if holder.is_some() { None } else { location },
                    values,
                };
                self.edit_create(made, location, holder, cause)
            }
            Edit::Remove { entity } => self.remove_entity(entity, &Actor::Gm, cause),
            Edit::Rename { entity, name } => self.edit_rename(entity, name, cause),
            Edit::StartStatus {
                entity,
                status,
                lasts,
                anyway,
                until,
                source,
            } => {
                let by_hand = StartedByHand {
                    lasts,
                    until,
                    source,
                };
                self.edit_start_status(entity, status, by_hand, anyway, cause)
            }
            Edit::EndStatus { entity, status } => self.edit_end_status(entity, status, cause),
            Edit::EndSustain { instance } => self.edit_end_sustain(instance, cause),
            Edit::Play {
                seat,
                entity,
                lasts,
            } => self.edit_play(seat, entity, lasts, cause),
            Edit::EndPlay { seat } => self.edit_end_play(seat, cause),
            Edit::Place {
                entity,
                map,
                at,
                facing,
            } => self.place(entity, map, at, facing, cause),
            Edit::Unplace { entity } => self.unplace(entity, cause),
            Edit::Barrier {
                entity,
                new,
                map,
                line,
                clear_walls,
            } => self.stand_barrier(entity, new, map, line, clear_walls, cause),
            Edit::OffMap { entity } => self.edit_off_map(entity, cause),
            #[cfg(not(target_arch = "wasm32"))]
            Edit::Show { .. } | Edit::Hide { .. } | Edit::Portrait { .. } => {
                self.apply_picture_edit(edit, cause)
            }
            // The module shows no pictures (see Module budget in docs/page/module.md)
            #[cfg(target_arch = "wasm32")]
            Edit::Show { .. } | Edit::Hide { .. } | Edit::Portrait { .. } => {
                Err("pictures are not shown in the module".into())
            }
            Edit::Reveal { entity, grant } => self.reveal_grant(entity, &grant, cause),
            Edit::FreeMove { on } => {
                self.world.free_move = on;
                self.push(&Actor::Gm, Some(cause), None, EntryKind::FreeMoveSet { on });
                Ok(())
            }
            Edit::OwnDice { seat, on } => self.edit_own_dice(seat, on, cause),
            Edit::DecideRoll {
                roller,
                roll,
                succeeded,
                grade,
            } => self.edit_decide_roll(roller, roll, succeeded, grade, cause),
            Edit::AcceptDice { on } => {
                self.world.accept_dice = on;
                self.push(
                    &Actor::Gm,
                    Some(cause),
                    None,
                    EntryKind::AcceptDiceSet { on },
                );
                Ok(())
            }
            Edit::TimeRuns { on } => {
                self.world.time_runs = on;
                self.push(&Actor::Gm, Some(cause), None, EntryKind::TimeRunsSet { on });
                Ok(())
            }
            // What would change nothing is refused before the tick (see
            // `hands_refused`).
            Edit::Gm { mode } => {
                self.world.gm = Some(mode);
                self.push(&Actor::Gm, Some(cause), None, EntryKind::GmSet { mode });
                Ok(())
            }
            Edit::RulesPlay { entity, on } => self.edit_rules_play(entity, on, cause),
            Edit::Wall { map, add, remove } => self.edit_wall(map, add, remove, cause),
            Edit::Paint {
                map,
                terrain,
                label,
                color,
                cells,
                on,
            } => self.paint(map, (terrain, label, color), cells, on, cause),
            Edit::Ground {
                map,
                ground,
                cells,
                on,
            } => self.paint_ground(map, ground, cells, on, cause),
            Edit::Region {
                map,
                name,
                label,
                visible,
                cells,
                remove,
            } => self.edit_region(map, (name, label, visible), cells, remove, cause),
            Edit::Fog { map, change } => self.edit_fog(map, change, cause),
            Edit::Layer { map, name, change } => self.edit_layer(map, name, change, cause),
            Edit::Mark {
                map,
                layer,
                add,
                remove,
            } => self.edit_mark(map, layer, add, remove, cause),
            Edit::Map { map, set } => self.edit_map(map, set, cause),
            Edit::Trigger { map, change } => self.edit_trigger(map, change, cause),
            Edit::Site { map, site, change } => self.edit_site(map, site, change, cause),
            Edit::Bring { map, leave_out } => self.bring_everyone(map, &leave_out, cause),
            Edit::Seat { entity, change } => self.edit_seat(entity, change, cause),
            Edit::NewSeat { name, key } => self.new_seat(name, key, cause),
            Edit::AwaySession {
                started,
                people,
                ran,
                played,
            } => self.edit_away_session(started, people, ran, played, cause),
            Edit::Attendance {
                session,
                people,
                ran,
            } => self.edit_attendance(session, people, ran),
            Edit::Batch { edits } => {
                for edit in edits {
                    self.apply_edit(edit, cause)?;
                }
                Ok(())
            }
        }
    }

    /// A status or ability is in no place, so no edit puts it in one.
    fn refuse_instance_edit(&self, edit: &Edit) -> Result<(), EvalError> {
        if let Edit::Move { entity, .. }
        | Edit::MoveAnyway { entity, .. }
        | Edit::Remove { entity }
        | Edit::Place { entity, .. }
        | Edit::Unplace { entity }
        | Edit::OffMap { entity } = edit
            && self.world.entity(*entity).is_some_and(|e| e.is_instance())
        {
            let ability = crate::eval::ABILITIES
                && self
                    .world
                    .entity(*entity)
                    .is_some_and(|e| self.game.ability_of(&e.entity_type).is_some());
            return Err(if ability {
                format!(
                    "{} is an ability, which is in no place; it goes with `forget`",
                    self.name_of(*entity)
                )
            } else {
                format!(
                    "{} is a status, which is in no place; end it with `end_status`",
                    self.name_of(*entity)
                )
            }
            .into());
        }
        Ok(())
    }

    /// A clock set.
    fn edit_clock(&mut self, clock: String, value: Decimal, cause: u64) -> Result<(), EvalError> {
        if self.game.clock(&clock).is_none() {
            return Err(format!("there is no clock `{clock}`").into());
        }
        let attribute = Ref::Clock(clock);
        self.apply(
            Planned::Set {
                attribute,
                value: Value::Number(value),
            },
            &Actor::Gm,
            cause,
        )
    }

    /// An attribute set.
    fn edit_set(
        &mut self,
        entity: EntityId,
        attribute: String,
        value: Value,
        cause: u64,
    ) -> Result<(), EvalError> {
        let Some(e) = self.world.entity(entity) else {
            return Err(format!("there is no entity {}", entity.0).into());
        };
        if self.game.attribute(&e.entity_type, &attribute).is_none() {
            return Err(format!(
                    "{} has no stored attribute `{attribute}`; a derived attribute is worked out, and cannot be set",
                    self.name_of(entity)
                ).into());
        }
        let attribute = Ref::Attribute(entity, attribute);
        self.apply(Planned::Set { attribute, value }, &Actor::Gm, cause)
    }

    /// An entity moved by the GM, past a status which holds it in place if
    /// `anyway`.
    fn edit_move(
        &mut self,
        entity: EntityId,
        to: EntityId,
        holder: Option<String>,
        anyway: bool,
        cause: u64,
    ) -> Result<(), EvalError> {
        if self.world.entity(to).is_none() {
            return Err(format!("there is no entity {}", to.0).into());
        }
        let to = match holder {
            Some(h) => Ref::Holder(to, h),
            None => Ref::Entity(to),
        };
        // Held in place, which only forcing the move gets past (see Held in
        // place in docs/dsl/statuses.md)
        if !anyway && let Some(why) = self.held_in_place(entity)? {
            return Err(format!("{why} Move it anyway to override.").into());
        }
        let planned = Planned::Move {
            entity,
            to: Some(to),
            at: None,
            by: if anyway {
                MovedBy::Forced
            } else {
                MovedBy::Edit
            },
        };
        self.apply(planned, &Actor::Gm, cause)
    }

    /// An entity renamed.
    fn edit_rename(&mut self, entity: EntityId, name: String, cause: u64) -> Result<(), EvalError> {
        let name = name.trim();
        if name.is_empty() {
            return Err("a name cannot be empty".into());
        }
        if self.world.entity(entity).is_none() {
            return Err(format!("there is no entity {}", entity.0).into());
        }
        if self.name_of(entity) == name {
            return Err(format!("It is already called {name}.").into());
        }
        // By its player, where its player renamed it, as the edit says
        let actor = self
            .written
            .entries
            .iter()
            .find(|e| e.id == cause)
            .filter(|e| matches!(e.kind, EntryKind::Edited { by: Some(_), .. }))
            .map_or(Actor::Gm, |e| Actor::Recorded(e.actor.clone()));
        self.rename(entity, name, &actor, cause)
    }

    /// A status started.
    fn edit_start_status(
        &mut self,
        entity: EntityId,
        status: String,
        by_hand: StartedByHand,
        anyway: bool,
        cause: u64,
    ) -> Result<(), EvalError> {
        let StartedByHand {
            lasts,
            until,
            source,
        } = by_hand;
        if source.is_some_and(|s| self.world.entity(s).is_none()) {
            return Err("whoever this status is from is not in this world".into());
        }
        if lasts.is_some() && self.game.system.time.is_none() {
            return Err("this game has no Game Time, so nothing can last for a while".into());
        }
        if until.is_some() && self.game.system.turns.is_none() {
            return Err("this game has no turns, so nothing can end with one".into());
        }
        // Refused as an effect would be, unless the GM says to start
        // it anyway (see Immunity in docs/dsl/statuses.md).
        if !anyway
            && let Some(def) = self.game.status(&status)
            && let Some(reason) = self.refusal(def, entity, source)?
        {
            return Err(format!("{reason} Start it anyway to override.").into());
        }
        let planned = Planned::StartStatus {
            status,
            entities: vec![entity],
            source,
            lasts: lasts.filter(|l| *l > 0),
            sustain: None,
            ends: until
                .map(|u| EndsOnDef {
                    event: match u {
                        Until::TurnStart => TURN_STARTED,
                        Until::TurnEnd | Until::NextTurnEnd => TURN_ENDED,
                    }
                    .to_string(),
                    of: Whose::Target,
                    next: u == Until::NextTurnEnd,
                    span: None,
                })
                .into_iter()
                .collect(),
            params: None,
        };
        self.apply(planned, &Actor::Gm, cause)
    }

    /// A status ended.
    fn edit_end_status(
        &mut self,
        entity: EntityId,
        status: String,
        cause: u64,
    ) -> Result<(), EvalError> {
        // What a grant gives is ended by what gives it (see What a
        // definition gives in docs/dsl/abilities.md).
        let all = self.instances_of(&status, entity);
        let given: Vec<String> = all.iter().filter_map(|i| self.given_by(*i)).collect();
        if !all.is_empty() && given.len() == all.len() {
            return Err(given.join(" ").into());
        }
        match self.end_status(&status, entity, StatusEnd::Gm, &Actor::Gm, cause) {
            Some(_) => Ok(()),
            None => Err(format!("{} has no status `{status}`", self.name_of(entity)).into()),
        }
    }

    /// A sustained status, or something kept up, ended.
    fn edit_end_sustain(&mut self, instance: EntityId, cause: u64) -> Result<(), EvalError> {
        // An instance of the use, or something it made.
        let found = self.world.instance(instance);
        let found = found.filter(|i| i.sustain.is_some()).map(|i| i.use_id);
        let made = self.world.made.iter().find(|m| m.id == instance);
        let made = made.filter(|m| m.sustain.is_some()).map(|m| m.use_id);
        match found.or(made) {
            Some(use_id) => self.end_use_quietly(use_id, SustainEnd::Gm, &Actor::Gm, cause),
            None => Err("that is not a sustained status, or something kept up".into()),
        }
    }

    /// A seat set to play an entity.
    fn edit_play(
        &mut self,
        seat: EntityId,
        entity: Option<EntityId>,
        lasts: Option<u64>,
        cause: u64,
    ) -> Result<(), EvalError> {
        if lasts.is_some() && self.game.system.time.is_none() {
            return Err("this game has no Game Time, so nothing can last for a while".into());
        }
        if !self.world.seats().contains(&seat) {
            return Err(format!("{} is not a seat", self.name_of(seat)).into());
        }
        if let Some(on) = entity.and_then(|e| self.world.seat_playing(e))
            && on != seat
        {
            return Err(format!(
                "{} seat is playing that already",
                possessive(&self.name_of(on))
            )
            .into());
        }
        let lasts = lasts.filter(|l| *l > 0);
        self.add_play(seat, entity, lasts, &Actor::Gm, cause);
        Ok(())
    }

    /// A seat's latest play ended.
    fn edit_end_play(&mut self, seat: EntityId, cause: u64) -> Result<(), EvalError> {
        let last = self.world.plays.iter().rev().find(|p| p.seat == seat);
        match last.map(|p| p.id) {
            Some(id) => {
                self.drop_play(id, StatusEnd::Gm, &Actor::Gm, cause);
                Ok(())
            }
            None => Err(format!("{} is playing nothing else", self.name_of(seat)).into()),
        }
    }

    /// A seat set to roll its own dice, or not.
    fn edit_own_dice(&mut self, seat: EntityId, on: bool, cause: u64) -> Result<(), EvalError> {
        if !self.world.seats().contains(&seat) {
            let name = self.name_of(seat);
            return Err(format!("{name} is not a seat, so has no player to roll").into());
        }
        if on {
            self.world.own_dice.insert(seat);
        } else {
            self.world.own_dice.remove(&seat);
        }
        self.push(
            &Actor::Gm,
            Some(cause),
            Some(seat),
            EntryKind::OwnDiceSet { on },
        );
        Ok(())
    }

    /// An entity made, and put in a holder if one is named.
    fn edit_create(
        &mut self,
        made: NewEntity,
        location: Option<EntityId>,
        holder: Option<String>,
        cause: u64,
    ) -> Result<(), EvalError> {
        if let Some(parent) = location
            && self.world.entity(parent).is_none()
        {
            return Err(format!("there is no entity {}", parent.0).into());
        }
        let id = self.create_entity(made, &Actor::Gm, cause)?;
        match (holder, location) {
            (None, _) => Ok(()),
            (Some(holder), Some(parent)) => {
                let planned = Planned::Move {
                    entity: id,
                    to: Some(Ref::Holder(parent, holder)),
                    at: None,
                    by: MovedBy::Edit,
                };
                self.apply(planned, &Actor::Gm, cause)
            }
            (Some(holder), None) => Err(format!(
                "`{holder}` is a slot or container of something, so it needs `location`, what has it"
            )
            .into()),
        }
    }

    /// An entity taken off its map.
    fn edit_off_map(&mut self, entity: EntityId, cause: u64) -> Result<(), EvalError> {
        let planned = Planned::Move {
            entity,
            to: Some(Ref::OffMap),
            at: None,
            by: MovedBy::Edit,
        };
        self.apply(planned, &Actor::Gm, cause)
    }

    /// An entity set to be played by the rules, or not.
    /// Decides how `roller`'s next roll named `roll` comes out (see Deciding
    /// a roll in docs/engine/gm.md). One already waiting for that roll is replaced.
    fn edit_decide_roll(
        &mut self,
        roller: EntityId,
        roll: String,
        succeeded: bool,
        grade: Option<String>,
        cause: u64,
    ) -> Result<(), EvalError> {
        if self.world.entity(roller).is_none() {
            return Err("that roller is not in the world".into());
        }
        self.world
            .decided_rolls
            .retain(|d| !(d.roller == roller && d.roll == roll));
        self.world.decided_rolls.push(crate::world::DecidedRoll {
            roller,
            roll: roll.clone(),
            succeeded,
            grade: grade.clone(),
        });
        self.push(
            &Actor::Gm,
            Some(cause),
            Some(roller),
            EntryKind::RollDecided {
                roll,
                succeeded,
                grade,
            },
        );
        Ok(())
    }

    fn edit_rules_play(&mut self, entity: EntityId, on: bool, cause: u64) -> Result<(), EvalError> {
        if on {
            self.world.rules_play.push(entity);
        } else {
            self.world.rules_play.retain(|e| *e != entity);
        }
        self.push(
            &Actor::Gm,
            Some(cause),
            Some(entity),
            EntryKind::RulesPlaySet { on },
        );
        Ok(())
    }

    /// A free move: a jump, which sets nothing off, as an edit does not (see
    /// Free move in docs/engine/maps.md). What may be done is decided before this.
    pub(super) fn free_step(&mut self, entity: EntityId, to: Point, actor: &Actor) {
        let Some(Location::Map {
            map,
            at: Some(placed),
        }) = self.world.entity(entity).and_then(|e| e.location.clone())
        else {
            return;
        };
        let from_at = placed.at;
        if let Some(Location::Map {
            at: Some(placed), ..
        }) = self
            .world
            .entity_mut(entity)
            .and_then(|e| e.location.as_mut())
        {
            placed.at = to;
        }
        let id = self.push(
            actor,
            None,
            Some(entity),
            EntryKind::Moved {
                from: Some(map),
                from_holder: None,
                to: Some(map),
                to_holder: None,
                from_at: Some(from_at),
                to_at: Some(to),
                cost: None,
                free: true,
                forced: None,
            },
        );
        self.last_change.insert(entity, id);
    }

    /// Leaves a note for the GM, which changes nothing else.
    pub(super) fn remind(&mut self, entity: EntityId, at: Point, title: String, note: String) {
        let map = self.world.map_of(self.game, entity);
        let when = self.time_now();
        self.leave_note(
            Reminder {
                id: 0,
                entity: Some(entity),
                map,
                at: Some(crate::map_view::At(at)),
                tick: *self.world.tick,
                title,
                when,
                trigger: None,
                note,
                command: None,
            },
            None,
        );
    }

    /// A note a rule's `remind` leaves for the GM, caused by the tick's entry:
    /// about `entity` if it names one, with the command it offers, its button
    /// as the rule words it or as the command is labelled.
    pub(super) fn remind_by_rule(
        &mut self,
        note: String,
        title: Option<String>,
        entity: Option<EntityId>,
        command: Option<(String, Option<String>, Vec<EntityId>)>,
        cause: u64,
    ) {
        let map = entity.and_then(|e| self.world.map_of(self.game, e));
        let command = command.map(|(name, label, on)| {
            let own = self.game.commands.iter().find(|c| c.name == name);
            crate::world::ReminderCommand {
                label: label
                    .or_else(|| own.map(|c| c.label.clone()))
                    .unwrap_or_else(|| name.clone()),
                name,
                on,
            }
        });
        let when = self.time_now();
        self.leave_note(
            Reminder {
                id: 0,
                entity,
                map,
                at: None,
                tick: *self.world.tick,
                title: title.unwrap_or_default(),
                when,
                trigger: None,
                note,
                command,
            },
            Some(cause),
        );
    }

    /// Records a note for the GM, and leaves it waiting for them.
    pub(super) fn leave_note(&mut self, mut reminder: Reminder, cause: Option<u64>) {
        let reminded = EntryKind::Reminded {
            note: reminder.note.clone(),
        };
        reminder.id = self.push(&Actor::Engine, cause, reminder.entity, reminded);
        self.world.reminders.push(reminder);
    }

    /// Notes for what an edit moved, by its final position. Nothing else is
    /// set off (see Reminders change nothing in docs/engine/maps.md).
    pub(super) fn notes_for_moves(&mut self, before: &Inside, cause: u64) -> Result<(), Halt> {
        let moved: Vec<EntityId> = self
            .written
            .entries
            .iter()
            .filter(|e| matches!(e.kind, EntryKind::Moved { .. }))
            .filter_map(|e| e.target)
            .collect();
        if moved.is_empty() {
            return Ok(());
        }
        self.after_moving(before, &moved, cause, Firing::NotesOnly)?;
        self.after_settling(cause, Firing::NotesOnly)
    }

    /// A seat of the world added, set aside or brought back, which sets
    /// nothing off (see Seats in docs/engine/seats.md).
    fn edit_seat(
        &mut self,
        entity: EntityId,
        change: SeatChange,
        cause: u64,
    ) -> Result<(), EvalError> {
        let name = self.name_of(entity);
        let Some(e) = self.world.entity(entity) else {
            return Err(format!("there is no entity {}", entity.0).into());
        };
        let seats = self.world.all_seats();
        let is_seat = seats.contains(&entity);
        match change {
            SeatChange::Add => {
                if is_seat {
                    return Err(format!("{name} is a seat already").into());
                }
                if e.key.is_none() {
                    return Err(format!(
                        "{name} has no key, which a seat is named by: give it one as it is made"
                    )
                    .into());
                }
                // `viewer` is a seat's character, so a seat is of the type
                // of the others (see Seats in docs/engine/seats.md)
                let types: Vec<&str> = (seats.iter())
                    .filter_map(|s| Some(self.world.entity(*s)?.entity_type.as_str()))
                    .collect();
                if let Some(first) = types.first()
                    && !types.contains(&e.entity_type.as_str())
                {
                    return Err(format!(
                        "{name} is a `{}`, and a seat is a `{first}`, as the others are",
                        e.entity_type
                    )
                    .into());
                }
                self.world.seats.push(Seat {
                    entity,
                    aside: false,
                });
                self.push(
                    &Actor::Gm,
                    Some(cause),
                    Some(entity),
                    EntryKind::SeatChanged { change },
                );
                if self.world.map_of(self.game, entity).is_none() {
                    self.beside_party(entity, cause)?;
                }
            }
            SeatChange::Aside => {
                if !is_seat {
                    return Err(format!("{name} is not a seat of this world").into());
                }
                if self.world.aside(entity) {
                    return Err(format!("{name} is set aside already").into());
                }
                let turns = self.world.time.turns.as_ref();
                if turns.is_some_and(|t| t.participants.iter().any(|(p, _)| *p == entity)) {
                    return Err(format!(
                        "{name} is taking part in turns: take them out of the Encounter first"
                    )
                    .into());
                }
                let elsewhere = self.world.playing(entity) != Some(entity)
                    || self.world.plays.iter().any(|p| p.entity == Some(entity));
                if elsewhere {
                    return Err(format!(
                        "{name} is playing something else, or played, for now: end that first"
                    )
                    .into());
                }
                if let Some(s) = self.world.seats.iter_mut().find(|s| s.entity == entity) {
                    s.aside = true;
                }
                self.push(
                    &Actor::Gm,
                    Some(cause),
                    Some(entity),
                    EntryKind::SeatChanged { change },
                );
                if self
                    .world
                    .entity(entity)
                    .is_some_and(|e| e.location.is_some())
                {
                    let planned = Planned::Move {
                        entity,
                        to: Some(Ref::OffMap),
                        at: None,
                        by: MovedBy::Edit,
                    };
                    self.apply(planned, &Actor::Gm, cause)?;
                }
            }
            SeatChange::Back => {
                if !self.world.aside(entity) {
                    return Err(format!("{name} is not set aside").into());
                }
                if let Some(s) = self.world.seats.iter_mut().find(|s| s.entity == entity) {
                    s.aside = false;
                }
                self.push(
                    &Actor::Gm,
                    Some(cause),
                    Some(entity),
                    EntryKind::SeatChanged { change },
                );
                self.beside_party(entity, cause)?;
            }
        }
        Ok(())
    }

    /// A session played away from Charming, recorded as the next one, ended,
    /// and counted for each of `played`. The `edited` entry says it.
    fn edit_away_session(
        &mut self,
        started: u64,
        people: Vec<Attending>,
        ran: Vec<String>,
        played: Vec<EntityId>,
        cause: u64,
    ) -> Result<(), EvalError> {
        if let Some(open) = self.world.session.filter(|s| s.open) {
            return Err(format!(
                "Session {} is being played: end it first, and the session played away is the next.",
                open.number
            )
            .into());
        }
        if let Some(missing) = played.iter().find(|id| self.world.entity(**id).is_none()) {
            return Err(format!(
                "A session cannot be counted for entity {}, which is not in the world.",
                missing.0
            )
            .into());
        }
        let number = self.world.session.map_or(1, |s| s.number + 1);
        self.world.session = Some(crate::world::Session {
            number,
            open: false,
        });
        self.world.attendance.push(crate::world::Attendance {
            session: number,
            started,
            people,
            ran,
        });
        let mut played = played;
        played.sort_unstable();
        played.dedup();
        for id in played {
            if let Some(e) = self.world.entity_mut(id) {
                e.sessions = e.sessions.saturating_add(1);
            }
            self.last_change.insert(id, cause);
        }
        Ok(())
    }

    /// Who came to a session, as the GM says now, in place of what was
    /// recorded as it started. The `edited` entry says it.
    fn edit_attendance(
        &mut self,
        session: u64,
        people: Vec<Attending>,
        ran: Option<Vec<String>>,
    ) -> Result<(), EvalError> {
        let Some(kept) = self
            .world
            .attendance
            .iter_mut()
            .find(|a| a.session == session)
        else {
            return Err(format!("session {session} has not started, so nobody came to it").into());
        };
        kept.people = people;
        if let Some(ran) = ran {
            kept.ran = ran;
        }
        Ok(())
    }

    /// A new seat: a character of the type of the world's first seat, as
    /// a seat is of the others' type, named as the GM says, with a key
    /// made from its name, which the server names a seat by.
    fn new_seat(&mut self, name: String, key: Option<String>, cause: u64) -> Result<(), EvalError> {
        let first = self.world.all_seats().first().copied();
        let Some(like) = first.and_then(|s| self.world.entity(s)) else {
            return Err("this world has no seat to make another like".into());
        };
        let entity_type = like.entity_type.clone();
        // What its type gives no value is the first seat's, for the GM to
        // change, so a new seat is whole in any game
        let values: BTreeMap<String, Value> = self
            .game
            .attributes_of(&entity_type)
            .into_iter()
            .filter(|a| self.game.default_of(&entity_type, &a.name).is_none())
            .filter_map(|a| Some((a.name.clone(), like.stored.get(&a.name)?.clone())))
            .collect();
        let base = super::map_edits::key_from(&name);
        let base = if base.is_empty() {
            "seat".to_string()
        } else {
            base
        };
        let key = match key {
            Some(key) if self.world.by_key(&key).is_some() => {
                return Err(format!("there is a `{key}` already").into());
            }
            Some(key) => Some(key),
            None => (1..)
                .map(|n| match n {
                    1 => base.clone(),
                    _ => format!("{base}_{n}"),
                })
                .find(|k| self.world.by_key(k).is_none()),
        };
        let made = NewEntity {
            key,
            name: Some(name),
            description: None,
            entity_type: Some(entity_type),
            definition: None,
            location: None,
            values,
        };
        let id = self.create_entity(made, &Actor::Gm, cause)?;
        self.edit_seat(id, SeatChange::Add, cause)
    }

    /// Stands a seat beside the first other seat in play which is on a
    /// map, at the nearest free cell to it, or in that map's tray if it has
    /// no place there. With none on a map it stays where it is, for the GM
    /// to place.
    fn beside_party(&mut self, entity: EntityId, cause: u64) -> Result<(), EvalError> {
        let party = self.world.played().into_iter().filter(|s| *s != entity);
        let found = party
            .filter_map(|s| Some((self.world.map_of(self.game, s)?, s)))
            .next();
        let Some((map, by)) = found else {
            return Ok(());
        };
        let eval = Eval::new(self.game, &self.world);
        let at = match self.world.position(by) {
            Some(spot) => crate::maps::nearest_free(&eval, map, entity, spot)?,
            None => None,
        };
        let planned = Planned::Move {
            entity,
            to: Some(Ref::Entity(map)),
            at,
            by: MovedBy::Edit,
        };
        self.apply(planned, &Actor::Gm, cause)
    }

    /// Brings each seat not on a map to it, which sets nothing off.
    fn bring_everyone(
        &mut self,
        map: EntityId,
        leave_out: &[EntityId],
        cause: u64,
    ) -> Result<(), EvalError> {
        if !self
            .world
            .entity(map)
            .is_some_and(|e| self.game.is_map(&e.entity_type))
        {
            return Err(format!("{} is not a map", self.name_of(map)).into());
        }
        for entity in self.world.played() {
            let from = self.world.map_of(self.game, entity);
            if from == Some(map) || leave_out.contains(&entity) {
                continue;
            }
            let eval = Eval::new(self.game, &self.world);
            // Beside a seat already on the map, where the one who went came
            // out, rather than at the way in for the map left, which may be
            // elsewhere on a map with several (a hex map's, from a cellar)
            let beside = self
                .world
                .played()
                .into_iter()
                .filter(|other| {
                    *other != entity && self.world.map_of(self.game, *other) == Some(map)
                })
                .find_map(|other| self.world.position(other));
            let at = match beside {
                Some(spot) => crate::maps::arrival_beside(&eval, entity, map, spot)?,
                None => crate::maps::arrival_near_fight(&eval, entity, map, from)?,
            };
            let planned = Planned::Move {
                entity,
                to: Some(Ref::Entity(map)),
                at,
                by: MovedBy::Edit,
            };
            self.apply(planned, &Actor::Gm, cause)?;
        }
        Ok(())
    }

    /// Stands something at a point, as the GM says. No route and no rules.
    fn place(
        &mut self,
        entity: EntityId,
        map: Option<EntityId>,
        at: Point,
        facing: Option<Decimal>,
        cause: u64,
    ) -> Result<(), EvalError> {
        if self.world.entity(entity).is_none() {
            return Err(format!("there is no entity {}", entity.0).into());
        }
        let on = self
            .world
            .entity(entity)
            .and_then(|e| e.location.as_ref())
            .and_then(|l| match l {
                Location::Map { map, .. } => Some(*map),
                Location::Held { .. } | Location::On { .. } => None,
            });
        let Some(map) = map.or(on) else {
            return Err(format!(
                "{} is on no map, so say which map to place it on",
                self.name_of(entity)
            )
            .into());
        };
        if self.world.entity(map).is_none() {
            return Err(format!("there is no entity {}", map.0).into());
        }
        // A barrier stands along a line: a point says no side of a cell, so
        // one with no line yet is not placed so (see Doors are entities in
        // docs/engine/maps.md)
        let is_barrier = self
            .world
            .entity(entity)
            .is_some_and(|e| crate::maps::is_barrier(self.game, e));
        if is_barrier
            && !self
                .world
                .maps
                .get(&map)
                .is_some_and(|m| m.barriers.contains_key(&entity))
        {
            return Err(format!(
                "{} stands along a line, and a point does not say which side of a cell, so say where it runs with the `barrier` edit (the Doors tool does)",
                self.name_of(entity)
            )
            .into());
        }
        let from = self.world.position(entity);
        let planned = Planned::Move {
            entity,
            to: Some(Ref::Entity(map)),
            at: Some(at),
            by: MovedBy::Edit,
        };
        self.apply(planned, &Actor::Gm, cause)?;
        self.carry_line(entity, map, from, at);
        match facing {
            Some(degrees) => self.apply_face(entity, degrees, &Actor::Gm, cause),
            None => Ok(()),
        }
    }

    /// Takes something's position away, leaving it on its map.
    fn unplace(&mut self, entity: EntityId, cause: u64) -> Result<(), EvalError> {
        let name = self.name_of(entity);
        let Some(e) = self.world.entity_mut(entity) else {
            return Err(format!("there is no entity {}", entity.0).into());
        };
        let Some(Location::Map { map, at }) = &mut e.location else {
            return Err(format!("{name} is not on a map").into());
        };
        let map = *map;
        let Some(placed) = at.take() else {
            return Err(format!("{name} is not placed").into());
        };
        self.record_taken_up(map, entity, placed.at, cause);
        Ok(())
    }

    pub(super) fn name_of(&self, id: EntityId) -> String {
        Eval::new(self.game, &self.world).name_or_error(id)
    }

    pub(super) fn create_entity(
        &mut self,
        new: NewEntity,
        actor: &Actor,
        cause: u64,
    ) -> Result<EntityId, EvalError> {
        let NewEntity {
            key,
            name,
            description,
            entity_type,
            definition,
            location,
            values,
        } = new;
        let game = self.game;
        if name.as_ref().is_some_and(|n| n.trim().is_empty()) {
            return Err("an entity needs a name".into());
        }
        if let Some(key) = &key {
            self.check_new_key(key)?;
        }
        let def = match &definition {
            Some(d) => Some(
                game.definition(d)
                    .ok_or_else(|| EvalError::new(None, format!("there is no definition `{d}`")))?,
            ),
            None => None,
        };
        let entity_type = match (def, entity_type) {
            (Some(d), None) => d.entity_type.clone(),
            (None, Some(t)) => t,
            _ => return Err("give either a type or a definition".into()),
        };
        match game.entity_type(&entity_type) {
            None => {
                return Err(format!("there is no entity type `{entity_type}`").into());
            }
            Some(t) if t.is_abstract => {
                return Err(format!("`{entity_type}` is abstract, so has no entities").into());
            }
            Some(_) => {}
        }
        if let Some(parent) = location
            && self.world.entity(parent).is_none()
        {
            return Err(format!("there is no entity {}", parent.0).into());
        }
        let highest = self
            .world
            .entities
            .iter()
            .map(|e| e.id.0)
            .max()
            .unwrap_or(0);
        let id = EntityId((*self.world.time.next_entity).max(highest + 1));
        *self.world.time.next_entity = id.0 + 1;
        let attributes = game.attributes_of(&entity_type);
        if let Some(unknown) = values
            .keys()
            .find(|n| !attributes.iter().any(|a| a.name == **n))
        {
            return Err(format!("`{entity_type}` has no attribute `{unknown}`").into());
        }
        let stored = self.new_attributes(id, &entity_type, def, attributes, &values)?;
        let from = definition.clone();
        self.world.entities.insert(Entity {
            id,
            key,
            entity_type,
            definition,
            location: location.map(|parent| self.world.location_in(self.game, parent, None)),
            stored,
            name: match name {
                Some(name) => Some(Expr {
                    kind: ExprKind::String(name),
                    span: None,
                }),
                None => def.and_then(|d| d.display_name.clone()),
            },
            description: match description {
                Some(text) => Some(Expr {
                    kind: ExprKind::String(text),
                    span: None,
                }),
                None => def.and_then(|d| d.description.clone()),
            },
            number: None,
            sessions: 0,
        });
        super::setup::number_made(game, &mut self.world, &[id]);
        let name = self.name_of(id);
        self.push(
            actor,
            Some(cause),
            Some(id),
            EntryKind::EntityCreated {
                name,
                definition: from,
                values,
            },
        );
        // Its definition's abilities, ready as far as their kinds allow, as
        // an entity the world starts with has them (see Abilities in docs/dsl/abilities.md)
        for ability in def.map(|d| d.abilities.as_slice()).unwrap_or_default() {
            let learnt = super::abilities::Learnt::default();
            self.learn_ready(ability, id, &learnt, actor, cause)?;
        }
        Ok(id)
    }

    fn check_new_key(&self, key: &str) -> Result<(), EvalError> {
        let plain = key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if key.is_empty() || !plain {
            return Err(format!("`{key}` cannot be a key: use letters, digits and `_`").into());
        }
        if self.world.by_key(key).is_some() {
            return Err(format!("there is already an entity `{key}`").into());
        }
        Ok(())
    }

    /// A new entity's attributes: what the GM gave, else what its definition
    /// or type says.
    fn new_attributes(
        &self,
        id: EntityId,
        entity_type: &str,
        def: Option<&DefinitionDef>,
        attributes: Vec<&AttributeDef>,
        values: &BTreeMap<String, Value>,
    ) -> Result<BTreeMap<String, Value>, EvalError> {
        let game = self.game;
        let mut stored = BTreeMap::new();
        for a in attributes {
            let inherited = def
                .and_then(|d| d.values.iter().find(|(n, _)| *n == a.name).map(|(_, v)| v))
                .or(game.default_of(entity_type, &a.name));
            let eval = Eval::new(game, &self.world);
            let scope = Scope::of_self(Some(id));
            let value = match (values.get(&a.name), inherited) {
                (Some(v), _) => v.clone(),
                (None, Some(e)) => eval.eval(e, &scope)?,
                (None, None) => {
                    return Err(format!("`{}` needs a value", a.name).into());
                }
            };
            if let Some(problem) = value_problem(game, &self.world, &value, &a.ty) {
                return Err(format!("`{}` is {}, but {problem}", a.name, a.ty.describe()).into());
            }
            stored.insert(a.name.clone(), value);
        }
        Ok(stored)
    }

    /// Removes an entity, unless that would leave something pointing at it.
    pub(super) fn remove_entity(
        &mut self,
        id: EntityId,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let Some(entity) = self.world.entity(id) else {
            return Err(format!("there is no entity {}", id.0).into());
        };
        let held_by = match &entity.location {
            Some(Location::Held { parent, .. }) => Some(*parent),
            _ => None,
        };
        let name = self.name_of(id);
        if self.world.all_seats().contains(&id) {
            return Err(format!("{name} is a seat of this world, so stays").into());
        }
        for other in self.world.things() {
            if other.location.as_ref().is_some_and(|l| l.parent() == id) {
                return Err(format!(
                    "{name} holds {}; move that out first",
                    self.name_of(other.id)
                )
                .into());
            }
            if other.id != id && other.stored.values().any(|v| refers_to(v, id)) {
                return Err(format!(
                    "{} refers to {name}; change that first",
                    self.name_of(other.id)
                )
                .into());
            }
        }
        let scheduled =
            |s: &Scheduled| s.target == Some(id) || s.args.values().any(|v| refers_to(v, id));
        if self.world.time.queue.iter().any(scheduled) {
            return Err(format!("a scheduled event is waiting for {name}").into());
        }
        let turns = self.world.time.turns.as_ref();
        if turns.is_some_and(|t| t.participants.iter().any(|(p, _)| *p == id)) {
            return Err(format!("{name} is taking part in turns").into());
        }
        let holds = |l: &Instance| {
            l.target != id
                && self
                    .world
                    .entity(l.id)
                    .is_some_and(|e| e.stored.values().any(|v| refers_to(v, id)))
        };
        if let Some(l) = self.world.instances.iter().find(|l| holds(l)) {
            return Err(format!(
                "status `{}` on {} refers to {name}; end it first",
                l.status,
                self.name_of(l.target)
            )
            .into());
        }
        let running: Vec<String> = self
            .world
            .instances
            .iter()
            .filter(|l| l.target == id)
            .map(|l| l.status.clone())
            .collect();
        for status in running {
            self.end_status(&status, id, StatusEnd::Removed, actor, cause);
        }
        // What it sustains ends with it (see Sustaining in docs/dsl/statuses.md).
        for use_id in super::sustain::sustained_by(&self.world, id) {
            self.end_use_quietly(use_id, SustainEnd::Removed, actor, cause)?;
        }
        let plays = self.world.plays.iter().filter(|p| p.entity == Some(id));
        let plays: Vec<u64> = plays.map(|p| p.id).collect();
        self.end_plays(&plays, StatusEnd::Removed, actor, cause)?;
        // Its abilities go with it (see Abilities in docs/dsl/abilities.md).
        self.lose_all(id, actor, cause);
        self.world.entities.retain(|e| e.id != id);
        self.world.places.remove(&id);
        self.world.spans.remove(&id);
        self.world.origins.remove(&id);
        self.last_change.remove(&id);
        let removed = self.push(
            actor,
            Some(cause),
            Some(id),
            EntryKind::EntityRemoved { name, held_by },
        );
        // Its zone goes with it, and nothing leaves it, and a barrier's line
        // with it (see Zones in docs/dsl/maps.md).
        self.world.zone_spent.retain(|z| z.carrier != id);
        for held in self.world.maps.values_mut() {
            held.barriers.remove(&id);
        }
        // Kept up by a use, it is taken out of it, which ends with the last
        // thing it made (see Keeping up what was made in docs/dsl/statuses.md).
        if let Some(at) = self.world.made.iter().position(|m| m.id == id) {
            let made = self.world.made.remove(at);
            let left = |u: u64| {
                self.world.made.iter().any(|m| m.use_id == u)
                    || self.world.instances.iter().any(|i| i.use_id == u)
            };
            if !left(made.use_id) {
                self.push(
                    actor,
                    Some(removed),
                    made.source,
                    EntryKind::UseEnded {
                        use_id: made.use_id,
                        status: String::new(),
                        source: made.source,
                        sustain: made.sustain,
                    },
                );
            }
        }
        Ok(())
    }
}

/// The most characters a player's name for their character holds, as a
/// library character's does.
pub const MAX_NAME: usize = 100;

impl<S: Storage> Game<S> {
    /// The GM changes the world (see GM edits in docs/engine/gm.md). It sets nothing off.
    pub fn edit(&mut self, edit: Edit, reason: Option<String>) -> Result<Outcome, GameError> {
        self.edit_by(edit, reason, None)
    }
    /// Writes what a character's player may write of it, e.g. its notes,
    /// as the player of `viewer`'s character or the GM. It is an edit, on
    /// the Timeline with who wrote it (see Notes in docs/engine/sheets.md).
    /// What text written into `attribute` of `id`, one a player may write,
    /// is kept as, or why it is not, in its label's words (see
    /// `written::plain_text`). `None` if a player may not write it.
    pub fn written_as(
        &self,
        id: EntityId,
        attribute: &str,
        text: &str,
    ) -> Option<Result<String, String>> {
        let entity = self.world.entity(id)?;
        let def = self.game.attribute(&entity.entity_type, attribute)?;
        if !def.written_by_player {
            return None;
        }
        let what = def.label.as_deref().unwrap_or(&def.name);
        Some(crate::written::plain_text(text, what))
    }
    pub fn write_as_player(
        &mut self,
        id: EntityId,
        attribute: &str,
        value: Value,
        viewer: crate::view::Viewer,
    ) -> Result<Outcome, GameError> {
        let refuse = |reason: &str| {
            Ok(Outcome::Rejected {
                reason: reason.into(),
            })
        };
        let Some(entity) = self.world.entity(id) else {
            return refuse("There is no such entity.");
        };
        let def = self.game.attribute(&entity.entity_type, attribute);
        let Some(def) = def.filter(|a| a.written_by_player) else {
            return refuse("Only the GM can change that.");
        };
        let gm = viewer.gm || viewer.editing;
        if !gm && (viewer.watching || viewer.character != Some(id)) {
            return refuse("Only its player and the GM can write that.");
        }
        let Value::String(text) = value else {
            return refuse("That is written as text.");
        };
        if def.ty != charming_rpg_dsl::model::AttrType::String {
            return refuse("That is written as text.");
        }
        let value = match self.written_as(id, attribute, &text) {
            Some(Ok(kept)) => Value::String(kept),
            Some(Err(why)) => return refuse(&why),
            None => return refuse("Only the GM can change that."),
        };
        let by = (!gm).then_some(id);
        let edit = Edit::Set {
            entity: id,
            attribute: attribute.to_string(),
            value,
        };
        self.edit_by(edit, None, by)
    }
    /// Renames a character, as the player of `viewer`'s seat or the GM. Its
    /// player may rename only the character their seat plays, and to a name
    /// of plain text on one line, as a library character's is; the GM's
    /// rename is `Edit::Rename`. It is an edit, on the Timeline with who
    /// renamed it, and its `renamed` entry is by them (see Rename an entity
    /// in ENGINE.md).
    pub fn rename_as_player(
        &mut self,
        id: EntityId,
        name: &str,
        viewer: crate::view::Viewer,
    ) -> Result<Outcome, GameError> {
        let refuse = |reason: String| Ok(Outcome::Rejected { reason });
        if self.world.entity(id).is_none() {
            return refuse("There is no such entity.".into());
        }
        let gm = viewer.gm || viewer.editing;
        let seat = self.world.all_seats().contains(&id);
        if !gm && (viewer.watching || viewer.character != Some(id) || !seat) {
            return refuse("Only its player and the GM can rename it.".into());
        }
        let name = name.trim();
        if name.is_empty() {
            return refuse("A name cannot be empty.".into());
        }
        if name.contains(['\n', '\t']) {
            return refuse("A name is one line, with no tabs.".into());
        }
        let name = match crate::written::plain_text_within(name, "A name", MAX_NAME) {
            Ok(kept) => kept,
            Err(why) => return refuse(why),
        };
        if self.name(id) == name {
            return refuse(format!("It is already called {name}."));
        }
        let by = (!gm).then_some(id);
        let edit = Edit::Rename { entity: id, name };
        self.edit_by(edit, None, by)
    }
    /// Turns a seat's own dice on or off (see Own dice in docs/engine/randomness.md), as
    /// its player or the GM. It is an edit, on the Timeline with who changed
    /// it.
    pub fn set_own_dice(
        &mut self,
        seat: EntityId,
        on: bool,
        viewer: crate::view::Viewer,
    ) -> Result<Outcome, GameError> {
        if !self.world.seats().contains(&seat) {
            return Ok(Outcome::Rejected {
                reason: format!(
                    "{} is not a seat, so has no player to roll",
                    self.name(seat)
                ),
            });
        }
        let gm = viewer.gm || viewer.editing;
        let plays = self.world.playing(seat);
        if !gm && (viewer.character.is_none() || viewer.character != plays) {
            return Ok(Outcome::Rejected {
                reason: "Only its player and the GM can say how a seat rolls.".into(),
            });
        }
        let by = (!gm).then_some(seat);
        self.edit_by(Edit::OwnDice { seat, on }, None, by)
    }
    /// An edit made by a seat's player, `by`, or the GM, with no reason.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn edit_as(
        &mut self,
        edit: Edit,
        by: Option<EntityId>,
    ) -> Result<Outcome, GameError> {
        self.edit_by(edit, None, by)
    }
    fn edit_by(
        &mut self,
        edit: Edit,
        reason: Option<String>,
        by: Option<EntityId>,
    ) -> Result<Outcome, GameError> {
        // Who plays the turns may change, so the rules may take the one
        // waiting (see The GM's hands free in docs/engine/gm.md).
        let hands_over = matches!(edit, Edit::Gm { .. } | Edit::RulesPlay { .. });
        if let Some(reason) = self.hands_refused(&edit) {
            return Ok(Outcome::Rejected { reason });
        }
        if let Some(reason) = self.prompt_refusal() {
            return Ok(Outcome::Rejected { reason });
        }
        // A seat set aside in a fight leaves the turns first, as the GM
        // taking it out of the Encounter does, in a tick of its own (see
        // A seat set aside in docs/engine/seats.md)
        if let Edit::Seat {
            entity,
            change: SeatChange::Aside,
        } = &edit
            && self.is_participant(*entity)
            && self.world.all_seats().contains(entity)
        {
            let left = self.leave_encounter(*entity)?;
            if !matches!(left, Outcome::Accepted { .. }) {
                return Ok(left);
            }
        }
        if let Edit::Attendance { people, .. } | Edit::AwaySession { people, .. } = &edit
            && let Some(reason) = self.attendance_refusal(people)
        {
            return Ok(Outcome::Rejected { reason });
        }
        // Setting what is already there is done, and records nothing (see
        // GM edits in docs/engine/gm.md).
        if self.unchanged_by(&edit) {
            return Ok(Outcome::Accepted {
                tick: *self.world.tick,
            });
        }
        let target = match &edit {
            Edit::Set { entity, .. }
            | Edit::Move { entity, .. }
            | Edit::MoveAnyway { entity, .. }
            | Edit::Remove { entity }
            | Edit::Rename { entity, .. }
            | Edit::StartStatus { entity, .. }
            | Edit::EndStatus { entity, .. }
            | Edit::Play { seat: entity, .. }
            | Edit::EndPlay { seat: entity }
            | Edit::Place { entity, .. }
            | Edit::Unplace { entity }
            | Edit::OffMap { entity }
            | Edit::RulesPlay { entity, .. }
            | Edit::Portrait { entity, .. }
            | Edit::Reveal { entity, .. }
            | Edit::DecideRoll { roller: entity, .. }
            | Edit::OwnDice { seat: entity, .. }
            | Edit::Seat { entity, .. } => Some(*entity),
            Edit::Barrier { entity, .. } => *entity,
            Edit::Create { .. }
            | Edit::AcceptDice { .. }
            | Edit::TimeRuns { .. }
            | Edit::Clock { .. }
            | Edit::EndSustain { .. }
            | Edit::FreeMove { .. }
            | Edit::Gm { .. }
            | Edit::Wall { .. }
            | Edit::Paint { .. }
            | Edit::Ground { .. }
            | Edit::Region { .. }
            | Edit::Fog { .. }
            | Edit::Layer { .. }
            | Edit::Mark { .. }
            | Edit::Map { .. }
            | Edit::Trigger { .. }
            | Edit::Site { .. }
            | Edit::Bring { .. }
            | Edit::NewSeat { .. }
            | Edit::Attendance { .. }
            | Edit::AwaySession { .. }
            | Edit::Show { .. }
            | Edit::Hide { .. }
            | Edit::Batch { .. } => None,
        };
        let mut run = TickRun::new(
            &self.game,
            &self.world,
            &self.timeline,
            self.clock.now(),
            "edit",
        );
        let secret = super::map_edits::kept_from_players(&self.world, &edit);
        run.secret_edit = secret;
        let actor = by.map_or(Actor::Gm, |who| Actor::Character(self.name(who)));
        let entry = run.push(
            &actor,
            None,
            target,
            EntryKind::Edited {
                reason,
                secret,
                by,
                edit: Some(Box::new(edit.clone())),
            },
        );
        let before = run.inside(&everything_standing(&self.world));
        let result = run
            .apply_edit(edit, entry)
            .map_err(Halt::Error)
            .and_then(|()| run.accept_as_it_is())
            .and_then(|()| run.notes_for_moves(&before, entry));
        let (world, entries, result) = run.end(result);
        let outcome = self.finish(world, entries, result, "")?;
        // A GM switched to automatic answers what waits (see The GM's hands free in docs/engine/gm.md).
        let outcome = self.after_tick(outcome)?;
        // Whose turn which cannot be worked out is handed to nobody; the
        // next tick in the Encounter halts on it.
        let waiting = self.world.time.turns.as_ref().is_some_and(|t| {
            eligible(&self.game, &self.world, t)
                .is_ok_and(|who| rules_take(&self.game, &self.world, &who))
        });
        if hands_over && waiting && matches!(outcome, Outcome::Accepted { .. }) {
            return self.rules_take_turn();
        }
        Ok(outcome)
    }
    /// Whether an edit sets an attribute to the value it has, or a seat's
    /// own dice to what they are.
    fn unchanged_by(&self, edit: &Edit) -> bool {
        match edit {
            Edit::Set {
                entity,
                attribute,
                value,
            } => self
                .world
                .entity(*entity)
                .and_then(|e| e.stored.get(attribute))
                .is_some_and(|stored| stored == value),
            Edit::OwnDice { seat, on } => {
                self.world.seats().contains(seat) && self.world.own_dice.contains(seat) == *on
            }
            _ => false,
        }
    }
    /// Why switching the GM's mode, or who the rules play, would change
    /// nothing, if it would not.
    fn hands_refused(&self, edit: &Edit) -> Option<String> {
        match edit {
            Edit::Gm { mode } if gm_mode(&self.game, &self.world) == *mode => Some(match mode {
                GmMode::Auto => "The GM is already automatic.".into(),
                GmMode::Manual => "The GM is already manual.".into(),
            }),
            Edit::RulesPlay { entity, .. } if self.world.entity(*entity).is_none() => {
                Some("There is no such entity.".into())
            }
            Edit::RulesPlay { entity, on } if self.world.rules_play.contains(entity) == *on => {
                let name = self.name(*entity);
                Some(if *on {
                    format!("The rules already play {name}.")
                } else {
                    format!("The rules do not play {name}.")
                })
            }
            _ => None,
        }
    }
}
