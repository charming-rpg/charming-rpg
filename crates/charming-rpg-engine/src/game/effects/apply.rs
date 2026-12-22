//! Applying planned effects: setting, changing, moving, emitting and
//! scheduling.

use super::*;
use crate::actor::Actor;
use crate::words::possessive;

impl<'g> TickRun<'g> {
    pub(in crate::game) fn apply(
        &mut self,
        planned: Planned,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        match planned {
            Planned::Encounter(ask) => {
                self.encounter.push(ask);
                Ok(())
            }
            Planned::Set { attribute, value } => self.apply_set(attribute, value, actor, cause),
            Planned::Reset { values } => values
                .into_iter()
                .try_for_each(|(attribute, value)| self.apply_set(attribute, value, actor, cause)),
            Planned::Change { attribute, by } => self.apply_change(attribute, by, actor, cause),
            Planned::Move { entity, to, at, by } => {
                self.apply_move(entity, to, at, by, actor, cause)
            }
            // Effects come through `apply_all`, which runs `on_start` and
            // `on_end`. Here nothing is set off, as for a GM's edit.
            Planned::StartStatus {
                status,
                entities,
                source,
                lasts,
                sustain,
                ends,
                params,
            } => {
                let mut sharing = Sharing {
                    lasts,
                    source,
                    use_id: None,
                    sustain,
                    ends,
                    params,
                };
                for entity in entities {
                    if let Some(entry) =
                        self.start_quietly(&status, entity, &sharing, actor, cause)?
                        && sharing.use_id.is_none()
                    {
                        sharing.use_id = Some(entry);
                        self.nested.making_uses.push(entry);
                    }
                }
                self.use_made(sharing.use_id);
                Ok(())
            }
            // Ending statuses runs `on_end`, so only `apply_all` does it; a
            // GM's edit ends them itself, setting nothing off.
            Planned::EndStatus { .. } | Planned::EndUse { .. } | Planned::EndSustain { .. } => {
                Err("a status can only be ended by an effect or an edit".into())
            }
            // Effects come through `apply_all`, which applies them together.
            Planned::Play {
                seat,
                entity,
                lasts,
            } => {
                self.add_play(seat, entity, lasts, actor, cause);
                Ok(())
            }
            Planned::EndPlay { seat } => self.end_play(seat, StatusEnd::Effect, actor, cause),
            Planned::Walk(walk) => self.start_walk(*walk, actor, cause),
            Planned::StopWalk { entity } => {
                self.stop_walk(entity);
                Ok(())
            }
            Planned::StopAct { act, refund } => self.stop_act(act, refund, actor, cause),
            Planned::Face { entity, degrees } => self.apply_face(entity, degrees, actor, cause),
            Planned::Shuffle { container, gather } => {
                self.apply_shuffle(container, gather, actor, cause)
            }
            Planned::Draw(draw) => self.apply_draw(*draw, actor, cause),
            Planned::Create(create) => self.apply_create(*create, actor, cause),
            Planned::Remove { entity } if DECKS => self.remove_entity(entity, actor, cause),
            Planned::Remove { .. } => Ok(()),
            Planned::Emit {
                event,
                target,
                args,
            } => self.apply_emit(event, target, args, actor, cause),
            Planned::EmitEach {
                event,
                targets,
                args,
            } => {
                for target in targets {
                    self.apply_emit(event.clone(), Some(target), args.clone(), actor, cause)?;
                }
                Ok(())
            }
            // It ends once the rest of the tick is done, as an ending's
            // rewards may set things off which stop it for a Prompt.
            Planned::EndScenario { message, ending } => {
                if self.end_asked.is_none() {
                    self.end_asked = Some((message, ending, actor.clone(), cause));
                }
                Ok(())
            }
            Planned::Remind {
                note,
                title,
                entity,
                command,
                errors,
            } => {
                self.message_errors(errors, cause, None);
                self.remind_by_rule(note, title, entity, command, cause);
                Ok(())
            }
            Planned::RequestTime {
                amount,
                reason,
                long,
                by,
                key,
            } => {
                // Only a player's action names who asked: a rule's request is
                // not any one entity's
                let asker = by.filter(|_| matches!(actor, Actor::Action(_)));
                self.request_time(amount, reason, long, key, asker.as_slice(), actor, cause);
                Ok(())
            }
            // Through `apply_all`, as their dice may be thrown by hand,
            // which stops the tick.
            Planned::Reroll { dice, keep } => self
                .apply_reroll(&dice, keep, actor, cause)
                .map_err(in_hand),
            Planned::AddToRoll { add, source, tags } => self
                .add_to_roll(add, source, tags, actor, cause)
                .map_err(in_hand),
            Planned::ReplaceRoll { value, source } => {
                self.replace_roll(value, source, actor, cause)
            }
            Planned::SetOutcome { succeeded, source } => {
                self.set_outcome(succeeded, source, actor, cause)
            }
            Planned::Schedule {
                event,
                target,
                after,
                args,
                key,
            } => {
                self.apply_schedule(event, target, after, args, key, actor, cause);
                Ok(())
            }
            Planned::Unschedule { key } => {
                self.apply_unschedule(&key, actor, cause);
                Ok(())
            }
            Planned::Learn { .. }
            | Planned::Forget { .. }
            | Planned::Use { .. }
            | Planned::RecoverUse { .. }
            | Planned::Prepare { .. }
            | Planned::Recover { .. }
                if !crate::eval::ABILITIES =>
            {
                Ok(())
            }
            Planned::Learn {
                ability,
                holder,
                source,
            } => self.learn(&ability, holder, source, actor, cause),
            Planned::Forget { ability } => self.forget(ability, actor, cause),
            Planned::Use { ability } => self.use_ability(ability, actor, cause),
            Planned::RecoverUse { ability } => self.recover_use(ability, actor, cause),
            Planned::Prepare { ability, ready } => self.prepare(ability, ready, actor, cause),
            Planned::Recover { recovery, targets } => {
                self.recover(&recovery, targets, actor, cause)
            }
        }
    }

