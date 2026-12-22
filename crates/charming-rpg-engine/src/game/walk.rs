//! Walks: an entity moving along a route one step at a time, while rules and
//! reactions answer each step (see The `walk` effect in docs/engine/maps.md).
//!
//! A walk's progress is kept in the tick, never in the world. Its steps come
//! in later Passes, once the queue is empty, and a Prompt in the middle of one
//! stops the tick like any other. The tick then runs again from its start with
//! the answers given, so the same steps and rolls come round again.

use crate::actor::Actor;
use std::collections::BTreeMap;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::expr::Expr;
use charming_rpg_dsl::geometry::{Grid, Measure, Point, Token};
use charming_rpg_dsl::model::{
    ENGINE_ENTERED, ENGINE_LEFT, ENGINE_MOVED, ReactionDef, RuleTrigger, STOPS_MOVE, WalkDef,
};
use charming_rpg_dsl::paths::{RouteStep, route_to_edge, walled};

use super::effects::{TOO_LARGE, stored_attribute, thing_to_move};
use super::tick::{Halt, TickRun};
use super::triggers::Firing;
use crate::eval::{Eval, EvalError, Scope};
use crate::maps;
use crate::previews::step_cost;
use crate::timeline::EntryKind;
use crate::world::{EntityId, Location, Placement, Value};

/// The most walks a tick can start. A walk's steps are finite and do not
/// count towards the Pass limit, so this is what stops rules which answer
/// each walk with another.
pub const WALK_LIMIT: u32 = 100;

/// Why a walk ended before its route did, as `trigger.stopped`.
pub const STOPPED_BLOCKED: &str = "blocked";
pub const STOPPED_BY_RULE: &str = "stopped";
pub const STOPPED_SPENT: &str = "spent";
pub const STOPPED_MOVED: &str = "moved";
pub const STOPPED_ENDED: &str = "ended";
pub const STOPPED_HELD: &str = "held";

/// A walk's arguments, worked out with the rest of its effect.
pub(super) struct PlannedWalk {
    entity: EntityId,
    path: Vec<Point>,
    forced: bool,
    spends: Option<(EntityId, String)>,
    /// What a step costs, and the scope it reads, which `each` joins.
    cost: Option<(Expr, Scope)>,
    then: Option<String>,
    /// Those its `with` names, in order, before those not on its cell are
    /// left out.
    with: Vec<EntityId>,
}

/// Works out a `walk`'s arguments against the world as it is now.
pub(super) fn plan_walk(
    eval: &Eval,
    walk: &WalkDef,
    scope: &Scope,
) -> Result<PlannedWalk, EvalError> {
    let error = |message: String, span| EvalError { message, span };
    let span = walk.path.span;
    let path = match eval.eval(&walk.path, scope)? {
        Value::Null => Vec::new(),
        Value::List(items) => items
            .into_iter()
            .map(|v| match v {
                Value::Point(p) => Ok(p),
                other => Err(error(
                    format!("`path` must hold points, not {}", other.type_name()),
                    span,
                )),
            })
            .collect::<Result<_, _>>()?,
        other => {
            return Err(error(
                format!("`path` must be a list of points, not {}", other.type_name()),
                span,
            ));
        }
    };
    let forced = match &walk.forced {
        Some(e) => eval.condition(e, scope)?,
        None => false,
    };
    let spends = match &walk.spends {
        // A forced walk pays nothing.
        Some(e) if !forced => {
            Some(stored_attribute(eval.reference(e, scope)?).map_err(|m| m.or_at(e.span))?)
        }
        _ => None,
    };
    let entity = thing_to_move(eval, &walk.entity, scope, "walk")?;
    let mut with: Vec<EntityId> = Vec::new();
    if let Some(e) = &walk.with {
        let items = match eval.eval(e, scope)? {
            Value::Null => Vec::new(),
            Value::List(items) => items,
            other => {
                return Err(error(
                    format!(
                        "`with` must be a list of entities, not {}",
                        other.type_name()
                    ),
                    e.span,
                ));
            }
        };
        for item in items {
            match item {
                Value::Entity(id) if id != entity && !with.contains(&id) => with.push(id),
                Value::Entity(_) | Value::Null => {}
                other => {
                    return Err(error(
                        format!("`with` must hold entities, not {}", other.type_name()),
                        e.span,
                    ));
                }
            }
        }
    }
    Ok(PlannedWalk {
        entity,
        path,
        forced,
        spends,
        cost: walk.cost.clone().map(|c| (c, scope.clone())),
        then: walk.then.clone(),
        with,
    })
}

