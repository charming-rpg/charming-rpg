//! Triggers: watching a map, and doing something when something happens on it
//! (see Triggers in docs/engine/maps.md). A note for the GM changes nothing, so it is
//! written where it happens, with no Pass, and whatever else a tick does comes
//! out the same with it or without it. A `stop` ends the walk at that step.
//! Only a trigger's `effect`s run as a rule does, in a Pass of their own.

use crate::actor::Actor;
use crate::words::possessive;
use std::collections::{BTreeMap, BTreeSet};

use charming_rpg_dsl::chosen;
use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::expr::{Expr, ExprKind};
use charming_rpg_dsl::geometry::{Area, Measure, Point};
use charming_rpg_dsl::model::{
    BlockKind, Coverage, EffectDef, FogMode, GameDefinition, MAX_TRIGGERS, ORIGIN, TriggerDef,
    TriggerOn, TriggerRepeat, TriggerWhere,
};

use super::tick::{Halt, TickRun};
use crate::eval::{Eval, EvalError, Scope};
use crate::maps::{self, Map, Spent, is_barrier, lattice_cell};
use crate::sight::Field;
use crate::timeline::{EntryKind, Segment};
use crate::world::{
    EntityId, Location, NewTrigger, Origin, Reminder, TriggerChange, TriggerDoes, TriggerWho, Value,
};

/// What `TriggerChange::Set` changes of a trigger: each field, if it is given.
struct TriggerEdit {
    enabled: Option<bool>,
    remind: Option<String>,
    stop: Option<bool>,
    label: Option<String>,
    who: Option<TriggerWho>,
    on: Option<String>,
    repeat: Option<String>,
    does: Option<Option<TriggerDoes>>,
}

/// Who stands within reach of each trigger, by map and trigger, and of each
/// zone, by its bearer, or why that could not be worked out.
#[derive(Debug, Default)]
pub(super) struct Inside {
    triggers: BTreeMap<(EntityId, u64), Result<BTreeSet<EntityId>, EvalError>>,
    zones: super::zones::ZonesIn,
}

impl Inside {
    fn is_empty(&self) -> bool {
        self.triggers.is_empty() && self.zones.is_empty()
    }
}

/// `effect`s waiting for a Pass.
pub(super) struct TriggerRun {
    pub(super) effects: Vec<EffectDef>,
    pub(super) scope: Scope,
    pub(super) actor: Actor,
    pub(super) cause: u64,
}

/// What a firing may do. A move which is not by the rules gets a note and
/// nothing else (see Reminders change nothing in docs/engine/maps.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Firing {
    Rules,
    NotesOnly,
}

/// What set a trigger off.
struct Moment<'a> {
    entity: EntityId,
    action: Option<&'a str>,
    cause: u64,
    firing: Firing,
}

/// The part of a map a trigger watches, for now.
enum Reach {
    Cover(Coverage),
}

impl Reach {
    fn holds(&self, measure: &Measure, p: Point) -> bool {
        let Reach::Cover(cover) = self;
        maps::covers(cover, measure, p)
    }
}

/// Where a trigger reaches now. `None` if it has no `where`, what it
/// follows is not on the map, or its area is `null`, which takes in nothing
/// as in a selector. An area which cannot be worked out is a mistake.
fn reach_of(
    eval: &Eval,
    map: EntityId,
    held: &Map,
    t: &TriggerDef,
) -> Result<Option<Reach>, EvalError> {
    let grid = held.def.grid;
    let Some(place) = &t.place else {
        return Ok(None);
    };
    let cover = match place {
        TriggerWhere::Region(name) => {
            let Some(region) = held.def.regions.iter().find(|r| r.name == *name) else {
                return Ok(None);
            };
            region.covers.clone()
        }
        TriggerWhere::Cells(cells) => {
            Coverage::Cells(cells.iter().map(|c| lattice_cell(grid, *c)).collect())
        }
        TriggerWhere::Around { entity, range } => {
            let Some(centre) = eval.world.position(EntityId(*entity)) else {
                return Ok(None);
            };
            Coverage::Area(Area::Circle {
                centre,
                radius: *range,
            })
        }
        TriggerWhere::Area(e) => match eval.eval(e, &Scope::of_self(Some(map)))? {
            Value::Area(area) => Coverage::Area(area),
            Value::Null => return Ok(None),
            other => {
                return Err(EvalError::new(
                    e.span,
                    format!("`where` must be an area, but this is {}", other.type_name()),
                ));
            }
        },
    };
    Ok(Some(Reach::Cover(cover)))
}

/// The cells a trigger reaches now, for the GM's overlay. None for one whose
/// `where` cannot be worked out, which says so where it would fire.
pub(crate) fn cells_of(eval: &Eval, map: EntityId, held: &Map, t: &TriggerDef) -> Vec<Point> {
    let Ok(Some(reach)) = reach_of(eval, map, held, t) else {
        return Vec::new();
    };
    let measure = Measure {
        grid: held.def.grid,
        diagonals: eval.game.diagonals(),
    };
    let cells = held.def.grid.cells().into_iter();
    cells.filter(|c| reach.holds(&measure, *c)).collect()
}

