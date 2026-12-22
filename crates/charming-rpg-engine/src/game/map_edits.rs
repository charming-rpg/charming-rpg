//! The GM changing a map (see Edits of a map in docs/engine/maps.md): walls, land, regions and its
//! settings. Each is an edit, so it is on the Timeline, sets nothing off, and
//! is refused while a Prompt waits.

use crate::actor::Actor;
use crate::words::possessive;
use charming_rpg_dsl::MARK_ICONS;
use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::expr::{Expr, ExprKind};
use charming_rpg_dsl::geometry::{Grid, Lattice, Orientation, Point, Segment, WallLine};
use charming_rpg_dsl::model::{
    Coverage, FogMode, GroundDef, LayerDef, LayerFilter, MAX_LAYERS, MAX_MAP_SIDE, MAX_MARKS,
    MAX_SITES, MAX_WALLS, MapDef, MarkDef, RegionDef, SITE_ICONS, STOPS_MOVE, STOPS_SENSES,
    SiteDef, TerrainDef, WallDef,
};

use super::edits::NewEntity;
use super::effects::{MovedBy, Planned};
use super::tick::TickRun;
use crate::eval::{EvalError, Ref};
use crate::maps::Map;
use crate::sight::{Board, CellSet};
use crate::timeline::EntryKind;
use crate::world::{
    Edit, EntityId, FogChange, LayerChange, LayerSettings, Location, MapSettings, NewBarrier,
    NewMark, NewSite, NewWall, SiteChange, World,
};

/// What a new map of a kind starts as, for what the GM leaves out.
const NEW_COLUMNS: u32 = 20;
const NEW_ROWS: u32 = 14;
const NEW_SCALE: i64 = 5;
const NEW_WIDTH: i64 = 100;
const NEW_HEIGHT: i64 = 70;

fn number(n: i64) -> Decimal {
    Decimal::from_int(n).unwrap_or(Decimal::ZERO)
}

/// A map's kind, as an edit names it.
fn kind_of(grid: Option<&Grid>) -> &'static str {
    match grid {
        Some(Grid::Square { .. }) => "square",
        Some(Grid::Hex { .. }) => "hex",
        Some(Grid::Measured { .. }) => "measured",
        None => "none",
    }
}

impl<'g> TickRun<'g> {
    fn map_mut(&mut self, map: EntityId) -> Result<&mut Map, EvalError> {
        let name = self.name_of(map);
        self.world.maps.get_mut(&map).ok_or_else(|| {
            EvalError::new(
                None,
                format!("{name} has no positions; give it a grid first"),
            )
        })
    }

    fn map_changed(&mut self, map: EntityId, what: String, cause: u64) {
        let secret = self.secret_edit;
        let kind = EntryKind::MapChanged { map, what, secret };
        self.push(&Actor::Gm, Some(cause), None, kind);
    }

    pub(super) fn edit_wall(
        &mut self,
        map: EntityId,
        add: Option<NewWall>,
        remove: Option<u64>,
        cause: u64,
    ) -> Result<(), EvalError> {
        match (add, remove) {
            (Some(new), None) => {
                let held = self.map_mut(map)?;
                if held.def.walls.len() >= MAX_WALLS {
                    return Err(format!("a map can have at most {MAX_WALLS} walls").into());
                }
                check_line(&held.def.grid, &new.line)?;
                let id = held.def.walls.iter().map(|w| w.id).max().unwrap_or(0) + 1;
                let stops = new
                    .stops
                    .unwrap_or_else(|| vec![STOPS_MOVE.into(), STOPS_SENSES.into()]);
                check_stops(self.game, &stops)?;
                let held = self.map_mut(map)?;
                held.def.walls.push(WallDef {
                    id,
                    line: new.line,
                    stops,
                    look: new.look.filter(|l| !l.is_empty()),
                    span: None,
                });
                held.version += 1;
                self.push(
                    &Actor::Gm,
                    Some(cause),
                    None,
                    EntryKind::WallAdded { map, wall: id },
                );
                Ok(())
            }
            (None, Some(id)) => {
                let held = self.map_mut(map)?;
                let before = held.def.walls.len();
                held.def.walls.retain(|w| w.id != id);
                if held.def.walls.len() == before {
                    return Err(format!("this map has no wall {id}").into());
                }
                held.version += 1;
                self.push(
                    &Actor::Gm,
                    Some(cause),
                    None,
                    EntryKind::WallRemoved { map, wall: id },
                );
                Ok(())
            }
            _ => Err("give `add` or `remove`, and not both".into()),
        }
    }

    /// Stands a barrier along a line: one there is, or one made now (see
    /// Doors are entities in docs/engine/maps.md). It stands where the line starts,
    /// as a scenario's `at` of corners or edges says, and with
    /// `clear_walls` takes the map's walls out from under it.
    pub(super) fn stand_barrier(
        &mut self,
        entity: Option<EntityId>,
        new: Option<NewBarrier>,
        map: Option<EntityId>,
        line: WallLine,
        clear_walls: bool,
        cause: u64,
    ) -> Result<(), EvalError> {
        let game = self.game;
        // What it is, to know it is a barrier before anything is made
        let entity_type = match (&entity, &new) {
            (Some(id), None) => self
                .world
                .entity(*id)
                .map(|e| e.entity_type.clone())
                .ok_or_else(|| EvalError::new(None, format!("there is no entity {}", id.0)))?,
            (None, Some(new)) => match (&new.definition, &new.entity_type) {
                (Some(d), None) => game
                    .definition(d)
                    .map(|d| d.entity_type.clone())
                    .ok_or_else(|| EvalError::new(None, format!("there is no definition `{d}`")))?,
                (None, Some(t)) => t.clone(),
                _ => return Err("give either a type or a definition".into()),
            },
            _ => return Err("give `entity`, or `new`, and not both".into()),
        };
        if game.barrier_of(&entity_type).is_none() {
            return Err(
                format!("`{entity_type}` has no `barrier`, so it cannot run along a line").into(),
            );
        }
        let on = entity.and_then(|id| match self.world.entity(id)?.location.as_ref()? {
            Location::Map { map, .. } => Some(*map),
            _ => None,
        });
        let Some(map) = map.or(on) else {
            return Err("say which map it runs along".into());
        };
        let held = self.map_mut(map)?;
        check_line(&held.def.grid, &line)?;
        let start = match &line {
            WallLine::Points(points) => points.first().copied(),
            WallLine::Edges(edges) => edges.first().and_then(|e| Point::whole(e.q, e.r)),
        }
        .ok_or_else(|| EvalError::new(None, "a barrier needs somewhere to run"))?;
        let id = match (entity, new) {
            (Some(id), _) => id,
            (None, Some(new)) => {
                // Named by a key, so a scenario can be written with it (see
                // Exporting a map in docs/engine/maps.md)
                let key = new.key.clone().or_else(|| {
                    let words = new.name.as_deref().unwrap_or(&entity_type);
                    let base = key_from(words);
                    let base = if base.is_empty() {
                        "barrier".to_string()
                    } else {
                        base
                    };
                    (1..)
                        .map(|n| {
                            if n == 1 {
                                base.clone()
                            } else {
                                format!("{base}_{n}")
                            }
                        })
                        .find(|k| self.world.by_key(k).is_none())
                });
                let made = NewEntity {
                    key,
                    name: new.name,
                    description: None,
                    entity_type: new.entity_type,
                    definition: new.definition,
                    location: Some(map),
                    values: new.values,
                };
                self.create_entity(made, &Actor::Gm, cause)?
            }
            (None, None) => return Err("give `entity`, or `new`".into()),
        };
        let planned = Planned::Move {
            entity: id,
            to: Some(Ref::Entity(map)),
            at: Some(start),
            by: MovedBy::Edit,
        };
        self.apply(planned, &Actor::Gm, cause)?;
        let held = self.map_mut(map)?;
        held.barriers.insert(id, line);
        held.version += 1;
        let name = self.name_of(id);
        self.map_changed(map, format!("{} line", possessive(&name)), cause);
        if clear_walls {
            self.clear_walls_under(map, id, cause)?;
        }
        Ok(())
    }

