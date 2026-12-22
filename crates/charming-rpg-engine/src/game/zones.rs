//! Zones: an area which goes where its bearer goes, and the triggers it
//! fires on those it reaches (see Zones in docs/dsl/maps.md). A zone's triggers are a map's
//! triggers, with `where` and `who` the zone's, so they fire at the same
//! moments, and their `effect`s run in a Pass of their own as a map's do.
//!
//! A zone is carried by an entity of a type with one, or by a status's
//! instance, whose target bears it. Each is known by its carrier, so two
//! auras on one creature are two zones.

use crate::actor::Actor;
use std::collections::{BTreeMap, BTreeSet};

use charming_rpg_dsl::model::{ORIGIN, TriggerOn, ZoneDef, ZoneTriggerDef};

use super::effects::Sharing;
use crate::world::Origin;
use crate::zones::Carrier;

use super::tick::{Halt, TickRun};
use super::triggers::{Firing, TriggerRun, spend_on, spent_for};
use crate::eval::{Eval, EvalError};
use crate::maps::{Spent, is_barrier};
use crate::timeline::{EntryKind, Segment, StatusEnd};
use crate::world::{EntityId, Location, Reminder, Value, ZoneGiven, ZoneSpent};

/// Who each zone reaches now, by its carrier, or why that could not be
/// worked out.
pub(super) type ZonesIn = BTreeMap<EntityId, Result<BTreeSet<EntityId>, EvalError>>;

/// A zone's trigger going off for one it reaches.
struct ZoneMoment {
    carrier: EntityId,
    entity: EntityId,
    cause: u64,
    firing: Firing,
}