/// The cells where `mover` arriving would set off a trigger of `map` which
/// does something (an `effect`), so that an `entry` taken does not put it
/// down on one: a trigger which sends it on, or back, as a door does. Only
/// `"enter"`, which is on, not spent for it, and holds for it as `who`.
/// A `who` which cannot be worked out counts as holding. The entry's own
/// cell is the author's, and is not looked at.
pub(crate) fn cells_it_would_set_off(eval: &Eval, map: EntityId, mover: EntityId) -> Vec<Point> {
    let Some(held) = eval.world.maps.get(&map) else {
        return Vec::new();
    };
    let mut cells = Vec::new();
    for t in &held.def.triggers {
        let for_mover = match (t.who_entity, &t.who) {
            (Some(one), _) => one == mover.0,
            (None, Some(who)) => {
                let each = Scope::of_self(Some(map)).with("each", Value::Entity(mover));
                eval.condition(who, &each).unwrap_or(true)
            }
            (None, None) => eval.world.played().contains(&mover),
        };
        if t.enabled
            && t.on == TriggerOn::Enter
            && !t.effects.is_empty()
            && for_mover
            && !is_spent(held, t, mover, false)
        {
            cells.extend(cells_of(eval, map, held, t));
        }
    }
    cells
}

/// Whether what a trigger watches can come to someone who stands still.
fn follows(t: &TriggerDef) -> bool {
    matches!(
        t.place,
        Some(TriggerWhere::Area(_) | TriggerWhere::Around { .. })
    )
}

fn is_spent(held: &Map, t: &TriggerDef, entity: EntityId, turn: bool) -> bool {
    held.spent
        .get(&t.name)
        .is_some_and(|spent| spent_for(spent, t.repeat, entity, turn))
}

/// Whether what a trigger has fired for stops it firing for `entity`.
/// `turn` is whether a turn is running, without which `"each_turn"` is
/// `"each"`.
pub(super) fn spent_for(
    spent: &Spent,
    repeat: TriggerRepeat,
    entity: EntityId,
    turn: bool,
) -> bool {
    match repeat {
        TriggerRepeat::Once => spent.all,
        TriggerRepeat::Each => false,
        TriggerRepeat::EachEntity => spent.entities.contains(&entity),
        TriggerRepeat::EachTurn => turn && spent.entities.contains(&entity),
    }
}

/// Marks a trigger as having fired for `entity`.
pub(super) fn spend_on(spent: &mut Spent, repeat: TriggerRepeat, entity: EntityId, turn: bool) {
    match repeat {
        TriggerRepeat::Once => spent.all = true,
        TriggerRepeat::Each => {}
        TriggerRepeat::EachEntity => {
            spent.entities.insert(entity);
        }
        TriggerRepeat::EachTurn if turn => {
            spent.entities.insert(entity);
        }
        TriggerRepeat::EachTurn => {}
    }
}

/// Whether a trigger is spent for everyone.
pub(crate) fn spent_for_all(held: &Map, t: &TriggerDef) -> bool {
    matches!(t.repeat, TriggerRepeat::Once) && held.spent.get(&t.name).is_some_and(|s| s.all)
}

/// A trigger as the GM reads it: its label, or, if it has none, what it
/// belongs to or its name in words, never the program's id.
fn trigger_words(game: &GameDefinition, t: &TriggerDef) -> String {
    name_in_words(game, t)
}

/// A trigger as a GM reads it: its label, or else, for one which starts an
/// encounter, "Ovin's sermon starts" from the encounter's own label, or
/// else its name in words, "Into the culvert" for `into_the_culvert`, never
/// the id as it is written (one made before the page gave triggers labels
/// has none, and its key, made from a name with an apostrophe, reads badly).
pub(crate) fn name_in_words(game: &GameDefinition, t: &TriggerDef) -> String {
    known_name(game, t).unwrap_or_else(|| words_of(&t.name))
}

/// What a trigger is called by its label, or by the encounter it starts.
fn known_name(game: &GameDefinition, t: &TriggerDef) -> Option<String> {
    if let Some(label) = &t.label {
        return Some(label.clone());
    }
    if let Some(Some(chosen::Does::Encounter(key))) = chosen::Does::of(&t.effects)
        && let Some(label) = game
            .encounters
            .iter()
            .find(|e| e.name == key)
            .and_then(|e| e.label.as_ref())
    {
        return Some(format!("{label} starts"));
    }
    None
}

fn words_of(name: &str) -> String {
    let spaced = name.replace('_', " ");
    let mut chars = spaced.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => spaced,
    }
}

fn title_of(
    game: &GameDefinition,
    t: &TriggerDef,
    name: &str,
    action: Option<&str>,
    target: &str,
) -> String {
    // A trigger written in the text may have no label, and is named in words,
    // `altar_bell` as "altar bell", never as the id is written
    let place = &known_name(game, t).unwrap_or_else(|| t.name.replace('_', " "));
    match t.on {
        _ if t.stop => format!("{name} stopped: {place}."),
        TriggerOn::Enter => format!("{name} reached {place}."),
        TriggerOn::Leave => format!("{name} left {place}."),
        TriggerOn::Stop => format!("{name} stopped at {place}."),
        TriggerOn::Step => format!("{name} is on {place}."),
        TriggerOn::Turn => format!("{} turn started at {place}.", possessive(name)),
        TriggerOn::TurnEnd => format!("{} turn ended at {place}.", possessive(name)),
        TriggerOn::Appear => format!("{place} appeared on {name}."),
        TriggerOn::Sees => format!("{name} sees {target}."),
        TriggerOn::Action => format!("{name} did {}: {place}.", action.unwrap_or("something")),
    }
}

