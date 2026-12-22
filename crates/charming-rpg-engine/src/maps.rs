//! Maps as the engine holds them (see Maps in docs/engine/maps.md).

use std::collections::{BTreeMap, BTreeSet};

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::expr::Expr;
use charming_rpg_dsl::geometry::{Grid, Measure, Point, Segment, Token, WallLine};
use charming_rpg_dsl::model::{
    Coverage, GameDefinition, GroundDef, MapDef, RegionDef, STOPS_MOVE, STOPS_SENSES, TerrainDef,
    WallDef,
};
use charming_rpg_dsl::paths::{KnownMap, RouteStep, overlap};
use serde::{Deserialize, Serialize};

use crate::eval::{Eval, EvalError, Scope};
use crate::world::{Entity, EntityId, Location, Value};

/// A world's own copy of a map with positions, and what has happened to it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Map {
    pub def: MapDef,
    /// Rises with each edit, so an input can say which map it was chosen on.
    #[serde(default)]
    pub version: u64,
    #[serde(default)]
    pub fog: Fog,
    /// Triggers which have fired, by name, as far as `repeat` cares.
    #[serde(default)]
    pub spent: BTreeMap<String, Spent>,
    /// Where each barrier on it runs, if it says.
    #[serde(default)]
    pub barriers: BTreeMap<EntityId, WallLine>,
    /// Table talk, which is not game state (see Drawings and pings in
    /// docs/engine/maps.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drawings: Vec<Drawing>,
    /// The sites each fog group has found by sight, by name, which stay
    /// found (see Sites in docs/dsl/maps.md).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub found: BTreeMap<String, BTreeSet<String>>,
}

/// The most drawings on a map.
pub const MAX_DRAWINGS: usize = 500;

/// A line, arrow, shape or text on a map, for planning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drawing {
    pub id: u64,
    /// The character whose player drew it. `None` is the GM.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<EntityId>,
    /// `line`, `arrow`, `box`, `circle` or `text`.
    pub kind: String,
    pub points: Vec<crate::map_view::At>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// For the GM alone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub secret: bool,
}

impl Map {
    pub fn new(def: &MapDef) -> Self {
        Map {
            def: def.clone(),
            version: 0,
            fog: Fog::default(),
            spent: BTreeMap::new(),
            barriers: BTreeMap::new(),
            drawings: Vec::new(),
            found: BTreeMap::new(),
        }
    }
}

/// What players of a map know of it (see Who sees what in docs/engine/maps.md).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fog {
    /// Cells remembered, by fog group, then by sense, as runs of their
    /// numbers in `Grid::cells`.
    #[serde(default)]
    pub seen: BTreeMap<String, BTreeMap<String, crate::sight::Runs>>,
    /// Cells the GM has revealed, with `fog = "manual"`, in the same way.
    #[serde(default)]
    pub revealed: crate::sight::Runs,
    /// Barriers as each fog group last saw them, so that what they remember
    /// is what was so then, not what is so now.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub barriers: BTreeMap<String, BTreeMap<EntityId, SeenBarrier>>,
}

/// A barrier as it was when last seen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenBarrier {
    pub name: String,
    pub line: WallLine,
    pub stops: Vec<String>,
    pub locked: bool,
}

/// How far a trigger is spent: altogether, or for these entities.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spent {
    #[serde(default)]
    pub all: bool,
    #[serde(default)]
    pub entities: BTreeSet<EntityId>,
    /// Those who perceive what a `"sees"` trigger looks for, so that each is
    /// told of only when they first do.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub seeing: BTreeSet<EntityId>,
}

impl Drawing {
    /// Its number, as everyone is told it. What is stored rises with each
    /// drawing, so would count the GM's own.
    pub fn shown_id(&self) -> u64 {
        let what = (self.author, &self.kind, &self.points, &self.text);
        opaque_id(&(what, &self.color, self.secret))
    }
}