impl<'g> TickRun<'g> {
    fn carriers(&self) -> Vec<Carrier<'g>> {
        crate::zones::carriers(self.game, &self.world)
    }

    fn carrier(&self, key: EntityId) -> Option<Carrier<'g>> {
        self.carriers().into_iter().find(|c| c.key == key)
    }

    /// Who each zone reaches now. Nothing is worked out in a game with no
    /// zones.
    pub(super) fn zones_inside(&self) -> ZonesIn {
        let mut out = ZonesIn::new();
        let carriers = self.carriers();
        if carriers.is_empty() {
            return out;
        }
        let eval = Eval::new(self.game, &self.world);
        for c in carriers {
            out.insert(c.key, self.reached(&eval, &c));
        }
        out
    }

    /// Those standing on the bearer's map, in the zone's area, whom `who`
    /// takes in. An area which reads as `null` reaches no one.
    fn reached(&self, eval: &Eval, c: &Carrier) -> Result<BTreeSet<EntityId>, EvalError> {
        let mut found = BTreeSet::new();
        let Some((map, areas)) = crate::zones::cover(eval, c)? else {
            return Ok(found);
        };
        let Some(held) = self.world.maps.get(&map) else {
            return Ok(found);
        };
        let measure = charming_rpg_dsl::geometry::Measure {
            grid: held.def.grid,
            diagonals: self.game.diagonals(),
        };
        let scope = c.scope();
        for e in self
            .world
            .entities
            .iter()
            .filter(|e| !is_barrier(self.game, e))
        {
            let Some(Location::Map {
                map: on,
                at: Some(placed),
            }) = &e.location
            else {
                continue;
            };
            if *on != map || !crate::zones::covers(&areas, &measure, placed.at) {
                continue;
            }
            let each = scope.clone().with("each", Value::Entity(e.id));
            if eval.condition(&c.zone.who, &each)? {
                found.insert(e.id);
            }
        }
        Ok(found)
    }

    /// Fires what a move set off in zones, given who each reached before
    /// it. A zone which was not there before has appeared. Says whether
    /// any `effect` now waits for a Pass.
    pub(super) fn zones_after_moving(
        &mut self,
        before: &ZonesIn,
        after: &ZonesIn,
        moved: &[EntityId],
        walking: bool,
        cause: u64,
        firing: Firing,
    ) -> Result<bool, Halt> {
        let mut waits = false;
        let empty = BTreeSet::new();
        for (carrier, now) in after {
            let now = match now {
                Ok(now) => now,
                Err(e) if firing == Firing::Rules => return Err(e.clone().into()),
                Err(_) => continue,
            };
            let was = match before.get(carrier) {
                Some(Ok(was)) => Some(was),
                Some(Err(_)) => Some(&empty),
                None => None,
            };
            let mut moments: Vec<(TriggerOn, Vec<EntityId>)> = Vec::new();
            match was {
                None => moments.push((TriggerOn::Appear, now.iter().copied().collect())),
                Some(was) => {
                    moments.push((TriggerOn::Leave, was.difference(now).copied().collect()));
                    moments.push((TriggerOn::Enter, now.difference(was).copied().collect()));
                }
            }
            let stepped: Vec<EntityId> =
                now.iter().filter(|e| moved.contains(e)).copied().collect();
            moments.push((TriggerOn::Step, stepped.clone()));
            if !walking {
                moments.push((TriggerOn::Stop, stepped));
            }
            for (on, who) in moments {
                for entity in who {
                    let moment = ZoneMoment {
                        carrier: *carrier,
                        entity,
                        cause,
                        firing,
                    };
                    waits |= self.fire_zone(on, &moment)?;
                }
            }
        }
        Ok(waits)
    }

    /// A walk ended or a turn started or ended: each zone `entity` is in
    /// fires what is on that moment.
    pub(super) fn zones_where(
        &mut self,
        zones: &ZonesIn,
        entity: EntityId,
        on: TriggerOn,
        cause: u64,
    ) -> Result<(), Halt> {
        for (carrier, reached) in zones {
            let reached = reached.as_ref().map_err(|e| Halt::from(e.clone()))?;
            if !reached.contains(&entity) {
                continue;
            }
            let moment = ZoneMoment {
                carrier: *carrier,
                entity,
                cause,
                firing: Firing::Rules,
            };
            self.fire_zone(on, &moment)?;
        }
        Ok(())
    }

    /// A zone started other than by a move, as a status with one started:
    /// whoever it reaches already sees it appear.
    pub(super) fn zone_appeared(&mut self, carrier: EntityId, cause: u64) -> Result<(), Halt> {
        let Some(c) = self.carrier(carrier) else {
            return Ok(());
        };
        let reached = {
            let eval = Eval::new(self.game, &self.world);
            self.reached(&eval, &c)?
        };
        for entity in reached {
            let moment = ZoneMoment {
                carrier,
                entity,
                cause,
                firing: Firing::Rules,
            };
            self.fire_zone(TriggerOn::Appear, &moment)?;
        }
        Ok(())
    }

    /// Fires each of a zone's triggers which is on `on`, in the order
    /// written, if it may fire. Says whether any `effect` now waits.
    fn fire_zone(&mut self, on: TriggerOn, moment: &ZoneMoment) -> Result<bool, Halt> {
        // It may have gone since who it reached was worked out.
        let Some(carrier) = self.carrier(moment.carrier) else {
            return Ok(false);
        };
        let mut waits = false;
        for t in carrier.zone.triggers.iter().filter(|t| t.on.contains(&on)) {
            let name = format!("{}.{}", carrier.declared, t.name);
            waits |= self.fire_zone_trigger(&carrier, t, &name, moment)?;
        }
        Ok(waits)
    }

    fn fire_zone_trigger(
        &mut self,
        carrier: &Carrier,
        t: &ZoneTriggerDef,
        name: &str,
        moment: &ZoneMoment,
    ) -> Result<bool, Halt> {
        let (key, bearer, entity) = (carrier.key, carrier.bearer, moment.entity);
        if moment.firing == Firing::NotesOnly && t.remind.is_none() {
            return Ok(false);
        }
        let turn = self.turn_running();
        let spent = self
            .world
            .zone_spent
            .iter()
            .find(|z| z.carrier == key && z.trigger == t.name);
        if spent.is_some_and(|z| spent_for(&z.spent, t.repeat, entity, turn)) {
            return Ok(false);
        }
        let trigger = Value::Object(BTreeMap::from([
            ("entity".to_string(), Value::Entity(entity)),
            ("target".to_string(), Value::Entity(entity)),
            ("action".to_string(), Value::Null),
            // What set it off, e.g. the walker's move
            (ORIGIN.to_string(), self.origin_value(moment.cause)),
        ]));
        let scope = carrier.scope().with("trigger", trigger);
        let notes_only = t.effects.is_empty() && !t.stop;
        if let Some(when) = &t.when {
            let passes = Eval::new(self.game, &self.world).condition(when, &scope);
            match passes {
                Ok(true) => {}
                Ok(false) => return Ok(false),
                // A trigger with only a note must never change a result, as
                // a map's (see Maps in docs/engine/maps.md).
                Err(e) if notes_only => {
                    let fired = self.zone_fired(bearer, entity, name, moment);
                    let note = format!("{name} could not be worked out: {}", e.message);
                    self.zone_note(bearer, entity, name, note, fired);
                    return Ok(false);
                }
                // A move by the GM cannot fail for this.
                Err(_) if moment.firing == Firing::NotesOnly => return Ok(false),
                Err(e) => return Err(e.into()),
            }
        }
        if moment.firing == Firing::Rules || notes_only {
            self.spend_zone(key, t, entity, turn);
        }
        let fired = self.zone_fired(bearer, entity, name, moment);
        if let Some(remind) = &t.remind {
            let text = Eval::new(self.game, &self.world).text(remind, &scope);
            let note = match text {
                Ok(note) => note,
                Err(e) => format!("{name} could not be worked out: {}", e.message),
            };
            self.zone_note(bearer, entity, name, note, fired);
        }
        if moment.firing == Firing::NotesOnly {
            return Ok(false);
        }
        if t.stop && self.hold(entity) {
            let actor = Actor::Zone(name.to_string());
            match &t.message {
                Some(m) => {
                    self.say(m, &scope, &actor, moment.cause, Some(entity));
                }
                None => {
                    let message = vec![
                        Segment::Entity(entity),
                        Segment::Text(" stops.".to_string()),
                    ];
                    self.push(
                        &actor,
                        Some(moment.cause),
                        Some(entity),
                        EntryKind::Message { message },
                    );
                }
            }
        }
        if t.effects.is_empty() {
            return Ok(false);
        }
        // Its effects act for whoever uses the zone (rule 4 of Origins in docs/engine/timeline.md),
        // caused by its firing.
        let acts_for = self.zone_acts_for(carrier, moment.cause);
        self.pin(fired, acts_for);
        self.queue.push(super::tick::Pending::Trigger(TriggerRun {
            effects: t.effects.clone(),
            scope,
            actor: Actor::Zone(name.to_string()),
            cause: fired,
        }));
        Ok(true)
    }

    /// What a zone does acts for: the act `cause` led to, if it was by its
    /// bearer or what holds it, or else what made the zone, the status's
    /// instance or the entity bearing it (rule 4 of Origins in docs/engine/timeline.md).
    fn zone_acts_for(&self, carrier: &Carrier, cause: u64) -> Option<Origin> {
        let made_by = self.world.origins.get(&carrier.key).cloned();
        let woken_by = self.origin_of(cause);
        self.lasting_acts_for(carrier.bearer, made_by, woken_by)
    }

    fn spend_zone(&mut self, carrier: EntityId, t: &ZoneTriggerDef, entity: EntityId, turn: bool) {
        let spent = &mut self.world.zone_spent;
        let at = spent
            .iter()
            .position(|z| z.carrier == carrier && z.trigger == t.name);
        let at = at.unwrap_or_else(|| {
            spent.push(ZoneSpent {
                carrier,
                trigger: t.name.clone(),
                repeat: t.repeat,
                spent: Spent::default(),
            });
            spent.len() - 1
        });
        spend_on(&mut spent[at].spent, t.repeat, entity, turn);
    }

    /// A note for the GM, where whoever set the zone off stands.
    /// Records that a zone's trigger fired on `entity`, the cause of what it
    /// does.
    fn zone_fired(
        &mut self,
        bearer: EntityId,
        entity: EntityId,
        name: &str,
        moment: &ZoneMoment,
    ) -> u64 {
        self.push(
            &Actor::Zone(name.to_string()),
            Some(moment.cause),
            Some(entity),
            EntryKind::ZoneFired {
                bearer,
                name: name.to_string(),
            },
        )
    }

    fn zone_note(
        &mut self,
        bearer: EntityId,
        entity: EntityId,
        name: &str,
        note: String,
        fired: u64,
    ) {
        let title = format!("{} is in {name}.", self.name_of(entity));
        let at = self.world.position(entity);
        let map = self.world.map_of(self.game, bearer);
        self.leave_note(
            Reminder {
                id: 0,
                entity: Some(entity),
                map,
                at: at.map(crate::map_view::At),
                tick: *self.world.tick,
                title,
                when: self.time_now(),
                trigger: None,
                note,
                command: None,
            },
            Some(fired),
        );
    }

    /// Gives a zone's `status` to each one it reaches who has not had it
    /// from this zone since they came in, and ends what it gave to those it
    /// no longer reaches, or whose zone has gone (see Zones in docs/dsl/maps.md). Run at the
    /// end of each Pass, so a walk's next step already has it. An instance
    /// which ended by itself is not given again while they stay.
    pub(super) fn settle_zone_statuses(&mut self, cause: u64) -> Result<(), Halt> {
        let game = self.game;
        let gives = |z: &Option<ZoneDef>| z.as_ref().is_some_and(|z| z.status.is_some());
        let any = game.entity_types.iter().any(|t| gives(&t.zone))
            || game.statuses.iter().any(|s| gives(&s.zone));
        if !any && self.world.zone_given.is_empty() {
            return Ok(());
        }
        let zones = self.zones_inside();
        let reaches = |carrier: EntityId, entity: EntityId| matches!(zones.get(&carrier), Some(Ok(set)) if set.contains(&entity));
        let mut ending = Vec::new();
        self.world.zone_given.retain(|g| {
            let stays = reaches(g.carrier, g.entity);
            if !stays {
                ending.extend(g.instance);
            }
            stays
        });
        for instance in ending {
            if self.world.instances.iter().any(|i| i.id == instance) {
                self.finish_instance(instance, StatusEnd::Left, &Actor::Engine, cause)?;
            }
        }
        for c in self.carriers() {
            let Some(status) = &c.zone.status else {
                continue;
            };
            let reached = match zones.get(&c.key) {
                Some(Ok(set)) => set.clone(),
                Some(Err(e)) => return Err(e.clone().into()),
                None => continue,
            };
            for entity in reached {
                let had = (self.world.zone_given.iter())
                    .any(|g| g.carrier == c.key && g.entity == entity);
                if had {
                    continue;
                }
                let sharing = Sharing {
                    lasts: None,
                    source: Some(c.source()),
                    use_id: None,
                    sustain: None,
                    ends: Vec::new(),
                    params: None,
                };
                let actor = Actor::Zone(c.declared.to_string());
                let entry =
                    self.begin_status(status, entity, &sharing, &actor, cause, c.zone.span)?;
                let instance = entry.and_then(|entry| {
                    self.written
                        .entries
                        .iter()
                        .rev()
                        .find(|e| e.id == entry)
                        .and_then(|e| match &e.kind {
                            EntryKind::StatusStarted { instance, .. } => Some(*instance),
                            _ => None,
                        })
                });
                // It acts for whoever uses the zone, as its triggers do.
                if let Some(instance) = instance {
                    match self.zone_acts_for(&c, cause) {
                        Some(origin) => self.world.origins.insert(instance, origin),
                        None => self.world.origins.remove(&instance),
                    };
                }
                self.world.zone_given.push(ZoneGiven {
                    carrier: c.key,
                    entity,
                    instance,
                });
            }
        }
        Ok(())
    }
}
