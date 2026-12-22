//! Senses, light and fog (see Senses and light, and Who sees what, in
//! ENGINE.md). What a sense finds is worked out from where things stand, so a
//! replay gives the same. Lines of sight are kept in memory, and worked out
//! again only for what has changed, so that reading one is a lookup.

mod board;
mod tiles;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::expr::Expr;
use charming_rpg_dsl::geometry::{Grid, Lattice, Measure, Point, Segment, Token, WallLine};
use charming_rpg_dsl::model::{DEFAULT_SENSE, FogMode, GameDefinition, SenseDef};
use charming_rpg_dsl::paths::neighbours;

use crate::eval::{Eval, EvalError, Scope};
use crate::game::Game;
use crate::maps::{self, Barrier, SeenBarrier, lattice_cell};
use crate::reading::Reading;
use crate::storage::Storage;
use crate::view::Viewer;
use crate::world::{EntityId, Location, Value, World};

pub use board::*;
pub use tiles::*;

fn number(eval: &Eval, e: &Expr, scope: &Scope, what: &str) -> Result<Option<Decimal>, EvalError> {
    match eval.eval(e, scope)? {
        Value::Number(n) => Ok(Some(n)),
        Value::Null => Ok(None),
        other => Err(EvalError {
            message: format!("`{what}` must be a number, not {}", other.type_name()),
            span: e.span,
        }),
    }
}

/// The sense something has, with how far it reaches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sense {
    pub name: String,
    pub range: Option<Decimal>,
}

/// The sense of what has no `sees`: `sight`, or the first the game declares.
fn plain_sense(game: &GameDefinition) -> String {
    let senses = game.senses();
    let sight = senses.iter().find(|s| s.name == DEFAULT_SENSE);
    sight
        .or(senses.first())
        .map_or(DEFAULT_SENSE.to_string(), |s| s.name.clone())
}

/// The senses of an entity (see Senses and light in docs/engine/maps.md).
pub fn senses_of(eval: &Eval, id: EntityId) -> Result<Vec<Sense>, EvalError> {
    let def = eval
        .world
        .entity(id)
        .and_then(|e| eval.game.token_of(&e.entity_type));
    let Some(def) = def.filter(|d| !d.sees.is_empty()) else {
        return Ok(vec![Sense {
            name: plain_sense(eval.game),
            range: None,
        }]);
    };
    let scope = Scope::of_self(Some(id));
    let mut out = Vec::new();
    for sees in &def.sees {
        if let Some(when) = &sees.when
            && !eval.condition(when, &scope)?
        {
            continue;
        }
        let range = match &sees.range {
            Some(e) => number(eval, e, &scope, "range")?,
            None => None,
        };
        out.push(Sense {
            name: sees.sense.clone(),
            range,
        });
    }
    Ok(out)
}

/// How something looks to a sense: whether it finds it, and in what colour.
pub(crate) fn appears_to(
    eval: &Eval,
    id: EntityId,
    sense: &str,
) -> Result<(bool, Option<String>), EvalError> {
    let def = eval
        .world
        .entity(id)
        .and_then(|e| eval.game.token_of(&e.entity_type));
    let Some(appears) = def.and_then(|d| d.appears.iter().find(|a| a.sense == sense)) else {
        return Ok((true, None));
    };
    let scope = Scope::of_self(Some(id));
    if let Some(when) = &appears.when
        && !eval.condition(when, &scope)?
    {
        return Ok((false, None));
    }
    let color = appears
        .color
        .as_ref()
        .map(|c| eval.text(c, &scope))
        .transpose()?;
    Ok((true, color))
}

/// A token giving light.
#[derive(Debug, Clone, PartialEq)]
pub struct Light {
    pub token: Token,
    pub level: Decimal,
    pub radius: Decimal,
    /// The sense whose walls stop it.
    pub stopped_by: String,
}

/// What gives light on a map.
pub fn lights_on(eval: &Eval, map: EntityId) -> Result<Vec<Light>, EvalError> {
    let mut lights = Vec::new();
    for (id, token) in maps::tokens_on(eval, map, None)? {
        let def = eval
            .world
            .entity(id)
            .and_then(|e| eval.game.token_of(&e.entity_type));
        let scope = Scope::of_self(Some(id));
        for light in def.map_or(&[][..], |d| d.lights.as_slice()) {
            let level = number(eval, &light.level, &scope, "level")?.unwrap_or(Decimal::ZERO);
            let radius = number(eval, &light.radius, &scope, "radius")?.unwrap_or(Decimal::ZERO);
            if level > Decimal::ZERO && radius > Decimal::ZERO {
                let stopped_by = light.stopped_by.clone();
                lights.push(Light {
                    token,
                    level,
                    radius,
                    stopped_by: stopped_by.unwrap_or_else(|| plain_sense(eval.game)),
                });
            }
        }
    }
    Ok(lights)
}

/// What rules read of light and senses on one map, worked out once for many
/// questions, e.g. a selector.
pub(crate) struct Field<'e, 'a> {
    eval: &'e Eval<'a>,
    map: EntityId,
    grid: Grid,
    ambient: Decimal,
    lights: Vec<Light>,
    senses: Vec<SenseDef>,
    walls: RefCell<BTreeMap<String, Rc<Vec<Segment>>>>,
}

impl<'e, 'a> Field<'e, 'a> {
    /// `None` for a map with no positions.
    pub(crate) fn new(eval: &'e Eval<'a>, map: EntityId) -> Result<Option<Self>, EvalError> {
        let Some(held) = eval.world.maps.get(&map) else {
            return Ok(None);
        };
        Ok(Some(Field {
            eval,
            map,
            grid: held.def.grid,
            ambient: held.def.ambient,
            lights: lights_on(eval, map)?,
            senses: eval.game.senses(),
            walls: RefCell::new(BTreeMap::new()),
        }))
    }

