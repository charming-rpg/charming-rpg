//! What a client is told of a map, as a viewer may see it (see Maps in
//! docs/API.md). Everything here is worked out from `Game::known`, so nothing
//! reaches a viewer which that leaves out.

use std::collections::BTreeMap;

use charming_rpg_dsl::chosen;
use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::expr::ExprKind;
use charming_rpg_dsl::geometry::{Area, Grid, Point, Token, WallLine};
use charming_rpg_dsl::model::{
    AreaDef, Coverage, FogMode, GroundDef, LayerDef, MarkDef, RegionDef, SpaceDef, SpaceWords,
    TerrainDef, TokenDef, TriggerDef, TriggerOn, TriggerRepeat, TriggerWhere, WallDef, Wants,
};
use charming_rpg_dsl::paths::Reach;

use crate::eval::{Eval, EvalError, Scope};
use crate::game::{ANY_IN_A_SEAT, Game, any_of_type, cells_of, made_on_the_page, spent_for_all};
use crate::maps::{self, Known};
use crate::previews::{Earlier, area_on, measure_on};
use crate::reading::Reading;
use crate::sight::{CellSet, Knowledge, Runs, tiles_of, tiling};
use crate::storage::Storage;
use crate::view::Viewer;
use crate::world::{EntityId, Location, Value};

mod models;

pub use models::*;

impl<S: Storage> Game<S> {
    /// Whether a viewer knows of a map: the GM of all of them, and a player
    /// of the one their character is on, and any their view shows. Anything
    /// else is as if it were not there.
    pub fn knows_map(&self, map: EntityId, viewer: Viewer) -> bool {
        self.reading().knows_map(map, viewer)
    }
    /// The maps a viewer knows of, in entity order.
    pub fn maps_for(&self, viewer: Viewer) -> Vec<MapListing> {
        self.reading().maps_for(viewer)
    }
    pub(crate) fn units(&self) -> SpaceWords {
        self.reading().units()
    }
    /// A map as `viewer` may see it. `None` for one they do not know of.
    #[cfg_attr(
        feature = "trace",
        tracing::instrument(level = "info", name = "map", skip_all)
    )]
    pub fn map_for(&self, map: EntityId, viewer: Viewer) -> Result<Option<MapModel>, EvalError> {
        self.kept_page(
            "map",
            || format!("map {map:?} {viewer:?}"),
            || self.reading().map_for(map, viewer),
        )
    }
    /// The picture a layer has, if `viewer` may be sent this tile of it, with
    /// how it is cut. Anything else is as if it were not there.
    pub fn tile_for(
        &self,
        map: EntityId,
        layer: &str,
        tile: u32,
        viewer: Viewer,
    ) -> Option<LayerPicture> {
        self.reading().tile_for(map, layer, tile, viewer)
    }
    /// Whether `viewer` may have all of a picture: the GM, and anyone who may
    /// see a layer using it with no fog limiting what they know.
    pub fn may_have_picture(&self, viewer: Viewer, uses: impl Fn(&str) -> bool) -> bool {
        self.reading().may_have_picture(viewer, uses)
    }
    /// What the GM's overlay draws. `None` for a map with no positions.
    pub fn overlay_for(
        &self,
        map: EntityId,
        character: Option<EntityId>,
    ) -> Result<Option<OverlayModel>, EvalError> {
        self.reading().overlay_for(map, character)
    }
    /// Every trigger on a map, for the GM. `None` for one with no positions.
    pub fn triggers_on(&self, map: EntityId) -> Option<Vec<TriggerModel>> {
        self.reading().triggers_on(map)
    }
    /// The triggers of zones on a map which would go off for one walking onto
    /// their cells and do something or stop them, for the GM's drops.
    pub fn zone_triggers_on(&self, map: EntityId) -> Option<Vec<ZoneTriggerModel>> {
        self.reading().zone_triggers_on(map)
    }
    /// The triggers, on every map, which start prepared encounter `name`,
    /// each with its map, for the GM.
    pub fn triggers_starting(&self, name: &str) -> Vec<(EntityId, TriggerModel)> {
        self.reading().triggers_starting(name)
    }
    /// What a `map` panel shows, if it shows anything: a map with no positions
    /// shows nothing, and one the viewer does not know of is not there.
    pub(crate) fn map_panel(
        &self,
        map: EntityId,
        viewer: Viewer,
        errors: &mut Vec<String>,
    ) -> Option<crate::view::PanelModel> {
        self.reading().map_panel(map, viewer, errors)
    }
    /// `reach`, as a client is sent it.
    pub fn reach_for(
        &self,
        mover: EntityId,
        action: &str,
        viewer: Viewer,
    ) -> Result<Option<ReachModel>, EvalError> {
        self.reading().reach_for(mover, action, viewer)
    }
    /// The distance through two or more places on a map, by the game's
    /// rules. `None` if an entity is not one the viewer can see standing on
    /// it, so that a hidden one is just like one which is not there.
    pub fn measure_for(
        &self,
        map: EntityId,
        places: &[Place],
        viewer: Viewer,
    ) -> Result<Option<Measured>, EvalError> {
        self.reading().measure_for(map, places, viewer)
    }
    /// What an area by `action`, chosen at a point, would cover. It changes
    /// nothing. `None` if that action is not `mover`'s, or asks for no area.
    pub fn area_for(
        &self,
        mover: EntityId,
        action: &str,
        point: Point,
        viewer: Viewer,
        inputs: &crate::world::Inputs,
    ) -> Result<Option<AreaModel>, EvalError> {
        // Those chosen before the area, which its size may read
        let earlier = match self.earlier_inputs(mover, action, inputs)? {
            Ok(earlier) => earlier,
            Err(refused) => {
                return Ok(
                    matches!(self.wanted_of(mover, action, inputs), Some(Wants::Area(_))).then(
                        || AreaModel {
                            refused: Some(refused),
                            cells: Vec::new(),
                            entities: Vec::new(),
                            ask: None,
                        },
                    ),
                );
            }
        };
        let Some(Wants::Area(area)) = self.wanted_of(mover, action, inputs) else {
            return Ok(None);
        };
        let Some(mut model) = self
            .reading()
            .area_for(mover, area, point, viewer, &earlier)?
        else {
            return Ok(None);
        };
        // The question the game asks first, from who it catches (see Inputs
        // from a client in docs/dsl/actions.md). The module cannot work it out: it reads
        // their sides.
        if let (None, AreaDef { ask: Some(ask), .. }) = (&model.refused, area) {
            let caught = model.entities.iter().map(|s| Value::Entity(s.id)).collect();
            let scope = Scope::of_self(Some(mover))
                .with("caught", Value::List(caught))
                .with("input", Value::Object(earlier));
            let eval = self.eval();
            let said = (!matches!(eval.eval(ask, &scope)?, Value::Null))
                .then(|| self.render_for(&eval.message(ask, &scope), viewer))
                .filter(|said| !said.trim().is_empty());
            model.ask = said;
        }
        Ok(Some(model))
    }
}