    /// Takes what of a map's walls lies along a barrier out from under it:
    /// a wall all along it goes, and one partly along it is cut, each part
    /// left a wall of its own, as it was drawn. Each is on the Timeline, as
    /// a wall removed and added.
    fn clear_walls_under(
        &mut self,
        map: EntityId,
        barrier: EntityId,
        cause: u64,
    ) -> Result<(), EvalError> {
        let held = self.map_mut(map)?;
        let grid = held.def.grid;
        let Some(line) = held.barriers.get(&barrier) else {
            return Ok(());
        };
        let under = grid.segments(line);
        let mut gone = Vec::new();
        let mut added = Vec::new();
        for wall in &held.def.walls {
            let left = match &wall.line {
                WallLine::Edges(edges) => {
                    let kept: Vec<_> = edges
                        .iter()
                        .filter(|e| {
                            let s = charming_rpg_dsl::geometry::hex_edge(**e);
                            !under
                                .iter()
                                .any(|u| charming_rpg_dsl::geometry::same_segment(s, *u))
                        })
                        .copied()
                        .collect();
                    if kept.len() == edges.len() {
                        continue;
                    }
                    if kept.is_empty() {
                        Vec::new()
                    } else {
                        vec![WallLine::Edges(kept)]
                    }
                }
                WallLine::Points(points) => {
                    let parts = grid.segments(&wall.line);
                    // A corner which is not on the lattice is left as it is
                    if parts.len() + 1 != points.len() {
                        continue;
                    }
                    let pieces: Vec<Vec<Segment>> = parts
                        .iter()
                        .map(|p| charming_rpg_dsl::geometry::cut(*p, &under))
                        .collect();
                    if pieces
                        .iter()
                        .zip(&parts)
                        .all(|(left, was)| left.as_slice() == [*was])
                    {
                        continue;
                    }
                    runs(pieces.into_iter().flatten())
                        .into_iter()
                        .map(|run| WallLine::Points(run.into_iter().map(corner).collect()))
                        .collect()
                }
            };
            gone.push(wall.id);
            for line in left {
                added.push(NewWall {
                    line,
                    stops: Some(wall.stops.clone()),
                    look: wall.look.clone(),
                });
            }
        }
        let held = self.map_mut(map)?;
        if held.def.walls.len() - gone.len() + added.len() > MAX_WALLS {
            return Err(format!("a map can have at most {MAX_WALLS} walls").into());
        }
        for id in gone {
            self.edit_wall(map, None, Some(id), cause)?;
        }
        for wall in added {
            self.edit_wall(map, Some(wall), None, cause)?;
        }
        Ok(())
    }

    pub(super) fn paint(
        &mut self,
        map: EntityId,
        (terrain, label, color): (String, Option<String>, Option<String>),
        cells: Vec<Point>,
        on: bool,
        cause: u64,
    ) -> Result<(), EvalError> {
        if terrain.trim().is_empty() {
            return Err("terrain needs a name".into());
        }
        let held = self.map_mut(map)?;
        let grid = held.def.grid;
        let cells = cells_on(grid, cells)?;
        let found = held
            .def
            .terrain
            .iter()
            .position(|t| t.name == terrain && matches!(t.covers, Coverage::Cells(_)));
        let index = if let Some(index) = found {
            index
        } else if on {
            held.def.terrain.push(TerrainDef {
                name: terrain.clone(),
                label: label.clone(),
                color: color.clone(),
                ground: None,
                covers: Coverage::Cells(Vec::new()),
                span: None,
            });
            held.def.terrain.len() - 1
        } else {
            return Err(format!("no cells of this map have `{terrain}`").into());
        };
        let entry = &mut held.def.terrain[index];
        if let Coverage::Cells(have) = &mut entry.covers {
            put_or_take(have, cells, on);
        }
        if color.is_some() {
            entry.color = color;
        }
        if label.is_some() {
            entry.label = label;
        }
        held.version += 1;
        self.map_changed(map, format!("terrain {terrain}"), cause);
        Ok(())
    }

    /// Puts a ground on cells, or takes it off them. The engine knows no
    /// tile set, so the server holds the name to those it has.
    pub(super) fn paint_ground(
        &mut self,
        map: EntityId,
        ground: String,
        cells: Vec<Point>,
        on: bool,
        cause: u64,
    ) -> Result<(), EvalError> {
        if ground.trim().is_empty() {
            return Err("a ground needs a name".into());
        }
        let held = self.map_mut(map)?;
        let grid = held.def.grid;
        let cells = cells_on(grid, cells)?;
        // A cell has one ground: painting one takes the others off it
        if on {
            for other in &mut held.def.grounds {
                if other.name != ground
                    && let Coverage::Cells(have) = &mut other.covers
                {
                    have.retain(|c| !cells.contains(c));
                }
            }
        }
        let found = held
            .def
            .grounds
            .iter()
            .position(|g| g.name == ground && matches!(g.covers, Coverage::Cells(_)));
        let index = if let Some(index) = found {
            index
        } else if on {
            held.def.grounds.push(GroundDef {
                name: ground.clone(),
                covers: Coverage::Cells(Vec::new()),
                span: None,
            });
            held.def.grounds.len() - 1
        } else {
            return Err(format!("no cells of this map have the ground `{ground}`").into());
        };
        if let Coverage::Cells(have) = &mut held.def.grounds[index].covers {
            put_or_take(have, cells, on);
        }
        held.def
            .grounds
            .retain(|g| !matches!(&g.covers, Coverage::Cells(c) if c.is_empty()));
        held.version += 1;
        self.map_changed(map, format!("ground {ground}"), cause);
        Ok(())
    }

    pub(super) fn edit_region(
        &mut self,
        map: EntityId,
        (name, label, visible): (String, Option<String>, Option<bool>),
        cells: Option<Vec<Point>>,
        remove: bool,
        cause: u64,
    ) -> Result<(), EvalError> {
        if name.trim().is_empty() {
            return Err("a region needs a name".into());
        }
        let held = self.map_mut(map)?;
        let grid = held.def.grid;
        if remove {
            let before = held.def.regions.len();
            held.def.regions.retain(|r| r.name != name);
            if held.def.regions.len() == before {
                return Err(format!("this map has no region `{name}`").into());
            }
        } else {
            let cells = cells.ok_or(EvalError::new(None, "a region needs `cells`"))?;
            let cells = cells_on(grid, cells)?;
            match held.def.regions.iter_mut().find(|r| r.name == name) {
                Some(region) => {
                    region.covers = Coverage::Cells(cells);
                    if label.is_some() {
                        region.label = label;
                    }
                    if let Some(visible) = visible {
                        region.visible = visible;
                    }
                }
                None => held.def.regions.push(RegionDef {
                    name: name.clone(),
                    label,
                    covers: Coverage::Cells(cells),
                    visible: visible.unwrap_or(true),
                    span: None,
                }),
            }
        }
        held.version += 1;
        self.map_changed(map, format!("region {name}"), cause);
        Ok(())
    }