    fn walls(&self, what: &str) -> Result<Rc<Vec<Segment>>, EvalError> {
        if let Some(found) = self.walls.borrow().get(what) {
            return Ok(Rc::clone(found));
        }
        let lines = Rc::new(self.eval.walls_of(self.map, what)?);
        self.walls
            .borrow_mut()
            .insert(what.to_string(), Rc::clone(&lines));
        Ok(lines)
    }

    /// The light level at a point (see Senses and light in docs/engine/maps.md). The
    /// highest wins.
    pub(crate) fn light_at(&self, p: Point) -> Result<Decimal, EvalError> {
        let measure = self.measure();
        let there = Token::grounded(p, Decimal::ZERO);
        let mut level = self.ambient;
        for light in &self.lights {
            if light.level > level
                && measure
                    .tokens_within(light.token, there, light.radius)
                    .unwrap_or(false)
                && charming_rpg_dsl::paths::clear_between(
                    &self.grid,
                    &self.walls(&light.stopped_by)?,
                    light.token,
                    there,
                )
            {
                level = light.level;
            }
        }
        Ok(level)
    }

    fn measure(&self) -> Measure<'a> {
        Measure {
            grid: self.grid,
            diagonals: self.eval.game.diagonals(),
        }
    }

    fn finds_cell(&self, seer: Token, sense: &Sense, cell: Point) -> Result<bool, EvalError> {
        let there = Token::grounded(cell, Decimal::ZERO);
        if let Some(range) = sense.range
            && !self
                .measure()
                .tokens_within(seer, there, range)
                .unwrap_or(false)
        {
            return Ok(false);
        }
        if !charming_rpg_dsl::paths::clear_between(
            &self.grid,
            &self.walls(&sense.name)?,
            seer,
            there,
        ) {
            return Ok(false);
        }
        let needs_light = self.senses.iter().any(|s| s.name == sense.name && s.light);
        Ok(!needs_light || self.light_at(cell)? > Decimal::ZERO)
    }

    /// Whether `seer` finds `target`: by `only`, or by any of its senses.
    pub(crate) fn perceives(
        &self,
        seer: EntityId,
        target: EntityId,
        only: Option<&str>,
    ) -> Result<bool, EvalError> {
        let world = self.eval.world;
        let token = |id: EntityId| -> Result<Option<Token>, EvalError> {
            Ok(world.position(id).map(|at| {
                Token::grounded(at, maps::token_size(self.eval, id).unwrap_or(Decimal::ZERO))
            }))
        };
        let (Some(from), Some(to)) = (token(seer)?, token(target)?) else {
            return Ok(false);
        };
        // A barrier stands on no cell. It is found by those it runs beside,
        // or a shut door would hide itself.
        let cells = match self.barrier_cells(target)? {
            Some(cells) => cells,
            None => self.grid.footprint(to),
        };
        for sense in senses_of(self.eval, seer)? {
            if only.is_some_and(|o| o != sense.name)
                || !appears_to(self.eval, target, &sense.name)?.0
            {
                continue;
            }
            for cell in &cells {
                if self.grid.contains(*cell) && self.finds_cell(from, &sense, *cell)? {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// The cells beside a barrier, if `id` is one.
    fn barrier_cells(&self, id: EntityId) -> Result<Option<Vec<Point>>, EvalError> {
        let entity = self.eval.world.entity(id);
        if !entity.is_some_and(|e| maps::is_barrier(self.eval.game, e)) {
            return Ok(None);
        }
        let barriers = maps::barriers_on(self.eval, self.map)?;
        let Some(barrier) = barriers.iter().find(|b| b.entity == id) else {
            return Ok(None);
        };
        let board = Board::of(self.grid);
        let cells = pieces(&board, &barrier.line).into_iter();
        Ok(Some(cells.flat_map(|(_, cells)| cells).collect()))
    }
}

/// One group's sight now.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GroupSight {
    /// Those whose sight it is.
    pub(crate) members: Vec<EntityId>,
    /// The cells found, by sense.
    pub(crate) visible: BTreeMap<String, CellSet>,
    /// What they find, with the senses which found it.
    pub(crate) found: BTreeMap<EntityId, Vec<String>>,
    /// The barriers beside a cell they can see now.
    pub(crate) barriers: BTreeSet<EntityId>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct SightLine {
    at: Point,
    size: Decimal,
    walls: u64,
    range: Option<Decimal>,
}

/// A character looking.
struct Seer {
    token: Token,
    senses: Vec<Sense>,
}

/// One map's sight, kept between ticks. What is here is only ever worked out
/// from the world, so it is not stored.
struct MapSight {
    board: Rc<Board>,
    /// What stops each sense.
    walls: BTreeMap<String, Rc<(u64, Lines)>>,
    /// What stops all of them, and what stops each past that.
    shared: Rc<Shared>,
    lines: BTreeMap<SightLine, Rc<CellSet>>,
    groups: BTreeMap<String, Rc<GroupSight>>,
    /// Those with no seat whose sight could not be worked out, by their
    /// group, so it is not worked out again until something happens.
    failed: BTreeSet<(String, EntityId)>,
}

/// The walls all senses share, as most are, and what each sense adds, so that
/// senses stopped by nearly the same walls cost nearly the same as one.
struct Shared {
    /// The walls of each sense this was made from.
    from: Vec<u64>,
    common: (u64, Lines),
    extras: BTreeMap<String, Lines>,
}

/// Sight for the world as it stands.
#[derive(Default)]
pub(crate) struct SightCache {
    /// The tick and Timeline length this is for.
    stamp: Option<(u64, usize)>,
    maps: BTreeMap<EntityId, MapSight>,
    next_walls: u64,
    /// Each seat's group, as `group_key` works it out, for the stamp it was
    /// worked out at.
    keys: (Option<(u64, usize)>, BTreeMap<EntityId, String>),
    /// The seers whose senses could not be worked out when sight was last
    /// brought up to date, and why.
    blind: Vec<(EntityId, EvalError)>,
    /// How many times the sight of someone with no seat was worked out, for
    /// a test to count.
    worked_apart: u64,
}

/// What is needed to work out a map's sight, in one place.
struct Working<'e, 'a> {
    eval: &'e Eval<'a>,
    map: EntityId,
    board: Rc<Board>,
    walls: BTreeMap<String, Rc<(u64, Lines)>>,
    shared: Rc<Shared>,
    old_lines: BTreeMap<SightLine, Rc<CellSet>>,
    lines: BTreeMap<SightLine, Rc<CellSet>>,
    lit: Option<CellSet>,
    tokens: Option<Rc<Vec<Standing>>>,
    barriers: Option<Rc<Vec<(EntityId, WallLine)>>>,
    /// Seers whose senses could not be worked out, who see nothing, and why.
    blind: RefCell<Vec<(EntityId, EvalError)>>,
}

/// Something on a map, with what a group needs of it.
struct Standing {
    id: EntityId,
    under: Vec<usize>,
    /// The senses which do not find it, of those with an `appears`.
    unseen_by: Vec<String>,
}

impl Working<'_, '_> {
    /// What stands on the map, kept as it is the same for all groups.
    fn standing(&mut self) -> Result<Rc<Vec<Standing>>, EvalError> {
        if let Some(tokens) = &self.tokens {
            return Ok(Rc::clone(tokens));
        }
        let senses = self.eval.game.senses();
        let mut out = Vec::new();
        for (id, token) in maps::tokens_on(self.eval, self.map, None)? {
            let def = self
                .eval
                .world
                .entity(id)
                .and_then(|e| self.eval.game.token_of(&e.entity_type));
            let appears = def.map_or(&[][..], |d| d.appears.as_slice());
            let unseen_by = senses
                .iter()
                .filter(|s| appears.iter().any(|a| a.sense == s.name))
                .filter(|s| !appears_to(self.eval, id, &s.name).is_ok_and(|a| a.0))
                .map(|s| s.name.clone())
                .collect();
            out.push(Standing {
                id,
                under: self.board.under(token),
                unseen_by,
            });
        }
        let out = Rc::new(out);
        self.tokens = Some(Rc::clone(&out));
        Ok(out)
    }

    fn barriers(&mut self) -> Result<Rc<Vec<(EntityId, WallLine)>>, EvalError> {
        if let Some(barriers) = &self.barriers {
            return Ok(Rc::clone(barriers));
        }
        let all = maps::barriers_on(self.eval, self.map)?;
        let out = Rc::new(
            all.into_iter()
                .map(|b: Barrier| (b.entity, b.line))
                .collect(),
        );
        self.barriers = Some(Rc::clone(&out));
        Ok(out)
    }

    fn measure(&self) -> Measure<'_> {
        Measure {
            grid: self.board.grid,
            diagonals: self.eval.game.diagonals(),
        }
    }

    /// What is in `reach` of a token and clear of the walls all senses share.
    fn base(&mut self, token: Token, reach: Option<Decimal>) -> Rc<CellSet> {
        let shared = Rc::clone(&self.shared);
        let key = SightLine {
            at: token.at,
            size: token.size,
            walls: shared.common.0,
            range: reach,
        };
        if let Some(found) = self.lines.get(&key) {
            return Rc::clone(found);
        }
        let found = self.old_lines.get(&key).cloned().unwrap_or_else(|| {
            let measure = self.measure();
            Rc::new(lines_from(
                &self.board,
                &measure,
                &shared.common.1,
                token,
                reach,
            ))
        });
        self.lines.insert(key, Rc::clone(&found));
        found
    }

    /// Every cell a token has a clear line to by a sense, in `range`, which
    /// `reach`, the most of any sense, takes in.
    fn line(
        &mut self,
        token: Token,
        what: &str,
        (range, reach): (Option<Decimal>, Option<Decimal>),
    ) -> Option<Rc<CellSet>> {
        let walls = Rc::clone(self.walls.get(what)?);
        let shared = Rc::clone(&self.shared);
        let extra = shared.extras.get(what)?;
        let base = self.base(token, reach);
        if extra.walls.is_empty() && range == reach {
            return Some(base);
        }
        let key = SightLine {
            at: token.at,
            size: token.size,
            walls: walls.0,
            range,
        };
        if let Some(found) = self.lines.get(&key) {
            return Some(Rc::clone(found));
        }
        let found = self.old_lines.get(&key).cloned().unwrap_or_else(|| {
            let measure = self.measure();
            let walls = (extra, &walls.1);
            Rc::new(narrowed(&self.board, &measure, walls, &base, token, range))
        });
        self.lines.insert(key, Rc::clone(&found));
        Some(found)
    }

    /// Every cell with light above 0, kept as it is the same for all.
    fn lit(&mut self) -> Result<CellSet, EvalError> {
        if let Some(lit) = &self.lit {
            return Ok(lit.clone());
        }
        let ambient = self.eval.world.maps.get(&self.map).map(|m| m.def.ambient);
        let lit = if ambient.is_some_and(|a| a > Decimal::ZERO) {
            CellSet::all(self.board.size())
        } else {
            let mut lit = CellSet::empty(self.board.size());
            for light in lights_on(self.eval, self.map)? {
                let radius = Some(light.radius);
                let found = self.line(light.token, &light.stopped_by, (radius, radius));
                if let Some(found) = found {
                    lit.union(&found);
                }
            }
            lit
        };
        self.lit = Some(lit.clone());
        Ok(lit)
    }

    fn group(&mut self, members: Vec<EntityId>) -> Result<GroupSight, EvalError> {
        let senses = self.eval.game.senses();
        let mut visible: BTreeMap<String, CellSet> = BTreeMap::new();
        for id in &members {
            let Some(seer) = self.seer(*id)? else {
                continue;
            };
            let reach = seer
                .senses
                .iter()
                .try_fold(Decimal::ZERO, |most, s| s.range.map(|r| most.max(r)));
            for sense in seer.senses {
                let ranges = (sense.range, reach);
                let Some(mut found) = self.line(seer.token, &sense.name, ranges) else {
                    continue;
                };
                let needs_light = senses.iter().any(|s| s.name == sense.name && s.light);
                if needs_light {
                    let mut lit = self.lit()?;
                    lit.intersect(&found);
                    found = Rc::new(lit);
                }
                visible
                    .entry(sense.name.clone())
                    .or_insert_with(|| CellSet::empty(self.board.size()))
                    .union(&found);
            }
        }
        let mut seen = BTreeMap::new();
        for token in self.standing()?.iter() {
            let by: Vec<String> = visible
                .iter()
                .filter(|(sense, _)| !token.unseen_by.contains(sense))
                .filter(|(_, cells)| token.under.iter().any(|i| cells.contains(*i)))
                .map(|(sense, _)| sense.clone())
                .collect();
            if !by.is_empty() {
                seen.insert(token.id, by);
            }
        }
        let mut all = CellSet::empty(self.board.size());
        visible.values().for_each(|cells| all.union(cells));
        let barriers = self
            .barriers()?
            .iter()
            .filter(|(_, line)| borders(&self.board, line, &all))
            .map(|(id, _)| *id)
            .collect();
        Ok(GroupSight {
            members,
            visible,
            found: seen,
            barriers,
        })
    }

    fn seer(&self, id: EntityId) -> Result<Option<Seer>, EvalError> {
        let world = self.eval.world;
        if world.map_of(self.eval.game, id) != Some(self.map) {
            return Ok(None);
        }
        let Some(at) = world.position(id) else {
            return Ok(None);
        };
        Ok(Some(Seer {
            token: Token::grounded(at, maps::token_size(self.eval, id)?),
            // One whose senses fail sees nothing, and is told of, rather than
            // failing sight for every seat
            senses: senses_of(self.eval, id).unwrap_or_else(|e| {
                self.blind.borrow_mut().push((id, e));
                Vec::new()
            }),
        }))
    }
}

/// Splits the walls of each sense into those all share, and the rest.
fn shared_of(
    board: &Board,
    walls: &BTreeMap<String, Rc<(u64, Lines)>>,
    from: Vec<u64>,
    id: u64,
) -> Shared {
    type Ends = (Lattice, Lattice);
    let ends = |w: &Segment| (w.from, w.to);
    let mut common: Option<BTreeSet<Ends>> = None;
    for sense in walls.values() {
        let these: BTreeSet<Ends> = sense.1.walls.iter().map(ends).collect();
        common = Some(match common {
            Some(so_far) => so_far.intersection(&these).copied().collect(),
            None => these,
        });
    }
    let common = common.unwrap_or_default();
    let shared = |w: &&Segment| common.contains(&ends(w));
    let first = walls.values().next();
    let in_all = first.iter().flat_map(|w| &w.1.walls).filter(shared);
    let extras = walls
        .iter()
        .map(|(sense, w)| {
            let rest = w.1.walls.iter().filter(|s| !common.contains(&ends(s)));
            (sense.clone(), Lines::new(board, rest.copied().collect()))
        })
        .collect();
    Shared {
        from,
        common: (id, Lines::new(board, in_all.copied().collect())),
        extras,
    }
}

/// A map's fog as a viewer has it: `None` from `knowledge` means all of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Knowledge {
    pub board: Rc<Board>,
    /// What is found now, by sense.
    pub visible: BTreeMap<String, CellSet>,
    /// What was found before and is not now, by sense.
    pub remembered: BTreeMap<String, CellSet>,
    /// The cells their own characters stand on, known whatever else is so.
    pub own: CellSet,
    /// All of those.
    pub all: CellSet,
}

impl Knowledge {
    /// Whether a point is on a cell found now, or one their own stand on.
    pub fn finds(&self, at: Point) -> bool {
        self.board.number(at).is_some_and(|i| {
            self.own.contains(i) || self.visible.values().any(|cells| cells.contains(i))
        })
    }
}

impl<S: Storage> Game<S> {
    /// Adds what each group finds now to what it remembers, at the end of a
    /// tick. It is worked out from where things stand, so a replay gives the
    /// same, and nothing in the rules reads it. All of it is worked out before
    /// any is kept, so a mistake leaves memory as it was.
    pub(crate) fn remember(
        &self,
        world: &mut World,
    ) -> Result<Vec<(EntityId, EvalError)>, EvalError> {
        self.reading().remember(world)
    }
    /// What a viewer knows of a map's cells. `None` if nothing is hidden from
    /// them there: the GM, and any map with no fog.
    pub fn knowledge(&self, map: EntityId, viewer: Viewer) -> Option<Knowledge> {
        self.reading().knowledge(map, viewer)
    }
    /// The names of the senses a viewer's characters have on a map, or that
    /// have found something there for them.
    pub(crate) fn senses_held(&self, map: EntityId, viewer: Viewer) -> BTreeSet<String> {
        self.reading().senses_held(map, viewer)
    }
    /// The cells a viewer can see now, if a fog limits them: not those they
    /// only remember.
    pub fn cells_seen_now(&self, map: EntityId, viewer: Viewer) -> Option<BTreeSet<Point>> {
        self.reading().cells_seen_now(map, viewer)
    }
}

fn not_revealed(eval: &Eval, map: EntityId, id: EntityId) -> bool {
    let Some(held) = eval.world.maps.get(&map) else {
        return true;
    };
    let Some(at) = eval.world.position(id) else {
        return true;
    };
    let board = Board::of(held.def.grid);
    let shown = CellSet::from_runs(board.size(), &held.fog.revealed);
    let size = maps::token_size(eval, id).unwrap_or(Decimal::ZERO);
    !board
        .under(Token::grounded(at, size))
        .iter()
        .any(|i| shown.contains(*i))
}

/// Whether fog keeps a walker from one who might react to it, by where it
/// stands in the middle of a tick, so `eval` is on the world as it is then.
pub(crate) fn fog_keeps(eval: &Eval, seer: EntityId, walker: EntityId) -> Result<bool, EvalError> {
    let Some(map) = eval.world.map_of(eval.game, walker) else {
        return Ok(false);
    };
    match eval.world.maps.get(&map).map(|m| m.def.fog) {
        None | Some(FogMode::Off) => Ok(false),
        Some(FogMode::Manual) => Ok(not_revealed(eval, map, walker)),
        Some(FogMode::Sight) => Ok(!eval.seer_finds(seer, walker)?),
    }
}

/// The cells `mover` may step on: those it knows, and those beside it, as
/// anyone can feel their way a step in the dark.
pub(crate) fn step_cells(
    grid: &Grid,
    known: &BTreeSet<Point>,
    covering: &[Point],
) -> BTreeSet<Point> {
    let mut cells = known.clone();
    for cell in covering {
        cells.insert(lattice_cell(*grid, *cell));
        cells.extend(neighbours(grid, *cell));
        if let Grid::Measured { step, .. } = grid {
            let step = step.thousandths();
            let moved =
                |d: Decimal, by: i64| Decimal::from_thousandths(d.thousandths() + by * step);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    let near = Point::new(moved(cell.x, dx), moved(cell.y, dy));
                    cells.insert(lattice_cell(*grid, near));
                }
            }
        }
    }
    cells
}