/// A number for something, worked out from all that is sent of it, for what
/// is numbered in order among things which may be hidden. So it counts
/// nothing, and tells nothing more than what is sent with it: two with the
/// same number are the same thing. It stays the same while that does. FNV-1a,
/// to 53 bits, as a browser reads numbers no longer than that.
pub fn opaque_id<T: Serialize>(sent: &T) -> u64 {
    let text = serde_json::to_vec(sent).unwrap_or_default();
    let hash = text.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    hash >> 11
}

fn one() -> Decimal {
    Decimal::from_int(1).unwrap_or(Decimal::ZERO)
}

/// How large a token is (see The `token` block in docs/dsl/maps.md).
pub fn token_size(eval: &Eval, id: EntityId) -> Result<Decimal, EvalError> {
    let entity = eval.world.entity(id);
    if let Some(Value::Number(size)) = entity.and_then(|e| e.stored.get(KNOWN_SIZE)) {
        return Ok(*size);
    }
    let def = entity.and_then(|e| eval.game.token_of(&e.entity_type));
    let Some(size) = def.and_then(|t| t.size.as_ref()) else {
        return Ok(one());
    };
    match eval.eval(size, &Scope::of_self(Some(id)))? {
        Value::Number(n) => Ok(n),
        Value::Null => Ok(one()),
        other => Err(EvalError {
            message: format!("`size` must be a number, not {}", other.type_name()),
            span: size.span,
        }),
    }
}

/// How far above the ground a token is (see The `token` block in
/// docs/dsl/maps.md): 0 where its type says nothing. A stand-in in the
/// browser has the height it was sent.
pub fn token_height(eval: &Eval, id: EntityId) -> Result<Decimal, EvalError> {
    let entity = eval.world.entity(id);
    if let Some(Value::Number(height)) = entity.and_then(|e| e.stored.get(KNOWN_HEIGHT)) {
        return Ok(*height);
    }
    let def = entity.and_then(|e| eval.game.token_of(&e.entity_type));
    let Some(height) = def.and_then(|t| t.height.as_ref()) else {
        return Ok(Decimal::ZERO);
    };
    match eval.eval(height, &Scope::of_self(Some(id)))? {
        Value::Number(n) => Ok(n),
        Value::Null => Ok(Decimal::ZERO),
        other => Err(EvalError {
            message: format!("`height` must be a number, not {}", other.type_name()),
            span: height.span,
        }),
    }
}

/// An attribute of a stand-in for a token in the browser, saying its height
/// (see `previews`). It cannot be written in the DSL.
pub(crate) const KNOWN_HEIGHT: &str = "%height";

/// An attribute of a stand-in for a token in the browser, saying its size,
/// which is all that is known of it (see `previews`). It cannot be written in
/// the DSL.
pub(crate) const KNOWN_SIZE: &str = "%size";

/// Whether a wall's `stops` takes in `what`: `"move"`, or a sense.
fn stops(list: &[String], what: &str) -> bool {
    list.iter()
        .any(|s| s == what || (s == STOPS_SENSES && what != STOPS_MOVE))
}

fn lines_stopping(grid: &Grid, walls: &[WallDef], what: &str) -> Vec<Segment> {
    walls
        .iter()
        .filter(|w| stops(&w.stops, what))
        .flat_map(|w| grid.segments(&w.line))
        .collect()
}

/// A barrier on a map, as it stands now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Barrier {
    pub entity: EntityId,
    pub line: WallLine,
    pub stops: Vec<String>,
    /// Whether its `locked` says it is locked.
    pub locked: bool,
    /// Its name when last seen, if this is what a viewer remembers of it.
    pub seen_as: Option<String>,
}

/// The names a value lists, none for `null`, or what is `wrong` with it.
pub(crate) fn names_in(
    value: Value,
    wrong: impl Fn(&Value) -> EvalError,
) -> Result<Vec<String>, EvalError> {
    match value {
        Value::Null => Ok(Vec::new()),
        Value::List(items) => items
            .into_iter()
            .map(|i| match i {
                Value::String(name) => Ok(name),
                other => Err(wrong(&other)),
            })
            .collect(),
        other => Err(wrong(&other)),
    }
}