/// A walk in progress.
pub(super) struct Walk {
    entity: EntityId,
    map: EntityId,
    /// Where it started, and where it has got to.
    start: Point,
    at: Point,
    /// The steps left, the next one last.
    left: Vec<RouteStep>,
    /// Whether its route went on past the edge of the map, which stops it.
    off_map: bool,
    taken: u64,
    forced: bool,
    spends: Option<(EntityId, String)>,
    cost: Option<(Expr, Scope)>,
    then: Option<String>,
    /// Why it is ending, once something has said so.
    ending: Option<&'static str>,
    actor: Actor,
    /// The `walk` entry, the cause of its steps.
    cause: u64,
    /// Those still stepping with it, in the order of its `with`.
    with: Vec<Companion>,
    /// Those yet to take the step the walker has just taken, the next last.
    following: Vec<(EntityId, RouteStep)>,
    /// Companions something has stopped, who leave it before anything else.
    stopping: Vec<(EntityId, &'static str)>,
}

/// One stepping with a walk, onto the walker's cell at each step.
struct Companion {
    entity: EntityId,
    start: Point,
    at: Point,
    taken: u64,
}

/// Where one walker of a walk got to, as it stops.
struct Ended {
    entity: EntityId,
    start: Point,
    at: Point,
    taken: u64,
}

/// What a walk tells each of its walkers as they stop.
struct WalkShown {
    actor: Actor,
    cause: u64,
    then: Option<String>,
    how: &'static str,
}

impl Walk {
    pub(super) fn who(&self) -> EntityId {
        self.entity
    }

    fn how(&self) -> &'static str {
        if self.forced { "forced" } else { "walk" }
    }
}