impl TickRun<'_> {
    fn scope_of(&self, map: EntityId, moment: &Moment) -> Scope {
        let entity = Value::Entity(moment.entity);
        let action = moment
            .action
            .map_or(Value::Null, |a| Value::block(BlockKind::Action, a));
        let trigger = Value::Object(BTreeMap::from([
            ("entity".to_string(), entity.clone()),
            ("target".to_string(), entity),
            ("action".to_string(), action),
            // What set it off, e.g. the walker's move (rule 7 of Origins in docs/engine/timeline.md)
            (ORIGIN.to_string(), self.origin_value(moment.cause)),
        ]));
        Scope::of_self(Some(map)).with("trigger", trigger)
    }

    /// Who stands within reach of each trigger: of `movers`, and of everyone
    /// for one which follows something. Nothing is worked out for a world
    /// with no triggers on a place.
    pub(super) fn inside(&self, movers: &[EntityId]) -> Inside {
        let mut out = Inside {
            zones: self.zones_inside(),
            ..Inside::default()
        };
        let watched = |held: &&Map| held.def.triggers.iter().any(|t| t.place.is_some());
        if !self.world.maps.values().any(|m| watched(&m)) {
            return out;
        }
        let eval = Eval::new(self.game, &self.world);
        for (map, held) in &self.world.maps {
            if !watched(&held) {
                continue;
            }
            let measure = Measure {
                grid: held.def.grid,
                diagonals: self.game.diagonals(),
            };
            let standing: Vec<(EntityId, Point)> = self
                .world
                .entities
                .iter()
                .filter(|e| !is_barrier(self.game, e))
                .filter_map(|e| match &e.location {
                    Some(Location::Map {
                        map: on,
                        at: Some(placed),
                    }) if on == map => Some((e.id, placed.at)),
                    _ => None,
                })
                .collect();
            for t in held.def.triggers.iter().filter(|t| t.enabled) {
                let reach = match reach_of(&eval, *map, held, t) {
                    Ok(Some(reach)) => reach,
                    Ok(None) => continue,
                    Err(e) => {
                        out.triggers.insert((*map, t.id), Err(e));
                        continue;
                    }
                };
                let everyone = follows(t);
                let found = standing
                    .iter()
                    .filter(|(id, _)| everyone || movers.contains(id))
                    .filter(|(_, at)| reach.holds(&measure, *at))
                    .map(|(id, _)| *id)
                    .collect();
                out.triggers.insert((*map, t.id), Ok(found));
            }
        }
        out
    }

    /// The triggers of the maps in `inside`, in order.
    fn watching(&self, ons: &[TriggerOn]) -> Vec<(EntityId, TriggerDef)> {
        let maps = self.world.maps.iter();
        maps.flat_map(|(map, held)| {
            let on = held.def.triggers.iter();
            on.filter(|t| t.enabled && ons.contains(&t.on))
                .map(|t| (*map, t.clone()))
        })
        .collect()
    }

    /// Fires what a move set off, after it, given who was inside before it.
    /// Says whether any `effect` now waits for a Pass.
    pub(super) fn after_moving(
        &mut self,
        before: &Inside,
        moved: &[EntityId],
        cause: u64,
        firing: Firing,
    ) -> Result<bool, Halt> {
        let walking =
            firing == Firing::Rules && self.walking.walks.iter().any(|w| moved.contains(&w.who()));
        let mut ons = vec![TriggerOn::Enter, TriggerOn::Leave, TriggerOn::Step];
        if !walking {
            ons.push(TriggerOn::Stop);
        }
        let after = self.inside(moved);
        if before.is_empty() && after.is_empty() {
            return Ok(false);
        }
        let empty = BTreeSet::new();
        let mut waits = false;
        for (map, t) in self.watching(&ons) {
            let key = (map, t.id);
            let unworkable = [before.triggers.get(&key), after.triggers.get(&key)]
                .into_iter()
                .flatten()
                .find_map(|r| r.as_ref().err());
            if let Some(e) = unworkable {
                // Nobody can say who is within reach, so each who moved on
                // its map meets the mistake, as with a `who` which fails.
                for entity in self.on_map(moved, map) {
                    let moment = Moment {
                        entity,
                        action: None,
                        cause,
                        firing,
                    };
                    waits |= self.fire(map, &t, &moment, Some(e))?;
                }
                continue;
            }
            let was = before.triggers.get(&key).and_then(|r| r.as_ref().ok());
            let now = after.triggers.get(&key).and_then(|r| r.as_ref().ok());
            let (was, now) = (was.unwrap_or(&empty), now.unwrap_or(&empty));
            let who: Vec<EntityId> = match t.on {
                TriggerOn::Enter => now.difference(was).copied().collect(),
                TriggerOn::Leave => was.difference(now).copied().collect(),
                _ => now.iter().filter(|e| moved.contains(e)).copied().collect(),
            };
            for entity in who {
                let moment = Moment {
                    entity,
                    action: None,
                    cause,
                    firing,
                };
                waits |= self.fire(map, &t, &moment, None)?;
            }
        }
        // Then zones, which go where their bearers go (see Zones in docs/dsl/maps.md).
        waits |=
            self.zones_after_moving(&before.zones, &after.zones, moved, walking, cause, firing)?;
        Ok(waits)
    }

    /// Of `entities`, those on `map`, in order.
    fn on_map(&self, entities: &[EntityId], map: EntityId) -> Vec<EntityId> {
        let on = |e: &&EntityId| self.world.map_of(self.game, **e) == Some(map);
        entities.iter().filter(on).copied().collect()
    }

    /// A walk ended, so `"stop"` looks at where it did.
    pub(super) fn walk_ended(&mut self, entity: EntityId, cause: u64) -> Result<(), Halt> {
        self.fired_where(entity, TriggerOn::Stop, cause)
    }

    /// A turn started, so `"turn"` looks at where it did.
    pub(super) fn turn_started(&mut self, entity: EntityId, cause: u64) -> Result<(), Halt> {
        self.fired_where(entity, TriggerOn::Turn, cause)
    }

    fn fired_where(&mut self, entity: EntityId, on: TriggerOn, cause: u64) -> Result<(), Halt> {
        let inside = self.inside(&[entity]);
        for (map, t) in self.watching(&[on]) {
            let moment = Moment {
                entity,
                action: None,
                cause,
                firing: Firing::Rules,
            };
            match inside.triggers.get(&(map, t.id)) {
                Some(Ok(i)) if i.contains(&entity) => {
                    self.fire(map, &t, &moment, None)?;
                }
                Some(Err(e)) if !self.on_map(&[entity], map).is_empty() => {
                    self.fire(map, &t, &moment, Some(e))?;
                }
                _ => {}
            }
        }
        self.zones_where(&inside.zones, entity, on, cause)
    }

    /// An action was taken: `"action"` looks at what, by whom and on what.
    pub(super) fn action_taken(
        &mut self,
        action: &str,
        inputs: &BTreeMap<String, Value>,
        actor: Option<EntityId>,
        cause: u64,
    ) -> Result<(), Halt> {
        let Some(actor) = actor else {
            return Ok(());
        };
        let targets: Vec<EntityId> = inputs
            .values()
            .filter_map(|v| match v {
                Value::Entity(id) => Some(*id),
                _ => None,
            })
            .collect();
        let inside = self.inside(&[actor]);
        for (map, t) in self.watching(&[TriggerOn::Action]) {
            let said = t.action.as_deref().is_none_or(|a| a == action);
            let on_it = self.target_of(&t).is_none_or(|e| targets.contains(&e));
            let reach = inside.triggers.get(&(map, t.id));
            if let Some(Err(e)) = reach {
                if said && on_it && !self.on_map(&[actor], map).is_empty() {
                    let moment = Moment {
                        entity: actor,
                        action: Some(action),
                        cause,
                        firing: Firing::Rules,
                    };
                    self.fire(map, &t, &moment, Some(e))?;
                }
                continue;
            }
            let from_there = t.place.is_none()
                || reach.is_some_and(|i| i.as_ref().is_ok_and(|i| i.contains(&actor)));
            let here = t.place.is_some()
                || self.world.map_of(self.game, actor) == Some(map)
                || targets
                    .iter()
                    .any(|e| self.world.map_of(self.game, *e) == Some(map));
            if said && on_it && from_there && here {
                let moment = Moment {
                    entity: actor,
                    action: Some(action),
                    cause,
                    firing: Firing::Rules,
                };
                self.fire(map, &t, &moment, None)?;
            }
        }
        Ok(())
    }

    fn target_of(&self, t: &TriggerDef) -> Option<EntityId> {
        t.target_entity.map(EntityId).or_else(|| {
            let key = t.target.as_deref()?;
            Some(self.world.by_key(key)?.id)
        })
    }

    /// `"sees"`, once a tick has settled, as sight is worked out then. Its
    /// `effect`s come in a following Pass of the tick.
    pub(super) fn after_settling(&mut self, cause: u64, firing: Firing) -> Result<(), Halt> {
        // Each round adds to what has been seen, so this ends.
        for _ in 0..super::PASS_LIMIT {
            self.seen_now(cause, firing)?;
            if self.queue.is_empty() {
                break;
            }
            self.process()?;
        }
        Ok(())
    }

    fn seen_now(&mut self, cause: u64, firing: Firing) -> Result<(), Halt> {
        for (map, t) in self.watching(&[TriggerOn::Sees]) {
            let Some(target) = self.target_of(&t) else {
                continue;
            };
            let sighted = self.world.maps.get(&map).map(|m| m.def.fog);
            if sighted != Some(FogMode::Sight) {
                continue;
            }
            let mut seats = self.world.played();
            seats.retain(|id| self.world.map_of(self.game, *id) == Some(map));
            let mut now = BTreeSet::new();
            {
                let eval = Eval::new(self.game, &self.world);
                let Some(field) = Field::new(&eval, map)? else {
                    continue;
                };
                for seat in seats {
                    if field.perceives(seat, target, None)? {
                        now.insert(seat);
                    }
                }
            }
            let was = self
                .world
                .maps
                .get_mut(&map)
                .map(|held| {
                    let spent = held.spent.entry(t.name.clone()).or_default();
                    std::mem::replace(&mut spent.seeing, now.clone())
                })
                .unwrap_or_default();
            for entity in now.difference(&was) {
                let moment = Moment {
                    entity: *entity,
                    action: None,
                    cause,
                    firing,
                };
                self.fire(map, &t, &moment, None)?;
            }
        }
        Ok(())
    }

    fn who_and_when(
        &self,
        t: &TriggerDef,
        entity: EntityId,
        scope: &Scope,
    ) -> Result<bool, EvalError> {
        let eval = Eval::new(self.game, &self.world);
        let who = match (t.who_entity, &t.who) {
            (Some(one), _) => one == entity.0,
            (None, Some(who)) => {
                let each = scope.clone().with("each", Value::Entity(entity));
                eval.condition(who, &each)?
            }
            (None, None) => self.world.played().contains(&entity),
        };
        Ok(who
            && match &t.when {
                Some(when) => eval.condition(when, scope)?,
                None => true,
            })
    }

    /// Fires a trigger, if it may fire. Says whether its `effect`s now wait.
    /// `unreached` is why its `where` could not be worked out, if it could
    /// not: then whether it fires cannot be known.
    fn fire(
        &mut self,
        map: EntityId,
        t: &TriggerDef,
        moment: &Moment,
        unreached: Option<&EvalError>,
    ) -> Result<bool, Halt> {
        let entity = moment.entity;
        let notes_only = t.effects.is_empty() && !t.stop;
        let Some(held) = self.world.maps.get(&map) else {
            return Ok(false);
        };
        let turn = self.turn_running();
        if is_spent(held, t, entity, turn)
            || (moment.firing == Firing::NotesOnly && t.remind.is_none() && notes_only)
        {
            return Ok(false);
        }
        let scope = self.scope_of(map, moment);
        let worked_out = match unreached {
            Some(e) => Err(e.clone()),
            None => self.who_and_when(t, entity, &scope),
        };
        let passes = match worked_out {
            Ok(passes) => passes,
            // A trigger with only a note must never change a result.
            Err(e) if notes_only => {
                let note = format!("{} could not be worked out: {}", t.name, e.message);
                self.note(map, t, moment, note);
                return Ok(false);
            }
            // A move by the GM cannot fail for this.
            Err(_) if moment.firing == Firing::NotesOnly => return Ok(false),
            Err(e) => return Err(e.into()),
        };
        if !passes {
            return Ok(false);
        }
        // A GM's drag or a free move sets off no `stop` or `effect`: a
        // trigger with no note of its own says so, so the GM can run what
        // it would have done.
        if moment.firing == Firing::NotesOnly && t.remind.is_none() {
            let note = format!(
                "{} was not set off, as this move sets nothing off: what it does has not happened. To walk them in as the rules do, drag them there and choose to walk, or take their walking action under Act for them.",
                trigger_words(self.game, t)
            );
            self.note(map, t, moment, note);
            return Ok(false);
        }
        if moment.firing == Firing::Rules || notes_only {
            self.spend(map, t, entity);
        }
        let fired = if let Some(remind) = &t.remind {
            let text = Eval::new(self.game, &self.world).text(remind, &scope);
            let note = match text {
                Ok(note) => note,
                Err(e) => format!("{} could not be worked out: {}", t.name, e.message),
            };
            self.note(map, t, moment, note)
        } else {
            self.fired(map, t, moment)
        };
        if moment.firing == Firing::NotesOnly {
            return Ok(false);
        }
        if t.stop {
            self.hold_walk(t, entity, &scope, moment.cause);
        }
        if t.effects.is_empty() {
            return Ok(false);
        }
        // A map's trigger is an act of its own, with no actor, the cause of
        // what its effects do: a dart trap's damage is nobody's (rule 7 of
        // Origins in docs/engine/timeline.md).
        let own = Origin {
            id: fired,
            kind: "trigger".to_string(),
            actor: None,
            action: None,
            source: None,
        };
        self.pin(fired, Some(own));
        self.queue.push(super::tick::Pending::Trigger(TriggerRun {
            effects: t.effects.clone(),
            scope,
            actor: Actor::Trigger(t.name.to_string()),
            cause: fired,
        }));
        Ok(true)
    }

    /// Ends the walk at this step, if it had further to go.
    fn hold_walk(&mut self, t: &TriggerDef, entity: EntityId, scope: &Scope, cause: u64) {
        if !self.hold(entity) {
            return;
        }
        let actor = Actor::Trigger(t.name.to_string());
        if let Some(m) = &t.message {
            self.say(m, scope, &actor, cause, Some(entity));
            return;
        }
        let message = vec![
            Segment::Entity(entity),
            Segment::Text(" stops.".to_string()),
        ];
        self.push(
            &actor,
            Some(cause),
            Some(entity),
            EntryKind::Message { message },
        );
    }

    fn spend(&mut self, map: EntityId, t: &TriggerDef, entity: EntityId) {
        let Some(held) = self.world.maps.get_mut(&map) else {
            return;
        };
        let turn = self
            .world
            .time
            .turns
            .as_ref()
            .is_some_and(|t| t.current < t.slots.len());
        let spent = held.spent.entry(t.name.clone()).or_default();
        spend_on(spent, t.repeat, entity, turn);
    }

    /// Whether a turn is running: a slot's, in an Encounter.
    pub(super) fn turn_running(&self) -> bool {
        let turns = self.world.time.turns.as_ref();
        turns.is_some_and(|t| t.current < t.slots.len())
    }

    /// A turn is starting, so what fired once a turn may fire again: on
    /// every map, and in every zone.
    pub(super) fn new_turn_counts(&mut self) {
        for held in self.world.maps.values_mut() {
            for t in &held.def.triggers {
                if t.repeat == TriggerRepeat::EachTurn
                    && let Some(spent) = held.spent.get_mut(&t.name)
                {
                    spent.entities.clear();
                }
            }
        }
        for z in &mut self.world.zone_spent {
            if z.repeat == TriggerRepeat::EachTurn {
                z.spent.entities.clear();
            }
        }
    }

    /// A turn ended, so `"turn_end"` looks at where it did.
    pub(super) fn turn_ended(&mut self, entity: EntityId, cause: u64) -> Result<(), Halt> {
        self.fired_where(entity, TriggerOn::TurnEnd, cause)
    }

    fn fired(&mut self, map: EntityId, t: &TriggerDef, moment: &Moment) -> u64 {
        let actor = Actor::Trigger(t.name.to_string());
        self.push(
            &actor,
            Some(moment.cause),
            Some(moment.entity),
            EntryKind::TriggerFired {
                map,
                trigger: t.id,
                name: t.name.clone(),
            },
        )
    }

    /// Records a firing and its note, for the GM alone, and gives the
    /// firing.
    fn note(&mut self, map: EntityId, t: &TriggerDef, moment: &Moment, note: String) -> u64 {
        let fired = self.fired(map, t, moment);
        let name = self.name_of(moment.entity);
        let target = self.target_of(t).map(|e| self.name_of(e));
        let title = title_of(
            self.game,
            t,
            &name,
            moment.action,
            target.as_deref().unwrap_or(""),
        );
        let at = self.world.position(moment.entity);
        self.leave_note(
            Reminder {
                id: 0,
                entity: Some(moment.entity),
                map: Some(map),
                at: at.map(crate::map_view::At),
                tick: *self.world.tick,
                title,
                when: self.time_now(),
                trigger: Some(t.id),
                note,
                command: None,
            },
            Some(fired),
        );
        fired
    }

    /// Game Time as a reminder says it: `Round 4` where the game's time has
    /// no larger unit, and otherwise as the header says how long a world has
    /// been going, e.g. `1 day and 2 watches in`, as the smallest unit alone
    /// would be "Round 4366". None before any has passed, where "Round 0"
    /// would be read as a fight's.
    pub(super) fn time_now(&self) -> Option<String> {
        let now = *self.world.time.now;
        if now == 0 {
            return None;
        }
        let time = self.game.system.time.as_ref()?;
        if !time.larger.is_empty() {
            return Some(format!(
                "{} in",
                crate::words::time_said(self.game, now, true, 2)
            ));
        }
        let mut letters = time.unit.chars();
        let first = letters.next()?.to_uppercase();
        Some(format!("{first}{} {now}", letters.as_str()))
    }

    /// A trigger changed in place: only what `edit` gives is changed, and one the
    /// page could not have made keeps to its note, its stop and its label.
    fn set_trigger(
        &mut self,
        map: EntityId,
        id: u64,
        edit: TriggerEdit,
    ) -> Result<(u64, &'static str), EvalError> {
        let TriggerEdit {
            enabled,
            remind,
            stop,
            label,
            who,
            on,
            repeat,
            does,
        } = edit;
        let mut t = self.trigger_mut(map, id)?.clone();
        let chosen = who.is_some() || on.is_some() || repeat.is_some() || does.is_some();
        if chosen && !made_on_the_page(&t) {
            return Err(format!(
                "{} is written in the text, and does more than Add a trigger can say: only whether it is on, its note, its stop and its label change here",
                trigger_words(self.game, &t)
            )
            .into());
        }
        if let Some(enabled) = enabled {
            t.enabled = enabled;
        }
        // An empty note is no note, so the trigger still says a drag did not
        // set it off
        if let Some(remind) = remind {
            t.remind = (!remind.trim().is_empty()).then(|| words(remind));
        }
        if let Some(stop) = stop {
            t.stop = stop;
        }
        if let Some(label) = label {
            t.label = Some(label);
        }
        if let Some(who) = who {
            (t.who, t.who_entity) = self.who_of(who)?;
        }
        if let Some(on) = on {
            let on = trigger_on(&on)?;
            if t.place.is_none() || matches!(on, TriggerOn::Sees | TriggerOn::Action) {
                return Err(
                    "only when someone arrives, leaves, stops, steps, or starts or ends a turn changes here; add a new trigger for something done or seen"
                        .into(),
                );
            }
            t.on = on;
        }
        if let Some(repeat) = repeat {
            t.repeat = trigger_repeat(Some(&repeat))?;
        }
        if let Some(does) = does {
            t.effects = match does {
                Some(does) => self.does_effects(&does)?,
                None => Vec::new(),
            };
        }
        if t.remind.is_none() && !t.stop && t.effects.is_empty() {
            return Err("a trigger needs a note, to stop them, or something to happen".into());
        }
        if chosen {
            self.as_checked(map, &t)?;
        }
        *self.trigger_mut(map, id)? = t;
        Ok((id, "changed"))
    }

    /// The **Triggers** tool, and **Add a trigger**. Each edit of a trigger
    /// is for the GM alone, and does not touch the map's `version`, which
    /// players can read.
    pub(super) fn edit_trigger(
        &mut self,
        map: EntityId,
        change: TriggerChange,
        cause: u64,
    ) -> Result<(), EvalError> {
        let name = self.name_of(map);
        if !self.world.maps.contains_key(&map) {
            return Err(format!("{name} has no positions; give it a grid first").into());
        }
        let (id, what) = match change {
            TriggerChange::Add(new) => self.add_trigger(map, *new)?,
            TriggerChange::Set {
                id,
                enabled,
                remind,
                stop,
                label,
                who,
                on,
                repeat,
                does,
            } => {
                let edit = TriggerEdit {
                    enabled,
                    remind,
                    stop,
                    label,
                    who,
                    on,
                    repeat,
                    does,
                };
                self.set_trigger(map, id, edit)?
            }
            TriggerChange::Rearm { id } => {
                let name = self.trigger_mut(map, id)?.name.clone();
                if let Some(held) = self.world.maps.get_mut(&map) {
                    held.spent.remove(&name);
                }
                (id, "set again")
            }
            TriggerChange::Remove { id } => {
                let name = self.trigger_mut(map, id)?.name.clone();
                if let Some(held) = self.world.maps.get_mut(&map) {
                    held.def.triggers.retain(|t| t.id != id);
                    held.spent.remove(&name);
                }
                (id, "removed")
            }
        };
        self.push(
            &Actor::Gm,
            Some(cause),
            None,
            EntryKind::TriggerEdited {
                map,
                trigger: id,
                what: what.to_string(),
            },
        );
        Ok(())
    }

    fn trigger_mut(&mut self, map: EntityId, id: u64) -> Result<&mut TriggerDef, EvalError> {
        let held = self.world.maps.get_mut(&map);
        held.and_then(|m| m.def.triggers.iter_mut().find(|t| t.id == id))
            .ok_or_else(|| EvalError::new(None, format!("this map has no trigger {id}")))
    }

    /// Who a trigger made on the page is for, as its `who` and its
    /// `who_entity`.
    fn who_of(&self, who: TriggerWho) -> Result<(Option<Expr>, Option<u64>), EvalError> {
        match who {
            TriggerWho::Seats => Ok((None, None)),
            TriggerWho::One(id) if self.world.entity(id).is_some() => Ok((None, Some(id.0))),
            TriggerWho::One(id) => Err(format!("there is no entity {}", id.0).into()),
            TriggerWho::Type(t) if self.game.entity_type(&t).is_some() => {
                Ok((Some(chosen::who_of_type(&t)), None))
            }
            TriggerWho::Type(t) => Err(format!("this game has no entity type `{t}`").into()),
        }
    }

    /// What a trigger made on the page does, as the effects its block
    /// would have, the values it is given checked as a command's are, or
    /// why it cannot do it.
    fn does_effects(&self, does: &TriggerDoes) -> Result<Vec<EffectDef>, EvalError> {
        let does = match does {
            TriggerDoes::Event { event, args } => {
                let Some(ev) = self.game.event(event) else {
                    return Err(format!("this game has no event `{event}`").into());
                };
                let Some(label) = &ev.label else {
                    return Err(format!(
                        "the event `{event}` is not one a GM may send: the game gives it no `label`"
                    )
                    .into());
                };
                super::commands::judge_values(self.game, &self.world, &ev.params, label, args)
                    .map_err(|e| EvalError::new(None, e))?;
                // Those given, in the order the event declares them, as a
                // block writes them
                let mut written = Vec::new();
                for p in &ev.params {
                    let Some(value) = args.get(&p.name) else {
                        continue;
                    };
                    let Some(literal) = literal(value) else {
                        let label = p.label.as_deref().unwrap_or(&p.name);
                        return Err(format!(
                            "{label} is {}, which a trigger cannot be given: only a number, text, or true or false",
                            value.type_name()
                        )
                        .into());
                    };
                    written.push((p.name.clone(), literal));
                }
                chosen::Does::Event {
                    event: event.clone(),
                    args: written,
                }
            }
            TriggerDoes::Move(to) => {
                let name = self.name_of(*to);
                let Some(place) = self.world.entity(*to) else {
                    return Err(format!("there is no entity {}", to.0).into());
                };
                if !self.world.maps.contains_key(to) {
                    return Err(format!("{name} holds no map, so nobody can be moved there").into());
                }
                let Some(key) = place.key.clone() else {
                    return Err(format!(
                        "{name} was made in play, so a trigger cannot name it: only a place the scenario has"
                    )
                    .into());
                };
                chosen::Does::Move(key)
            }
            TriggerDoes::Encounter(name) => {
                if self.game.encounter(name).is_none() {
                    return Err(format!("this scenario has no encounter `{name}`").into());
                }
                chosen::Does::Encounter(name.clone())
            }
            TriggerDoes::EndScenario(name) => {
                if !self.game.endings.iter().any(|e| e.name == *name) {
                    return Err(format!("this scenario has no ending `{name}`").into());
                }
                chosen::Does::EndScenario(name.clone())
            }
        };
        Ok(does.effects())
    }

    /// A trigger made on the page, checked as `charming-rpg check` checks a
    /// scenario's, before it is added or changed.
    fn as_checked(&self, map: EntityId, t: &TriggerDef) -> Result<(), EvalError> {
        if t.who.is_none() && t.effects.is_empty() {
            return Ok(());
        }
        let map_type = self
            .world
            .entity(map)
            .map(|e| e.entity_type.clone())
            .unwrap_or_default();
        let problems = charming_rpg_dsl::trigger_problems(self.game, &map_type, t);
        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems.join("; ").into())
        }
    }

    fn add_trigger(
        &mut self,
        map: EntityId,
        new: NewTrigger,
    ) -> Result<(u64, &'static str), EvalError> {
        let Some(held) = self.world.maps.get(&map) else {
            return Err("that map has no positions".into());
        };
        if held.def.triggers.len() >= MAX_TRIGGERS {
            return Err(format!("a map can have at most {MAX_TRIGGERS} triggers").into());
        }
        let grid = held.def.grid;
        let on = trigger_on(&new.on)?;
        let entity_exists = |id: EntityId| self.world.entity(id).is_some();
        let place = if let Some(cells) = new.cells {
            if let Some(p) = cells.iter().find(|p| !grid.contains(**p)) {
                return Err(format!("the cell ({}, {}) is not on this map", p.x, p.y).into());
            }
            Some(TriggerWhere::Cells(cells))
        } else if let Some(region) = new.region {
            if !held.def.regions.iter().any(|r| r.name == region) {
                return Err(format!("this map has no region `{region}`").into());
            }
            Some(TriggerWhere::Region(region))
        } else if let Some(around) = new.around {
            if !entity_exists(around) {
                return Err(format!("there is no entity {}", around.0).into());
            }
            let range = new.range.unwrap_or(Decimal::ZERO);
            if range <= Decimal::ZERO {
                return Err("`around` needs a `range` above 0".into());
            }
            Some(TriggerWhere::Around {
                entity: around.0,
                range,
            })
        } else {
            None
        };
        match on {
            TriggerOn::Sees | TriggerOn::Action => {}
            _ if place.is_none() => {
                return Err("give `cells`, `region`, or `around` and `range`"
                    .to_string()
                    .into());
            }
            _ => {}
        }
        if on == TriggerOn::Sees && new.target.is_none() {
            return Err("`sees` needs a `target`, what is seen".into());
        }
        if on == TriggerOn::Sees && held.def.fog != FogMode::Sight {
            return Err("`sees` needs `fog` to be `sight`, or nothing works it out"
                .to_string()
                .into());
        }
        if on == TriggerOn::Action && new.action.is_none() && new.target.is_none() {
            return Err("`action` needs an `action`, a `target` or both"
                .to_string()
                .into());
        }
        if let Some(action) = new
            .action
            .as_ref()
            .filter(|a| self.game.action(a).is_none())
        {
            return Err(format!("there is no action `{action}`").into());
        }
        if let Some(target) = new.target.filter(|t| !entity_exists(*t)) {
            return Err(format!("there is no entity {}", target.0).into());
        }
        let id = held.def.triggers.iter().map(|t| t.id).max().unwrap_or(0) + 1;
        let (who, who_entity) = self.who_of(new.who)?;
        let effects = match &new.does {
            Some(does) => self.does_effects(does)?,
            None => Vec::new(),
        };
        let remind = new.remind.filter(|r| !r.trim().is_empty());
        if remind.is_none() && !new.stop && effects.is_empty() {
            return Err("a trigger needs a note, to stop them, or something to happen".into());
        }
        // Its key is made from its label, as a recipe's are, and is not one
        // of the map's others; with no label it is `note_` and its number
        let base = new
            .label
            .as_deref()
            .map(super::map_edits::key_from)
            .filter(|k| !k.is_empty());
        let name = match base {
            Some(base) => {
                let taken = |k: &str| held.def.triggers.iter().any(|t| t.name == k);
                let mut found = base.clone();
                let mut n = 2;
                while taken(&found) {
                    found = format!("{base}_{n}");
                    n += 1;
                }
                found
            }
            None => format!("note_{id}"),
        };
        let trigger = TriggerDef {
            id,
            name,
            label: new.label,
            on,
            place,
            action: new.action,
            target: None,
            who,
            when: None,
            repeat: trigger_repeat(new.repeat.as_deref())?,
            enabled: true,
            remind: remind.map(words),
            stop: new.stop,
            message: None,
            effects,
            who_entity,
            target_entity: new.target.map(|t| t.0),
            span: None,
        };
        self.as_checked(map, &trigger)?;
        if let Some(held) = self.world.maps.get_mut(&map) {
            held.def.triggers.push(trigger);
        }
        Ok((id, "added"))
    }
}