    /// The **Sites** tool: puts a site on a map, changes, moves, finds,
    /// hides, shows or removes one (see Sites in docs/dsl/maps.md). A change to a
    /// site players cannot see does not raise the map's version.
    pub(super) fn edit_site(
        &mut self,
        map: EntityId,
        name: String,
        change: SiteChange,
        cause: u64,
    ) -> Result<(), EvalError> {
        let made = |new: &NewSite, run: &Self| -> Result<SiteDef, EvalError> {
            if new.to == map {
                return Err("a site cannot lead to its own map".into());
            }
            let to = run.world.entity(new.to);
            if !to.is_some_and(|e| run.game.is_map(&e.entity_type)) {
                return Err(format!("{} is not a map", run.name_of(new.to)).into());
            }
            let icon = new.icon.clone().unwrap_or_else(|| "pin".into());
            if !SITE_ICONS.contains(&icon.as_str()) {
                return Err(format!(
                    "`{icon}` is not a site's icon: one of {}",
                    SITE_ICONS.join(", ")
                )
                .into());
            }
            let key = to.and_then(|e| e.key.clone());
            Ok(SiteDef {
                name: name.clone(),
                at: new.at,
                to_entity: key.is_none().then_some(new.to.0),
                to: key.unwrap_or_default(),
                icon,
                label: new.label.clone().filter(|l| !l.trim().is_empty()),
                note: new.note.clone().filter(|n| !n.trim().is_empty()),
                found: new.found,
                visible: new.visible,
                span: None,
            })
        };
        if name.trim().is_empty() {
            return Err("a site needs a name".into());
        }
        let new = match &change {
            SiteChange::Add(new) | SiteChange::Set(new) => Some(made(new, self)?),
            _ => None,
        };
        let held = self.map_mut(map)?;
        let grid = held.def.grid;
        let on = |at: Point| cell_on(grid, at);
        let index = held.def.sites.iter().position(|s| s.name == name);
        let taken = |at: Point, sites: &[SiteDef]| {
            sites
                .iter()
                .find(|s| s.at == at && s.name != name)
                .map(|s| s.name.clone())
        };
        let was_visible = index.is_some_and(|i| held.def.sites[i].visible);
        let what = match (change, index) {
            (SiteChange::Add(_), Some(_)) => {
                return Err(format!("this map already has a site `{name}`").into());
            }
            (SiteChange::Add(_) | SiteChange::Set(_), at) => {
                let Some(mut site) = new else {
                    return Ok(());
                };
                if at.is_none() && held.def.sites.len() >= MAX_SITES {
                    return Err(format!("a map can have at most {MAX_SITES} sites").into());
                }
                site.at = on(site.at)?;
                if let Some(other) = taken(site.at, &held.def.sites) {
                    return Err(format!("site `{other}` is on that cell already").into());
                }
                match at {
                    Some(i) => held.def.sites[i] = site,
                    None => held.def.sites.push(site),
                }
                format!("site {name}")
            }
            (_, None) => return Err(format!("this map has no site `{name}`").into()),
            (SiteChange::Move { at }, Some(i)) => {
                let at = on(at)?;
                if let Some(other) = taken(at, &held.def.sites) {
                    return Err(format!("site `{other}` is on that cell already").into());
                }
                held.def.sites[i].at = at;
                format!("site {name} moved")
            }
            (SiteChange::Found { found }, Some(i)) => {
                held.def.sites[i].found = found;
                if !found {
                    for sites in held.found.values_mut() {
                        sites.remove(&name);
                    }
                }
                format!("site {name} {}", if found { "found" } else { "not found" })
            }
            (SiteChange::Show { visible }, Some(i)) => {
                held.def.sites[i].visible = visible;
                format!("site {name} {}", if visible { "shown" } else { "hidden" })
            }
            (SiteChange::Remove, Some(i)) => {
                held.def.sites.remove(i);
                for sites in held.found.values_mut() {
                    sites.remove(&name);
                }
                format!("site {name} removed")
            }
        };
        let now_visible = held.def.sites.iter().any(|s| s.name == name && s.visible);
        if was_visible || now_visible {
            held.version += 1;
        }
        self.map_changed(map, what, cause);
        Ok(())
    }

    /// The **Fog** tool. On a map with `fog = "manual"` it says what players
    /// are shown. With `fog = "sight"` it changes what they remember, for
    /// every group and sense.
    pub(super) fn edit_fog(
        &mut self,
        map: EntityId,
        change: FogChange,
        cause: u64,
    ) -> Result<(), EvalError> {
        let plain = self.game.senses();
        let held = self.map_mut(map)?;
        let board = Board::of(held.def.grid);
        let size = board.size();
        let (shown, on, what) = match change {
            FogChange::Reset { group } => {
                match &group {
                    Some(group) => {
                        held.fog.seen.remove(group);
                        held.fog.barriers.remove(group);
                    }
                    None => held.fog = Default::default(),
                }
                held.version += 1;
                let whose = group.unwrap_or_else(|| "everyone".to_string());
                self.map_changed(map, format!("fog reset for {whose}"), cause);
                return Ok(());
            }
            FogChange::All { revealed } => (CellSet::all(size), revealed, "all of it"),
            FogChange::Cells { cells, revealed } => {
                if let Some(p) = cells.iter().find(|p| !board.grid.contains(**p)) {
                    return Err(format!("the cell ({}, {}) is not on this map", p.x, p.y).into());
                }
                (board.set_of(cells), revealed, "cells")
            }
        };
        let change_of = |runs: &mut crate::sight::Runs| {
            let mut now = CellSet::from_runs(size, runs);
            if on {
                now.union(&shown);
            } else {
                now.remove_all(&shown);
            }
            *runs = now.runs();
        };
        if held.def.fog == FogMode::Sight {
            for senses in held.fog.seen.values_mut() {
                for sense in &plain {
                    change_of(senses.entry(sense.name.clone()).or_default());
                }
            }
        } else {
            change_of(&mut held.fog.revealed);
        }
        held.version += 1;
        let word = if on { "revealed" } else { "hidden" };
        self.map_changed(map, format!("fog {word}, {what}"), cause);
        Ok(())
    }

    /// The **Layers** tool. A layer changes what is shown and nothing else,
    /// and it is recorded, as showing players something is part of what
    /// happened (see Maps on the Timeline in docs/engine/maps.md).
    pub(super) fn edit_layer(
        &mut self,
        map: EntityId,
        name: String,
        change: LayerChange,
        cause: u64,
    ) -> Result<(), EvalError> {
        if name.trim().is_empty() {
            return Err("a layer needs a name".into());
        }
        let senses = self.game.senses();
        let secret = self.secret_edit;
        let held = self.map_mut(map)?;
        let found = held.def.layers.iter().position(|l| l.name == name);
        let what = match (change, found) {
            (LayerChange::Add(_), Some(_)) => {
                return Err(format!("this map has a layer `{name}`").into());
            }
            (LayerChange::Add(_), None) if held.def.layers.len() >= MAX_LAYERS => {
                return Err(format!("a map can have at most {MAX_LAYERS} layers").into());
            }
            (LayerChange::Add(set), None) => {
                let mut layer = LayerDef {
                    name: name.clone(),
                    label: None,
                    image: None,
                    from: None,
                    sense: None,
                    visible: None,
                    opacity: Decimal::from_int(1).unwrap_or(Decimal::ZERO),
                    tint: None,
                    filter: None,
                    above: false,
                    marks: Vec::new(),
                    span: None,
                };
                apply_layer(&mut layer, &set, &senses)?;
                held.def.layers.push(layer);
                place_layer(&mut held.def.layers, &name, set.before.as_deref())?;
                "added"
            }
            (LayerChange::Set(set), Some(index)) => {
                apply_layer(&mut held.def.layers[index], &set, &senses)?;
                place_layer(&mut held.def.layers, &name, set.before.as_deref())?;
                match set.visible {
                    Some(true) => "shown",
                    Some(false) => "hidden",
                    None => "changed",
                }
            }
            (LayerChange::Remove, Some(index)) => {
                held.def.layers.remove(index);
                "removed"
            }
            _ => {
                return Err(format!("this map has no layer `{name}`").into());
            }
        };
        held.version += u64::from(!secret);
        self.map_changed(map, format!("layer {what}, {name}"), cause);
        Ok(())
    }

