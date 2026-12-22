//! What a client gives an action: a route, a point or an area (see Inputs from a client in docs/dsl/actions.md), and finding routes for one.

use std::collections::{BTreeMap, BTreeSet};

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::{Grid, Measure, Point, Token};
use charming_rpg_dsl::model::{
    Coverage, InputDef, PathDef, SETTING, SOURCE, STOPS_MOVE, STOPS_SENSES, WITH, Wants,
};
use charming_rpg_dsl::paths::{KnownMap, Reach, route_steps};

use super::tick::TickRun;
use super::{ActionOption, Game, GameError, Outcome};
use crate::eval::{EvalError, Scope};
use crate::maps::{self, Known, lattice_cell};
use crate::previews::{
    self, Earlier, Plan, Reads, Refusable, choices_on, judge_area, judge_point, reach_on,
    rules_would_say,
};
use crate::reading::Reading;
use crate::sight::{self, Knowledge};
use crate::storage::Storage;
use crate::summary::FreeMoveSummary;
use crate::timeline::{Answerer, EntryKind, Segment};
use crate::view::Viewer;
use crate::world::{EntityId, Input, Inputs, Location, Value};

impl<S: Storage> Game<S> {
    /// Who is choosing, for what they may know. The GM acting for a character
    /// sees what the GM sees.
    pub(super) fn chooser(mover: Option<EntityId>, by: Answerer) -> Viewer {
        match by {
            Answerer::Player => Viewer::player(mover),
            Answerer::Gm | Answerer::Rules => Viewer::gm(mover),
        }
    }
    /// What `viewer` may know of a map with positions: the one place what
    /// they are told of it comes from. While a tick waits, a walker is where
    /// it has got to (see `shown_position`).
    pub fn known(&self, map: EntityId, viewer: Viewer) -> Result<Option<Known>, EvalError> {
        self.reading().known(map, viewer)
    }
    /// The map as `viewer` knows it, for `mover` to find its way. `None` if
    /// it is not on a map with positions.
    pub fn known_map(
        &self,
        mover: EntityId,
        viewer: Viewer,
    ) -> Result<Option<KnownMap>, EvalError> {
        let Some(map) = self.world.map_of(&self.game, mover) else {
            return Ok(None);
        };
        self.known(map, viewer)?
            .map(|known| known.for_mover(&self.eval(), mover))
            .transpose()
    }
    fn path_of(&self, action: &str) -> Option<&PathDef> {
        self.reading().path_of(action)
    }
    /// Every cell `mover` can reach by `action`, from what `viewer` knows.
    /// `None` if the action asks for no path, or `mover` is not standing on a
    /// map. A measured map has no search, so its answer has no cells, and
    /// `limit` is what a client works with.
    pub fn reach(
        &self,
        mover: EntityId,
        action: &str,
        viewer: Viewer,
    ) -> Result<Option<Reach>, EvalError> {
        self.reading().reach(mover, action, viewer)
    }
    /// What `viewer` may know of the map `mover` is on.
    fn known_to_mover(&self, mover: EntityId, viewer: Viewer) -> Result<Option<Known>, EvalError> {
        self.reading().known_to_mover(mover, viewer)
    }
    /// An action's input, if `mover` can take it: the first asking for a
    /// place not among those `given`.
    pub(crate) fn wanted_of(
        &self,
        mover: EntityId,
        action: &str,
        given: &Inputs,
    ) -> Option<&Wants> {
        self.reading().wanted_of(mover, action, given)
    }
    /// Every cell an action wanting a point or an area can be aimed at, so
    /// that a client can light them. `None` for any other.
    ///
    /// `inputs` are those chosen before it, which an area's `shape` and
    /// `range`, or a point's `from`, `range` and `where`, may read (see
    /// Inputs from a client in docs/dsl/actions.md). Where they will not do, no cell can
    /// be chosen.
    pub fn choices(
        &self,
        mover: EntityId,
        action: &str,
        viewer: Viewer,
        inputs: &Inputs,
    ) -> Result<Option<Vec<Point>>, EvalError> {
        let Some(wanted @ (Wants::Point(_) | Wants::Area(_))) =
            self.wanted_of(mover, action, inputs)
        else {
            return Ok(None);
        };
        let Some(known) = self.known_to_mover(mover, viewer)? else {
            return Ok(None);
        };
        let Ok(earlier) = self.earlier_inputs(mover, action, inputs)? else {
            return Ok(Some(Vec::new()));
        };
        choices_on(
            &self.eval().knowing(&known),
            &known,
            wanted,
            mover,
            &earlier,
        )
        .map(Some)
    }
    /// The values of the inputs chosen before the map's input, as far as
    /// they were given, or why they will not do.
    pub(crate) fn earlier_inputs(
        &self,
        mover: EntityId,
        action: &str,
        inputs: &Inputs,
    ) -> Refusable<Earlier> {
        if inputs.is_empty() {
            return Ok(Ok(Earlier::new()));
        }
        let with = super::actions::with_of(inputs);
        let Some(def) = super::actions::as_taken(&self.game, action, &with) else {
            return Ok(Err(format!("`{action}` is not an action.")));
        };
        Ok(self
            .judge_inputs(def, mover, inputs, Answerer::Player, true)?
            .map(|judged| earlier_of(&judged.values)))
    }
    /// What the module needs to preview `action` for `mover`, if it reads
    /// only what `viewer` may see (see Map previews in docs/page/maps.md).
    #[cfg_attr(
        feature = "trace",
        tracing::instrument(level = "info", name = "preview", skip_all)
    )]
    pub fn preview_plan(&self, mover: EntityId, action: &str, viewer: Viewer) -> Option<Plan> {
        let wanted = self.wanted_of(mover, action, &Inputs::new())?;
        let mut reads = Reads::new(&self.game);
        let wants = reads.input(wanted)?;
        let values = self.read_values(mover, &mut reads, viewer)?;
        let writes_anything = !reads.words.is_empty() || !reads.places.is_empty();
        if writes_anything {
            let on = self.world.map_of(&self.game, mover);
            let known = self.known_to_mover(mover, viewer).ok().flatten();
            let senses = on.map(|m| self.senses_held(m, viewer)).unwrap_or_default();
            if !reads.names_only_what_is_known(known.as_ref(), &senses) {
                return None;
            }
        }
        let functions = reads.functions.iter();
        let functions = functions.filter_map(|f| self.game.function(f).cloned());
        Some(Plan {
            wants,
            values,
            functions: functions.collect(),
        })
    }
    /// The values of the attributes `reads` found, as far as `viewer` may
    /// see them, or `None` if they may not. An attribute worked out from
    /// others counts as reading those. A value naming an entity would need
    /// that entity, so is left to the server.
    fn read_values(
        &self,
        mover: EntityId,
        reads: &mut Reads,
        viewer: Viewer,
    ) -> Option<BTreeMap<String, Value>> {
        let entity_type = &self.world.entity(mover)?.entity_type;
        let mut done = BTreeSet::new();
        let mut values = BTreeMap::new();
        while let Some(name) = reads.attributes.difference(&done).next().cloned() {
            done.insert(name.clone());
            if matches!(name.as_str(), "position" | "facing") {
                continue;
            }
            if let Some(a) = self.game.attribute(entity_type, &name) {
                if a.hidden || !self.sees_attribute(a.visible.as_ref(), mover, viewer) {
                    return None;
                }
            } else {
                let d = self.game.derived(entity_type, &name)?;
                let seen = !d.hidden && self.sees_attribute(d.visible.as_ref(), mover, viewer);
                if !seen || !reads.derived(&d.value) {
                    return None;
                }
            }
            let value = self.eval().attribute(None, mover, &name).ok()?;
            if holds_an_entity(&value) {
                return None;
            }
            values.insert(name, value);
        }
        Some(values)
    }
    /// The route the server would take to a cell, by `action`, if there is
    /// one, e.g. for a client with no map which names where to go.
    pub fn find_route(
        &self,
        mover: EntityId,
        action: &str,
        to: Point,
        viewer: Viewer,
    ) -> Result<Option<Vec<Point>>, EvalError> {
        let reach = self.reach(mover, action, viewer)?;
        let on = self.world.map_of(&self.game, mover);
        let on = on.and_then(|m| self.world.maps.get(&m));
        // A measured map has no search: a straight line, to be judged as any.
        if matches!(on.map(|m| m.def.grid), Some(Grid::Measured { .. })) {
            return Ok(reach.map(|_| vec![to]));
        }
        Ok(reach.and_then(|r| {
            let usable = r.cells.get(&to).is_some_and(|c| c.can_stop);
            r.route_to(to).filter(|_| usable)
        }))
    }
    /// Looks at what a client gave for a path, point or area. Nothing here
    /// says more than the mover can know: it is judged on the known map.
    pub(super) fn resolve_map_input(
        &self,
        input: &InputDef,
        mover: EntityId,
        given: Option<&Input>,
        by: Answerer,
        values: &BTreeMap<String, Value>,
    ) -> Refusable<(Value, Input)> {
        let earlier = earlier_of(values);
        let Some(wanted) = &input.wants else {
            return Ok(Err("That action asks for nothing else.".into()));
        };
        let viewer = Self::chooser(Some(mover), by);
        let version = self
            .world
            .map_of(&self.game, mover)
            .and_then(|m| self.world.maps.get(&m))
            .map(|m| m.version);
        Ok(match (wanted, given) {
            (Wants::Path(def), Some(Input::Path { path, .. })) => {
                self.resolve_path(def, mover, path, viewer)?.map(|()| {
                    let points = path.iter().copied().map(Value::Point).collect();
                    let recorded = Input::Path {
                        path: path.clone(),
                        version,
                    };
                    (Value::List(points), recorded)
                })
            }
            (Wants::Point(def), Some(Input::Point { point, .. })) => self
                .known_for_judging(mover, viewer, |eval, known| {
                    judge_point(eval, known, def, mover, *point, &earlier)
                })?
                .map(|()| {
                    let recorded = Input::Point {
                        point: *point,
                        version,
                    };
                    (Value::Point(*point), recorded)
                }),
            (Wants::Area(def), Some(Input::Area { area, .. })) => self
                .known_for_judging(mover, viewer, |eval, known| {
                    judge_area(eval, known, def, mover, *area, &earlier)
                })?
                .map(|shape| {
                    let recorded = Input::Area {
                        area: *area,
                        shape: Some(shape),
                        version,
                    };
                    (Value::Area(shape), recorded)
                }),
            (wanted, _) => Err(format!("This action needs a {}.", wanted.kind())),
        })
    }
    /// Whether a route will do. It may run into what the mover does not know
    /// of, and the walk stops there. With `through`, it may run into what it
    /// does know of, too.
    fn resolve_path(
        &self,
        def: &PathDef,
        mover: EntityId,
        path: &[Point],
        viewer: Viewer,
    ) -> Refusable<()> {
        let name = self.name(mover);
        let (Some(start), Some(on)) = (
            self.world.position(mover),
            self.known_to_mover(mover, viewer)?,
        ) else {
            return Ok(Err(format!("{name} is not standing on a map.")));
        };
        let eval = self.eval().knowing(&on);
        let known = on.for_mover(&eval, mover)?;
        let steps = match route_steps(&known.grid, &known.diagonals, start, path) {
            Ok(steps) => steps,
            Err(why) => return Ok(Err(format!("That route will not do: {why}."))),
        };
        // The same words for all of it, as this must say nothing of why.
        let token = Token::grounded(start, known.size);
        if let Some(cells) = on.step_cells(token)
            && steps
                .iter()
                .any(|s| !cells.contains(&lattice_cell(on.grid, s.to)))
        {
            return Ok(Err("There is nothing there to aim at.".to_string()));
        }
        let scope = Scope::of_self(Some(mover));
        let mut total = Decimal::ZERO;
        let terrain = on.terrain_with_zones();
        for step in &steps {
            let ground = (on.grid, terrain.as_slice());
            let cost = previews::step_cost(&eval, def.cost.as_ref(), &scope, ground, step, None)?;
            total = total.checked_add(cost).unwrap_or(total);
        }
        if let Some(limit) = &def.limit
            && let Some(limit) = previews::number(&eval, limit, &scope, "`limit`")?
            && total > limit
        {
            return Ok(Err(format!(
                "That route costs {total}, and {name} can go {limit}."
            )));
        }
        let through = match &def.through {
            Some(e) => eval.or_if_unseen(true, || eval.condition(e, &scope))?,
            None => true,
        };
        // The corners of a measured route are the player's own, and no leg
        // of it can be drawn through a wall they know of.
        let measured = matches!(known.grid, Grid::Measured { .. });
        let last = steps.last().map(|s| s.to);
        let stopped = steps.iter().any(|s| {
            known.walled(s.from, s.to) && (measured || !through)
                || (!through && !known.enterable(s.to))
                || (!through && Some(s.to) == last && !known.can_stop(s.to))
        });
        Ok(if stopped {
            Err("That route goes through something in the way.".to_string())
        } else {
            Ok(())
        })
    }
    /// Whether free move is on, and what says so: the GM, then the scenario,
    /// then the game system (see Free move in docs/engine/maps.md).
    pub fn free_move_is(&self) -> FreeMoveSummary {
        let space = self.game.system.space.as_ref();
        let (on, set_by) = match (self.world.free_move, self.game.scenario.free_move) {
            (Some(on), _) => (on, "gm"),
            (None, Some(on)) => (on, "scenario"),
            (None, None) => (space.is_some_and(|s| s.free_move), "system"),
        };
        // Where the GM has not said, a map may say for itself
        let maps = if self.world.free_move.is_some() {
            std::collections::BTreeMap::new()
        } else {
            let own = self.world.maps.iter();
            let own = own.filter_map(|(id, m)| m.def.free_move.map(|on| (id.0, on)));
            own.filter(|(_, own)| *own != on).collect()
        };
        FreeMoveSummary {
            on,
            set_by: set_by.to_string(),
            maps,
        }
    }
    /// Whether free move is on for `map`: the GM's switch, then what the map
    /// says, then the scenario's and the game system's.
    pub fn free_move_on(&self, map: EntityId) -> bool {
        let summary = self.free_move_is();
        summary.maps.get(&map.0).copied().unwrap_or(summary.on)
    }
    /// What the rules would have said of `mover` going to `goal`, as far as
    /// `viewer` knows: by its first `path` action it can take, or else its
    /// first, with why it cannot. A game with none has nothing to compare.
    pub fn free_move_warnings(
        &self,
        mover: EntityId,
        goal: Point,
        viewer: Viewer,
    ) -> Result<Vec<String>, EvalError> {
        let options = if viewer.gm {
            self.options_for(mover)
        } else {
            self.options_told(mover, viewer)
        };
        let paths = options
            .iter()
            .filter(|o| o.wants.values().any(|w| w.kind == "path"));
        let paths: Vec<&ActionOption> = paths.collect();
        let open = paths.iter().find(|o| o.unavailable.is_none());
        let Some(option) = open.or(paths.first()) else {
            return Ok(Vec::new());
        };
        let said = option.reason.iter().map(|m| self.render_for(m, viewer));
        let mut out: Vec<String> = said.collect();
        let (Some(path), Some(start), Some(known)) = (
            self.path_of(&option.action),
            self.world.position(mover),
            self.known_to_mover(mover, viewer)?,
        ) else {
            return Ok(out);
        };
        let eval = self.eval().knowing(&known);
        let map = known.for_mover(&eval, mover)?;
        let words = self.units();
        let at = (mover, start);
        let said = rules_would_say(&eval, &known, &map, at, goal, path, &words)?;
        out.extend(said);
        Ok(out)
    }
    /// Why `mover` cannot make a free move to `goal`, in words, if it cannot.
    /// Each thing a walk asks is asked here, but those which it skips on
    /// purpose: walls, turns and cost.
    pub fn free_move_refused(
        &self,
        mover: EntityId,
        goal: Point,
        viewer: Viewer,
    ) -> Result<Option<String>, EvalError> {
        if let Some(reason) = self.tick_refusal() {
            return Ok(Some(reason));
        }
        let name = self.name(mover);
        let standing = self.world.entity(mover).and_then(|e| e.location.as_ref());
        let standing = standing.filter(|l| matches!(l, Location::Map { at: Some(_), .. }));
        let Some(Location::Map { map, .. }) = standing else {
            return Ok(Some(format!("{name} is not standing on a map.")));
        };
        let Some(known) = self.known(*map, viewer)? else {
            return Ok(Some(format!("{name} is not standing on a map.")));
        };
        if !known.knows_cell(goal) {
            // The same words for all of it, as this must say nothing of why.
            return Ok(Some("There is nothing there to aim at.".to_string()));
        }
        let token = Token::grounded(goal, maps::token_size(&self.eval(), mover)?);
        let fits = known
            .grid
            .footprint(token)
            .iter()
            .all(|c| known.knows_cell(*c));
        Ok((!fits).then(|| format!("{name} does not fit there.")))
    }
    /// Moves a player's character with no action (see Free move in docs/engine/maps.md).
    /// The GM hears of what the rules would have said, from all there is, so
    /// it can say what the mover could not know.
    pub fn free_move(
        &mut self,
        mover: EntityId,
        goal: Point,
        by: Answerer,
    ) -> Result<Outcome, GameError> {
        let actor = self.acted_by(Some(mover), by);
        let viewer = Self::chooser(Some(mover), by);
        let broken = |game: &Self, e: EvalError| Outcome::Halted {
            reason: game.error_text(&e),
        };
        let refused = match self.free_move_refused(mover, goal, viewer) {
            Ok(refused) => refused,
            Err(e) => return Ok(broken(self, e)),
        };
        if let Some(reason) = refused {
            let entry = self.entry(
                &actor,
                None,
                Some(mover),
                EntryKind::RejectedAction {
                    action: "free move".into(),
                    inputs: Inputs::new(),
                    reason: vec![Segment::Text(reason.clone())],
                    out_of_turn: false,
                },
            );
            self.storage.append(std::slice::from_ref(&entry))?;
            self.timeline.push(entry);
            return Ok(Outcome::Rejected { reason });
        }
        let broke = match self.free_move_warnings(mover, goal, Viewer::gm(Some(mover))) {
            Ok(broke) => broke,
            Err(e) => return Ok(broken(self, e)),
        };
        let name = self.name(mover);
        let mut run = TickRun::new(
            &self.game,
            &self.world,
            &self.timeline,
            self.clock.now(),
            "free move",
        );
        let before = run.inside(&[mover]);
        run.free_step(mover, goal, &actor);
        if !broke.is_empty() {
            let title = format!("{name} made a free move.");
            let note = format!(
                "{name} made a free move to ({}, {}). {}",
                goal.x,
                goal.y,
                broke.join(" ")
            );
            run.remind(mover, goal, title, note);
        }
        // It sets nothing off but a note, as a GM's move does.
        let cause = run.written.entries.first().map_or(0, |e| e.id);
        let result = run
            .accept_as_it_is()
            .and_then(|()| run.notes_for_moves(&before, cause));
        let (world, entries, result) = run.end(result);
        self.finish(world, entries, result, "")
    }
    /// Clears a note for the GM. This is housekeeping, and not on the
    /// Timeline, as nothing in the game changed. False if it is not there.
    pub fn clear_reminder(&mut self, id: u64) -> Result<bool, GameError> {
        self.take_reminder(id).map(|r| r.is_some())
    }
    /// Clears a note, and gives it.
    fn take_reminder(&mut self, id: u64) -> Result<Option<crate::world::Reminder>, GameError> {
        let found = self.world.reminders.iter().find(|r| r.id == id).cloned();
        if found.is_none() {
            return Ok(None);
        }
        self.world.reminders.retain(|r| r.id != id);
        self.storage.commit(&self.world, &[])?;
        Ok(found)
    }
    /// **Remind me again**: clears a note, and sets back the trigger which
    /// left it, which is an edit. `None` if there is no such note.
    pub fn remind_again(&mut self, id: u64) -> Result<Option<Outcome>, GameError> {
        let Some(found) = self.take_reminder(id)? else {
            return Ok(None);
        };
        let (Some(map), Some(trigger)) = (found.map, found.trigger) else {
            return Ok(Some(Outcome::Rejected {
                reason: "No trigger left that note, so there is nothing to set again.".to_string(),
            }));
        };
        let change = crate::world::TriggerChange::Rearm { id: trigger };
        let edit = crate::world::Edit::Trigger { map, change };
        self.edit(edit, None).map(Some)
    }
    /// Adds a drawing. It is kept in the world, off the Timeline, as it is
    /// not part of the game (see Drawings and pings in docs/engine/maps.md).
    pub fn draw(
        &mut self,
        map: EntityId,
        mut drawing: maps::Drawing,
        viewer: Viewer,
    ) -> Result<Result<u64, String>, GameError> {
        const KINDS: [&str; 5] = ["line", "arrow", "box", "circle", "text"];
        let Some(held) = self.world.maps.get(&map) else {
            return Ok(Err("that map has no positions".to_string()));
        };
        let grid = held.def.grid;
        if !KINDS.contains(&drawing.kind.as_str()) {
            return Ok(Err(format!("a drawing is one of {}", KINDS.join(", "))));
        }
        if drawing.points.is_empty() || drawing.points.len() > 200 {
            return Ok(Err("a drawing has from 1 to 200 points".to_string()));
        }
        if let Some(p) = drawing.points.iter().find(|p| !grid.contains(p.0)) {
            return Ok(Err(format!("({}, {}) is not on this map", p.0.x, p.0.y)));
        }
        // Plain text of at most 500 letters, as another client may not show
        // it as text (see Drawings in ENGINE.md)
        if let Some(text) = drawing.text.take() {
            match crate::written::plain_text_within(&text, "a drawing's text", 500) {
                Ok(kept) => drawing.text = Some(kept),
                Err(why) => return Ok(Err(why)),
            }
        }
        if drawing.kind == "text" && drawing.text.as_ref().is_none_or(|t| t.trim().is_empty()) {
            return Ok(Err("give the drawing some text".to_string()));
        }
        if held.drawings.len() >= maps::MAX_DRAWINGS {
            return Ok(Err(format!(
                "a map can have at most {} drawings; remove some first",
                maps::MAX_DRAWINGS
            )));
        }
        if drawing.secret && !viewer.gm {
            return Ok(Err("only the GM can draw for the GM alone".to_string()));
        }
        drawing.id = held.drawings.iter().map(|d| d.id).max().unwrap_or(0) + 1;
        drawing.author = if viewer.gm { None } else { viewer.character };
        let id = drawing.shown_id();
        if let Some(held) = self.world.maps.get_mut(&map) {
            held.drawings.push(drawing);
        }
        self.storage.commit(&self.world, &[])?;
        Ok(Ok(id))
    }
    /// Removes a drawing, by the number they are told, for its author or the
    /// GM. `None` if it is not one they can see, and otherwise whether they
    /// may.
    pub fn rub_out(
        &mut self,
        map: EntityId,
        id: u64,
        viewer: Viewer,
    ) -> Result<Option<bool>, GameError> {
        let held = self.world.maps.get(&map);
        let found = held.and_then(|m| m.drawings.iter().find(|d| d.shown_id() == id));
        let Some(drawing) = found.filter(|d| viewer.gm || !d.secret) else {
            return Ok(None);
        };
        if !viewer.gm && (drawing.author.is_none() || drawing.author != viewer.character) {
            return Ok(Some(false));
        }
        if let Some(held) = self.world.maps.get_mut(&map)
            && let Some(at) = held.drawings.iter().position(|d| d.shown_id() == id)
        {
            held.drawings.remove(at);
        }
        self.storage.commit(&self.world, &[])?;
        Ok(Some(true))
    }
    /// Runs a judgement of a point or area on what `viewer` knows.
    fn known_for_judging<T>(
        &self,
        mover: EntityId,
        viewer: Viewer,
        judge: impl FnOnce(&crate::eval::Eval, &Known) -> Refusable<T>,
    ) -> Refusable<T> {
        match self.known_to_mover(mover, viewer)? {
            Some(known) => judge(&self.eval().knowing(&known), &known),
            None => Ok(Err("That needs somewhere to start from.".to_string())),
        }
    }
}