    pub(in crate::game) fn apply_set(
        &mut self,
        attribute: Ref,
        value: Value,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        if let Ref::Clock(clock) = &attribute {
            let Value::Number(n) = value else {
                return Err(format!(
                    "`clock.{clock}` is a number of segments, not {}",
                    value.type_name()
                )
                .into());
            };
            return self.set_clock(clock, n, actor, cause);
        }
        let game = self.game;
        let (id, name) = stored_attribute(attribute)?;
        // An effect before this one may have removed it.
        let Some(entity) = self.world.entity(id) else {
            return Err(format!("the entity to set `{name}` on no longer exists").into());
        };
        let ty = game
            .attribute(&entity.entity_type, &name)
            .map(|a| a.ty.clone());
        if let Some(ty) = ty
            && let Some(problem) = value_problem(game, &self.world, &value, &ty)
        {
            return Err(format!("`{name}` is {}, but {problem}", ty.describe()).into());
        }
        let target = self.change_target(id, &name)?;
        self.change_attribute(id, &name, target, value, actor, cause);
        self.rework_bonuses(target.unwrap_or(id))
    }

    pub(in crate::game) fn apply_change(
        &mut self,
        attribute: Ref,
        by: Decimal,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        if let Ref::Clock(clock) = &attribute {
            let now = self
                .world
                .clocks
                .get(clock)
                .copied()
                .unwrap_or(Decimal::ZERO);
            let after = now.checked_add(by).ok_or(TOO_LARGE)?;
            return self.set_clock(clock, after, actor, cause);
        }
        let (id, name) = stored_attribute(attribute)?;
        if self.world.entity(id).is_none() {
            return Err(format!("the entity to change `{name}` on no longer exists").into());
        }
        let target = self.change_target(id, &name)?;
        let Some(Value::Number(n)) = self.held_value(id, &name, target) else {
            return Err(
                format!("`{name}` is not a number, so it cannot be changed by `change`").into(),
            );
        };
        let after = n.checked_add(by).ok_or(TOO_LARGE)?;
        self.change_attribute(id, &name, target, Value::Number(after), actor, cause);
        self.rework_bonuses(target.unwrap_or(id))
    }