/// A list of what is stopped, as `stops` gives it.
fn stop_names(eval: &Eval, e: &Expr, id: EntityId) -> Result<Vec<String>, EvalError> {
    let wrong = |v: &Value| EvalError {
        message: format!("`stops` must be a list of names, not {}", v.type_name()),
        span: e.span,
    };
    names_in(eval.eval(e, &Scope::of_self(Some(id)))?, wrong)
}

/// Whether something is a barrier, which is drawn as a line and stands on no
/// cell.
pub fn is_barrier(game: &GameDefinition, entity: &Entity) -> bool {
    game.barrier_of(&entity.entity_type).is_some()
}

/// The barriers on a map, in entity order. One placed with nowhere to run has
/// a short line, so anything with a `barrier` can come from the tray.
pub fn barriers_on(eval: &Eval, map: EntityId) -> Result<Vec<Barrier>, EvalError> {
    let Some(held) = eval.world.maps.get(&map) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for e in eval.world.things() {
        let Some(def) = eval.game.barrier_of(&e.entity_type) else {
            continue;
        };
        let Some(Location::Map {
            map: on,
            at: Some(placed),
        }) = &e.location
        else {
            continue;
        };
        if *on != map {
            continue;
        }
        let stops = match &def.stops {
            Some(stops) => stop_names(eval, stops, e.id)?,
            None => vec![STOPS_MOVE.to_string(), STOPS_SENSES.to_string()],
        };
        let locked = match &def.locked {
            Some(locked) => eval.condition(locked, &Scope::of_self(Some(e.id)))?,
            None => false,
        };
        let line = held.barriers.get(&e.id).cloned();
        out.push(Barrier {
            entity: e.id,
            line: line.unwrap_or_else(|| held.def.grid.short_line(placed.at)),
            stops,
            locked,
            seen_as: None,
        });
    }
    Ok(out)
}

/// What a token's `stops` says, if it says.
pub fn token_stops(eval: &Eval, id: EntityId) -> Result<Vec<String>, EvalError> {
    let def = eval
        .world
        .entity(id)
        .and_then(|e| eval.game.token_of(&e.entity_type));
    match def.and_then(|d| d.stops.as_ref()) {
        Some(e) => stop_names(eval, e, id),
        None => Ok(Vec::new()),
    }
}

/// Every line on a map which stops `what`: its walls, its barriers as they
/// are now, what tokens stop through their cells, and the edges of what
/// zones which stop it cover (see Zones in docs/dsl/maps.md).
pub fn all_lines_stopping(
    eval: &Eval,
    map: EntityId,
    what: &str,
) -> Result<Vec<Segment>, EvalError> {
    let Some(held) = eval.world.maps.get(&map) else {
        return Ok(Vec::new());
    };
    let grid = held.def.grid;
    let mut lines = lines_stopping(&grid, &held.def.walls, what);
    for barrier in barriers_on(eval, map)? {
        if stops(&barrier.stops, what) {
            lines.extend(grid.segments(&barrier.line));
        }
    }
    for (id, token) in tokens_on(eval, map, None)? {
        if stops(&token_stops(eval, id)?, what) {
            lines.extend(grid.crossing(token));
        }
    }
    let measure = Measure {
        grid,
        diagonals: eval.game.diagonals(),
    };
    lines.extend(crate::zones::lines_stopping(
        eval, map, &measure, what, stops,
    )?);
    Ok(lines)
}

/// The cell of a map a point is in. On a grid a point is a cell, and on a
/// measured map it is the middle of a cell of the hidden lattice.
pub fn lattice_cell(grid: Grid, p: Point) -> Point {
    let Grid::Measured { step, .. } = grid else {
        return p;
    };
    let step = step.thousandths().max(1);
    let snap = |n: Decimal| {
        let cells = n.thousandths().div_euclid(step);
        Decimal::from_thousandths(cells.saturating_mul(step).saturating_add(step / 2))
    };
    Point::new(snap(p.x), snap(p.y))
}

/// Whether a cover of the map takes in a point.
pub(crate) fn covers(coverage: &Coverage, measure: &Measure, p: Point) -> bool {
    match coverage {
        Coverage::Cells(cells) => cells.contains(&lattice_cell(measure.grid, p)),
        Coverage::Area(area) => measure.covers(area, p).unwrap_or(false),
    }
}