/// Leaves in what stops things only what a viewer can know of: a sense they
/// do not have is not named (see Who sees what in docs/engine/maps.md).
fn keep_to_own_senses(known: &mut Known, senses: &BTreeSet<String>) {
    let keep = |stops: &mut Vec<String>| {
        stops.retain(|s| s == STOPS_MOVE || s == STOPS_SENSES || senses.contains(s));
    };
    known.walls.iter_mut().for_each(|w| keep(&mut w.stops));
    known.barriers.iter_mut().for_each(|b| keep(&mut b.stops));
    known.token_stops.values_mut().for_each(keep);
    known.zones.iter_mut().for_each(|z| keep(&mut z.stops));
}

/// Leaves in `known` only what borders or is on a known cell, so that nothing
/// says what the rest of the map is like. Land and regions become the cells
/// of them which are known.
fn limit_to(known: &mut Known, knowledge: &Knowledge) {
    let board = &knowledge.board;
    let cells = board.points(&knowledge.all);
    known.walls = known
        .walls
        .iter()
        .flat_map(|w| sight::known_parts(board, w, &knowledge.all))
        .collect();
    let diagonals = known.diagonals.clone();
    let measure = Measure {
        grid: known.grid,
        diagonals: &diagonals,
    };
    let in_sight = |covers: &Coverage| -> Coverage {
        let on = |c: &&Point| match covers {
            Coverage::Cells(have) => have.contains(c),
            Coverage::Area(area) => measure.covers(area, **c).unwrap_or(false),
        };
        Coverage::Cells(cells.iter().filter(on).copied().collect())
    };
    let empty = |c: &Coverage| matches!(c, Coverage::Cells(cells) if cells.is_empty());
    for land in &mut known.terrain {
        land.covers = in_sight(&land.covers);
    }
    known.terrain.retain(|t| !empty(&t.covers));
    for region in &mut known.regions {
        region.covers = in_sight(&region.covers);
    }
    known.regions.retain(|r| !empty(&r.covers));
    for ground in &mut known.grounds {
        ground.covers = in_sight(&ground.covers);
    }
    known.grounds.retain(|g| !empty(&g.covers));
    for zone in &mut known.zones {
        zone.cells.retain(|c| cells.contains(c));
    }
    known.zones.retain(|z| !z.cells.is_empty());
    known.cells = Some(cells);
}