    pub(in crate::game) fn apply_move(
        &mut self,
        entity: EntityId,
        to: Option<Ref>,
        at: Option<Point>,
        by: MovedBy,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let by_rules = by == MovedBy::Rules;
        let name = self.name_of(entity);
        let Some(moving) = self.world.entity(entity) else {
            return Err("the entity to move no longer exists".into());
        };
        if self.game.is_map(&moving.entity_type) {
            return Err(format!("{name} is a map, and a map cannot be moved or held").into());
        }
        let moving_type = moving.entity_type.clone();
        let from = moving.location.clone();
        let destination = match to {
            Some(Ref::Entity(p)) => Some((p, None)),
            Some(Ref::Holder(p, h)) => Some((p, Some(h))),
            Some(Ref::OffMap) => None,
            Some(Ref::Clock(c)) => {
                return Err(
                    format!("`clock.{c}` is a clock, not a place, slot or container").into(),
                );
            }
            Some(Ref::Attribute(_, a)) => {
                return Err(
                    format!("`{a}` is an attribute, not a place, slot or container").into(),
                );
            }
            None => match &from {
                Some(Location::Map { map, .. }) => Some((*map, None)),
                _ => {
                    return Err(format!("{name} is not on a map, so has no `at` to go to").into());
                }
            },
        };
        if let Some((parent, holder)) = &destination {
            if self.world.is_inside(*parent, entity) {
                return Err(
                    "an entity cannot be moved into itself, or into something inside it".into(),
                );
            }
            if let Some(h) = holder {
                self.check_holder(entity, &moving_type, *parent, h)?;
            }
        }
        let placement = self.placement_for(entity, destination.as_ref(), at, by)?;
        let before = if by_rules {
            self.inside(&[entity])
        } else {
            Default::default()
        };
        let (to, to_holder) = match destination {
            Some((parent, holder)) => (Some(parent), holder),
            None => (None, None),
        };
        let mut location = to.map(|p| self.world.location_in(self.game, p, to_holder.clone()));
        if let Some(Location::Map { at, .. }) = &mut location {
            at.clone_from(&placement);
        }
        // A status may hold it where it is, which only the GM may force
        // (see Held in place in docs/dsl/statuses.md)
        let mut forced = None;
        if location != from
            && let Some(why) = self.held_in_place(entity)?
        {
            if by != MovedBy::Forced {
                return Err(why.into());
            }
            forced = Some(why);
        }
        let from_at = from.as_ref().and_then(Location::placement).map(|p| p.at);
        let to_at = placement.as_ref().map(|p| p.at);
        let left_map = match &from {
            Some(Location::Map { map, .. }) => Some(*map),
            _ => None,
        };
        let place = to.zip(to_holder.as_deref()).and_then(|(parent, holder)| {
            self.is_ordered(parent, holder)
                .then(|| self.world.bottom_of(parent, holder))
        });
        if let Some(e) = self.world.entity_mut(entity) {
            e.location = location;
        }
        match place {
            Some(place) => self.world.places.insert(entity, place),
            None => self.world.places.remove(&entity),
        };
        self.record_spans(entity, to.zip(to_holder.as_deref()));
        let id = self.push(
            actor,
            Some(cause),
            Some(entity),
            EntryKind::Moved {
                from: from.as_ref().map(Location::parent),
                from_holder: from.and_then(|l| l.holder().map(String::from)),
                to,
                to_holder: to_holder.clone(),
                from_at,
                to_at,
                cost: None,
                free: false,
                forced,
            },
        );
        self.last_change.insert(entity, id);
        if let Some(to_at) = to_at.filter(|_| by_rules && self.moved_is_listened_to(entity)) {
            let args = BTreeMap::from([
                (
                    "from".to_string(),
                    from_at.map_or(Value::Null, Value::Point),
                ),
                ("to".to_string(), Value::Point(to_at)),
                ("how".to_string(), Value::String("placed".to_string())),
                ("step".to_string(), Value::whole(1)),
            ]);
            self.apply_emit(ENGINE_MOVED.into(), Some(entity), args, actor, id)?;
        }
        if let Some((a, b)) = from_at.zip(to_at).filter(|_| by_rules) {
            self.send_crossings(entity, a, b, id).map_err(|h| match h {
                Halt::Error(e) => e.message,
                _ => "this move could not be finished".to_string(),
            })?;
        }
        if by_rules {
            self.after_moving(&before, &[entity], id, Firing::Rules)
                .map_err(|h| match h {
                    Halt::Error(e) => e.message,
                    _ => "this move could not be finished".to_string(),
                })?;
        }
        self.companions_follow(
            entity,
            left_map,
            to,
            to_holder.as_deref(),
            to_at,
            by,
            actor,
            cause,
        );
        Ok(())
    }