/// Whether a map has layers, so that what stands on it wants its colours.
fn held_layers(map: Option<&crate::maps::Map>) -> bool {
    map.is_some_and(|m| !m.def.layers.is_empty())
}

/// The cells a layer can be seen in, if something limits them: those found by
/// its sense, or with none, all those known.
fn layer_cells(layer: &LayerDef, knowledge: &Knowledge) -> CellSet {
    let Some(sense) = &layer.sense else {
        return knowledge.all.clone();
    };
    let mut cells = CellSet::empty(knowledge.board.size());
    for found in [
        knowledge.visible.get(sense),
        knowledge.remembered.get(sense),
    ] {
        found.into_iter().for_each(|c| cells.union(c));
    }
    cells
}

/// The marks of a layer on what a viewer knows of it.
fn marks_for(
    layer: &LayerDef,
    knowledge: Option<&Knowledge>,
    known: Option<&Known>,
) -> Vec<MarkModel> {
    let model = |m: &MarkDef| MarkModel {
        id: m.id,
        at: m.at.map(At),
        area: m.area,
        cells: Vec::new(),
        text: m.text.clone(),
        icon: m.icon.clone(),
    };
    let Some(knowledge) = knowledge else {
        return layer.marks.iter().map(model).collect();
    };
    let cells = layer_cells(layer, knowledge);
    let on = |p: Point| knowledge.board.number(p).is_some_and(|i| cells.contains(i));
    let mut out = Vec::new();
    for mark in &layer.marks {
        if let Some(at) = mark.at.filter(|at| on(*at)) {
            out.push(model(mark).with_at(at));
        } else if let (Some(area), Some(known)) = (&mark.area, known) {
            let measure = known.measure();
            let inside = knowledge.board.cells.iter().copied();
            let inside: Vec<At> = inside
                .filter(|c| on(*c) && measure.covers(area, *c).unwrap_or(false))
                .map(At)
                .collect();
            if !inside.is_empty() {
                out.push(MarkModel {
                    area: None,
                    cells: inside,
                    ..model(mark)
                });
            }
        }
    }
    out
}

impl MarkModel {
    /// With a number which counts no marks the viewer does not see.
    fn numbered(mut self) -> Self {
        self.id = 0;
        self.id = maps::opaque_id(&self);
        self
    }

    fn with_at(self, at: Point) -> Self {
        MarkModel {
            at: Some(At(at)),
            ..self
        }
    }
}

fn coverage_parts(covers: &Coverage) -> (Vec<At>, Option<Area>) {
    match covers {
        Coverage::Cells(cells) => (at_all(cells), None),
        Coverage::Area(area) => (Vec::new(), Some(*area)),
    }
}

fn terrain_model(t: &TerrainDef) -> TerrainModel {
    let (cells, area) = coverage_parts(&t.covers);
    TerrainModel {
        name: t.name.clone(),
        label: t.label.clone().unwrap_or_else(|| t.name.clone()),
        color: t.color.clone(),
        ground: t.ground.clone(),
        cells,
        area,
    }
}

fn ground_model(g: &GroundDef) -> GroundModel {
    let (cells, area) = coverage_parts(&g.covers);
    GroundModel {
        name: g.name.clone(),
        cells,
        area,
    }
}

fn zone_model(z: &maps::KnownZone) -> ZoneModel {
    ZoneModel {
        label: z.label.clone(),
        color: z.color.clone(),
        cells: z.cells.iter().map(|c| At(*c)).collect(),
        terrain: z.terrain.clone(),
        stops: z.stops.clone(),
    }
}

fn region_model(r: &RegionDef) -> RegionModel {
    let (cells, area) = coverage_parts(&r.covers);
    RegionModel {
        name: r.name.clone(),
        label: r.label.clone().unwrap_or_else(|| r.name.clone()),
        cells,
        area,
        visible: r.visible,
    }
}

fn line_of(points: &[At], edges: &[Edge]) -> WallLine {
    if edges.is_empty() {
        WallLine::Points(points.iter().map(|a| a.0).collect())
    } else {
        WallLine::Edges(edges.iter().map(|e| e.0).collect())
    }
}

fn barrier_line(barrier: &BarrierModel) -> WallLine {
    line_of(&barrier.points, &barrier.edges)
}

fn line_parts(line: &WallLine) -> (Vec<At>, Vec<Edge>) {
    match line {
        WallLine::Points(points) => (at_all(points), Vec::new()),
        WallLine::Edges(edges) => (Vec::new(), edges.iter().copied().map(Edge).collect()),
    }
}

fn wall_def(wall: &WallModel) -> WallDef {
    WallDef {
        id: wall.id,
        line: line_of(&wall.points, &wall.edges),
        stops: wall.stops.clone(),
        look: wall.look.clone(),
        span: None,
    }
}

fn wall_model(wall: &charming_rpg_dsl::model::WallDef) -> WallModel {
    let (points, edges) = line_parts(&wall.line);
    WallModel {
        id: wall.id,
        points,
        edges,
        stops: wall.stops.clone(),
        look: wall.look.clone(),
    }
}

/// A `reach`, as a client is sent it.
pub fn reach_model(
    mover: EntityId,
    action: &str,
    reach: &Reach,
    step: Option<Decimal>,
) -> ReachModel {
    ReachModel {
        entity: mover,
        action: action.to_string(),
        start: At(reach.start),
        limit: reach.limit,
        step,
        cells: reach
            .cells
            .iter()
            .map(|(at, cell)| ReachCell {
                at: At(*at),
                cost: cell.cost,
                steps: cell.steps,
                previous: cell.previous.map(At),
                can_stop: cell.can_stop,
                route: cell.route.as_deref().map(at_all),
            })
            .collect(),
    }
}

impl<'a> Reading<'a> {
    fn listing_grid(&self, map: EntityId) -> GridModel {
        let held = self.world.maps.get(&map);
        held.map_or(GridModel::None, |m| GridModel::of(&m.def.grid))
    }

    fn is_a_map(&self, id: EntityId) -> bool {
        let entity = self.world.entity(id);
        entity.is_some_and(|e| self.game.is_map(&e.entity_type))
    }

    /// The maps the `play` view's `map` panels show this viewer.
    fn maps_on_panels(&self, viewer: Viewer) -> Vec<EntityId> {
        let view = self.game.view("play");
        let scoped = view.and_then(|v| Some((v, self.view_scope(v, None, viewer).ok()?)));
        let Some((view, (scope, _))) = scoped else {
            return Vec::new();
        };
        let eval = self.eval();
        view.panels
            .iter()
            .filter_map(|c| self.game.panel(c))
            .filter_map(|c| c.map.as_ref())
            .filter_map(|e| match eval.eval(e, &scope) {
                Ok(Value::Entity(id)) => Some(id),
                _ => None,
            })
            .collect()
    }