impl<'a> Reading<'a> {
    fn group_key(game: &GameDefinition, world: &World, id: EntityId) -> String {
        let eval = Eval::new(game, world);
        let group = game
            .system
            .space
            .as_ref()
            .and_then(|s| s.fog_group.as_ref());
        match group.map(|e| eval.eval(e, &Scope::of_self(Some(id)))) {
            Some(Ok(value)) if value != Value::Null => format!("group {}", eval.value_text(&value)),
            _ => format!("seat {}", id.0),
        }
    }

    /// The fog group a character is in, as a map's memory names it.
    pub(crate) fn fog_key(&self, id: EntityId) -> String {
        self.key_of(id)
    }

    /// The group a seat of the world as it stands is in. It is worked out
    /// once for each seat until something happens, as each look at the map
    /// asks it.
    fn key_of(&self, id: EntityId) -> String {
        let stamp = Some((*self.world.tick.quietly(), self.entries().len()));
        {
            let cache = self.sight_cache().borrow();
            if cache.keys.0 == stamp
                && let Some(key) = cache.keys.1.get(&id)
            {
                return key.clone();
            }
        }
        let key = Self::group_key(self.game, self.world, id);
        let mut cache = self.sight_cache().borrow_mut();
        if cache.keys.0 != stamp {
            cache.keys = (stamp, BTreeMap::new());
        }
        cache.keys.1.insert(id, key.clone());
        key
    }