    /// What goes with a seat to another map goes beside it: its companions
    /// which stood on the map it left, to the nearest free cell to where it
    /// stands (see Companions in docs/engine/worlds.md). One which cannot
    /// (a status holds it where it is) stays, as it would have.
    #[allow(clippy::too_many_arguments)]
    fn companions_follow(
        &mut self,
        entity: EntityId,
        left: Option<EntityId>,
        to: Option<EntityId>,
        to_holder: Option<&str>,
        to_at: Option<Point>,
        by: MovedBy,
        actor: &Actor,
        cause: u64,
    ) {
        let (Some(left), Some(map), None) = (left, to, to_holder) else {
            return;
        };
        let is_map = self
            .world
            .entity(map)
            .is_some_and(|e| self.game.is_map(&e.entity_type));
        if left == map || !is_map {
            return;
        }
        for companion in crate::commanders::companions_of(self.game, &self.world, entity) {
            if self.world.map_of(self.game, companion) != Some(left) {
                continue;
            }
            let eval = Eval::new(self.game, &self.world);
            let at = to_at.map(|spot| {
                crate::maps::nearest_free(&eval, map, companion, spot)
                    .ok()
                    .flatten()
                    .unwrap_or(spot)
            });
            // Failing to follow leaves it where it is
            let _ = self.apply_move(companion, Some(Ref::Entity(map)), at, by, actor, cause);
        }
    }

    /// What holds `entity` where it is, if a status does: the first `pins`
    /// of the statuses on it, worked out as the text it is (see Held in
    /// place in docs/dsl/statuses.md).
    pub(in crate::game) fn held_in_place(
        &self,
        entity: EntityId,
    ) -> Result<Option<String>, EvalError> {
        let eval = Eval::new(self.game, &self.world);
        for i in self.world.instances.iter().filter(|i| i.target == entity) {
            let Some(pins) = self.game.status(&i.status).and_then(|s| s.pins.as_ref()) else {
                continue;
            };
            let scope = Scope::of_self(Some(entity)).with("instance", Value::Entity(i.id));
            return eval.text(pins, &scope).map(Some);
        }
        Ok(None)
    }

    /// Where a move leaves something standing, if anywhere (see The `walk` effect in docs/engine/maps.md).
    fn placement_for(
        &self,
        entity: EntityId,
        destination: Option<&(EntityId, Option<String>)>,
        at: Option<Point>,
        by: MovedBy,
    ) -> Result<Option<Placement>, EvalError> {
        let game = self.game;
        let onto_map = destination
            .filter(|(_, holder)| holder.is_none())
            .map(|(parent, _)| *parent)
            .filter(|p| {
                self.world
                    .entity(*p)
                    .is_some_and(|e| game.is_map(&e.entity_type))
            });
        let Some(map) = onto_map else {
            return match at {
                Some(_) => Err("`at` needs a map to be on".into()),
                None => Ok(None),
            };
        };
        let current = match self.world.entity(entity).and_then(|e| e.location.as_ref()) {
            Some(Location::Map { map: on, at }) if *on == map => Some(at.clone()),
            _ => None,
        };
        let facing = current.iter().flatten().next().map_or(0, |p| p.facing);
        let placed = |at| Placement { at, facing };
        match (at, self.world.maps.get(&map)) {
            (Some(_), None) => Err(format!(
                "{} has no positions, so nothing can stand at a point on it",
                self.name_of(map)
            )
            .into()),
            (Some(p), Some(m)) if !m.def.grid.contains(p) => {
                Err(format!("({}, {}) is not on {}", p.x, p.y, self.name_of(map)).into())
            }
            (Some(p), Some(_)) => Ok(Some(placed(p))),
            (None, _) if current.is_some() => Ok(current.flatten()),
            (None, Some(_)) if by == MovedBy::Rules => {
                let from = self.world.map_of(game, entity);
                let eval = Eval::new(game, &self.world);
                let spot = maps::arrival_near_fight(&eval, entity, map, from)?;
                Ok(spot.map(placed))
            }
            (None, _) => Ok(None),
        }
    }