impl TickRun<'_> {
    /// Where everything which has walked in this tick stands now, those
    /// who walked with another among them.
    pub(super) fn walked(&self) -> BTreeMap<EntityId, Point> {
        self.written
            .entries
            .iter()
            .filter_map(|e| match &e.kind {
                EntryKind::Walk { with, .. } => Some(e.target.into_iter().chain(with.clone())),
                _ => None,
            })
            .flatten()
            .filter_map(|id| Some((id, self.world.position(id)?)))
            .collect()
    }

    /// Starts a walk. Its steps come once the rules in hand are done.
    pub(super) fn start_walk(
        &mut self,
        walk: PlannedWalk,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        self.walking.started += 1;
        if self.walking.started > WALK_LIMIT {
            return Err(format!(
                "more than {WALK_LIMIT} walks were started in one tick, as rules kept starting them"
            )
            .into());
        }
        let name = self.name_of(walk.entity);
        if let Some(why) = self.held_in_place(walk.entity)? {
            return Err(why.into());
        }
        let Some(Location::Map {
            map,
            at: Some(placed),
        }) = self
            .world
            .entity(walk.entity)
            .and_then(|e| e.location.clone())
        else {
            return Err(format!("{name} is not standing on a map, so cannot walk").into());
        };
        let Some(grid) = self.world.maps.get(&map).map(|m| m.def.grid) else {
            return Err(format!("{name} is on a map with no positions").into());
        };
        // What goes on past the edge of the map is stopped there, as by a wall
        let (mut left, off_map) =
            route_to_edge(&grid, self.game.diagonals(), placed.at, &walk.path).map_err(|why| {
                EvalError::new(None, format!("{name} cannot walk that route: {why}"))
            })?;
        let path = left.iter().map(|s| s.to).collect();
        left.reverse();
        // Those on the walker's cell, on its map, go with it.
        let (with, left_out): (Vec<EntityId>, Vec<EntityId>) = walk.with.iter().partition(|id| {
            matches!(
                self.world.entity(**id).and_then(|e| e.location.as_ref()),
                Some(Location::Map { map: m, at: Some(p) }) if *m == map && p.at == placed.at
            )
        });
        let id = self.push(
            actor,
            Some(cause),
            Some(walk.entity),
            EntryKind::Walk {
                path,
                forced: walk.forced,
                with: with.clone(),
                left_out,
            },
        );
        self.walking.walks.push(Walk {
            entity: walk.entity,
            map,
            start: placed.at,
            at: placed.at,
            left,
            off_map,
            taken: 0,
            forced: walk.forced,
            spends: walk.spends,
            cost: walk.cost,
            then: walk.then,
            ending: None,
            actor: actor.clone(),
            cause: id,
            with: with
                .into_iter()
                .map(|entity| Companion {
                    entity,
                    start: placed.at,
                    at: placed.at,
                    taken: 0,
                })
                .collect(),
            following: Vec::new(),
            stopping: Vec::new(),
        });
        Ok(())
    }

    /// `stop_walk`: ends the entity's walk, if it has steps left. The steps
    /// not taken are not paid for.
    pub(super) fn stop_walk(&mut self, entity: EntityId) {
        if self.companion_stops(entity, STOPPED_BY_RULE) {
            return;
        }
        let walking = self
            .walking
            .walks
            .iter_mut()
            .rev()
            .find(|w| w.entity == entity);
        if let Some(walk) = walking.filter(|w| !w.left.is_empty()) {
            walk.ending = Some(STOPPED_BY_RULE);
        }
    }

    /// A trigger's `stop`: ends the entity's walk, with `trigger.stopped` of
    /// `"held"`. Says whether it had further to go.
    pub(super) fn hold(&mut self, entity: EntityId) -> bool {
        if self.companion_stops(entity, STOPPED_HELD) {
            return true;
        }
        let walking = self
            .walking
            .walks
            .iter_mut()
            .rev()
            .find(|w| w.entity == entity);
        let Some(walk) = walking.filter(|w| !w.left.is_empty()) else {
            return false;
        };
        walk.ending = Some(STOPPED_HELD);
        true
    }

    /// Marks a companion of a walk in progress to leave it before its next
    /// step, with why. False if it is walking with none.
    fn companion_stops(&mut self, entity: EntityId, why: &'static str) -> bool {
        let walk = self.walking.walks.iter_mut().rev().find(|w| {
            w.with.iter().any(|c| c.entity == entity)
                && (!w.left.is_empty() || w.following.iter().any(|(e, _)| *e == entity))
        });
        let Some(walk) = walk else {
            return false;
        };
        walk.following.retain(|(e, _)| *e != entity);
        walk.stopping.push((entity, why));
        true
    }

    /// Takes the newest walk on, as far as a step something answers, or
    /// to its end. Each step is the walker's, then each companion's in turn.
    pub(super) fn walk_on(&mut self) -> Result<(), Halt> {
        while let Some(index) = self.walking.walks.len().checked_sub(1) {
            if let Some((entity, why)) = self.walking.walks[index].stopping.pop() {
                self.companion_leaves(index, entity, why)?;
                return Ok(());
            }
            if let Some((entity, step)) = self.walking.walks[index].following.pop() {
                if self.companion_steps(index, entity, &step)? {
                    self.pass_base = self.pass;
                    return Ok(());
                }
                self.check_becomes()?;
                if !self.queue.is_empty() {
                    return Ok(());
                }
                continue;
            }
            let Some(step) = self.walking.walks[index].left.last().cloned() else {
                let edge = self.walking.walks[index].off_map;
                return self.end_walk(index, edge.then_some(STOPPED_BLOCKED));
            };
            if let Some(why) = self.why_walk_ends(index) {
                return self.end_walk(index, Some(why));
            }
            if self.step_blocked(index, &step)? {
                return self.end_walk(index, Some(STOPPED_BLOCKED));
            }
            let cost = self.step_cost(index, &step)?;
            if !self.pay_for_step(index, cost)? {
                return self.end_walk(index, Some(STOPPED_SPENT));
            }
            let walker = self.walking.walks[index].entity;
            let before = self.inside(&[walker]);
            let moved = self.take_step(index, &step, cost);
            self.follow(index, &step);
            let answered = self.moved_is_listened_to(walker);
            if answered {
                self.send_moved(index, &step, moved)?;
            }
            let crossed = self.send_crossings(walker, step.from, step.to, moved)?;
            let fired = self.after_moving(&before, &[walker], moved, Firing::Rules)?;
            if answered || crossed || fired {
                // Steps are finite, so they do not count towards the limit.
                self.pass_base = self.pass;
                return Ok(());
            }
            // Something may become true at each step, which is a listener too.
            self.check_becomes()?;
            if !self.queue.is_empty() {
                return Ok(());
            }
        }
        Ok(())
    }

    /// Runs what is left of any walks, for those started when no more Passes
    /// were expected.
    pub(super) fn finish_walks(&mut self) -> Result<(), Halt> {
        if self.walking.walks.is_empty() {
            return Ok(());
        }
        self.process()
    }

    /// Why a walk cannot go on, if something outside it has said so.
    fn why_walk_ends(&self, index: usize) -> Option<&'static str> {
        let walk = &self.walking.walks[index];
        if let Some(why) = walk.ending {
            return Some(why);
        }
        if self.world.ended.is_some() {
            return Some(STOPPED_ENDED);
        }
        let placed = self
            .world
            .entity(walk.entity)
            .and_then(|e| e.location.as_ref())
            .filter(|l| l.parent() == walk.map && l.holder().is_none())
            .and_then(Location::placement);
        // Something moved it in the meantime, e.g. a push.
        (placed.map(|p| p.at) != Some(walk.at)).then_some(STOPPED_MOVED)
    }

    /// Whether the next step cannot be taken: what stops the walk here,
    /// from the world as it is, not as the mover knew it.
    fn step_blocked(&self, index: usize, step: &RouteStep) -> Result<bool, Halt> {
        let walk = &self.walking.walks[index];
        let last = walk.left.len() == 1;
        self.blocked(walk.entity, walk.map, step, last, &[])
    }

    /// Whether `entity` cannot take `step` on `map`. Those in `together`
    /// walk with it, so do not crowd the cell it stops on.
    fn blocked(
        &self,
        entity: EntityId,
        map: EntityId,
        step: &RouteStep,
        last: bool,
        together: &[EntityId],
    ) -> Result<bool, Halt> {
        let eval = Eval::new(self.game, &self.world);
        let Some(held) = self.world.maps.get(&map) else {
            return Ok(true);
        };
        let grid = held.def.grid;
        let token = Token::grounded(step.from, maps::token_size(&eval, entity)?);
        let cells = grid.footprint(token);
        let walls = maps::all_lines_stopping(&eval, map, STOPS_MOVE)?;
        if walled(&grid, &walls, &cells, step.from, step.to) {
            return Ok(true);
        }
        let at = Token {
            at: step.to,
            ..token
        };
        if grid.footprint(at).iter().any(|c| !grid.contains(*c)) {
            return Ok(true);
        }
        // A forced step is stopped by what blocks, as any is: a push ends
        // beside what stands behind.
        Ok(maps::token_in_the_way_together(
            &eval, map, entity, at, last, together,
        )?)
    }

    /// What the next step costs: nothing if forced, its distance if nothing
    /// says.
    fn step_cost(&self, index: usize, step: &RouteStep) -> Result<Decimal, Halt> {
        let walk = &self.walking.walks[index];
        if walk.forced {
            return Ok(Decimal::ZERO);
        }
        let Some((cost, scope)) = &walk.cost else {
            return Ok(step.distance);
        };
        let eval = Eval::new(self.game, &self.world);
        let Some(map) = self.world.maps.get(&walk.map) else {
            return Ok(step.distance);
        };
        let ground = (map.def.grid, map.def.terrain.as_slice());
        Ok(step_cost(
            &eval,
            Some(cost),
            scope,
            ground,
            step,
            Some(walk.map),
        )?)
    }

    /// Pays `spends`. False if that would take it below 0, and nothing is
    /// paid.
    fn pay_for_step(&mut self, index: usize, cost: Decimal) -> Result<bool, Halt> {
        let walk = &self.walking.walks[index];
        let Some((id, attribute)) = walk.spends.clone() else {
            return Ok(true);
        };
        let (actor, cause) = (walk.actor.clone(), walk.cause);
        let target = self.change_target(id, &attribute).map_err(Halt::Error)?;
        let Some(Value::Number(held)) = self.held_value(id, &attribute, target) else {
            return Err(Halt::Error(EvalError {
                message: format!("`spends` needs a number, and `{attribute}` is not one"),
                span: None,
            }));
        };
        let left = held.checked_sub(cost).ok_or_else(|| EvalError {
            message: TOO_LARGE.into(),
            span: None,
        })?;
        if left < Decimal::ZERO {
            return Ok(false);
        }
        self.change_attribute(id, &attribute, target, Value::Number(left), &actor, cause);
        self.rework_bonuses(target.unwrap_or(id))?;
        Ok(true)
    }

    /// Moves it, and records the step. Gives the entry.
    fn take_step(&mut self, index: usize, step: &RouteStep, cost: Decimal) -> u64 {
        let walk = &mut self.walking.walks[index];
        walk.left.pop();
        walk.at = step.to;
        walk.taken += 1;
        let (entity, map, actor, cause) = (walk.entity, walk.map, walk.actor.clone(), walk.cause);
        if let Some(e) = self.world.entity_mut(entity)
            && let Some(Location::Map { at: Some(at), .. }) = &mut e.location
        {
            at.at = step.to;
        }
        let id = self.push(
            &actor,
            Some(cause),
            Some(entity),
            EntryKind::Moved {
                from: Some(map),
                from_holder: None,
                to: Some(map),
                to_holder: None,
                from_at: Some(step.from),
                to_at: Some(step.to),
                cost: Some(cost),
                free: false,
                forced: None,
            },
        );
        self.last_change.insert(entity, id);
        id
    }

    /// Whether anything can answer `engine.moved` for this entity. A trigger
    /// on the step will be one too (see When they run in docs/engine/maps.md).
    pub(super) fn moved_is_listened_to(&self, id: EntityId) -> bool {
        let game = self.game;
        let Some(entity) = self.world.entity(id) else {
            return false;
        };
        let on = RuleTrigger::On(ENGINE_MOVED.to_string());
        let rule = game.rules.iter().any(|r| {
            r.trigger == on
                && r.applies_to
                    .as_ref()
                    .is_none_or(|t| game.is_a(&entity.entity_type, t))
        });
        rule || game.reactions.iter().any(|r| r.on == ENGINE_MOVED)
    }

    /// Sends `engine.left` and `engine.entered` for each region whose edge a
    /// move crossed, those left first, in the order written, if anything
    /// listens. Says whether it sent any.
    pub(super) fn send_crossings(
        &mut self,
        entity: EntityId,
        from: Point,
        to: Point,
        cause: u64,
    ) -> Result<bool, Halt> {
        let map = self.world.map_of(self.game, entity);
        let held = map.and_then(|m| self.world.maps.get(&m));
        let Some(held) = held.filter(|h| !h.def.regions.is_empty()) else {
            return Ok(false);
        };
        let listened = |event: &str| {
            let on = RuleTrigger::On(event.to_string());
            self.game.rules.iter().any(|r| r.trigger == on)
        };
        let (left_heard, entered_heard) = (listened(ENGINE_LEFT), listened(ENGINE_ENTERED));
        if !left_heard && !entered_heard {
            return Ok(false);
        }
        let measure = Measure {
            grid: held.def.grid,
            diagonals: self.game.diagonals(),
        };
        let before = maps::regions_at(&measure, &held.def.regions, from);
        let after = maps::regions_at(&measure, &held.def.regions, to);
        let names = |list: &[Value], other: &[Value]| -> Vec<Value> {
            let gone = list.iter().filter(|r| !other.contains(r));
            gone.cloned().collect()
        };
        let left = names(&before, &after);
        let entered = names(&after, &before);
        let actor = Actor::Engine;
        let mut sent = false;
        let to_send = left
            .into_iter()
            .map(|r| (ENGINE_LEFT, r))
            .chain(entered.into_iter().map(|r| (ENGINE_ENTERED, r)));
        for (event, region) in to_send {
            let args = BTreeMap::from([("region".to_string(), region)]);
            self.apply_emit(event.into(), Some(entity), args, &actor, cause)?;
            sent = true;
        }
        Ok(sent)
    }

    fn send_moved(&mut self, index: usize, step: &RouteStep, cause: u64) -> Result<(), Halt> {
        let walk = &self.walking.walks[index];
        let number = i64::try_from(walk.taken).unwrap_or(i64::MAX);
        let args = BTreeMap::from([
            ("from".to_string(), Value::Point(step.from)),
            ("to".to_string(), Value::Point(step.to)),
            ("how".to_string(), Value::String(walk.how().to_string())),
            ("step".to_string(), Value::whole(number)),
        ]);
        let (entity, actor) = (walk.entity, walk.actor.clone());
        self.apply_emit(ENGINE_MOVED.into(), Some(entity), args, &actor, cause)?;
        Ok(())
    }

    /// Asks those a reaction on `engine.moved` is for, in seat order.
    pub(super) fn offer_moved(
        &mut self,
        target: Option<EntityId>,
        args: &BTreeMap<String, Value>,
        cause: u64,
    ) -> Result<(), Halt> {
        let game = self.game;
        let shown = args.get("step").zip(args.get("to"));
        let eval = Eval::new(game, &self.world);
        let about = shown.map_or_else(String::new, |(step, to)| {
            format!("step {} to {}", eval.value_text(step), eval.value_text(to))
        });
        let trigger = self.trigger_of(ENGINE_MOVED, target, args, cause);
        let reactions = game.reactions.iter().filter(|r| r.on == ENGINE_MOVED);
        // What a walker is not seen by is not asked, nor what is on another
        // map than the walker's, as nothing there can reach it
        let unseen = |run: &Self, reaction: &ReactionDef, actor: EntityId| {
            let Some(walker) = target else {
                return Ok(false);
            };
            let (there, here) = (
                run.world.map_of(game, actor),
                run.world.map_of(game, walker),
            );
            if there.is_some() && here.is_some() && there != here {
                return Ok(true);
            }
            if reaction.unseen {
                return Ok(false);
            }
            Ok(crate::sight::fog_keeps(
                &Eval::new(game, &run.world),
                actor,
                walker,
            )?)
        };
        self.offer_reactions(
            reactions,
            cause,
            |_| (trigger.clone(), about.clone()),
            unseen,
        )
    }

    /// Ends a walk, and sends its `then`, to the walker and then each still
    /// with it.
    fn end_walk(&mut self, index: usize, why: Option<&'static str>) -> Result<(), Halt> {
        let walk = self.walking.walks.remove(index);
        let ended = Ended {
            entity: walk.entity,
            start: walk.start,
            at: walk.at,
            taken: walk.taken,
        };
        self.walker_stops(&walk, &ended, why)?;
        for c in &walk.with {
            let ended = Ended {
                entity: c.entity,
                start: c.start,
                at: c.at,
                taken: c.taken,
            };
            self.walker_stops(&walk, &ended, why)?;
        }
        Ok(())
    }

    /// Puts the next step of a walk to each companion, from where it
    /// stands to where the walker now does.
    fn follow(&mut self, index: usize, step: &RouteStep) {
        let walk = &mut self.walking.walks[index];
        walk.following = walk
            .with
            .iter()
            .rev()
            .map(|c| {
                let step = RouteStep {
                    from: c.at,
                    to: step.to,
                    distance: step.distance,
                };
                (c.entity, step)
            })
            .collect();
    }

    /// A companion takes the step the walker took, unless something stops
    /// it, when it stays and leaves the walk. Says whether anything answered.
    fn companion_steps(
        &mut self,
        index: usize,
        entity: EntityId,
        step: &RouteStep,
    ) -> Result<bool, Halt> {
        let walk = &self.walking.walks[index];
        let map = walk.map;
        let placed = self
            .world
            .entity(entity)
            .and_then(|e| e.location.as_ref())
            .filter(|l| l.parent() == map && l.holder().is_none())
            .and_then(Location::placement);
        if placed.map(|p| p.at) != Some(step.from) {
            self.companion_leaves(index, entity, STOPPED_MOVED)?;
            return Ok(true);
        }
        let together: Vec<EntityId> = std::iter::once(walk.entity)
            .chain(walk.with.iter().map(|c| c.entity))
            .collect();
        let last = walk.left.is_empty();
        if self.blocked(entity, map, step, last, &together)? {
            self.companion_leaves(index, entity, STOPPED_BLOCKED)?;
            return Ok(true);
        }
        let walk = &mut self.walking.walks[index];
        let how = walk.how();
        let (actor, cause) = (walk.actor.clone(), walk.cause);
        let Some(c) = walk.with.iter_mut().find(|c| c.entity == entity) else {
            return Ok(false);
        };
        c.at = step.to;
        c.taken += 1;
        let number = i64::try_from(c.taken).unwrap_or(i64::MAX);
        let before = self.inside(&[entity]);
        if let Some(e) = self.world.entity_mut(entity)
            && let Some(Location::Map { at: Some(at), .. }) = &mut e.location
        {
            at.at = step.to;
        }
        let moved = self.push(
            &actor,
            Some(cause),
            Some(entity),
            EntryKind::Moved {
                from: Some(map),
                from_holder: None,
                to: Some(map),
                to_holder: None,
                from_at: Some(step.from),
                to_at: Some(step.to),
                cost: None,
                free: false,
                forced: None,
            },
        );
        self.last_change.insert(entity, moved);
        let answered = self.moved_is_listened_to(entity);
        if answered {
            let args = BTreeMap::from([
                ("from".to_string(), Value::Point(step.from)),
                ("to".to_string(), Value::Point(step.to)),
                ("how".to_string(), Value::String(how.to_string())),
                ("step".to_string(), Value::whole(number)),
            ]);
            self.apply_emit(ENGINE_MOVED.into(), Some(entity), args, &actor, moved)?;
        }
        let crossed = self.send_crossings(entity, step.from, step.to, moved)?;
        let fired = self.after_moving(&before, &[entity], moved, Firing::Rules)?;
        Ok(answered || crossed || fired)
    }

    /// A companion leaves a walk where it stands, with why, and is sent
    /// the walk's `then` as a walker would be.
    fn companion_leaves(
        &mut self,
        index: usize,
        entity: EntityId,
        why: &'static str,
    ) -> Result<(), Halt> {
        let walk = &mut self.walking.walks[index];
        let Some(at) = walk.with.iter().position(|c| c.entity == entity) else {
            return Ok(());
        };
        let c = walk.with.remove(at);
        walk.following.retain(|(e, _)| *e != entity);
        let ended = Ended {
            entity: c.entity,
            start: c.start,
            at: c.at,
            taken: c.taken,
        };
        let (actor, cause, then, how) = (
            walk.actor.clone(),
            walk.cause,
            walk.then.clone(),
            walk.how(),
        );
        let shown = WalkShown {
            actor,
            cause,
            then,
            how,
        };
        self.stops_walking(&shown, &ended, Some(why))
    }

    /// One walker stops: on the Timeline, a `"stop"` trigger where it
    /// stands, then the walk's `then`.
    fn walker_stops(
        &mut self,
        walk: &Walk,
        ended: &Ended,
        why: Option<&'static str>,
    ) -> Result<(), Halt> {
        let shown = WalkShown {
            actor: walk.actor.clone(),
            cause: walk.cause,
            then: walk.then.clone(),
            how: walk.how(),
        };
        self.stops_walking(&shown, ended, why)
    }

    fn stops_walking(
        &mut self,
        walk: &WalkShown,
        ended: &Ended,
        why: Option<&'static str>,
    ) -> Result<(), Halt> {
        let stopped = why.map(String::from);
        let id = self.push(
            &walk.actor,
            Some(walk.cause),
            Some(ended.entity),
            EntryKind::WalkEnded {
                steps: ended.taken,
                stopped: stopped.clone(),
            },
        );
        if ended.taken > 0 {
            self.walk_ended(ended.entity, id)?;
        }
        let Some(event) = walk.then.clone() else {
            return Ok(());
        };
        let eval = Eval::new(self.game, &self.world);
        let mut args = BTreeMap::new();
        if let Some(ev) = self.game.event(&event) {
            for p in &ev.params {
                if let Some(d) = &p.default {
                    args.insert(p.name.clone(), eval.eval(d, &Scope::new())?);
                }
            }
        }
        let taken = i64::try_from(ended.taken).unwrap_or(i64::MAX);
        args.insert("steps".to_string(), Value::whole(taken));
        args.insert(
            "stopped".to_string(),
            stopped.map_or(Value::Null, Value::String),
        );
        args.insert("how".to_string(), Value::String(walk.how.to_string()));
        args.insert("from".to_string(), Value::Point(ended.start));
        args.insert("to".to_string(), Value::Point(ended.at));
        self.apply_emit(event, Some(ended.entity), args, &walk.actor, id)?;
        Ok(())
    }

    /// `face`: turns something standing on a map.
    pub(super) fn apply_face(
        &mut self,
        entity: EntityId,
        degrees: Decimal,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let name = self.name_of(entity);
        let Some(whole) = degrees.to_int() else {
            return Err(format!("`degrees` must be whole, but is {degrees}").into());
        };
        let facing = whole.rem_euclid(360);
        let Some(Location::Map {
            map,
            at: Some(placed),
        }) = self.world.entity(entity).and_then(|e| e.location.clone())
        else {
            return Err(format!("{name} is not standing on a map, so cannot turn").into());
        };
        let hex = self
            .world
            .maps
            .get(&map)
            .is_some_and(|m| matches!(m.def.grid, Grid::Hex { .. }));
        if hex && facing % 60 != 0 {
            return Err(format!(
                "on a hex map, `degrees` must be a multiple of 60, but is {whole}"
            )
            .into());
        }
        let before = placed.facing;
        if let Some(e) = self.world.entity_mut(entity) {
            e.location = Some(Location::Map {
                map,
                at: Some(Placement {
                    at: placed.at,
                    facing,
                }),
            });
        }
        let id = self.push(
            actor,
            Some(cause),
            Some(entity),
            EntryKind::AttributeChanged {
                attribute: "facing".to_string(),
                before: Value::whole(before),
                after: Value::whole(facing),
                logged: false,
                held_from: None,
            },
        );
        self.last_change.insert(entity, id);
        Ok(())
    }
}