    /// Those who share sight, by the group they are in.
    fn groups_in(&self, world: &World) -> BTreeMap<String, Vec<EntityId>> {
        let mut groups: BTreeMap<String, Vec<EntityId>> = BTreeMap::new();
        for id in self.seats_of(world) {
            groups
                .entry(Self::group_key(self.game, world, id))
                .or_default()
                .push(id);
        }
        groups
    }

    /// The seats and what they play, as memory stays with the entity which
    /// saw (see What a player in another body sees in docs/engine/seats.md).
    fn seats_of(&self, world: &World) -> Vec<EntityId> {
        let mut seats = world.seats();
        for id in world.played() {
            if !seats.contains(&id) {
                seats.push(id);
            }
        }
        seats
    }

    /// Brings sight up to date with `world`, working out only what changed.
    fn see(&self, world: &World) -> Result<(), EvalError> {
        let eval = Eval::new(self.game, world);
        let mut guard = self.sight_cache().borrow_mut();
        let cache = &mut *guard;
        let senses = self.game.senses();
        let groups = self.groups_in(world);
        let mut maps = BTreeMap::new();
        let mut blind: Vec<(EntityId, EvalError)> = Vec::new();
        for (id, held) in &world.maps {
            if held.def.fog == FogMode::Off {
                continue;
            }
            let old = cache.maps.remove(id);
            let board = match old.as_ref().filter(|o| o.board.grid == held.def.grid) {
                Some(old) => Rc::clone(&old.board),
                None => Rc::new(Board::of(held.def.grid)),
            };
            let old_walls = old.as_ref().map(|o| &o.walls);
            let mut walls: BTreeMap<String, Rc<(u64, Lines)>> = BTreeMap::new();
            for sense in &senses {
                let lines = maps::all_lines_stopping(&eval, *id, &sense.name)?;
                let same = walls.values().find(|w| w.1.walls == lines).cloned();
                let same =
                    same.or_else(|| old_walls?.values().find(|w| w.1.walls == lines).cloned());
                let entry = same.unwrap_or_else(|| {
                    cache.next_walls += 1;
                    Rc::new((cache.next_walls, Lines::new(&board, lines)))
                });
                walls.insert(sense.name.clone(), entry);
            }
            let old_shared = old.as_ref().map(|o| Rc::clone(&o.shared));
            let ids: Vec<u64> = walls.values().map(|w| w.0).collect();
            let shared = match old_shared.filter(|s| s.from == ids) {
                Some(same) => same,
                None => {
                    cache.next_walls += 1;
                    Rc::new(shared_of(&board, &walls, ids, cache.next_walls))
                }
            };
            let mut working = Working {
                eval: &eval,
                map: *id,
                board: Rc::clone(&board),
                walls,
                shared,
                old_lines: old.map(|o| o.lines).unwrap_or_default(),
                lines: BTreeMap::new(),
                lit: None,
                tokens: None,
                barriers: None,
                blind: RefCell::default(),
            };
            let mut sights = BTreeMap::new();
            if held.def.fog == FogMode::Sight {
                for (key, members) in &groups {
                    let sight = working.group(members.clone())?;
                    sights.insert(key.clone(), Rc::new(sight));
                }
            }
            let (walls, shared, lines) = (working.walls, working.shared, working.lines);
            blind.extend(working.blind.into_inner());
            maps.insert(
                *id,
                MapSight {
                    board,
                    walls,
                    shared,
                    lines,
                    groups: sights,
                    failed: BTreeSet::new(),
                },
            );
        }
        cache.maps = maps;
        cache.blind = blind;
        Ok(())
    }