/// The names of the terrain at a point, in the order written.
pub fn terrain_at(measure: &Measure, terrain: &[TerrainDef], p: Point) -> Vec<Value> {
    terrain
        .iter()
        .filter(|t| covers(&t.covers, measure, p))
        .map(|t| Value::String(t.name.clone()))
        .collect()
}

/// `each` in a path's `cost`.
pub fn step_value(step: &RouteStep, terrain: Vec<Value>) -> Value {
    Value::Object(BTreeMap::from([
        ("from".to_string(), Value::Point(step.from)),
        ("to".to_string(), Value::Point(step.to)),
        ("distance".to_string(), Value::Number(step.distance)),
        ("terrain".to_string(), Value::List(terrain)),
    ]))
}

/// Everything else standing on a map, with its token.
pub fn tokens_on(
    eval: &Eval,
    map: EntityId,
    except: Option<EntityId>,
) -> Result<Vec<(EntityId, Token)>, EvalError> {
    let mut out = Vec::new();
    for e in eval.world.things() {
        if Some(e.id) == except || is_barrier(eval.game, e) {
            continue;
        }
        if let Some(Location::Map {
            map: on,
            at: Some(placed),
        }) = &e.location
            && *on == map
        {
            out.push((
                e.id,
                Token {
                    height: token_height(eval, e.id)?,
                    ..Token::grounded(placed.at, token_size(eval, e.id)?)
                },
            ));
        }
    }
    Ok(out)
}

/// Whether `mover`'s `blocks` or `crowds` says it cannot be somewhere: what
/// `other` says of a mover standing on it. `blocks` always counts, and
/// `crowds` only where it would stop.
pub fn in_the_way(
    eval: &Eval,
    other: EntityId,
    mover: EntityId,
    stopping: bool,
) -> Result<bool, EvalError> {
    let def = eval
        .world
        .entity(other)
        .and_then(|e| eval.game.token_of(&e.entity_type));
    let Some(def) = def else {
        return Ok(false);
    };
    if stops(&token_stops(eval, other)?, STOPS_MOVE) {
        return Ok(true);
    }
    let scope = Scope::of_self(Some(other)).with("mover", Value::Entity(mover));
    if let Some(blocks) = &def.blocks
        && eval.condition(blocks, &scope)?
    {
        return Ok(true);
    }
    match &def.crowds {
        Some(crowds) if stopping => eval.condition(crowds, &scope),
        _ => Ok(false),
    }
}

/// Whether anything stops `mover` standing as `at`, on `map`.
pub fn token_in_the_way(
    eval: &Eval,
    map: EntityId,
    mover: EntityId,
    at: Token,
    stopping: bool,
) -> Result<bool, EvalError> {
    token_in_the_way_together(eval, map, mover, at, stopping, &[])
}