    pub(super) fn edit_mark(
        &mut self,
        map: EntityId,
        layer: String,
        add: Option<NewMark>,
        remove: Option<u64>,
        cause: u64,
    ) -> Result<(), EvalError> {
        let secret = self.secret_edit;
        let held = self.map_mut(map)?;
        let grid = held.def.grid;
        let marks = held.def.layers.iter().flat_map(|l| &l.marks);
        let (most, count) = marks.fold((0, 0), |(most, count), m| (m.id.max(most), count + 1));
        let Some(found) = held.def.layers.iter_mut().find(|l| l.name == layer) else {
            return Err(format!("this map has no layer `{layer}`").into());
        };
        let what = match (add, remove) {
            (Some(new), None) => {
                if count >= MAX_MARKS {
                    return Err(format!("a map can have at most {MAX_MARKS} marks").into());
                }
                if !grid.contains(new.at) {
                    let at = new.at;
                    return Err(format!("the cell ({}, {}) is not on this map", at.x, at.y).into());
                }
                if let Some(icon) = new
                    .icon
                    .as_ref()
                    .filter(|i| !MARK_ICONS.contains(&i.as_str()))
                {
                    return Err(format!(
                        "there is no icon `{icon}`: use one of {}",
                        MARK_ICONS.join(", ")
                    )
                    .into());
                }
                found.marks.push(MarkDef {
                    id: most + 1,
                    at: Some(new.at),
                    area: None,
                    text: new.text,
                    icon: new.icon,
                    span: None,
                });
                "added"
            }
            (None, Some(id)) => {
                let before = found.marks.len();
                found.marks.retain(|m| m.id != id);
                if found.marks.len() == before {
                    return Err(format!("layer `{layer}` has no mark {id}").into());
                }
                "removed"
            }
            _ => {
                return Err("give `add` or `remove`, and not both".into());
            }
        };
        held.version += u64::from(!secret);
        self.map_changed(map, format!("mark {what}, {layer}"), cause);
        Ok(())
    }

    /// A map's settings. Changing its kind clears positions, and what was
    /// drawn for the old grid: what is on it goes in the tray.
    pub(super) fn edit_map(
        &mut self,
        map: EntityId,
        set: MapSettings,
        cause: u64,
    ) -> Result<(), EvalError> {
        let Some(entity) = self.world.entity(map) else {
            return Err(format!("there is no entity {}", map.0).into());
        };
        if !self.game.is_map(&entity.entity_type) {
            return Err(format!("{} is not a map", self.name_of(map)).into());
        }
        let old = self.world.maps.get(&map).map(|m| m.def.grid);
        let kind = set
            .grid
            .clone()
            .unwrap_or_else(|| kind_of(old.as_ref()).to_string());
        let same_kind = kind == kind_of(old.as_ref());
        let grid = new_grid(&kind, old.filter(|_| same_kind), &set)?;
        if !same_kind {
            self.clear_positions(map, cause);
        }
        match grid {
            None => {
                self.world.maps.remove(&map);
            }
            Some(grid) => {
                if !self.world.maps.contains_key(&map) || !same_kind {
                    let version = self.world.maps.get(&map).map_or(0, |m| m.version);
                    let mut fresh = Map::new(&blank_map(grid));
                    fresh.version = version;
                    self.world.maps.insert(map, fresh);
                }
                let held = self.map_mut(map)?;
                // Cells are kept by number, which means nothing on another grid.
                if held.def.grid != grid {
                    held.fog = Default::default();
                }
                held.def.grid = grid;
                if let Some(fog) = &set.fog {
                    held.def.fog = match fog.as_str() {
                        "off" => FogMode::Off,
                        "manual" => FogMode::Manual,
                        "sight" => FogMode::Sight,
                        other => {
                            return Err(format!("`fog` cannot be `{other}`").into());
                        }
                    };
                }
                if let Some(ambient) = set.ambient {
                    held.def.ambient = ambient;
                }
                if let Some(sets) = &set.tilesets {
                    if let Some(bad) = sets.iter().find(|s| s.trim().is_empty()) {
                        return Err(format!("a tile set needs a name, not `{bad}`").into());
                    }
                    held.def.tilesets = sets.clone();
                }
                if let Some(base) = &set.base {
                    held.def.base = Some(base.clone()).filter(|b| !b.is_empty());
                }
                if let Some(look) = &set.wall_look {
                    held.def.wall_look = Some(look.clone()).filter(|l| !l.is_empty());
                }
                held.version += 1;
                self.clear_those_off(map, grid, cause);
            }
        }
        self.map_changed(map, format!("settings, {kind}"), cause);
        Ok(())
    }

    /// Everything on a map goes in the tray.
    fn clear_positions(&mut self, map: EntityId, cause: u64) {
        let standing: Vec<EntityId> = self
            .world
            .entities
            .iter()
            .filter(|e| {
                matches!(&e.location, Some(Location::Map { map: on, at: Some(_) }) if *on == map)
            })
            .map(|e| e.id)
            .collect();
        for id in standing {
            self.take_up(map, id, cause);
        }
    }

    /// What a smaller map no longer has room for goes in the tray.
    fn clear_those_off(&mut self, map: EntityId, grid: Grid, cause: u64) {
        let off: Vec<EntityId> = self
            .world
            .entities
            .iter()
            .filter(|e| match &e.location {
                Some(Location::Map {
                    map: on,
                    at: Some(placed),
                }) => *on == map && !grid.contains(placed.at),
                _ => false,
            })
            .map(|e| e.id)
            .collect();
        for id in off {
            self.take_up(map, id, cause);
        }
    }

    fn take_up(&mut self, map: EntityId, id: EntityId, cause: u64) {
        let Some(e) = self.world.entity_mut(id) else {
            return;
        };
        let Some(Location::Map { at, .. }) = &mut e.location else {
            return;
        };
        let Some(placed) = at.take() else {
            return;
        };
        self.record_taken_up(map, id, placed.at, cause);
    }

    /// Records something taken off its place, staying on its map.
    pub(super) fn record_taken_up(&mut self, map: EntityId, id: EntityId, from: Point, cause: u64) {
        let entry = self.push(
            &Actor::Gm,
            Some(cause),
            Some(id),
            EntryKind::Moved {
                from: Some(map),
                from_holder: None,
                to: Some(map),
                to_holder: None,
                from_at: Some(from),
                to_at: None,
                cost: None,
                free: false,
                forced: None,
            },
        );
        self.last_change.insert(id, entry);
    }

    /// A barrier the GM moves keeps its shape.
    pub(super) fn carry_line(
        &mut self,
        entity: EntityId,
        map: EntityId,
        from: Option<Point>,
        to: Point,
    ) {
        let Some(from) = from else {
            return;
        };
        let Some(held) = self.world.maps.get_mut(&map) else {
            return;
        };
        let Some(line) = held.barriers.get_mut(&entity) else {
            return;
        };
        let shift = |p: &mut Point| {
            let moved =
                p.x.checked_add(to.x)
                    .and_then(|x| x.checked_sub(from.x))
                    .zip(p.y.checked_add(to.y).and_then(|y| y.checked_sub(from.y)));
            if let Some((x, y)) = moved {
                *p = Point::new(x, y);
            }
        };
        match line {
            WallLine::Points(points) => points.iter_mut().for_each(shift),
            WallLine::Edges(edges) => {
                if let (Some(dq), Some(dr)) = (
                    to.x.checked_sub(from.x).and_then(|d| d.to_int()),
                    to.y.checked_sub(from.y).and_then(|d| d.to_int()),
                ) {
                    for edge in edges {
                        edge.q += dq;
                        edge.r += dr;
                    }
                }
            }
        }
    }
}