/// Whether a value is or holds an entity.
fn holds_an_entity(value: &Value) -> bool {
    match value {
        Value::Entity(_) => true,
        Value::List(items) => items.iter().any(holds_an_entity),
        Value::Object(fields) => fields.values().any(holds_an_entity),
        _ => false,
    }
}

impl<'a> Reading<'a> {
    /// What `viewer` may know of a map with positions: the one place what
    /// they are told of it comes from. While a tick waits, a walker is where
    /// it has got to (see `shown_position`).
    pub fn known(&self, map: EntityId, viewer: Viewer) -> Result<Option<Known>, EvalError> {
        let Some(on) = self.world.maps.get(&map) else {
            return Ok(None);
        };
        let eval = self.eval();
        let knowledge = self.knowledge(map, viewer);
        // `can_see` goes by the world, so one who walks out of what the viewer
        // finds is shown where the world has it, not on a cell they do not know.
        let tokens: Vec<(EntityId, Token)> = maps::tokens_on(&eval, map, None)?
            .into_iter()
            .filter(|(id, _)| self.can_see(*id, viewer))
            .map(|(id, token)| {
                let at = self.shown_position(id).unwrap_or(token.at);
                let shown = knowledge.as_ref().is_none_or(|k| k.finds(at));
                let at = if shown { at } else { token.at };
                (id, Token { at, ..token })
            })
            .collect();
        let barriers = self.barriers_known(map, viewer, knowledge.as_ref())?;
        let mut token_stops = BTreeMap::new();
        for (id, _) in &tokens {
            let stops = maps::token_stops(&eval, *id)?;
            if !stops.is_empty() {
                token_stops.insert(*id, stops);
            }
        }
        let regions = on.def.regions.iter().filter(|r| viewer.gm || r.visible);
        let zones = self.zones_shown(map, viewer)?;
        let mut known = Known {
            map,
            grid: on.def.grid,
            diagonals: self.game.diagonals().to_vec(),
            walls: on.def.walls.clone(),
            terrain: on.def.terrain.clone(),
            regions: regions.cloned().collect(),
            grounds: on.def.grounds.clone(),
            tokens,
            barriers,
            token_stops,
            cells: None,
            unseen: self.unseen_by(viewer),
            zones,
        };
        if let Some(knowledge) = &knowledge {
            limit_to(&mut known, knowledge);
        }
        if !viewer.gm {
            let senses = self.senses_of_viewer(viewer, knowledge.as_ref());
            keep_to_own_senses(&mut known, &senses);
        }
        if !viewer.editing {
            for wall in &mut known.walls {
                wall.id = maps::opaque_id(&wall.line);
            }
        }
        Ok(Some(known))
    }