/// `on` as the page gives it.
fn trigger_on(on: &str) -> Result<TriggerOn, EvalError> {
    Ok(match on {
        "enter" => TriggerOn::Enter,
        "leave" => TriggerOn::Leave,
        "stop" => TriggerOn::Stop,
        "step" => TriggerOn::Step,
        "turn" => TriggerOn::Turn,
        "turn_end" => TriggerOn::TurnEnd,
        "sees" => TriggerOn::Sees,
        "action" => TriggerOn::Action,
        other => {
            return Err(format!(
                "`on` is `enter`, `leave`, `stop`, `step`, `turn`, `turn_end`, `sees` or `action`, not `{other}`"
            )
            .into());
        }
    })
}

/// `repeat` as the page gives it: once, by default.
fn trigger_repeat(repeat: Option<&str>) -> Result<TriggerRepeat, EvalError> {
    Ok(match repeat {
        None | Some("once") => TriggerRepeat::Once,
        Some("each") => TriggerRepeat::Each,
        Some("each_entity") => TriggerRepeat::EachEntity,
        Some(other) => {
            return Err(
                format!("`repeat` is `once`, `each` or `each_entity`, not `{other}`").into(),
            );
        }
    })
}

/// Whether the page could have made a trigger, so Add a trigger's choices
/// say all it is: its `who` none, one chosen or anyone of a type, at most
/// one thing done to whoever set it off, and nothing else worked out.
pub(crate) fn made_on_the_page(t: &TriggerDef) -> bool {
    t.when.is_none()
        && t.message.is_none()
        && t.target.is_none()
        && t.who
            .as_ref()
            .is_none_or(|w| chosen::type_of_who(w).is_some())
        && t.remind
            .as_ref()
            .is_none_or(|r| matches!(r.kind, ExprKind::String(_)))
        && chosen::Does::of(&t.effects).is_some()
}