/// Puts what an edit says of a layer on it, after checking it.
fn apply_layer(
    layer: &mut LayerDef,
    set: &LayerSettings,
    senses: &[charming_rpg_dsl::model::SenseDef],
) -> Result<(), EvalError> {
    if let Some(sense) = set.sense.as_ref().filter(|s| !s.is_empty())
        && !senses.iter().any(|s| s.name == *sense)
    {
        return Err(format!("there is no sense `{sense}`").into());
    }
    if let Some(opacity) = set.opacity
        && !(Decimal::ZERO..=number(1)).contains(&opacity)
    {
        return Err("`opacity` is from 0 to 1".into());
    }
    if let Some(tint) = set.tint.as_ref().filter(|t| !t.is_empty()) {
        let colour = tint.len() == 7
            && tint.starts_with('#')
            && tint.chars().skip(1).all(|d| d.is_ascii_hexdigit());
        if !colour {
            return Err("`tint` is a colour in #rrggbb".into());
        }
    }
    if let Some(label) = &set.label {
        layer.label = Some(label.clone());
    }
    if let Some(sense) = &set.sense {
        layer.sense = Some(sense.clone()).filter(|s| !s.is_empty());
    }
    if let Some(visible) = set.visible {
        layer.visible = Some(Expr::new(ExprKind::Bool(visible), None));
    }
    if let Some(opacity) = set.opacity {
        layer.opacity = opacity;
    }
    if let Some(tint) = &set.tint {
        layer.tint = Some(tint.clone()).filter(|t| !t.is_empty());
    }
    match set.filter.as_deref() {
        Some("grey") => layer.filter = Some(LayerFilter::Grey),
        Some("") => layer.filter = None,
        Some(other) => {
            return Err(format!("`filter` is `grey`, or empty, not `{other}`").into());
        }
        None => {}
    }
    if let Some(above) = set.above {
        layer.above = above;
    }
    if let Some(image) = set.image {
        layer.image = (image != 0).then(|| format!("#{image}"));
        layer.from = None;
    }
    Ok(())
}

/// Moves a layer to just under another.
fn place_layer(
    layers: &mut Vec<LayerDef>,
    name: &str,
    before: Option<&str>,
) -> Result<(), EvalError> {
    let Some(before) = before else {
        return Ok(());
    };
    if !layers.iter().any(|l| l.name == before) {
        return Err(format!("this map has no layer `{before}`").into());
    }
    let Some(from) = layers.iter().position(|l| l.name == name) else {
        return Ok(());
    };
    let layer = layers.remove(from);
    let to = layers
        .iter()
        .position(|l| l.name == before)
        .unwrap_or(layers.len());
    layers.insert(to, layer);
    Ok(())
}

/// A key made from words, as a recipe makes one: lower case, with `_`
/// between the words, starting with a letter, e.g. "Back door" is
/// `back_door`.
pub(super) fn key_from(words: &str) -> String {
    let mut key = String::new();
    for c in words.chars() {
        if c.is_ascii_alphanumeric() {
            key.push(c.to_ascii_lowercase());
        } else if !key.is_empty() && !key.ends_with('_') {
            key.push('_');
        }
    }
    let key = key.trim_end_matches('_');
    match key.chars().next() {
        Some(c) if c.is_ascii_digit() => format!("a_{key}"),
        _ => key.to_string(),
    }
}

/// Lines joined end to end, in order, into runs of corners: a new run
/// where one does not start where the last ended.
fn runs(lines: impl IntoIterator<Item = Segment>) -> Vec<Vec<Lattice>> {
    let mut out: Vec<Vec<Lattice>> = Vec::new();
    for s in lines {
        match out.last_mut() {
            Some(run) if run.last() == Some(&s.from) => run.push(s.to),
            _ => out.push(vec![s.from, s.to]),
        }
    }
    out
}

/// A corner of the lattice as a point of the map: whole thousandths of a
/// cell or unit (see `Grid::segments`).
fn corner(l: Lattice) -> Point {
    Point::new(
        Decimal::from_thousandths(l.x),
        Decimal::from_thousandths(l.y),
    )
}

/// A cell as this grid keeps it, or that it is not on the map.
fn cell_on(grid: Grid, p: Point) -> Result<Point, EvalError> {
    if grid.contains(p) {
        Ok(crate::maps::lattice_cell(grid, p))
    } else {
        Err(format!("the cell ({}, {}) is not on this map", p.x, p.y).into())
    }
}

/// As `cell_on`, for each of `cells`.
fn cells_on(grid: Grid, cells: Vec<Point>) -> Result<Vec<Point>, EvalError> {
    cells.into_iter().map(|p| cell_on(grid, p)).collect()
}

/// Puts `cells` with those there are, each once, or takes them away.
fn put_or_take(have: &mut Vec<Point>, cells: Vec<Point>, on: bool) {
    if !on {
        have.retain(|c| !cells.contains(c));
        return;
    }
    for cell in cells {
        if !have.contains(&cell) {
            have.push(cell);
        }
    }
}

fn check_line(grid: &Grid, line: &WallLine) -> Result<(), EvalError> {
    match (grid, line) {
        (Grid::Hex { .. }, WallLine::Edges(edges)) => {
            let bad = edges
                .iter()
                .find(|e| e.side >= 6 || Point::whole(e.q, e.r).is_none_or(|c| !grid.contains(c)));
            match bad {
                Some(e) => {
                    Err(format!("({}, {}, {}) is not an edge here", e.q, e.r, e.side).into())
                }
                None if edges.is_empty() => Err("a wall needs an edge".into()),
                None => Ok(()),
            }
        }
        (Grid::Hex { .. }, WallLine::Points(_)) => {
            Err("on a hex map a wall follows cell edges: give `edges`"
                .to_string()
                .into())
        }
        (_, WallLine::Edges(_)) => Err("only a hex map has edges: give `points`".into()),
        (_, WallLine::Points(points)) => {
            if points.len() < 2 {
                return Err("a wall needs at least two corners".into());
            }
            match points.iter().find(|p| !grid.contains_corner(**p)) {
                Some(p) => Err(format!("the corner ({}, {}) is not on this map", p.x, p.y).into()),
                None => Ok(()),
            }
        }
    }
}

fn check_stops(
    game: &charming_rpg_dsl::model::GameDefinition,
    stops: &[String],
) -> Result<(), EvalError> {
    let senses = game.senses();
    let known = |s: &String| {
        s == STOPS_MOVE || s == STOPS_SENSES || senses.iter().any(|sense| sense.name == *s)
    };
    match stops.iter().find(|s| !known(s)) {
        Some(s) => Err(format!("a wall stops `move`, `senses` or a sense, and not `{s}`").into()),
        None => Ok(()),
    }
}

fn blank_map(grid: Grid) -> MapDef {
    MapDef {
        grid,
        ambient: number(2),
        fog: FogMode::Off,
        free_move: None,
        layers: Vec::new(),
        entries: Vec::new(),
        walls: Vec::new(),
        terrain: Vec::new(),
        regions: Vec::new(),
        triggers: Vec::new(),
        tilesets: Vec::new(),
        base: None,
        wall_look: None,
        grounds: Vec::new(),
        sites: Vec::new(),
        span: None,
    }
}