    /// The zones on a map `viewer` is shown: of what they can see, a status's
    /// zone only if they can see the status too, and as the zone's own
    /// `visible` says. The GM is shown them all (see Zones in docs/dsl/maps.md).
    fn zones_shown(
        &self,
        map: EntityId,
        viewer: Viewer,
    ) -> Result<Vec<maps::KnownZone>, EvalError> {
        let Some(held) = self.world.maps.get(&map) else {
            return Ok(Vec::new());
        };
        let eval = self.eval();
        let measure = charming_rpg_dsl::geometry::Measure {
            grid: held.def.grid,
            diagonals: self.game.diagonals(),
        };
        let mut out = Vec::new();
        for c in crate::zones::carriers(self.game, self.world) {
            let shown = self.can_see(c.bearer, viewer)
                && (c.instance.is_none() || self.can_see(c.key, viewer))
                && self.sees(c.zone.visible.as_ref(), c.bearer, viewer);
            if !shown {
                continue;
            }
            let Some((on, areas)) = crate::zones::cover(&eval, &c)? else {
                continue;
            };
            if on != map {
                continue;
            }
            let cells = crate::zones::cells(&areas, &measure);
            let label = match (&c.zone.label, c.instance) {
                (Some(label), _) => label.clone(),
                (None, Some(_)) => match self.game.status(c.declared) {
                    Some(def) => eval.text(&def.label, &Scope::of_self(Some(c.bearer)))?,
                    None => c.declared.to_string(),
                },
                (None, None) => self.name(c.bearer),
            };
            out.push(maps::KnownZone {
                label,
                color: c.zone.color.clone(),
                cells: cells.into_iter().collect(),
                terrain: match &c.zone.terrain {
                    Some(e) => crate::zones::names(&eval, e, &c)?,
                    None => Vec::new(),
                },
                stops: match &c.zone.stops {
                    Some(e) => crate::zones::names(&eval, e, &c)?,
                    None => Vec::new(),
                },
            });
        }
        Ok(out)
    }