    /// Why `entity` cannot go in `parent`'s slot or container `holder`, if it
    /// cannot.
    pub(in crate::game) fn check_holder(
        &self,
        entity: EntityId,
        moving_type: &str,
        parent: EntityId,
        holder: &str,
    ) -> Result<(), EvalError> {
        let game = self.game;
        let parent_type = self
            .world
            .entity(parent)
            .map(|e| e.entity_type.clone())
            .unwrap_or_default();
        let (holds, is_slot) = match (
            game.slot_of(&parent_type, holder),
            game.container_of(&parent_type, holder),
        ) {
            (Some(s), _) => (s.holds.clone(), true),
            (None, Some(c)) => (c.holds.clone(), false),
            (None, None) => {
                return Err(format!("`{holder}` is not a slot or container").into());
            }
        };
        if !game.is_a(moving_type, &holds) {
            return Err(format!("`{holder}` holds {holds} entities, not {moving_type}").into());
        }
        if Eval::new(game, &self.world).closed(parent, holder) {
            return Err(format!(
                "`{holder}` of {} is closed by a status, so nothing can go in",
                self.name_of(parent)
            )
            .into());
        }
        let there = self.world.held(parent, holder).find(|e| e.id != entity);
        if let Some(there) = there.map(|e| e.id).filter(|_| is_slot) {
            return Err(self.slot_taken(parent, holder, there).into());
        }
        if !is_slot {
            self.check_room(entity, parent, holder)?;
        }
        // What it fills as well as the slot it goes in, which only the slot it
        // goes in need hold the type of
        for also in self.spans_of(entity, parent, holder)? {
            if Eval::new(game, &self.world).closed(parent, &also) {
                return Err(format!(
                    "{} fills `{also}` as well as `{holder}`, and `{also}` of {} is closed by a status",
                    self.name_of(entity),
                    self.name_of(parent)
                )
                .into());
            }
            let held = self.world.held(parent, &also).find(|e| e.id != entity);
            if let Some(held) = held {
                return Err(format!(
                    "{} fills `{also}` as well as `{holder}`, and {} `{also}` {}",
                    self.name_of(entity),
                    possessive(&self.name_of(parent)),
                    self.taken_text(parent, &also, held.id)
                )
                .into());
            }
        }
        Ok(())
    }

    /// An event's arguments as the Timeline shows them.
    pub(in crate::game) fn shown_args(&self, args: &BTreeMap<String, Value>) -> Vec<String> {
        let eval = Eval::new(self.game, &self.world);
        args.iter()
            .map(|(k, v)| format!("{k} = {}", eval.read_text(v)))
            .collect()
    }

    pub(in crate::game) fn apply_emit(
        &mut self,
        event: String,
        target: Option<EntityId>,
        args: BTreeMap<String, Value>,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let game = self.game;
        let shown = self.shown_args(&args);
        let id = self.push(
            actor,
            Some(cause),
            target,
            EntryKind::Event {
                event: event.clone(),
                args: shown,
                // Filled in as the run ends, once every pin is known
                origin: None,
            },
        );
        if let Some(message) = game.event(&event).and_then(|e| e.message.as_ref()) {
            let scope = Scope::new().with("trigger", self.trigger_of(&event, target, &args, id));
            self.say(message, &scope, actor, id, target);
        }
        self.queue.push(Pending::Event {
            event,
            target,
            args,
            cause: id,
        });
        Ok(())
    }

    /// Ends the scenario, saying `message`, or with `ending` and its label:
    /// its read-aloud, then its effects, the rewards, before the end, so
    /// what they set off happens (see Endings in docs/dsl/scenarios.md).
    /// Ends the scenario, if an effect asked for it in this tick.
    pub(in crate::game) fn settle_end(&mut self) -> Result<(), Halt> {
        match self.end_asked.take() {
            Some((message, ending, actor, cause)) => {
                self.end_scenario(message, ending, &actor, cause)
            }
            None => Ok(()),
        }
    }