/// What Add a trigger calls those in seats.
pub(crate) const ANY_IN_A_SEAT: &str = "Any character";

/// Anyone of an entity type, as Add a trigger says it, by the type's own
/// label, e.g. `Any creature`. A type whose label would read as those in
/// seats, a game's `character`, is `Any character, seat or not`, so the two
/// can be told apart and chosen.
pub(crate) fn any_of_type(game: &GameDefinition, entity_type: &str) -> String {
    let label = game.type_label(entity_type);
    let mut chars = label.chars();
    let lower: String = chars
        .next()
        .map_or_else(String::new, |c| c.to_lowercase().chain(chars).collect());
    let said = format!("Any {lower}");
    if said == ANY_IN_A_SEAT {
        format!("{ANY_IN_A_SEAT}, seat or not")
    } else {
        said
    }
}

/// A value a trigger is given, as the language writes it.
fn literal(value: &Value) -> Option<Expr> {
    let kind = match value {
        Value::Number(n) => ExprKind::Number(*n),
        Value::String(s) => ExprKind::String(s.clone()),
        Value::Bool(b) => ExprKind::Bool(*b),
        _ => return None,
    };
    Some(Expr::new(kind, None))
}

/// A note as the GM typed it: never a template.
fn words(text: String) -> Expr {
    Expr::new(ExprKind::String(text), None)
}