    /// Adds what each group finds now to what it remembers, at the end of a
    /// tick. It is worked out from where things stand, so a replay gives the
    /// same, and nothing in the rules reads it. All of it is worked out before
    /// any is kept, so a mistake leaves memory as it was.
    pub(crate) fn remember(
        &self,
        world: &mut World,
    ) -> Result<Vec<(EntityId, EvalError)>, EvalError> {
        if !world.maps.values().any(|m| m.def.fog == FogMode::Sight) {
            return Ok(Vec::new());
        }
        self.see(world)?;
        let blind = std::mem::take(&mut self.sight_cache().borrow_mut().blind);
        let cache = self.sight_cache().borrow();
        let mut found = BTreeMap::new();
        for (id, sight) in &cache.maps {
            if world
                .maps
                .get(id)
                .is_some_and(|m| m.def.fog == FogMode::Sight)
            {
                found.insert(*id, self.barriers_seen(world, *id, sight)?);
            }
        }
        for (id, sight) in &cache.maps {
            let (Some(seen), Some(held)) = (found.remove(id), world.maps.get_mut(id)) else {
                continue;
            };
            for (group, barriers) in seen {
                held.fog.barriers.entry(group).or_default().extend(barriers);
            }
            for (group, now) in &sight.groups {
                let kept = held.fog.seen.entry(group.clone()).or_default();
                for (sense, cells) in &now.visible {
                    let size = sight.board.size();
                    let old = kept.get(sense).map(|r| CellSet::from_runs(size, r));
                    let mut all = old.clone().unwrap_or_else(|| CellSet::empty(size));
                    all.union(cells);
                    if old.as_ref() != Some(&all) {
                        kept.insert(sense.clone(), all.runs());
                    }
                }
            }
        }
        Ok(blind)
    }