    pub(in crate::game) fn end_scenario(
        &mut self,
        message: Option<Message>,
        ending: Option<String>,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), Halt> {
        let game = self.game;
        let def = match &ending {
            Some(name) => Some(game.ending(name).ok_or_else(|| {
                Halt::Error(crate::eval::EvalError {
                    message: format!("there is no ending `{name}`"),
                    span: None,
                })
            })?),
            None => None,
        };
        let message = message.unwrap_or_else(|| {
            let text = match def {
                Some(d) => format!("The scenario ends: {}.", d.label()),
                None => "The scenario ends.".into(),
            };
            vec![crate::timeline::Segment::Text(text)]
        });
        let id = self.push(
            actor,
            Some(cause),
            None,
            EntryKind::Message {
                message: message.clone(),
            },
        );
        if let Some(def) = def {
            // As it ends: a character is named as it is now, and a part
            // which fails reads `ERROR`, with the error after it
            if let Some(read) = &def.read_aloud {
                self.say(read, &Scope::new(), actor, id, None);
            }
            // What it gives, in words, as its changes may not be logged
            if let Some(rewards) = &def.rewards {
                let eval = Eval::new(self.game, &self.world);
                let message = eval.message_after("Rewards: ", rewards, &Scope::new());
                let errors = eval.take_message_errors();
                let said = self.push(actor, Some(id), None, EntryKind::Message { message });
                self.message_errors(errors, said, None);
            }
            self.run_ending(def, id)?;
        }
        self.push(
            actor,
            Some(id),
            None,
            EntryKind::Lifecycle {
                what: Lifecycle::ScenarioEnded,
            },
        );
        self.world.ended = Some(message);
        self.world.ending = ending;
        // Nothing happens after the end, so no time is needed.
        *self.world.time.request = None;
        Ok(())
    }
}

impl<'g> TickRun<'g> {
    #[allow(clippy::too_many_arguments)] // one for each of the effect's keys
    pub(in crate::game) fn apply_schedule(
        &mut self,
        event: String,
        target: Option<EntityId>,
        after: u64,
        args: BTreeMap<String, Value>,
        key: Option<Value>,
        actor: &Actor,
        cause: u64,
    ) {
        let due = *self.world.time.now + after;
        let shown = self.shown_args(&args);
        let id = self.push(
            actor,
            Some(cause),
            target,
            EntryKind::Scheduled {
                event: event.clone(),
                args: shown,
                due,
            },
        );
        let origin = self.origin_of(id);
        self.world.time.queue.push(Scheduled {
            due,
            event,
            target,
            args,
            cause: id,
            origin,
            key,
        });
    }

    /// Cancels every event waiting with the key, each on the Timeline with
    /// the effect as its cause, and withdraws what was asked of the GM with
    /// it (see `unschedule` in docs/dsl/effects.md). Nothing waiting is nothing to do, so
    /// an event already fired, or cancelled before, is left alone.
    pub(in crate::game) fn apply_unschedule(&mut self, key: &Value, actor: &Actor, cause: u64) {
        let (gone, kept): (Vec<Scheduled>, Vec<Scheduled>) =
            std::mem::take(&mut *self.world.time.queue)
                .into_iter()
                .partition(|s| s.key.as_ref() == Some(key));
        *self.world.time.queue = kept;
        for s in gone {
            self.push(
                actor,
                Some(cause),
                s.target,
                EntryKind::Unscheduled {
                    event: s.event,
                    due: s.due,
                },
            );
        }
        self.withdraw_time(key, actor, cause);
    }

    /// Who changed a roll, e.g. `reaction duck by Uugh`.
    pub(in crate::game) fn change_source(&self, actor: &Actor, source: Option<EntityId>) -> String {
        match source {
            Some(id) => format!(
                "{actor} by {}",
                Eval::new(self.game, &self.world).name_or_error(id)
            ),
            None => actor.to_string(),
        }
    }