    /// Every entity `viewer` cannot see.
    fn unseen_by(&self, viewer: Viewer) -> BTreeSet<EntityId> {
        if viewer.gm {
            return BTreeSet::new();
        }
        let ids = self.world.things().map(|e| e.id);
        ids.filter(|id| !self.can_see(*id, viewer)).collect()
    }

    /// The barriers a viewer knows of. Those beside what they see now are as
    /// they are now, and the rest as they were last seen, so a door opened in
    /// a room someone has left stays shut to them.
    fn barriers_known(
        &self,
        map: EntityId,
        viewer: Viewer,
        knowledge: Option<&Knowledge>,
    ) -> Result<Vec<maps::Barrier>, EvalError> {
        let mut barriers = maps::barriers_on(&self.eval(), map)?;
        barriers.retain(|b| self.visible_to_all_but_fog(b.entity, viewer));
        let Some(knowledge) = knowledge else {
            return Ok(barriers);
        };
        let memory = self.barriers_remembered(map, viewer);
        let Some(memory) = memory else {
            barriers.retain(|b| sight::borders(&knowledge.board, &b.line, &knowledge.all));
            return Ok(barriers);
        };
        let mut now = knowledge.own.clone();
        knowledge.visible.values().for_each(|c| now.union(c));
        barriers.retain(|b| sight::borders(&knowledge.board, &b.line, &now));
        let there = |id: EntityId| {
            self.world.entity(id).is_some() && self.visible_to_all_but_fog(id, viewer)
        };
        for (id, seen) in memory {
            if there(id)
                && !barriers.iter().any(|b| b.entity == id)
                && sight::borders(&knowledge.board, &seen.line, &knowledge.all)
            {
                barriers.push(maps::Barrier {
                    entity: id,
                    line: seen.line,
                    stops: seen.stops,
                    locked: seen.locked,
                    seen_as: Some(seen.name),
                });
            }
        }
        barriers.sort_by_key(|b| b.entity);
        Ok(barriers)
    }