    /// The barriers each group sees now on a map, as they are, for memory.
    fn barriers_seen(
        &self,
        world: &World,
        map: EntityId,
        sight: &MapSight,
    ) -> Result<BTreeMap<String, BTreeMap<EntityId, SeenBarrier>>, EvalError> {
        let mut out = BTreeMap::new();
        if sight.groups.values().all(|g| g.barriers.is_empty()) {
            return Ok(out);
        }
        let eval = Eval::new(self.game, world);
        let all = maps::barriers_on(&eval, map)?;
        for (group, now) in &sight.groups {
            let seen = all.iter().filter(|b| now.barriers.contains(&b.entity));
            let seen = seen.map(|b| {
                let name = eval.name_or_error(b.entity);
                let (line, stops) = (b.line.clone(), b.stops.clone());
                let locked = b.locked;
                let seen = SeenBarrier {
                    name,
                    line,
                    stops,
                    locked,
                };
                (b.entity, seen)
            });
            out.insert(group.clone(), seen.collect());
        }
        Ok(out)
    }

    /// What a viewer's group remembers of the barriers on a map, if sight is
    /// what limits them.
    pub(crate) fn barriers_remembered(
        &self,
        map: EntityId,
        viewer: Viewer,
    ) -> Option<BTreeMap<EntityId, SeenBarrier>> {
        if self.fog_of(map) != FogMode::Sight {
            return None;
        }
        let held = self.world.maps.get(&map)?;
        let memory = viewer.character.and_then(|c| {
            let key = self.key_of(c);
            held.fog.barriers.get(&key).cloned()
        });
        Some(memory.unwrap_or_default())
    }

    /// How many times the sight of someone with no seat, such as a mob the
    /// GM looks as, was worked out, for a test to count.
    pub fn sight_worked_apart(&self) -> u64 {
        self.sight.borrow().worked_apart
    }