/// The grid an edit asks for, from what `old` has of the same kind. `None`
/// for a map with no positions.
fn new_grid(kind: &str, old: Option<Grid>, set: &MapSettings) -> Result<Option<Grid>, EvalError> {
    let scale = |old: Option<Decimal>| -> Result<Decimal, EvalError> {
        let scale = set.scale.or(old).unwrap_or_else(|| number(NEW_SCALE));
        if scale > Decimal::ZERO {
            Ok(scale)
        } else {
            Err("`scale` must be above 0".into())
        }
    };
    let sized = |n: Option<u32>, old: Option<u32>, new: u32| -> Result<u32, EvalError> {
        let n = n.or(old).unwrap_or(new);
        let most = u32::try_from(MAX_MAP_SIDE).unwrap_or(u32::MAX);
        if n == 0 || n > most {
            Err(format!("a map can be from 1 to {most} cells on a side").into())
        } else {
            Ok(n)
        }
    };
    Ok(Some(match (kind, old) {
        ("none", _) => return Ok(None),
        ("square", old) => {
            let (c, r, s) = match old {
                Some(Grid::Square {
                    columns,
                    rows,
                    scale,
                }) => (Some(columns), Some(rows), Some(scale)),
                _ => (None, None, None),
            };
            Grid::Square {
                columns: sized(set.columns, c, NEW_COLUMNS)?,
                rows: sized(set.rows, r, NEW_ROWS)?,
                scale: scale(s)?,
            }
        }
        ("hex", old) => {
            let (c, r, s, o) = match old {
                Some(Grid::Hex {
                    columns,
                    rows,
                    scale,
                    orientation,
                }) => (Some(columns), Some(rows), Some(scale), Some(orientation)),
                _ => (None, None, None, None),
            };
            Grid::Hex {
                columns: sized(set.columns, c, NEW_COLUMNS)?,
                rows: sized(set.rows, r, NEW_ROWS)?,
                scale: scale(s)?,
                orientation: match set.orientation.as_deref() {
                    Some("flat") => Orientation::Flat,
                    Some("pointy") => Orientation::Pointy,
                    Some(other) => {
                        return Err(format!("`orientation` cannot be `{other}`").into());
                    }
                    None => o.unwrap_or(Orientation::Flat),
                },
            }
        }
        ("measured", old) => {
            let (w, h, s) = match old {
                Some(Grid::Measured {
                    width,
                    height,
                    step,
                }) => (Some(width), Some(height), Some(step)),
                _ => (None, None, None),
            };
            let step = set.step.or(s).unwrap_or_else(|| number(NEW_SCALE));
            let width = set.width.or(w).unwrap_or_else(|| number(NEW_WIDTH));
            let height = set.height.or(h).unwrap_or_else(|| number(NEW_HEIGHT));
            if step <= Decimal::ZERO || width <= Decimal::ZERO || height <= Decimal::ZERO {
                return Err("`width`, `height` and `step` must be above 0"
                    .to_string()
                    .into());
            }
            let grid = Grid::Measured {
                width,
                height,
                step,
            };
            let most = MAX_MAP_SIDE;
            if grid.cells_across().is_none_or(|(a, d)| a.max(d) > most) {
                return Err(format!("a map can be at most {most} steps on a side").into());
            }
            grid
        }
        (other, _) => {
            return Err(
                format!("`grid` is `square`, `hex`, `measured` or `none`, not `{other}`").into(),
            );
        }
    }))
}

/// Whether only the GM may know of an edit: a trigger, or a layer no player
/// can see before or after it, or all of a batch of those. A layer whose
/// `visible` is an expression may be seen, so counts as seen.
pub(super) fn kept_from_players(world: &World, edit: &Edit) -> bool {
    let hidden = |map: &EntityId, name: &str| {
        let held = world.maps.get(map);
        let layer = held.and_then(|m| m.def.layers.iter().find(|l| l.name == name));
        layer
            .and_then(|l| l.visible.as_ref())
            .is_some_and(|e| e.kind == ExprKind::Bool(false))
    };
    match edit {
        Edit::Layer {
            change: LayerChange::Add(set),
            ..
        } => set.visible == Some(false),
        Edit::Layer {
            map,
            name,
            change: LayerChange::Set(set),
        } => hidden(map, name) && set.visible != Some(true),
        Edit::Layer {
            map,
            name,
            change: LayerChange::Remove,
        } => hidden(map, name),
        Edit::Mark { map, layer, .. } => hidden(map, layer),
        // A site hidden before and after is the GM's alone
        Edit::Site { map, site, change } => {
            let held = world.maps.get(map);
            let before = held.and_then(|m| m.def.sites.iter().find(|s| &s.name == site));
            let after = match change {
                SiteChange::Add(new) | SiteChange::Set(new) => new.visible,
                SiteChange::Show { visible } => *visible,
                _ => before.is_some_and(|s| s.visible),
            };
            !before.is_some_and(|s| s.visible) && !after
        }
        Edit::Batch { edits } => {
            !edits.is_empty() && edits.iter().all(|e| kept_from_players(world, e))
        }
        other => other.is_secret(),
    }
}