/// As `token_in_the_way`, but those in `together` walk with `mover`, so
/// their `crowds` does not stop it: a cell shared by those walking together
/// is not a crowd. Their `blocks` still does.
pub fn token_in_the_way_together(
    eval: &Eval,
    map: EntityId,
    mover: EntityId,
    at: Token,
    stopping: bool,
    together: &[EntityId],
) -> Result<bool, EvalError> {
    let Some(grid) = eval.world.maps.get(&map).map(|m| m.def.grid) else {
        return Ok(false);
    };
    for (other, token) in tokens_on(eval, map, Some(mover))? {
        let crowding = stopping && !together.contains(&other);
        if overlap(&grid, at, token) && in_the_way(eval, other, mover, crowding)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// What someone may know of a map: exactly what they are told of it. The map
/// they are sent, a route, `reach`, `measure` and `area` are all worked out
/// from this and nothing else, so there is one place to look for leaks (see
/// Moving into what cannot be seen in docs/engine/maps.md). Until sight is worked out,
/// every wall is known.
#[derive(Debug, Clone, PartialEq)]
pub struct Known {
    pub map: EntityId,
    pub grid: Grid,
    pub diagonals: Vec<u64>,
    pub walls: Vec<WallDef>,
    pub terrain: Vec<TerrainDef>,
    /// Those they may know of: a region can be for the GM alone.
    pub regions: Vec<RegionDef>,
    /// The grounds painted on it, presentation alone, which nothing worked
    /// out from this reads (see Tile sets in docs/dsl/maps.md).
    pub grounds: Vec<GroundDef>,
    /// What they can see standing on it, in entity order.
    pub tokens: Vec<(EntityId, Token)>,
    /// The barriers they can see, as they are now.
    pub barriers: Vec<Barrier>,
    /// What those tokens stop through their cells, where they say.
    pub token_stops: BTreeMap<EntityId, Vec<String>>,
    /// The cells known, where a fog limits them. `None` is all of the map.
    pub cells: Option<BTreeSet<Point>>,
    /// Every entity in the world they cannot see, on this map or not.
    /// Anything worked out from this takes them to be nothing.
    pub unseen: BTreeSet<EntityId>,
    /// The zones they are shown, as far as they know the cells (see Zones in docs/dsl/maps.md).
    pub zones: Vec<KnownZone>,
}

/// A zone as a viewer knows it: how it is drawn, the cells of it they know,
/// and what it says of them, its terrain and what it stops (see Zones in docs/dsl/maps.md).
#[derive(Debug, Clone, PartialEq)]
pub struct KnownZone {
    pub label: String,
    pub color: Option<String>,
    pub cells: Vec<Point>,
    pub terrain: Vec<String>,
    pub stops: Vec<String>,
}

impl Known {
    /// The terrain they know: the map's, then each zone's, on the cells of
    /// it they know, as `terrain_at` and a step's `each.terrain` read it.
    pub fn terrain_with_zones(&self) -> Vec<TerrainDef> {
        let mut out = self.terrain.clone();
        for zone in &self.zones {
            for name in &zone.terrain {
                out.push(TerrainDef {
                    name: name.clone(),
                    label: None,
                    color: None,
                    ground: None,
                    covers: Coverage::Cells(zone.cells.clone()),
                    span: None,
                });
            }
        }
        out
    }

    /// The lines of the known walls which stop `what`.
    pub fn walls_stopping(&self, what: &str) -> Vec<Segment> {
        let mut lines = lines_stopping(&self.grid, &self.walls, what);
        for zone in self.zones.iter().filter(|z| stops(&z.stops, what)) {
            for cell in &zone.cells {
                lines.extend(self.grid.outline(*cell));
            }
        }
        for barrier in self.barriers.iter().filter(|b| stops(&b.stops, what)) {
            lines.extend(self.grid.segments(&barrier.line));
        }
        for (id, token) in &self.tokens {
            if self.token_stops.get(id).is_some_and(|s| stops(s, what)) {
                lines.extend(self.grid.crossing(*token));
            }
        }
        lines
    }

    pub fn measure(&self) -> Measure<'_> {
        Measure {
            grid: self.grid,
            diagonals: &self.diagonals,
        }
    }

    /// Whether this is a place they know of, so can aim at.
    pub fn knows_cell(&self, at: Point) -> bool {
        self.grid.contains(at)
            && self
                .cells
                .as_ref()
                .is_none_or(|known| known.contains(&lattice_cell(self.grid, at)))
    }

    /// The cells `mover` may step on, if a fog limits them.
    pub fn step_cells(&self, mover: Token) -> Option<BTreeSet<Point>> {
        let known = self.cells.as_ref()?;
        Some(crate::sight::step_cells(
            &self.grid,
            known,
            &self.grid.footprint(mover),
        ))
    }

    pub fn token(&self, id: EntityId) -> Option<Token> {
        let found = self.tokens.iter().find(|(token, _)| *token == id);
        found.map(|(_, token)| *token)
    }

    /// The map as `mover` is to find its way round it. A route is worked out
    /// only from this.
    pub fn for_mover(&self, eval: &Eval, mover: EntityId) -> Result<KnownMap, EvalError> {
        let mut known = KnownMap {
            grid: self.grid,
            diagonals: self.diagonals.clone(),
            walls: self.walls_stopping(STOPS_MOVE),
            blocked: BTreeSet::new(),
            crowded: BTreeSet::new(),
            size: token_size(eval, mover)?,
            cells: None,
        };
        if !matches!(self.grid, Grid::Measured { .. })
            && let Some(at) = eval.world.position(mover)
        {
            let size = known.size;
            known.cells = self.step_cells(Token::grounded(at, size));
        }
        for (other, token) in self.tokens.iter().filter(|(id, _)| *id != mover) {
            let stops =
                |stopping| eval.or_if_unseen(false, || in_the_way(eval, *other, mover, stopping));
            if stops(false)? {
                known.blocked.extend(self.grid.footprint(*token));
            } else if stops(true)? {
                known.crowded.extend(self.grid.footprint(*token));
            }
        }
        Ok(known)
    }
}

/// The names of the regions at a point, in the order written.
pub fn regions_at(measure: &Measure, regions: &[RegionDef], p: Point) -> Vec<Value> {
    regions
        .iter()
        .filter(|r| covers(&r.covers, measure, p))
        .map(|r| Value::block(charming_rpg_dsl::model::BlockKind::Region, &r.name))
        .collect()
}

/// The nearest cell to `spot` with nothing on it where `mover` would stand:
/// by distance, then `y`, then `x` (see Placing on a map in docs/engine/maps.md).
/// What stands there takes the cell unless its type says when it `crowds`,
/// and that says it does not crowd `mover`, nor `blocks` it.
pub fn nearest_free(
    eval: &Eval,
    map: EntityId,
    mover: EntityId,
    spot: Point,
) -> Result<Option<Point>, EvalError> {
    nearest_free_but(eval, map, mover, spot, &[])
}

/// `nearest_free`, but where `spot` is taken, a cell in `avoid` is passed
/// over for the nearest one which is not, unless every free cell is in it.
fn nearest_free_but(
    eval: &Eval,
    map: EntityId,
    mover: EntityId,
    spot: Point,
    avoid: &[Point],
) -> Result<Option<Point>, EvalError> {
    let Some(grid) = eval.world.maps.get(&map).map(|m| m.def.grid) else {
        return Ok(None);
    };
    let size = token_size(eval, mover)?;
    let mut others = Vec::new();
    for (other, token) in tokens_on(eval, map, Some(mover))? {
        let says = eval
            .world
            .entity(other)
            .and_then(|e| eval.game.token_of(&e.entity_type))
            .is_some_and(|def| def.crowds.is_some());
        if !says || in_the_way(eval, other, mover, true)? {
            others.push((other, token));
        }
    }
    let free = |at: Point| {
        let token = Token::grounded(at, size);
        grid.footprint(token).iter().all(|c| grid.contains(*c))
            && !others
                .iter()
                .any(|(_, other)| overlap(&grid, token, *other))
    };
    if free(spot) {
        return Ok(Some(spot));
    }
    let measure = Measure {
        grid,
        diagonals: eval.game.diagonals(),
    };
    let mut cells: Vec<(Decimal, Point)> = grid
        .cells()
        .into_iter()
        .filter(|c| free(*c))
        .filter_map(|c| Some((measure.distance(spot, c)?, c)))
        .collect();
    cells.sort_by_key(|(distance, c)| (*distance, c.y, c.x));
    let clear = cells.iter().find(|(_, c)| !avoid.contains(c));
    Ok(clear.or(cells.first()).map(|(_, c)| *c))
}

/// Where something brought to a map stands beside `spot`, where another already
/// is: the nearest free cell to it which no trigger of the map would fire for
/// `mover` on (see Placing on a map in docs/engine/maps.md). `None` if the map
/// has no positions, or no room.
pub fn arrival_beside(
    eval: &Eval,
    mover: EntityId,
    map: EntityId,
    spot: Point,
) -> Result<Option<Point>, EvalError> {
    let avoid = crate::game::cells_it_would_set_off(eval, map, mover);
    nearest_free_but(eval, map, mover, spot, &avoid)
}

/// The cells of a map's entries which are ways out onto the map `to`: an
/// entry with no `from`, or whose `from` is `to`. An entry from another map
/// is the way in from there, not a way out, so the temple's door on the fen
/// is not mistaken for the way back to Greywater. With no such entry, every
/// entry is a way out, so no map is left with none (see Sites in docs/dsl/maps.md).
pub fn ways_out(world: &crate::world::World, map: EntityId, to: EntityId) -> Vec<Point> {
    let Some(entries) = world.maps.get(&map).map(|m| &m.def.entries) else {
        return Vec::new();
    };
    let to_key = world.entity(to).and_then(|e| e.key.as_deref());
    let out: Vec<Point> = entries
        .iter()
        .filter(|e| e.from.is_none() || e.from.as_deref() == to_key)
        .map(|e| e.at)
        .collect();
    if out.is_empty() {
        entries.iter().map(|e| e.at).collect()
    } else {
        out
    }
}

/// Where something arriving on a map stands: an `entry` for the map it comes
/// from, or the first one, or the nearest free cell to that which no trigger
/// of the map would fire for it on (see Placing on a map in docs/engine/maps.md).
/// `None` if the map has no entry, or no room, which leaves it not placed.
pub fn arrival(
    eval: &Eval,
    mover: EntityId,
    map: EntityId,
    from: Option<EntityId>,
) -> Result<Option<Point>, EvalError> {
    let Some(entries) = eval.world.maps.get(&map).map(|m| &m.def.entries) else {
        return Ok(None);
    };
    let from_key = from
        .and_then(|id| eval.world.entity(id))
        .and_then(|e| e.key.as_deref());
    let chosen = entries
        .iter()
        .find(|e| e.from.is_some() && e.from.as_deref() == from_key)
        .or_else(|| entries.first());
    match chosen {
        Some(entry) => {
            let avoid = crate::game::cells_it_would_set_off(eval, map, mover);
            nearest_free_but(eval, map, mover, entry.at, &avoid)
        }
        None => Ok(None),
    }
}

/// Where someone brought to a map stands: as `arrival` says, or, where the
/// map has no entry, the nearest free cell to the fight, which no trigger
/// of the map would fire for them on (see Placing on a map in docs/engine/maps.md).
/// The fight is what already stands on the map beside the seats' characters:
/// the one of them with the least distance in all to the others, the lowest
/// `y` and then `x` of equals; with none, the middle of the map. `None` if
/// the map has no positions, or no room.
pub fn arrival_near_fight(
    eval: &Eval,
    mover: EntityId,
    map: EntityId,
    from: Option<EntityId>,
) -> Result<Option<Point>, EvalError> {
    let has_entries = eval
        .world
        .maps
        .get(&map)
        .is_some_and(|m| !m.def.entries.is_empty());
    if has_entries {
        return arrival(eval, mover, map, from);
    }
    let Some(grid) = eval.world.maps.get(&map).map(|m| m.def.grid) else {
        return Ok(None);
    };
    let seated = eval.world.played();
    let mut standing: Vec<Point> = tokens_on(eval, map, Some(mover))?
        .into_iter()
        .filter(|(id, _)| !seated.contains(id))
        .map(|(_, token)| token.at)
        .collect();
    standing.sort_by_key(|c| (c.y, c.x));
    let measure = Measure {
        grid,
        diagonals: eval.game.diagonals(),
    };
    let total = |from: Point| {
        standing.iter().fold(Decimal::ZERO, |sum, other| {
            let apart = measure.distance(from, *other).unwrap_or(Decimal::ZERO);
            sum.checked_add(apart).unwrap_or(sum)
        })
    };
    let cells = grid.cells();
    let spot = standing
        .iter()
        .min_by_key(|c| total(**c))
        .copied()
        .or_else(|| {
            let (across, down) = grid.cells_across()?;
            let middle = usize::try_from(down / 2 * across + across / 2).ok()?;
            cells.get(middle).copied()
        });
    match spot {
        Some(spot) => {
            let avoid = crate::game::cells_it_would_set_off(eval, map, mover);
            nearest_free_but(eval, map, mover, spot, &avoid)
        }
        None => Ok(None),
    }
}