    /// Where a change to an attribute lands: the top instance which stores it,
    /// or with none, the entity. An instance which replaces it refuses, as what
    /// it reads as is worked out (see Reading a value in docs/engine/statuses.md).
    pub(in crate::game) fn change_target(
        &self,
        id: EntityId,
        name: &str,
    ) -> Result<Option<EntityId>, EvalError> {
        if !STATUSES_RUN {
            return Ok(None);
        }
        let eval = Eval::new(self.game, &self.world);
        for (instance, def) in eval.instances(id).into_iter().rev() {
            let stores = self.world.entity(instance.id).map(|e| &e.stored);
            if def.keeps(name) && stores.is_some_and(|s| s.contains_key(name)) {
                return Ok(Some(instance.id));
            }
            if def.values.iter().any(|(n, _)| n == name) {
                return Err(format!(
                        "{} is under status `{}`, which replaces `{name}`, so it cannot be changed. Add it to `stores` to give the status its own",
                        eval.name_or_error(id),
                        def.name
                    ).into());
            }
        }
        Ok(None)
    }

    /// What is held where a change to an attribute lands.
    pub(in crate::game) fn held_value(
        &self,
        id: EntityId,
        name: &str,
        target: Option<EntityId>,
    ) -> Option<Value> {
        let holder = target.unwrap_or(id);
        self.world.entity(holder)?.stored.get(name).cloned()
    }
}

impl<'g> TickRun<'g> {
    /// A clock's segments filled, held between none and all of them; as it
    /// fills, `engine.clock_filled` is sent to every entity (see Clocks in
    /// MVP36.md).
    pub(in crate::game) fn set_clock(
        &mut self,
        clock: &str,
        value: Decimal,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let Some(def) = self.game.clock(clock) else {
            return Err(format!("there is no clock `{clock}`").into());
        };
        let segments = match Eval::new(self.game, &self.world).eval(&def.segments, &Scope::new())? {
            Value::Number(n) => n,
            other => {
                return Err(format!(
                    "a clock's `segments` is a number, not {}",
                    other.type_name()
                )
                .into());
            }
        };
        let after = value.max(Decimal::ZERO).min(segments);
        let before = self
            .world
            .clocks
            .get(clock)
            .copied()
            .unwrap_or(Decimal::ZERO);
        self.world.clocks.insert(clock.to_string(), after);
        let entry = self.push(
            actor,
            Some(cause),
            None,
            EntryKind::ClockChanged {
                clock: clock.to_string(),
                before,
                after,
            },
        );
        // A GM's edit sets nothing off, as any edit does (see GM edits in docs/engine/gm.md)
        if before < segments && after >= segments && *actor != Actor::Gm {
            let args = BTreeMap::from([("clock".to_string(), Value::String(clock.to_string()))]);
            self.apply_emit(
                charming_rpg_dsl::model::CLOCK_FILLED.into(),
                None,
                args,
                &Actor::Engine,
                entry,
            )?;
        }
        Ok(())
    }

    pub(in crate::game) fn change_attribute(
        &mut self,
        id: EntityId,
        name: &str,
        target: Option<EntityId>,
        value: Value,
        actor: &Actor,
        cause: u64,
    ) {
        let logged = self
            .world
            .entity(id)
            .and_then(|e| self.game.attribute(&e.entity_type, name))
            .is_some_and(|a| a.logged);
        // Held to its `max` and `min`, read on the entity. A limit which
        // cannot be worked out says so wherever the value is read.
        let (value, held_from) = match value {
            Value::Number(n) => match Eval::new(self.game, &self.world).held(id, name, n) {
                Ok((held, Some(_))) => (Value::Number(held), Some(n)),
                _ => (Value::Number(n), None),
            },
            other => (other, None),
        };
        // A value an instance stores is the instance's own, so the change is
        // to it (see Statuses on the Timeline in docs/engine/statuses.md).
        let holder = target.unwrap_or(id);
        let before = self
            .world
            .entity_mut(holder)
            .and_then(|e| e.stored.insert(name.to_string(), value.clone()))
            .unwrap_or(Value::Null);
        let entry = self.push(
            actor,
            Some(cause),
            Some(holder),
            EntryKind::AttributeChanged {
                attribute: name.to_string(),
                before,
                after: value,
                logged,
                held_from,
            },
        );
        self.last_change.insert(id, entry);
    }
}

/// A change to a roll made outside `apply_all`, where no tick stops: only
/// its error.
fn in_hand(halt: Halt) -> EvalError {
    match halt {
        Halt::Error(e) => e,
        _ => "a roll is changed only in its moment".into(),
    }
}