    /// Whether a viewer knows of a map: the GM of all of them, and a player
    /// of the one their character is on, and any their view shows. Anything
    /// else is as if it were not there.
    pub fn knows_map(&self, map: EntityId, viewer: Viewer) -> bool {
        if !self.is_a_map(map) {
            return false;
        }
        if viewer.gm {
            return true;
        }
        let Some(character) = viewer.character else {
            return false;
        };
        self.can_see(map, viewer)
            && (self.world.map_of(self.game, character) == Some(map)
                || self.maps_on_panels(viewer).contains(&map))
    }

    /// The maps a viewer knows of, in entity order.
    pub fn maps_for(&self, viewer: Viewer) -> Vec<MapListing> {
        let ids = self.world.things().map(|e| e.id);
        ids.filter(|id| self.knows_map(*id, viewer))
            .map(|id| {
                let character = viewer.character;
                let on = character.and_then(|c| self.world.map_of(self.game, c));
                let here = on == Some(id);
                MapListing {
                    id,
                    name: self.name(id),
                    grid: self.listing_grid(id).kind().to_string(),
                    here,
                    at: character
                        .filter(|_| here)
                        .and_then(|c| self.shown_position(c))
                        .map(At),
                }
            })
            .collect()
    }

    pub(crate) fn units(&self) -> SpaceWords {
        self.game
            .system
            .space
            .as_ref()
            .map_or_else(SpaceWords::default, SpaceDef::words)
    }

    /// Whether its `token`'s `down` holds, e.g. it is dead (see The `token`
    /// block in docs/dsl/maps.md). Anyone who sees the token sees it is down.
    fn token_down(
        &self,
        eval: &Eval,
        id: EntityId,
        def: Option<&TokenDef>,
        errors: &mut Vec<String>,
    ) -> bool {
        let Some(e) = def.and_then(|d| d.down.as_ref()) else {
            return false;
        };
        eval.condition(e, &Scope::of_self(Some(id)))
            .unwrap_or_else(|e| {
                errors.push(self.error_text(&e));
                false
            })
    }

    /// Whether `id` is down, by its `token`'s `down`, on a map or not, e.g.
    /// dead, so out of a fight.
    pub(crate) fn is_down(&self, id: EntityId) -> bool {
        let def = self
            .world
            .entity(id)
            .and_then(|e| self.game.token_of(&e.entity_type));
        self.token_down(&self.eval(), id, def, &mut Vec::new())
    }

    /// The seats and what they play: the characters of a map, worked out
    /// once for all its tokens.
    fn players(&self) -> Vec<EntityId> {
        let mut players = self.seats();
        players.extend(self.played());
        players
    }