    /// Sight for the world as it is, worked out if anything has happened.
    fn fresh_sight(&self) {
        let stamp = (*self.world.tick.quietly(), self.entries().len());
        if self.sight_cache().borrow().stamp == Some(stamp) {
            return;
        }
        if !self.world.maps.values().any(|m| m.def.fog != FogMode::Off) {
            self.sight_cache().borrow_mut().stamp = Some(stamp);
            return;
        }
        // An expression which fails shows nothing, so a mistake keeps a secret.
        if self.see(self.world).is_err() {
            self.sight_cache().borrow_mut().maps.clear();
        }
        self.sight_cache().borrow_mut().stamp = Some(stamp);
    }

    /// The sight of the group `character` is in, on a map.
    fn group_sight(&self, map: EntityId, character: EntityId) -> Option<Rc<GroupSight>> {
        self.fresh_sight();
        let key = self.key_of(character);
        let mut guard = self.sight_cache().borrow_mut();
        let cache = &mut *guard;
        let sight = cache.maps.get_mut(&map)?;
        if let Some(found) = sight
            .groups
            .get(&key)
            .filter(|g| g.members.contains(&character))
        {
            return Some(Rc::clone(found));
        }
        // Someone with no seat, as when the GM looks as a mob, whose sight
        // could not be worked out for this world, sees nothing again
        let asked = (key.clone(), character);
        if sight.failed.contains(&asked) {
            return None;
        }
        let eval = self.eval();
        let mut members = self.groups_in(self.world).remove(&key).unwrap_or_default();
        if !members.contains(&character) {
            members.push(character);
        }
        let mut working = Working {
            eval: &eval,
            map,
            board: Rc::clone(&sight.board),
            walls: sight.walls.clone(),
            shared: Rc::clone(&sight.shared),
            old_lines: std::mem::take(&mut sight.lines),
            lines: BTreeMap::new(),
            lit: None,
            tokens: None,
            barriers: None,
            blind: RefCell::default(),
        };
        let group = working.group(members);
        let (mut lines, old) = (working.lines, working.old_lines);
        lines.extend(old);
        sight.lines = lines;
        cache.worked_apart += 1;
        let Ok(group) = group else {
            sight.failed.insert(asked);
            return None;
        };
        let group = Rc::new(group);
        sight.groups.insert(key, Rc::clone(&group));
        Some(group)
    }

    fn fog_of(&self, map: EntityId) -> FogMode {
        self.world
            .maps
            .get(&map)
            .map_or(FogMode::Off, |m| m.def.fog)
    }

    /// What a viewer knows of a map's cells. `None` if nothing is hidden from
    /// them there: the GM, and any map with no fog.
    pub fn knowledge(&self, map: EntityId, viewer: Viewer) -> Option<Knowledge> {
        let fog = self.fog_of(map);
        if viewer.gm || fog == FogMode::Off {
            return None;
        }
        self.fresh_sight();
        let held = self.world.maps.get(&map)?;
        let board = self.sight_cache().borrow().maps.get(&map).map_or_else(
            || Rc::new(Board::of(held.def.grid)),
            |s| Rc::clone(&s.board),
        );
        let size = board.size();
        let mut visible = BTreeMap::new();
        let mut remembered = BTreeMap::new();
        let mut own = CellSet::empty(size);
        let character = viewer.character;
        match fog {
            FogMode::Manual => {
                let shown = CellSet::from_runs(size, &held.fog.revealed);
                let eval = self.eval();
                if let Some(id) = character {
                    for sense in senses_of(&eval, id).unwrap_or_default() {
                        visible.insert(sense.name, shown.clone());
                    }
                }
                if visible.is_empty() {
                    visible.insert(plain_sense(self.game), shown);
                }
            }
            _ => {
                let group = character.and_then(|c| self.group_sight(map, c));
                if let Some(group) = &group {
                    visible = group.visible.clone();
                }
                let key = character.map(|c| self.key_of(c));
                let kept = key.and_then(|k| held.fog.seen.get(&k));
                for (sense, runs) in kept.into_iter().flatten() {
                    let mut was = CellSet::from_runs(size, runs);
                    if let Some(now) = visible.get(sense) {
                        was.remove_all(now);
                    }
                    if !was.is_empty() {
                        remembered.insert(sense.clone(), was);
                    }
                }
            }
        }
        let eval = self.eval();
        let group = character.and_then(|c| match fog {
            FogMode::Sight => self.group_sight(map, c),
            _ => None,
        });
        let members = group.map_or_else(|| character.into_iter().collect(), |g| g.members.clone());
        for id in members {
            if self.world.map_of(self.game, id) != Some(map) {
                continue;
            }
            if let Some(at) = self.shown_position(id) {
                let size = maps::token_size(&eval, id).unwrap_or(Decimal::ZERO);
                for i in board.under(Token::grounded(at, size)) {
                    own.insert(i);
                }
            }
        }
        let mut all = own.clone();
        visible
            .values()
            .chain(remembered.values())
            .for_each(|c| all.union(c));
        Some(Knowledge {
            board,
            visible,
            remembered,
            own,
            all,
        })
    }

    /// Whether fog keeps an entity from a viewer: on a map with fog, it is
    /// seen only if a character of theirs finds it. What is held goes with
    /// what holds it. The cost of this is a lookup.
    pub(crate) fn fog_hides(&self, id: EntityId, viewer: Viewer) -> bool {
        if viewer.gm || !self.world.maps.values().any(|m| m.def.fog != FogMode::Off) {
            return false;
        }
        let Some(entity) = self.world.entity(id) else {
            return false;
        };
        if self.game.is_map(&entity.entity_type) {
            return false;
        }
        let Some(map) = self.world.map_of(self.game, id) else {
            return false;
        };
        let fog = self.fog_of(map);
        if fog == FogMode::Off {
            return false;
        }
        if viewer.character == Some(id) {
            return false;
        }
        if let Some(Location::Held { parent, .. }) = &entity.location {
            return self.fog_hides(*parent, viewer);
        }
        let Some(character) = viewer.character else {
            return true;
        };
        if fog == FogMode::Manual {
            return self.not_revealed(map, id);
        }
        let Some(group) = self.group_sight(map, character) else {
            return true;
        };
        !(group.members.contains(&id)
            || group.found.contains_key(&id)
            || group.barriers.contains(&id))
    }