    fn path_of(&self, action: &str) -> Option<&'a PathDef> {
        match self.game.action(action)?.map_input()?.wants.as_ref()? {
            Wants::Path(path) => Some(path),
            _ => None,
        }
    }

    /// Every cell `mover` can reach by `action`, from what `viewer` knows.
    /// `None` if the action asks for no path, or `mover` is not standing on a
    /// map. A measured map has no search, so its answer has no cells, and
    /// `limit` is what a client works with.
    pub fn reach(
        &self,
        mover: EntityId,
        action: &str,
        viewer: Viewer,
    ) -> Result<Option<Reach>, EvalError> {
        let Some(path) = self.path_of(action) else {
            return Ok(None);
        };
        let Some(start) = self.world.position(mover) else {
            return Ok(None);
        };
        let Some(known) = self.known_to_mover(mover, viewer)? else {
            return Ok(None);
        };
        let eval = self.eval().knowing(&known);
        let map = known.for_mover(&eval, mover)?;
        reach_on(&eval, &known, &map, (mover, start), path).map(Some)
    }

    /// What `viewer` may know of the map `mover` is on.
    fn known_to_mover(&self, mover: EntityId, viewer: Viewer) -> Result<Option<Known>, EvalError> {
        match self.world.map_of(self.game, mover) {
            Some(map) => self.known(map, viewer),
            None => Ok(None),
        }
    }

    /// An action's input, if `mover` can take it: the first asking for a
    /// path, point or area which is not among those `given`, as inputs are
    /// chosen in order, so a wall's end is lit as its end, not its start
    /// (see Several inputs in docs/dsl/actions.md). With all of them given, the first.
    pub(crate) fn wanted_of(
        &self,
        mover: EntityId,
        action: &str,
        given: &Inputs,
    ) -> Option<&'a Wants> {
        let def = self.game.action(action);
        let of_type = self.world.entity(mover).map(|e| e.entity_type.as_str());
        let def = def.filter(|a| of_type.is_some_and(|t| self.game.is_a(t, &a.actor)))?;
        let mut places = def.inputs.iter().filter(|i| i.wants.is_some());
        let next = places.clone().find(|i| !given.contains_key(&i.name));
        next.or_else(|| places.next())?.wants.as_ref()
    }
}

/// The inputs chosen so far which an area or a point reads as
/// `input.<name>`: those of the action itself, not its source, modifiers or
/// settings.
fn earlier_of(values: &BTreeMap<String, Value>) -> Earlier {
    let own = |k: &&String| ![SOURCE, WITH, SETTING].contains(&k.as_str());
    values
        .iter()
        .filter(|(k, _)| own(k))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}