impl<S: crate::storage::Storage> super::Game<S> {
    /// A map as it is now, written as a `map` block, so a map changed in
    /// play can become a scenario's (see Exporting a map in docs/engine/maps.md).
    /// `None` if `map` is not a map with a grid.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn map_hcl(&self, map: EntityId) -> Option<String> {
        let held = self.world.maps.get(&map)?;
        let entity = self.world.entity(map)?;
        let key = self.map_key(map)?;
        let name = self.name(map);
        Some(charming_rpg_dsl::map_hcl::map_block(
            &key,
            &entity.entity_type,
            Some(&name),
            &held.def,
        ))
    }
    /// A map as `map_hcl` writes it, to take back into a design, with the
    /// triggers made on the page which a scenario can say the same of, and
    /// those which it cannot, each said for the GM, e.g. `"At the well" is
    /// for one character alone...` (see Exporting a map in docs/engine/maps.md). A
    /// hidden area only a trigger taken out used is left out
    /// (`map_areas_removed`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn map_hcl_taken(&self, map: EntityId) -> Option<(String, Vec<String>)> {
        self.map_hcl_taken_with(map, false)
    }

    /// `map_hcl_taken`, keeping every area of the map: for a design which
    /// still names one of `map_areas_removed` elsewhere, e.g. an entity
    /// placed `at = region.x`, which no trigger shows.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn map_hcl_taken_keeping_areas(&self, map: EntityId) -> Option<(String, Vec<String>)> {
        self.map_hcl_taken_with(map, true)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn map_hcl_taken_with(&self, map: EntityId, keep_areas: bool) -> Option<(String, Vec<String>)> {
        let held = self.world.maps.get(&map)?;
        let entity = self.world.entity(map)?;
        let key = self.map_key(map)?;
        let name = self.name(map);
        let (mut written, mut left) = (Vec::new(), Vec::new());
        let mut def = held.def.clone();
        if !keep_areas {
            let unused = self.map_areas_removed(map);
            def.regions.retain(|r| !unused.contains(&r.name));
        }
        let design = self
            .game
            .entities
            .iter()
            .find(|e| e.key == key)
            .and_then(|e| e.map.as_ref());
        let key_of = |id: u64| self.world.entity(EntityId(id))?.key.clone();
        for trigger in &held.def.triggers {
            let called = trigger.label.as_deref().unwrap_or(&trigger.name);
            // Those of the scenario are taken back only if they were
            // changed in the world, and as the page can say them
            if trigger.span.is_some() {
                let was = design
                    .and_then(|m| m.triggers.iter().find(|t| t.name == trigger.name))
                    .and_then(|t| {
                        charming_rpg_dsl::map_hcl::trigger_block(t, &self.game, key_of).ok()
                    });
                if let (Some(was), Ok(now)) = (
                    was,
                    charming_rpg_dsl::map_hcl::trigger_block(trigger, &self.game, key_of),
                ) && was != now
                {
                    written.push(now);
                }
                continue;
            }
            // One on cells is put on an area made of them, kept from the
            // players as the trigger is
            let mut area = None;
            if let Some(charming_rpg_dsl::model::TriggerWhere::Cells(cells)) = &trigger.place {
                let base = charming_rpg_dsl::recipe::key_from(called);
                let base = if base.is_empty() {
                    "area".to_string()
                } else {
                    base
                };
                let mut name = base.clone();
                let mut n = 1;
                while def.regions.iter().any(|r| r.name == name) {
                    n += 1;
                    name = format!("{base}_{n}");
                }
                def.regions.push(charming_rpg_dsl::model::RegionDef {
                    name: name.clone(),
                    label: Some(called.to_string()),
                    covers: charming_rpg_dsl::model::Coverage::Cells(cells.clone()),
                    visible: false,
                    span: None,
                });
                area = Some(name);
            }
            match charming_rpg_dsl::map_hcl::trigger_block_on(
                trigger,
                &self.game,
                key_of,
                area.as_deref(),
            ) {
                Ok(block) => written.push(block),
                Err(why) => left.push(format!("the trigger \"{called}\" on {name}: {why}")),
            }
        }
        let hcl = charming_rpg_dsl::map_hcl::map_block_with(
            &key,
            &entity.entity_type,
            Some(&name),
            &def,
            &written,
        );
        Some((hcl, left))
    }
    /// The names of the scenario's own triggers on a map which the world
    /// no longer has, taken out there, so taking the map back takes them
    /// out of the design too (see Exporting a map in docs/engine/maps.md).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn map_triggers_removed(&self, map: EntityId) -> Vec<String> {
        let (Some(held), Some(key)) = (self.world.maps.get(&map), self.map_key(map)) else {
            return Vec::new();
        };
        let Some(design) = self
            .game
            .entities
            .iter()
            .find(|e| e.key == key)
            .and_then(|e| e.map.as_ref())
        else {
            return Vec::new();
        };
        design
            .triggers
            .iter()
            .filter(|t| !held.def.triggers.iter().any(|h| h.name == t.name))
            .map(|t| t.name.clone())
            .collect()
    }
    /// The names of the scenario's own layers of a map which the world no
    /// longer has, taken out there, so taking the map back takes them out of
    /// the design too (see Exporting a map in docs/engine/maps.md).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn map_layers_removed(&self, map: EntityId) -> Vec<String> {
        let (Some(held), Some(design)) = (self.world.maps.get(&map), self.design_map(map)) else {
            return Vec::new();
        };
        design
            .layers
            .iter()
            .filter(|l| !held.def.layers.iter().any(|h| h.name == l.name))
            .map(|l| l.name.clone())
            .collect()
    }

    /// The keys of the scenario's own doors on a map which the world has
    /// taken out: gone from the world, or taken up and not put again, so
    /// taking the map back takes their `entity` blocks out of the design
    /// (see Exporting a map in docs/engine/maps.md).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn map_doors_removed(&self, map: EntityId) -> Vec<String> {
        let Some(key) = self.map_key(map) else {
            return Vec::new();
        };
        self.game
            .entities
            .iter()
            .filter(|e| e.line.is_some() && e.location.as_deref() == Some(key.as_str()))
            .filter(|e| match self.world.by_key(&e.key) {
                None => true,
                Some(door) => matches!(
                    door.location,
                    Some(Location::Map { map: on, at: None }) if on == map
                ),
            })
            .map(|e| e.key.clone())
            .collect()
    }

    /// The names of a map's hidden areas which only a trigger the world has
    /// taken out used: the scenario's own, kept from players as a trap's is,
    /// and now no trigger's, so taking the map back leaves them out too.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn map_areas_removed(&self, map: EntityId) -> Vec<String> {
        use charming_rpg_dsl::model::TriggerWhere;
        let (Some(held), Some(design)) = (self.world.maps.get(&map), self.design_map(map)) else {
            return Vec::new();
        };
        let used = |name: &str, triggers: &[charming_rpg_dsl::model::TriggerDef]| {
            triggers
                .iter()
                .any(|t| matches!(&t.place, Some(TriggerWhere::Region(r)) if r == name))
        };
        let removed = self.map_triggers_removed(map);
        design
            .regions
            .iter()
            .filter(|r| !r.visible)
            .filter(|r| held.def.regions.iter().any(|h| h.name == r.name))
            .filter(|r| {
                design
                    .triggers
                    .iter()
                    .any(|t| removed.contains(&t.name) && used(&r.name, std::slice::from_ref(t)))
            })
            .filter(|r| !used(&r.name, &held.def.triggers))
            .map(|r| r.name.clone())
            .collect()
    }

    /// The scenario's own `map` block of a map in a world, if it has one.
    #[cfg(not(target_arch = "wasm32"))]
    fn design_map(&self, map: EntityId) -> Option<&MapDef> {
        let key = self.map_key(map)?;
        self.game
            .entities
            .iter()
            .find(|e| e.key == key)
            .and_then(|e| e.map.as_ref())
    }
    /// Whether a map is as its scenario has it: its geometry as `map_hcl`
    /// writes it, where its doors run, and no trigger made on the page, so
    /// taking it back would change nothing (see Exporting a map in
    /// docs/engine/maps.md). One made in play is not.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn map_as_written(&self, map: EntityId) -> bool {
        let Some(held) = self.world.maps.get(&map) else {
            return false;
        };
        let Some(key) = self.world.entity(map).and_then(|e| e.key.clone()) else {
            return false;
        };
        let Some(def) = self
            .game
            .entities
            .iter()
            .find(|e| e.key == key)
            .and_then(|e| e.map.as_ref())
        else {
            return false;
        };
        let written = |d: &MapDef| charming_rpg_dsl::map_hcl::map_block(&key, "", None, d);
        let key_of = |id: u64| self.world.entity(EntityId(id))?.key.clone();
        // One of the scenario's, changed in the world, is not as written
        let edited = held.def.triggers.iter().any(|t| {
            t.span.is_some()
                && def
                    .triggers
                    .iter()
                    .find(|d| d.name == t.name)
                    .and_then(|d| {
                        charming_rpg_dsl::map_hcl::trigger_block(d, &self.game, key_of).ok()
                    })
                    .is_some_and(|was| {
                        charming_rpg_dsl::map_hcl::trigger_block(t, &self.game, key_of)
                            .is_ok_and(|now| now != was)
                    })
        });
        if written(def) != written(&held.def)
            || held.def.triggers.iter().any(|t| t.span.is_none())
            || edited
            || !self.map_triggers_removed(map).is_empty()
            || !self.map_layers_removed(map).is_empty()
            || !self.map_doors_removed(map).is_empty()
        {
            return false;
        }
        let mut doors: Vec<(String, String)> = self
            .game
            .entities
            .iter()
            .filter(|e| e.location.as_deref() == Some(key.as_str()))
            .filter_map(|e| {
                Some((
                    e.key.clone(),
                    charming_rpg_dsl::map_hcl::line_hcl(e.line.as_ref()?),
                ))
            })
            .collect();
        let mut now = self.map_doors(map);
        doors.sort();
        now.sort();
        doors == now
    }
    /// The world's maps with a grid, each with its key as a scenario names
    /// it: its own, or, for one made in play, one from its name, e.g.
    /// `the_far_hall`, numbered if another has it.
    pub fn maps_by_key(&self) -> Vec<(EntityId, String)> {
        let mut out: Vec<(EntityId, String)> = Vec::new();
        let taken: Vec<String> = self
            .world
            .maps
            .keys()
            .filter_map(|id| self.world.entity(*id)?.key.clone())
            .collect();
        for id in self.world.maps.keys() {
            if let Some(key) = self.world.entity(*id).and_then(|e| e.key.clone()) {
                out.push((*id, key));
                continue;
            }
            let words: String = self
                .name(*id)
                .to_lowercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect();
            let stem = words
                .split('_')
                .filter(|w| !w.is_empty())
                .collect::<Vec<_>>()
                .join("_");
            let stem = match stem.chars().next() {
                Some(c) if c.is_ascii_alphabetic() => stem,
                _ => format!("map_{stem}"),
            };
            let used = |k: &str| taken.iter().any(|t| t == k) || out.iter().any(|(_, o)| o == k);
            let mut key = stem.clone();
            let mut n = 2;
            while used(&key) {
                key = format!("{stem}_{n}");
                n += 1;
            }
            out.push((*id, key));
        }
        out
    }
    /// Where the party's characters stand on a map now, which the scenario
    /// does not say, as `(key, name, map key, at)`, `at` written as an
    /// entity's `at` writes it, to write back with the maps (see Exporting
    /// a map in docs/engine/maps.md). A character with no key, or off the maps, has
    /// none.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn party_places(&self) -> Vec<(String, String, String, String)> {
        let scenario = &self.game.scenario;
        let mut out: Vec<(String, String, String, String)> = Vec::new();
        for key in std::iter::once(&scenario.player).chain(&scenario.players) {
            let Some(def) = self.game.entities.iter().find(|e| e.key == *key) else {
                continue;
            };
            let Some(id) = self.world.by_key(key).map(|e| e.id) else {
                continue;
            };
            let Some(Location::Map {
                map,
                at: Some(placed),
            }) = self.world.entity(id).and_then(|e| e.location.as_ref())
            else {
                continue;
            };
            let Some(map_key) = self.map_key(*map) else {
                continue;
            };
            if def.location.as_deref() == Some(map_key.as_str()) && def.at == Some(placed.at) {
                continue;
            }
            let at = format!("point({}, {})", placed.at.x, placed.at.y);
            if !out.iter().any(|(k, ..)| k == key) {
                out.push((key.clone(), self.name(id), map_key, at));
            }
        }
        out
    }
    /// A map's key, as `maps_by_key` gives it.
    pub fn map_key(&self, map: EntityId) -> Option<String> {
        self.maps_by_key()
            .into_iter()
            .find_map(|(id, key)| (id == map).then_some(key))
    }
    /// Each door of a map which the scenario has no block for, as one made
    /// in a test world, as a scenario would write it, by its key: what it
    /// is, its name if the GM gave one, the map and where it runs (see
    /// Exporting a map in docs/engine/maps.md).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn map_door_blocks(&self, map: EntityId) -> Vec<(String, String)> {
        let Some(held) = self.world.maps.get(&map) else {
            return Vec::new();
        };
        let Some(map_key) = self.map_key(map) else {
            return Vec::new();
        };
        held.barriers
            .iter()
            .filter_map(|(id, line)| {
                let e = self.world.entity(*id)?;
                let key = e.key.clone()?;
                if self.game.entities.iter().any(|d| d.key == key) {
                    return None;
                }
                let what = match &e.definition {
                    Some(d) => format!("  definition = {d}\n"),
                    None => format!("  type = {}\n", e.entity_type),
                };
                let name = match e.name.as_ref().map(|n| &n.kind) {
                    Some(ExprKind::String(n)) => {
                        format!("  name = {}\n", charming_rpg_dsl::structure::quoted(n))
                    }
                    _ => String::new(),
                };
                let values: String = self
                    .barrier_values(*id)
                    .into_iter()
                    .map(|(attr, value)| format!("  {attr} = {value}\n"))
                    .collect();
                let text = format!(
                    "entity {} {{\n{what}{name}  location = {map_key}\n  at = {}\n{values}}}\n",
                    charming_rpg_dsl::structure::quoted(&key),
                    charming_rpg_dsl::map_hcl::line_hcl(line)
                );
                Some((key, charming_rpg_dsl::fmt::format(&text)))
            })
            .collect()
    }

    /// Each door of a map which the scenario has a block for, by its key,
    /// with what the GM set on it in the world which its block does not
    /// say, to write back with the map (see Exporting a map in docs/engine/maps.md).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn map_door_values(&self, map: EntityId) -> Vec<(String, Vec<(String, String)>)> {
        let Some(held) = self.world.maps.get(&map) else {
            return Vec::new();
        };
        held.barriers
            .keys()
            .filter_map(|id| {
                let key = self.world.entity(*id)?.key.clone()?;
                if !self.game.entities.iter().any(|d| d.key == key) {
                    return None;
                }
                let values = self.barrier_values(*id);
                (!values.is_empty()).then_some((key, values))
            })
            .collect()
    }

    /// What the GM set of a door's values (`settable_attributes`) which is
    /// not what its scenario's block, its definition or its type gives it,
    /// each as a scenario writes it: true or false, a number, text, `null`,
    /// or an entity with a key as `entity.<key>`. What the GM set is the
    /// value of the GM's last change to it since the world last restarted,
    /// or for a door made in the world, the value it was made with; what
    /// play changed, e.g. a door opened by walking through it, is not
    /// written. One which cannot be written so is left out.
    #[cfg(not(target_arch = "wasm32"))]
    fn barrier_values(&self, id: EntityId) -> Vec<(String, String)> {
        use crate::eval::{Eval, Scope};
        use crate::world::Value;
        let Some(e) = self.world.entity(id) else {
            return Vec::new();
        };
        let game = &self.game;
        let def = e.definition.as_deref().and_then(|d| game.definition(d));
        let block = e
            .key
            .as_deref()
            .and_then(|k| game.entities.iter().find(|d| d.key == k));
        let eval = Eval::new(game, &self.world);
        let scope = Scope::of_self(Some(id));
        let given = |name: &str| {
            let find = |values: &[(String, Expr)]| {
                values
                    .iter()
                    .find(|(n, _)| n == name)
                    .map(|(_, v)| v.clone())
            };
            block
                .and_then(|b| find(&b.values))
                .or_else(|| def.and_then(|d| find(&d.values)))
        };
        // Its changes since the world last restarted: who, and to what
        let since = self.timeline.last_restart().unwrap_or(0);
        let read: Vec<crate::timeline::Entry> = self
            .timeline
            .changes_to(id)
            .into_iter()
            .filter(|c| *c > since)
            .filter_map(|c| self.timeline.get(c, &self.storage).ok().flatten())
            .map(std::borrow::Cow::into_owned)
            .collect();
        let changes: Vec<(&str, &str, &Value, &Value)> = read
            .iter()
            .filter_map(|t| match &t.kind {
                EntryKind::AttributeChanged {
                    attribute,
                    before,
                    after,
                    ..
                } => Some((t.actor.as_str(), attribute.as_str(), before, after)),
                _ => None,
            })
            .collect();
        let made_here = block.is_none();
        game.settable_attributes(&e.entity_type)
            .into_iter()
            .filter_map(|a| {
                let of_it: Vec<_> = changes.iter().filter(|c| c.1 == a.name).collect();
                let by_gm = of_it.iter().rev().find(|c| c.0 == "GM").map(|c| c.3);
                let made_with = || {
                    made_here.then(|| of_it.first().map_or(e.stored.get(&a.name), |c| Some(c.2)))?
                };
                let now = by_gm.or_else(made_with)?;
                let was = given(&a.name)
                    .or_else(|| game.default_of(&e.entity_type, &a.name).cloned())
                    .and_then(|x| eval.eval(&x, &scope).ok());
                if was.as_ref() == Some(now) {
                    return None;
                }
                let written = self.written_value(now)?;
                Some((a.name.clone(), written))
            })
            .collect()
    }

    /// A value as a scenario writes it: true or false, a number, text,
    /// `null`, an entity with a key as `entity.<key>`, or a list of them.
    /// None for one which cannot be so written.
    #[cfg(not(target_arch = "wasm32"))]
    fn written_value(&self, value: &crate::world::Value) -> Option<String> {
        use crate::world::Value;
        Some(match value {
            Value::Null => "null".to_string(),
            Value::Bool(b) => b.to_string(),
            Value::Number(n) => n.to_string(),
            Value::String(t) => charming_rpg_dsl::structure::quoted(t),
            Value::Entity(other) => {
                format!("entity.{}", self.world.entity(*other)?.key.as_ref()?)
            }
            Value::List(items) => {
                let each: Option<Vec<String>> =
                    items.iter().map(|v| self.written_value(v)).collect();
                format!("[{}]", each?.join(", "))
            }
            _ => return None,
        })
    }

    /// The doors of a map with a key, and where each runs now, as an
    /// entity's `at` writes it, to write back with the map (see Exporting a
    /// map in docs/engine/maps.md).
    pub fn map_doors(&self, map: EntityId) -> Vec<(String, String)> {
        let Some(held) = self.world.maps.get(&map) else {
            return Vec::new();
        };
        held.barriers
            .iter()
            .filter_map(|(id, line)| {
                let key = self.world.entity(*id)?.key.clone()?;
                Some((key, charming_rpg_dsl::map_hcl::line_hcl(line)))
            })
            .collect()
    }
}