    fn not_revealed(&self, map: EntityId, id: EntityId) -> bool {
        not_revealed(&self.eval(), map, id)
    }

    /// Whether something waits in the GM's tray, or is held by what does: on
    /// a map with positions, with none of its own. No player is told of it,
    /// with fog or without, as it is not yet anywhere (see `can_see`).
    pub(crate) fn waits_in_tray(&self, id: EntityId, viewer: Viewer) -> bool {
        if viewer.gm || viewer.character == Some(id) {
            return false;
        }
        match self.world.entity(id).and_then(|e| e.location.as_ref()) {
            Some(Location::Map { map, at: None }) => self.world.maps.contains_key(map),
            Some(Location::Held { parent, .. }) => self.waits_in_tray(*parent, viewer),
            _ => false,
        }
    }

    /// The names of the senses a viewer's characters have on a map, or that
    /// have found something there for them.
    pub(crate) fn senses_held(&self, map: EntityId, viewer: Viewer) -> BTreeSet<String> {
        self.senses_of_viewer(viewer, self.knowledge(map, viewer).as_ref())
    }

    /// `senses_held`, with what they know of the map.
    pub(crate) fn senses_of_viewer(
        &self,
        viewer: Viewer,
        knowledge: Option<&Knowledge>,
    ) -> BTreeSet<String> {
        let mut held = BTreeSet::new();
        if let Some(character) = viewer.character {
            let eval = self.eval();
            let senses = senses_of(&eval, character).unwrap_or_default();
            held.extend(senses.into_iter().map(|s| s.name));
        }
        if let Some(knowledge) = knowledge {
            held.extend(knowledge.visible.keys().cloned());
            held.extend(knowledge.remembered.keys().cloned());
        }
        held
    }

    /// The cells a viewer can see now, if a fog limits them: not those they
    /// only remember.
    pub fn cells_seen_now(&self, map: EntityId, viewer: Viewer) -> Option<BTreeSet<Point>> {
        let knowledge = self.knowledge(map, viewer)?;
        let mut now = knowledge.own.clone();
        knowledge.visible.values().for_each(|c| now.union(c));
        Some(knowledge.board.points(&now))
    }

    /// Who shares sight, for the GM's Fog tool.
    pub fn fog_groups(&self) -> Vec<String> {
        self.groups_in(self.world).into_keys().collect()
    }

    /// What each of a character's senses finds now, by itself, for the GM's
    /// overlay.
    pub(crate) fn senses_found(
        &self,
        map: EntityId,
        character: EntityId,
    ) -> Result<BTreeMap<String, CellSet>, EvalError> {
        let mut out = BTreeMap::new();
        let eval = self.eval();
        let (Some(held), Some(at)) = (self.world.maps.get(&map), self.world.position(character))
        else {
            return Ok(out);
        };
        if self.world.map_of(self.game, character) != Some(map) {
            return Ok(out);
        }
        let board = Board::of(held.def.grid);
        let token = Token::grounded(at, maps::token_size(&eval, character)?);
        let measure = Measure {
            grid: held.def.grid,
            diagonals: self.game.diagonals(),
        };
        let Some(field) = Field::new(&eval, map)? else {
            return Ok(out);
        };
        for sense in senses_of(&eval, character)? {
            let walls = Lines::new(&board, maps::all_lines_stopping(&eval, map, &sense.name)?);
            let mut found = lines_from(&board, &measure, &walls, token, sense.range);
            let needs_light = self
                .game
                .senses()
                .iter()
                .any(|s| s.name == sense.name && s.light);
            if needs_light {
                let cells: Vec<usize> = found.iter().collect();
                for i in cells {
                    let lit = board.cells.get(i).map(|c| field.light_at(*c));
                    if !matches!(lit, Some(Ok(level)) if level > Decimal::ZERO) {
                        found.remove(i);
                    }
                }
            }
            out.insert(sense.name, found);
        }
        Ok(out)
    }

    /// The light at each cell, by level, for the GM's overlay.
    pub(crate) fn light_levels(&self, map: EntityId) -> Result<BTreeMap<String, Runs>, EvalError> {
        let eval = self.eval();
        let mut levels: BTreeMap<Decimal, CellSet> = BTreeMap::new();
        let Some(held) = self.world.maps.get(&map) else {
            return Ok(BTreeMap::new());
        };
        let board = Board::of(held.def.grid);
        let Some(field) = Field::new(&eval, map)? else {
            return Ok(BTreeMap::new());
        };
        for (i, cell) in board.cells.iter().enumerate() {
            levels
                .entry(field.light_at(*cell)?)
                .or_insert_with(|| CellSet::empty(board.size()))
                .insert(i);
        }
        Ok(levels
            .into_iter()
            .map(|(l, c)| (l.to_string(), c.runs()))
            .collect())
    }

    /// The senses each thing on a map was found by, for a viewer who has
    /// fog. Nothing for what is not found.
    pub(crate) fn found_by(
        &self,
        map: EntityId,
        viewer: Viewer,
    ) -> BTreeMap<EntityId, Vec<String>> {
        match viewer
            .character
            .filter(|_| self.fog_of(map) == FogMode::Sight)
        {
            Some(character) => self
                .group_sight(map, character)
                .map(|g| g.found.clone())
                .unwrap_or_default(),
            None => BTreeMap::new(),
        }
    }
}