    /// `character`, `mob` or `scenery` (see Standing circles in docs/page/maps.md).
    fn token_kind(
        &self,
        eval: &Eval,
        id: EntityId,
        def: Option<&TokenDef>,
        players: &[EntityId],
        errors: &mut Vec<String>,
    ) -> &'static str {
        if players.contains(&id) {
            return "character";
        }
        let scope = Scope::of_self(Some(id));
        let scenery = def.and_then(|d| d.scenery.as_ref());
        match scenery.map(|e| eval.condition(e, &scope)) {
            Some(Ok(true)) => return "scenery",
            Some(Err(e)) => errors.push(self.error_text(&e)),
            _ => {}
        }
        let of_type = self.world.entity(id).map(|e| e.entity_type.as_str());
        let acts = of_type.is_some_and(|t| {
            self.game
                .actions
                .iter()
                .any(|a| self.game.is_a(t, &a.actor))
        });
        if acts { "mob" } else { "scenery" }
    }

    /// Whether something is of a kind which a slot or a container of the game
    /// holds, so can lie on a map to be picked up, as a key does.
    fn carriable(&self, id: EntityId) -> bool {
        let Some(e) = self.world.entity(id) else {
            return false;
        };
        self.game.entity_types.iter().any(|t| {
            t.slots
                .iter()
                .chain(t.containers.iter())
                .any(|h| self.game.is_a(&e.entity_type, &h.holds))
        })
    }

    /// A short label: `label` of its `token`, or else the first letters of
    /// its name, of up to two words, then any number which tells it apart
    /// from others of its name, "Gw2" (see Names told apart in docs/engine/worlds.md).
    fn token_label(
        &self,
        eval: &Eval,
        id: EntityId,
        def: Option<&TokenDef>,
        errors: &mut Vec<String>,
    ) -> String {
        let scope = Scope::of_self(Some(id));
        let given = def
            .and_then(|d| d.label.as_ref())
            .map(|e| eval.text(e, &scope));
        if let Some(Err(e)) = &given {
            errors.push(self.error_text(e));
        }
        let number = self.world.entity(id).and_then(|e| e.number);
        let name = self.name(id);
        let name = number
            .and_then(|n| name.strip_suffix(&format!(" {n}")))
            .unwrap_or(&name);
        let label = match given {
            Some(Ok(label)) if !label.trim().is_empty() => label,
            _ => {
                let words: Vec<&str> = name.split_whitespace().collect();
                match words.as_slice() {
                    [one] => one.chars().take(2).collect(),
                    many => many
                        .iter()
                        .take(2)
                        .filter_map(|w| w.chars().next())
                        .collect(),
                }
            }
        };
        let label: String = label.trim().chars().take(2).collect();
        match number {
            Some(n) => format!("{label}{n}"),
            None => label,
        }
    }

    /// Tokens which would read alike, as "Br" does for Brannoc and Bramble,
    /// are given more letters of the first word of their names, three and
    /// then four, as soon as that tells them apart. Only a label made from
    /// the name is changed, never one a `token` block gives, and the rule
    /// reads nothing but the names, so it is the same every time.
    fn tell_labels_apart(&self, tokens: &mut [MapToken]) {
        let number = |t: &MapToken| {
            self.world
                .entity(t.id)
                .and_then(|e| e.number)
                .map_or_else(String::new, |n| n.to_string())
        };
        // The name's own letters, as `token_label` makes them, and its first word
        let made = |t: &MapToken| {
            let name = t.name.as_str();
            let name = self
                .world
                .entity(t.id)
                .and_then(|e| e.number)
                .and_then(|n| name.strip_suffix(&format!(" {n}")))
                .unwrap_or(name);
            let words: Vec<&str> = name.split_whitespace().collect();
            let label: String = match words.as_slice() {
                [one] => one.chars().take(2).collect(),
                many => many
                    .iter()
                    .take(2)
                    .filter_map(|w| w.chars().next())
                    .collect(),
            };
            (words.first().copied().unwrap_or("").to_string(), label)
        };
        let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, t) in tokens.iter().enumerate() {
            // "BA" and "Ba" read alike, so are one group
            groups.entry(t.label.to_lowercase()).or_default().push(i);
        }
        for members in groups.values().filter(|m| m.len() > 1) {
            // Those whose label is their name's own letters
            let own: Vec<usize> = members
                .iter()
                .copied()
                .filter(|i| {
                    tokens[*i].label == format!("{}{}", made(&tokens[*i]).1, number(&tokens[*i]))
                })
                .collect();
            if own.len() < 2 {
                continue;
            }
            for more in 3..=4usize {
                let longer: Vec<String> = own
                    .iter()
                    .map(|i| {
                        let first: String = made(&tokens[*i]).0.chars().take(more).collect();
                        format!("{first}{}", number(&tokens[*i]))
                    })
                    .collect();
                let alike = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
                let apart = longer
                    .iter()
                    .all(|l| longer.iter().filter(|m| alike(m, l)).count() == 1)
                    && !tokens.iter().enumerate().any(|(j, t)| {
                        !own.contains(&j) && longer.iter().any(|l| alike(l, &t.label))
                    });
                if apart {
                    for (i, label) in own.iter().zip(longer) {
                        tokens[*i].label = label;
                    }
                    break;
                }
            }
        }
    }

    fn token_color(
        &self,
        eval: &Eval,
        id: EntityId,
        def: Option<&TokenDef>,
        errors: &mut Vec<String>,
    ) -> Option<String> {
        let scope = Scope::of_self(Some(id));
        match eval.text(def?.color.as_ref()?, &scope) {
            Ok(color) => Some(color).filter(|c| {
                c.len() == 7
                    && c.starts_with('#')
                    && c.chars().skip(1).all(|d| d.is_ascii_hexdigit())
            }),
            Err(e) => {
                errors.push(self.error_text(&e));
                None
            }
        }
    }

    /// Bars and badges, of those the viewer may see. These read the entity,
    /// so a secret needs a `visible`, as on a panel.
    fn token_marks(
        &self,
        eval: &Eval,
        id: EntityId,
        def: Option<&TokenDef>,
        viewer: Viewer,
        errors: &mut Vec<String>,
    ) -> (Vec<TokenBar>, Vec<TokenBadge>) {
        let (mut bars, mut badges) = (Vec::new(), Vec::new());
        let Some(def) = def else {
            return (bars, badges);
        };
        let scope = Scope::of_self(Some(id));
        for bar in &def.bars {
            if !self.sees(bar.visible.as_ref(), id, viewer) {
                continue;
            }
            // With no `max`, the `max` of the attribute it shows
            let path = bar.value.path();
            let max = match (&bar.max, path.as_ref().map(|(r, x)| (*r, x.as_slice()))) {
                (Some(m), _) => eval.eval(m, &scope),
                (None, Some(("self", [attr]))) => eval
                    .limits(id, attr)
                    .map(|(_, most)| most.map_or(Value::Null, Value::Number)),
                (None, _) => Ok(Value::Null),
            };
            match (eval.eval(&bar.value, &scope), max) {
                (Ok(value), Ok(max)) => bars.push(TokenBar {
                    name: bar.name.clone(),
                    value: eval.value_text(&value),
                    max: eval.value_text(&max),
                }),
                (Err(e), _) | (_, Err(e)) => errors.push(self.error_text(&e)),
            }
        }
        for badge in &def.badges {
            if !self.sees(badge.visible.as_ref(), id, viewer) {
                continue;
            }
            let shows = badge
                .when
                .as_ref()
                .map_or(Ok(true), |w| eval.condition(w, &scope));
            match shows.and_then(|shows| shows.then(|| eval.text(&badge.text, &scope)).transpose())
            {
                Ok(Some(text)) => badges.push(TokenBadge {
                    name: badge.name.clone(),
                    text,
                }),
                Ok(None) => {}
                Err(e) => errors.push(self.error_text(&e)),
            }
        }
        (bars, badges)
    }

    fn map_token(
        &self,
        eval: &Eval,
        known: &Known,
        (id, token): (EntityId, Token),
        viewer: Viewer,
        players: &[EntityId],
        errors: &mut Vec<String>,
    ) -> MapToken {
        let def = self
            .world
            .entity(id)
            .and_then(|e| self.game.token_of(&e.entity_type));
        let (bars, badges) = self.token_marks(eval, id, def, viewer, errors);
        let kind = self.token_kind(eval, id, def, players, errors);
        MapToken {
            id,
            name: self.name(id),
            label: self.token_label(eval, id, def, errors),
            color: self.token_color(eval, id, def, errors),
            kind: kind.to_string(),
            carriable: kind == "scenery" && self.carriable(id),
            down: self.token_down(eval, id, def, errors),
            size: token.size,
            height: token.height,
            at: At(token.at),
            facing: self.world.facing(id).unwrap_or(0),
            cells: at_all(&known.grid.footprint(token)),
            yours: viewer.character == Some(id),
            seated: false,
            commanded: !viewer.gm
                && viewer
                    .character
                    .is_some_and(|c| c != id && self.may_act_for(c, id)),
            hidden: !self.visible_to_all_but_fog(id, Viewer::player(None)),
            found: Vec::new(),
            appears: BTreeMap::new(),
            bars,
            badges,
            stops: known.token_stops.get(&id).cloned().unwrap_or_default(),
            blocks: BTreeMap::new(),
            crowds: BTreeMap::new(),
        }
    }

    /// Fills in `blocks` and `crowds` of a token for the viewer's character.
    fn who_it_stops(
        &self,
        eval: &Eval,
        token: &mut MapToken,
        viewer: Viewer,
    ) -> Result<(), EvalError> {
        let Some(mover) = viewer.character.filter(|c| *c != token.id) else {
            return Ok(());
        };
        let stops = |stopping| {
            eval.or_if_unseen(false, || maps::in_the_way(eval, token.id, mover, stopping))
        };
        let (blocks, crowds) = (stops(false)?, stops(true)?);
        token.blocks.insert(mover, blocks);
        token.crowds.insert(mover, crowds);
        Ok(())
    }

    /// What is on this map with no position, and what is on the Off Map.
    fn tray(&self, map: EntityId, errors: &mut Vec<String>) -> Vec<TrayItem> {
        let eval = self.eval();
        let mut tray = Vec::new();
        let players = self.players();
        for e in self.world.things() {
            let place = match &e.location {
                Some(Location::Map { map: on, at: None }) if *on == map => "map",
                None if !self.game.is_map(&e.entity_type) => "off_map",
                _ => continue,
            };
            let def = self.game.token_of(&e.entity_type);
            tray.push(TrayItem {
                id: e.id,
                name: self.name(e.id),
                label: self.token_label(&eval, e.id, def, errors),
                color: self.token_color(&eval, e.id, def, errors),
                kind: self
                    .token_kind(&eval, e.id, def, &players, errors)
                    .to_string(),
                place: place.to_string(),
                barrier: maps::is_barrier(self.game, e),
            });
        }
        tray
    }

    /// A map as `viewer` may see it. `None` for one they do not know of.
    pub fn map_for(&self, map: EntityId, viewer: Viewer) -> Result<Option<MapModel>, EvalError> {
        if !self.knows_map(map, viewer) {
            return Ok(None);
        }
        let SpaceWords {
            unit,
            units,
            larger,
        } = self.units();
        let mut errors = Vec::new();
        let eval = self.eval();
        let known = self.known(map, viewer)?;
        let players = self.players();
        let (walls, mut tokens): (Vec<WallModel>, Vec<MapToken>) = match &known {
            Some(known) => (
                known.walls.iter().map(wall_model).collect(),
                known
                    .tokens
                    .iter()
                    .map(|t| self.map_token(&eval, known, *t, viewer, &players, &mut errors))
                    .collect(),
            ),
            None => (Vec::new(), Vec::new()),
        };
        self.tell_labels_apart(&mut tokens);
        let found = self.found_by(map, viewer);
        let knowing = known.as_ref().map(|k| self.eval().knowing(k));
        for token in &mut tokens {
            self.who_it_stops(knowing.as_ref().unwrap_or(&eval), token, viewer)?;
            token.found = found.get(&token.id).cloned().unwrap_or_default();
        }
        let knowledge = self.knowledge(map, viewer);
        let drawn = held_layers(self.world.maps.get(&map));
        if drawn && !viewer.gm {
            let senses = self.senses_held(map, viewer);
            for token in &mut tokens {
                if token.found.is_empty() {
                    token.found = senses.iter().cloned().collect();
                }
                for sense in &token.found {
                    if let Ok((true, Some(color))) =
                        crate::sight::appears_to(&eval, token.id, sense)
                    {
                        token.appears.insert(sense.clone(), color);
                    }
                }
            }
        }
        let barriers = known.iter().flat_map(|k| &k.barriers);
        let barriers: Vec<BarrierModel> = barriers.map(|b| self.barrier_model(b)).collect();
        let terrain = known.iter().flat_map(|k| &k.terrain);
        let regions = known.iter().flat_map(|k| &k.regions);
        let grounds = known.iter().flat_map(|k| &k.grounds);
        let zones = known.iter().flat_map(|k| &k.zones);
        let held = self.world.maps.get(&map);
        let tray = match held {
            Some(_) if viewer.gm => self.tray(map, &mut errors),
            _ => Vec::new(),
        };
        Ok(Some(MapModel {
            id: map,
            name: self.name(map),
            // It rises with each edit, wherever that is, so it would tell
            // someone in a fog of what they cannot see.
            version: if knowledge.is_some() {
                0
            } else {
                held.map_or(0, |m| m.version)
            },
            grid: self.listing_grid(map),
            unit,
            units,
            larger,
            fog: match held.map(|m| m.def.fog) {
                Some(FogMode::Manual) => "manual",
                Some(FogMode::Sight) => "sight",
                _ => "off",
            }
            .to_string(),
            sight: knowledge.as_ref().map(|k| self.sight_model(k)),
            ambient: held.filter(|_| viewer.gm).map(|m| m.def.ambient),
            diagonals: self.game.diagonals().to_vec(),
            walls,
            barriers,
            terrain: terrain.map(terrain_model).collect(),
            regions: regions.map(region_model).collect(),
            tilesets: held.map_or_else(Vec::new, |m| m.def.tilesets.clone()),
            base: held.and_then(|m| m.def.base.clone()),
            wall_look: held.and_then(|m| m.def.wall_look.clone()),
            grounds: grounds.map(ground_model).collect(),
            zones: zones.map(zone_model).collect(),
            sites: self.sites_for(map, viewer),
            way_out: self.way_out_for(map),
            way_out_at: self
                .way_out_map(map)
                .map(|to| crate::maps::ways_out(self.world, map, to))
                .unwrap_or_default(),
            tokens,
            layers: self.layers_for(map, viewer, knowledge.as_ref(), known.as_ref()),
            drawings: held.map_or_else(Vec::new, |m| {
                let shown = m.drawings.iter().filter(|d| viewer.gm || !d.secret);
                let told = |d: &maps::Drawing| maps::Drawing {
                    id: d.shown_id(),
                    ..d.clone()
                };
                shown.map(told).collect()
            }),
            tray,
            warnings: Vec::new(),
            errors,
        }))
    }

    /// The sites a viewer is told of, in order (see Sites in docs/dsl/maps.md).
    fn sites_for(&self, map: EntityId, viewer: Viewer) -> Vec<SiteModel> {
        let Some(held) = self.world.maps.get(&map) else {
            return Vec::new();
        };
        let group = viewer.character.map(|c| self.fog_key(c));
        held.def
            .sites
            .iter()
            .filter(|s| {
                viewer.gm
                    || (s.visible && crate::game::site_found(self.world, map, s, group.as_deref()))
            })
            .map(|s| {
                let to = crate::game::site_target(self.world, s);
                SiteModel {
                    name: s.name.clone(),
                    at: At(s.at),
                    icon: s.icon.clone(),
                    label: s
                        .label
                        .clone()
                        .unwrap_or_else(|| to.map_or_else(|| s.name.clone(), |id| self.name(id))),
                    note: s.note.clone(),
                    to: to.filter(|_| viewer.gm),
                    found: viewer.gm.then_some(s.found),
                    known: viewer.gm.then(|| {
                        crate::game::site_found(self.world, map, s, None)
                            || held.found.values().any(|f| f.contains(&s.name))
                    }),
                    visible: viewer.gm.then_some(s.visible),
                }
            })
            .collect()
    }

    /// Where coming out of `map` leads, by the name of the map, if a site
    /// leads there.
    fn way_out_for(&self, map: EntityId) -> Option<String> {
        self.way_out_map(map).map(|on| self.name(on))
    }

    /// The map coming out of `map` leads to: the first with a site leading
    /// there.
    fn way_out_map(&self, map: EntityId) -> Option<EntityId> {
        let world = self.world;
        let leads_here = |held: &maps::Map| {
            held.def
                .sites
                .iter()
                .any(|s| crate::game::site_target(world, s) == Some(map))
        };
        world
            .maps
            .iter()
            .find(|(_, held)| leads_here(held))
            .map(|(on, _)| *on)
    }

    /// The layers a viewer may see. A layer needing a sense they do not have
    /// is not named, and a mark is sent only if it is on what they know.
    fn layers_for(
        &self,
        map: EntityId,
        viewer: Viewer,
        knowledge: Option<&Knowledge>,
        known: Option<&Known>,
    ) -> Vec<LayerModel> {
        let Some(held) = self.world.maps.get(&map) else {
            return Vec::new();
        };
        let senses = self.senses_held(map, viewer);
        let shows = |l: &&LayerDef| {
            viewer.gm
                || (self.sees(l.visible.as_ref(), map, viewer)
                    && l.sense.as_ref().is_none_or(|s| senses.contains(s)))
        };
        let secret = |l: &LayerDef| !self.sees(l.visible.as_ref(), map, Viewer::player(None));
        held.def
            .layers
            .iter()
            .filter(shows)
            .map(|layer| LayerModel {
                name: layer.name.clone(),
                label: layer.label.clone().unwrap_or_else(|| layer.name.clone()),
                sense: layer.sense.clone(),
                opacity: layer.opacity,
                tint: layer.tint.clone(),
                filter: layer.filter.map(|_| "grey".to_string()),
                above: layer.above,
                marks: marks_for(layer, knowledge, known)
                    .into_iter()
                    .map(|mark| {
                        if viewer.editing {
                            mark
                        } else {
                            mark.numbered()
                        }
                    })
                    .collect(),
                secret: viewer.gm && secret(layer),
                image: layer.image.clone().filter(|_| viewer.gm),
                picture: self.picture_for(held, layer, knowledge),
            })
            .collect()
    }

    /// A layer's picture as a viewer may have it: `image`, or that of `from`.
    fn picture_for(
        &self,
        held: &maps::Map,
        layer: &LayerDef,
        knowledge: Option<&Knowledge>,
    ) -> Option<LayerPicture> {
        let from = layer.from.as_ref();
        let source = from.and_then(|f| held.def.layers.iter().find(|l| l.name == *f));
        let image = layer
            .image
            .as_ref()
            .or(source.and_then(|l| l.image.as_ref()))?;
        let (across, down) = tiling(&held.def.grid);
        let count = u64::from(across) * u64::from(down);
        let tiles = match knowledge {
            Some(k) => tiles_of(&k.board, &layer_cells(layer, k)).runs(),
            None => vec![(0, u32::try_from(count).unwrap_or(u32::MAX))],
        };
        Some(LayerPicture {
            source: image.clone(),
            asset: None,
            across,
            down,
            whole: knowledge.is_none(),
            tiles,
        })
    }

    /// The picture a layer has, if `viewer` may be sent this tile of it, with
    /// how it is cut. Anything else is as if it were not there.
    pub fn tile_for(
        &self,
        map: EntityId,
        layer: &str,
        tile: u32,
        viewer: Viewer,
    ) -> Option<LayerPicture> {
        let shown = self.map_for(map, viewer).ok()??;
        let picture = shown
            .layers
            .into_iter()
            .find(|l| l.name == layer)?
            .picture?;
        let held = picture
            .tiles
            .iter()
            .any(|(start, length)| tile >= *start && tile - *start < *length);
        (held && tile < picture.across.saturating_mul(picture.down)).then_some(picture)
    }

    /// Whether `viewer` may have all of a picture: the GM, and anyone who may
    /// see a layer using it with no fog limiting what they know.
    pub fn may_have_picture(&self, viewer: Viewer, uses: impl Fn(&str) -> bool) -> bool {
        if viewer.gm {
            return true;
        }
        let maps = self.world.maps.keys().copied();
        maps.filter_map(|map| self.map_for(map, viewer).ok().flatten())
            .flat_map(|m| m.layers)
            .filter_map(|l| l.picture)
            .any(|p| p.whole && uses(&p.source))
    }

    fn barrier_model(&self, barrier: &maps::Barrier) -> BarrierModel {
        let (points, edges) = line_parts(&barrier.line);
        BarrierModel {
            id: barrier.entity,
            name: barrier
                .seen_as
                .clone()
                .unwrap_or_else(|| self.name(barrier.entity)),
            points,
            edges,
            stops: barrier.stops.clone(),
            locked: barrier.locked,
            hidden: !self.visible_to_all_but_fog(barrier.entity, Viewer::player(None)),
        }
    }

    fn sight_model(&self, knowledge: &Knowledge) -> SightModel {
        let runs = |cells: &BTreeMap<String, CellSet>| {
            cells
                .iter()
                .map(|(sense, c)| (sense.clone(), c.runs()))
                .collect()
        };
        let named = |s: &&charming_rpg_dsl::model::SenseDef| {
            knowledge.visible.contains_key(&s.name) || knowledge.remembered.contains_key(&s.name)
        };
        SightModel {
            visible: runs(&knowledge.visible),
            remembered: runs(&knowledge.remembered),
            own: knowledge.own.runs(),
            senses: self
                .game
                .senses()
                .iter()
                .filter(named)
                .map(|s| SenseModel {
                    name: s.name.clone(),
                    label: s.label.clone(),
                })
                .collect(),
        }
    }

    /// The cells any seat's character knows of a map, as runs: what is seen
    /// now, remembered, or stood on. `None` where fog hides nothing, or no
    /// character of a seat is on the map, so the whole map is the party's.
    fn party_knows(&self, map: EntityId, seats: &[EntityId]) -> Option<Runs> {
        let mut all: Option<CellSet> = None;
        for seat in seats {
            if self.world.map_of(self.game, *seat) != Some(map) {
                continue;
            }
            let known = self.knowledge(map, Viewer::player(Some(*seat)))?;
            match &mut all {
                Some(cells) => cells.union(&known.all),
                None => all = Some(known.all),
            }
        }
        all.map(|cells| cells.runs())
    }

    /// What the GM's overlay draws. `None` for a map with no positions.
    pub fn overlay_for(
        &self,
        map: EntityId,
        character: Option<EntityId>,
    ) -> Result<Option<OverlayModel>, EvalError> {
        let viewer = Viewer::everything();
        let Some(known) = self.known(map, viewer)? else {
            return Ok(None);
        };
        let seats = self.played();
        let unseen = known.tokens.iter().map(|(id, _)| *id).filter(|id| {
            !seats
                .iter()
                .any(|s| self.can_see(*id, Viewer::player(Some(*s))))
        });
        let unseen = unseen.collect();
        let party = self.party_knows(map, &seats);
        let senses = character
            .map(|c| self.senses_found(map, c))
            .transpose()?
            .map(|found| found.into_iter().map(|(s, c)| (s, c.runs())).collect());
        Ok(Some(OverlayModel {
            unseen,
            known: party,
            walls: known.walls.iter().map(wall_model).collect(),
            barriers: known
                .barriers
                .iter()
                .map(|b| self.barrier_model(b))
                .collect(),
            regions: known.regions.iter().map(region_model).collect(),
            terrain: known.terrain.iter().map(terrain_model).collect(),
            light: self.light_levels(map)?,
            groups: self.fog_groups(),
            senses_known: self
                .game
                .senses()
                .iter()
                .map(|s| SenseModel {
                    name: s.name.clone(),
                    label: s.label.clone(),
                })
                .collect(),
            senses,
        }))
    }

    /// Every trigger on a map, for the GM. `None` for one with no positions.
    pub fn triggers_on(&self, map: EntityId) -> Option<Vec<TriggerModel>> {
        let held = self.world.maps.get(&map)?;
        let eval = self.eval();
        Some(
            held.def
                .triggers
                .iter()
                .map(|t| self.trigger_model(&eval, map, held, t))
                .collect(),
        )
    }

    /// The triggers of zones on `map`, on entering or stepping, which would
    /// go off for one walking onto the zone's cells and do something or
    /// stop them: not one whose `when` is false now (a trap disarmed), nor
    /// one used up. A `when` which cannot be worked out without whoever
    /// walks is taken as true.
    pub fn zone_triggers_on(&self, map: EntityId) -> Option<Vec<ZoneTriggerModel>> {
        let held = self.world.maps.get(&map)?;
        let eval = self.eval();
        let measure = charming_rpg_dsl::geometry::Measure {
            grid: held.def.grid,
            diagonals: self.game.diagonals(),
        };
        let mut out = Vec::new();
        for c in crate::zones::carriers(self.game, self.world) {
            let Ok(Some((on, areas))) = crate::zones::cover(&eval, &c) else {
                continue;
            };
            if on != map {
                continue;
            }
            let cells: Vec<Point> = crate::zones::cells(&areas, &measure).into_iter().collect();
            if cells.is_empty() {
                continue;
            }
            for t in &c.zone.triggers {
                let when = [TriggerOn::Enter, TriggerOn::Step]
                    .into_iter()
                    .find(|m| t.on.contains(m));
                let Some(when) = when else { continue };
                if t.effects.is_empty() && !t.stop {
                    continue;
                }
                let used = self
                    .world
                    .zone_spent
                    .iter()
                    .any(|z| z.carrier == c.key && z.trigger == t.name && z.spent.all)
                    && matches!(t.repeat, TriggerRepeat::Once);
                if used {
                    continue;
                }
                if let Some(cond) = &t.when {
                    let trigger = Value::Object(BTreeMap::from([
                        ("entity".to_string(), Value::Null),
                        ("target".to_string(), Value::Null),
                        ("action".to_string(), Value::Null),
                    ]));
                    let scope = c.scope().with("trigger", trigger);
                    if let Ok(false) = eval.condition(cond, &scope) {
                        continue;
                    }
                }
                let does = match chosen::Does::of(&t.effects) {
                    Some(Some(d)) => Some(self.does_words(&eval, &d)),
                    Some(None) => None,
                    None => t
                        .effects
                        .iter()
                        .find_map(|e| match &e.kind {
                            charming_rpg_dsl::model::EffectKind::Emit { event, .. } => {
                                self.game.event(event).and_then(|ev| ev.label.clone())
                            }
                            _ => None,
                        })
                        .or_else(|| Some("As its text says".to_string())),
                };
                out.push(ZoneTriggerModel {
                    carrier: c.key.0,
                    name: format!("{}.{}", c.declared, t.name),
                    label: self.name(c.bearer),
                    on: when.into(),
                    cells: at_all(&cells),
                    stop: t.stop,
                    does,
                });
            }
        }
        Some(out)
    }

    pub fn triggers_starting(&self, name: &str) -> Vec<(EntityId, TriggerModel)> {
        let eval = self.eval();
        self.world
            .maps
            .iter()
            .flat_map(|(map, held)| {
                held.def
                    .triggers
                    .iter()
                    .filter(|t| starts_encounter(&t.effects, name))
                    .map(|t| (*map, self.trigger_model(&eval, *map, held, t)))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    fn trigger_model(
        &self,
        eval: &Eval,
        map: EntityId,
        held: &maps::Map,
        t: &TriggerDef,
    ) -> TriggerModel {
        let cells = cells_of(eval, map, held, t);
        let target = t
            .target_entity
            .map(EntityId)
            .or_else(|| self.world.by_key(t.target.as_deref()?).map(|e| e.id));
        let place = match &t.place {
            Some(TriggerWhere::Region(name)) => held
                .def
                .regions
                .iter()
                .find(|r| &r.name == name)
                .and_then(|r| r.label.clone())
                .unwrap_or_else(|| format!("region {name}")),
            Some(TriggerWhere::Cells(cells)) => match cells.as_slice() {
                [one] => format!("({}, {})", one.x, one.y),
                many => format!("{} cells", many.len()),
            },
            Some(TriggerWhere::Around { entity, range }) => {
                format!("within {range} of {}", self.name(EntityId(*entity)))
            }
            Some(TriggerWhere::Area(_)) => "an area".to_string(),
            None => target.map_or_else(String::new, |e| self.name(e)),
        };
        let page = made_on_the_page(t);
        let who = match (t.who_entity, &t.who) {
            (Some(id), _) => self.name(EntityId(id)),
            (None, Some(w)) => chosen::type_of_who(w).map_or_else(
                || {
                    // Written by hand: the condition itself, in the text's words
                    let text = w
                        .span
                        .and_then(|s| self.game.sources.text(s))
                        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "));
                    text.map_or_else(
                        || "Written by hand".to_string(),
                        |t| format!("Written by hand: {t}"),
                    )
                },
                |t| any_of_type(self.game, t),
            ),
            (None, None) => ANY_IN_A_SEAT.to_string(),
        };
        let does = chosen::Does::of(&t.effects);
        let note = t.remind.as_ref().map(|e| match &e.kind {
            ExprKind::String(text) => text.clone(),
            _ => e.span.and_then(|s| self.game.sources.text(s)).map_or_else(
                || "(worked out as it fires)".to_string(),
                |s| s.trim_matches('"').to_string(),
            ),
        });
        TriggerModel {
            id: t.id,
            name: t.name.clone(),
            label: crate::game::name_in_words(self.game, t),
            on: t.on.into(),
            place,
            pin: cells
                .get(cells.len() / 2)
                .copied()
                .or_else(|| target.and_then(|e| self.world.position(e)))
                .map(At),
            cells: at_all(&cells),
            who,
            repeat: match t.repeat {
                TriggerRepeat::Once => "once",
                TriggerRepeat::Each => "each",
                TriggerRepeat::EachEntity => "each_entity",
                TriggerRepeat::EachTurn => "each_turn",
            }
            .to_string(),
            note,
            stop: t.stop,
            enabled: t.enabled,
            spent: spent_for_all(held, t),
            written: !page,
            does: match &does {
                Some(Some(d)) => Some(self.does_words(eval, d)),
                Some(None) => None,
                None => Some("As its text says".to_string()),
            },
            chosen: page.then(|| TriggerChosen {
                who: match (t.who_entity, t.who.as_ref().and_then(chosen::type_of_who)) {
                    (Some(id), _) => ChosenWho::Entity {
                        entity: EntityId(id),
                    },
                    (None, Some(ty)) => ChosenWho::EntityType {
                        entity_type: ty.to_string(),
                    },
                    (None, None) => ChosenWho::Seats,
                },
                does: does.flatten().and_then(|d| self.does_chosen(&d)),
            }),
        }
    }

    /// What a trigger does, in words, from the game's own labels: an
    /// event by its label, then its first line of text, then its other
    /// values, defaults and all: text as it is, a number after its label,
    /// and a tick by its name, e.g. `A trap: A pit opens (DEX, DC 15, 2d6,
    /// bludgeoning, prone)`.
    fn does_words(&self, eval: &Eval, does: &chosen::Does) -> String {
        match does {
            chosen::Does::Event { event, args } => self.does_event(eval, event, args),
            chosen::Does::Move(key) => {
                let name = self
                    .world
                    .by_key(key)
                    .map_or_else(|| key.clone(), |e| self.name(e.id));
                format!("Moves them to {name}")
            }
            chosen::Does::Encounter(name) => {
                let label = self
                    .game
                    .encounter(name)
                    .and_then(|e| e.label.clone())
                    .unwrap_or_else(|| name.clone());
                format!("Starts an encounter: {label}")
            }
            chosen::Does::EndScenario(name) => {
                let label = self
                    .game
                    .endings
                    .iter()
                    .find(|e| e.name == *name)
                    .map_or_else(|| name.clone(), |e| e.label().to_string());
                format!("Ends the scenario: {label}")
            }
        }
    }

    /// What a trigger which sends an event does, in words (see `does_words`).
    fn does_event(
        &self,
        eval: &Eval,
        event: &str,
        args: &[(String, charming_rpg_dsl::expr::Expr)],
    ) -> String {
        let Some(ev) = self.game.event(event) else {
            return format!("Sends {event}");
        };
        // One the game does not offer is said by its name
        let label = ev.label.clone().unwrap_or_else(|| format!("Sends {event}"));
        let mut headline = None;
        let mut rest = Vec::new();
        for p in &ev.params {
            let value = match args.iter().find(|(n, _)| n == &p.name) {
                Some((_, e)) => eval.eval(e, &Scope::new()),
                None => match &p.default {
                    Some(d) => eval.eval(d, &Scope::new()),
                    None => continue,
                },
            };
            match value {
                Ok(Value::String(s))
                    if headline.is_none() && p.options.is_none() && !s.is_empty() =>
                {
                    headline = Some(s);
                }
                Ok(Value::String(s)) if !s.is_empty() => rest.push(s),
                Ok(Value::Number(n)) => {
                    let called = p.label.as_deref().unwrap_or(&p.name);
                    rest.push(format!("{called} {n}"));
                }
                Ok(Value::Bool(true)) => rest.push(p.name.replace('_', " ")),
                _ => {}
            }
        }
        let mut out = label;
        if let Some(headline) = headline {
            out.push_str(&format!(": {headline}"));
        }
        if !rest.is_empty() {
            out.push_str(&format!(" ({})", rest.join(", ")));
        }
        out
    }

    /// What a trigger does, as Add a trigger chose it.
    fn does_chosen(&self, does: &chosen::Does) -> Option<ChosenDoes> {
        Some(match does {
            chosen::Does::Event { event, args } => {
                let eval = self.eval();
                let mut values = BTreeMap::new();
                for (name, e) in args {
                    values.insert(name.clone(), eval.eval(e, &Scope::new()).ok()?);
                }
                ChosenDoes::Event {
                    event: event.clone(),
                    args: values,
                }
            }
            chosen::Does::Move(key) => ChosenDoes::Move {
                to: self.world.by_key(key)?.id,
            },
            chosen::Does::Encounter(name) => ChosenDoes::Encounter {
                encounter: name.clone(),
            },
            chosen::Does::EndScenario(name) => ChosenDoes::EndScenario {
                ending: name.clone(),
            },
        })
    }

    /// What a `map` panel shows, if it shows anything: a map with no positions
    /// shows nothing, and one the viewer does not know of is not there.
    pub(crate) fn map_panel(
        &self,
        map: EntityId,
        viewer: Viewer,
        errors: &mut Vec<String>,
    ) -> Option<crate::view::PanelModel> {
        if !self.can_see(map, viewer) {
            return None;
        }
        let known = match self.known(map, viewer) {
            Ok(known) => known?,
            Err(e) => {
                errors.push(self.error_text(&e));
                return None;
            }
        };
        Some(crate::view::PanelModel::Map {
            map,
            name: self.name(map),
            grid: GridModel::of(&known.grid).kind().to_string(),
            tokens: known
                .tokens
                .iter()
                .map(|(id, token)| PanelToken {
                    id: *id,
                    name: self.name(*id),
                    at: At(token.at),
                })
                .collect(),
        })
    }

    /// `reach`, as a client is sent it.
    pub fn reach_for(
        &self,
        mover: EntityId,
        action: &str,
        viewer: Viewer,
    ) -> Result<Option<ReachModel>, EvalError> {
        let Some(reach) = self.reach(mover, action, viewer)? else {
            return Ok(None);
        };
        let grid = self
            .world
            .map_of(self.game, mover)
            .and_then(|m| self.world.maps.get(&m))
            .map(|m| m.def.grid);
        let step = match grid {
            Some(Grid::Measured { step, .. }) => Some(step),
            _ => None,
        };
        Ok(Some(reach_model(mover, action, &reach, step)))
    }

    /// The distance through two or more places on a map, by the game's
    /// rules. `None` if an entity is not one the viewer can see standing on
    /// it, so that a hidden one is just like one which is not there.
    pub fn measure_for(
        &self,
        map: EntityId,
        places: &[Place],
        viewer: Viewer,
    ) -> Result<Option<Measured>, EvalError> {
        let Some(known) = self
            .known(map, viewer)?
            .filter(|_| self.knows_map(map, viewer))
        else {
            return Ok(None);
        };
        let words = self.units();
        Ok(tokens_of(&known, places).and_then(|t| measure_on(&known, &words, &t)))
    }

    /// What `area`, chosen at a point, would cover. It changes nothing.
    /// `None` if `mover` is on no map known.
    pub fn area_for(
        &self,
        mover: EntityId,
        area: &AreaDef,
        point: Point,
        viewer: Viewer,
        inputs: &Earlier,
    ) -> Result<Option<AreaModel>, EvalError> {
        let on = self.world.map_of(self.game, mover);
        let Some(known) = on.map(|m| self.known(m, viewer)).transpose()?.flatten() else {
            return Ok(None);
        };
        area_on(
            &self.eval().knowing(&known),
            &known,
            area,
            mover,
            point,
            inputs,
        )
        .map(Some)
    }
}

/// Whether `effects` start prepared encounter `name`.
pub(crate) fn starts_encounter(effects: &[charming_rpg_dsl::model::EffectDef], name: &str) -> bool {
    effects.iter().any(|e| match &e.kind {
        charming_rpg_dsl::model::EffectKind::StartEncounter {
            encounter: Some(enc),
            ..
        } => enc
            .path()
            .is_some_and(|(root, rest)| root == "encounter" && rest == [name]),
        _ => false,
    })
}
