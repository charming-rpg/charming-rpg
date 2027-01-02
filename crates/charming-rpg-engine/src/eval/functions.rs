//! The functions of the language, and what they work out on maps.

use std::collections::{BTreeMap, BTreeSet};

use charming_rpg_dsl::builtins::Builtin;
use charming_rpg_dsl::decimal::{Decimal, Rounding};
use charming_rpg_dsl::diag::Span;
use charming_rpg_dsl::expr::{BinaryOp, Expr, ExprKind};
use charming_rpg_dsl::geometry::{
    Area, Grid, Measure, Point, Token, WallLine, direction, line_cells, steps_along,
};
use charming_rpg_dsl::model::{BlockKind, DEFAULT_SENSE, FunctionDef, MAX_MAP_SIDE, STOPS_MOVE};
use charming_rpg_dsl::paths::{KnownMap, clear_between, cut_off, search};

use crate::maps;
use crate::world::{EntityId, Use, Value};

use super::{
    AreaClause, DECKS, Eval, EvalError, MAP_IN_SCOPE, Place, Result, STATUSES_RUN, Scope, count,
    divide_by_zero, null_aware,
};

impl<'a> Eval<'a> {
    /// `point` and the areas. An area around something with no position is
    /// `null`, as is a point made from `null` (see Null in docs/dsl/language-rules.md).
    fn shape(&self, span: Option<Span>, builtin: Builtin, values: &[Value]) -> Result<Value> {
        let name = builtin.name();
        if values.iter().any(|v| matches!(v, Value::Null)) {
            return Ok(Value::Null);
        }
        let number = |v: &Value| match v {
            Value::Number(n) => Ok(*n),
            other => Err(EvalError::new(
                span,
                format!("`{name}` needs a number, not {}", other.type_name()),
            )),
        };
        let place = |v: &Value| match v {
            Value::Point(p) => Ok(Some(*p)),
            Value::Entity(id) => Ok(self.known_position(*id)),
            other => Err(EvalError::new(
                span,
                format!(
                    "`{name}` needs a point or an entity, not {}",
                    other.type_name()
                ),
            )),
        };
        let area = match (builtin, values) {
            (Builtin::Point, [x, y]) => {
                return Ok(Value::Point(Point::new(number(x)?, number(y)?)));
            }
            (Builtin::Circle, [centre, radius]) => place(centre)?
                .map(|centre| number(radius).map(|radius| Area::Circle { centre, radius })),
            (Builtin::Ring, [centre, outer, inner]) => place(centre)?.map(|centre| {
                Ok(Area::Ring {
                    centre,
                    outer: number(outer)?,
                    inner: number(inner)?,
                })
            }),
            (Builtin::Square, [centre, side, start @ ..]) if start.len() <= 1 => {
                let start = start.first().map(place).transpose()?;
                // One which starts at something with no position is no area,
                // as one around it is not
                place(centre)?
                    .filter(|_| start != Some(None))
                    .map(|centre| {
                        number(side).map(|side| Area::Square {
                            centre,
                            side,
                            start: start.flatten(),
                        })
                    })
            }
            (Builtin::Line, [from, to, width]) => place(from)?
                .zip(place(to)?)
                .map(|(from, to)| number(width).map(|width| Area::Line { from, to, width })),
            (Builtin::Cone, [from, towards, length, spread]) => {
                place(from)?.zip(place(towards)?).map(|(from, towards)| {
                    Ok(Area::Cone {
                        from,
                        towards,
                        length: number(length)?,
                        spread: number(spread)?,
                    })
                })
            }
            _ => {
                return Err(EvalError::new(
                    span,
                    format!("`{name}` has the wrong number of arguments"),
                ));
            }
        };
        Ok(area.transpose()?.map_or(Value::Null, Value::Area))
    }

    /// The map a bare point is on: that of the scope's `self`, or of what is
    /// being looked at. With only one map, there is nothing to choose.
    pub(super) fn map_in_scope(&self, scope: &Scope) -> Option<EntityId> {
        let of = |name: &str| match scope.get(name) {
            Some(Value::Entity(id)) => self.world.map_of(self.game, *id),
            _ => None,
        };
        of(MAP_IN_SCOPE)
            .or_else(|| of("self"))
            .or_else(|| of("subject"))
            .or_else(|| of("each"))
            .or_else(|| {
                let mut maps = self.world.maps.keys();
                maps.next().copied().filter(|_| maps.next().is_none())
            })
    }

    /// A value as somewhere on a map: an entity, or a bare point.
    fn place(&self, span: Option<Span>, name: &str, v: &Value) -> Result<Option<Place>> {
        match v {
            Value::Null => Ok(None),
            Value::Point(p) => Ok(Some(Place {
                map: None,
                at: *p,
                size: None,
                height: Decimal::ZERO,
            })),
            Value::Entity(id) => {
                let map = self.world.map_of(self.game, *id);
                let Some(at) = self.known_position(*id) else {
                    return Ok(None);
                };
                let size = maps::token_size(self, *id)?;
                let height = maps::token_height(self, *id)?;
                Ok(Some(Place {
                    map,
                    at,
                    size: Some(size),
                    height,
                }))
            }
            other => Err(EvalError::new(
                span,
                format!(
                    "`{name}` needs a point or an entity, not {}",
                    other.type_name()
                ),
            )),
        }
    }

    /// `a` and `b` as tokens on one map, if they are on one.
    fn tokens_on_one_map(
        &self,
        span: Option<Span>,
        name: &str,
        a: &Value,
        b: &Value,
        scope: &Scope,
    ) -> Result<Option<(EntityId, &'a crate::maps::Map, Token, Token)>> {
        let (Some(a), Some(b)) = (self.place(span, name, a)?, self.place(span, name, b)?) else {
            return Ok(None);
        };
        let (a_point, b_point) = (a.size.is_none(), b.size.is_none());
        let map = match (a.map, b.map) {
            (Some(x), Some(y)) if x != y => return Ok(None),
            (Some(x), _) | (_, Some(x)) => Some(x),
            (None, None) => self.map_in_scope(scope),
        };
        let Some((id, map)) = map.and_then(|m| Some((m, self.world.maps.get(&m)?))) else {
            return Ok(None);
        };
        let grid = map.def.grid;
        let (mut a, mut b) = (a.token(&grid), b.token(&grid));
        // A point is a place on the ground, and has no height: what is
        // measured to one is across the map.
        if a_point || b_point {
            a.height = Decimal::ZERO;
            b.height = Decimal::ZERO;
        }
        Ok(Some((id, map, a, b)))
    }

    /// `inside`: whether an entity or a point is in an area, as `within` asks
    /// of a selector, and with a third, what blocks it, as `blocked_by` does.
    /// Nothing is inside no area, or an area on no map.
    fn inside(&self, span: Option<Span>, values: &[Value], scope: &Scope) -> Result<Value> {
        let area = match &values[1] {
            Value::Null => return Ok(Value::Bool(false)),
            Value::Area(area) => *area,
            other => {
                return Err(EvalError::new(
                    span,
                    format!("`inside` needs an area, not {}", other.type_name()),
                ));
            }
        };
        let map = match &values[0] {
            Value::Entity(id) => self.world.map_of(self.game, *id),
            _ => self.map_in_scope(scope),
        };
        let Some((map, held)) = map.and_then(|m| Some((m, self.world.maps.get(&m)?))) else {
            return Ok(Value::Bool(false));
        };
        let grid = held.def.grid;
        // What may cut a place off from where the area starts
        let by = match values.get(2) {
            None | Some(Value::Null) => &[][..],
            Some(Value::List(names)) => names,
            Some(one) => std::slice::from_ref(one),
        };
        let walls = by
            .iter()
            .map(|what| match what {
                Value::String(what) => self.walls_of(map, what),
                other => Err(EvalError::new(
                    span,
                    format!(
                        "`inside` needs \"move\" or a sense as what blocks the area, not {}",
                        other.type_name()
                    ),
                )),
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Bool(match &values[0] {
            Value::Null => false,
            Value::Entity(id) => {
                let clause = AreaClause {
                    area,
                    map,
                    grid,
                    walls,
                };
                self.in_area(Some(&clause), *id)?
            }
            Value::Point(p) => {
                let diagonals = self.game.diagonals();
                let measure = Measure { grid, diagonals };
                measure.covers(&area, *p).unwrap_or(false)
                    && !cut_off(&grid, &walls, area.origin(), *p)
            }
            other => {
                return Err(EvalError::new(
                    span,
                    format!(
                        "`inside` needs an entity or a point, not {}",
                        other.type_name()
                    ),
                ));
            }
        }))
    }

    /// `route`: the way an entity would go, by what is so on the map rather
    /// than what anyone knows of it (see Decks and making entities in docs/engine/decks.md). Empty if there is none.
    fn route(&self, span: Option<Span>, values: &[Value]) -> Result<Value> {
        let none = Ok(Value::List(Vec::new()));
        let Some(mover) = self.mover(span, "route", &values[0])? else {
            return none;
        };
        let Some((map, grid, start)) = self.standing(mover) else {
            return none;
        };
        let (goal, target) = match &values[1] {
            Value::Null => return none,
            Value::Point(p) => (*p, None),
            Value::Entity(id) if self.world.map_of(self.game, *id) == Some(map) => {
                match self.known_position(*id) {
                    Some(at) => (at, Some(*id)),
                    None => return none,
                }
            }
            Value::Entity(_) => return none,
            other => {
                return Err(EvalError::new(
                    span,
                    format!(
                        "`route` needs a point or an entity, not {}",
                        other.type_name()
                    ),
                ));
            }
        };
        // A measured map has no search: a straight line, walked as far as it goes.
        if matches!(grid, Grid::Measured { .. }) {
            return Ok(Value::List(vec![Value::Point(goal)]));
        }
        let reach = self.reach_of(mover, map, grid, start, target)?;
        if !reach.cells.get(&goal).is_some_and(|c| c.can_stop) {
            return none;
        }
        let route = reach.route_to(goal).unwrap_or_default();
        Ok(Value::List(route.into_iter().map(Value::Point).collect()))
    }

    /// The entity a map function moves, or `None` for `null`.
    fn mover(&self, span: Option<Span>, name: &str, v: &Value) -> Result<Option<EntityId>> {
        match v {
            Value::Null => Ok(None),
            Value::Entity(id) => Ok(Some(*id)),
            other => Err(EvalError::new(
                span,
                format!(
                    "`{name}` needs an entity to move, not {}",
                    other.type_name()
                ),
            )),
        }
    }

    /// The map something stands on, its grid, and where it stands.
    fn standing(&self, id: EntityId) -> Option<(EntityId, Grid, Point)> {
        let map = self.world.map_of(self.game, id)?;
        let held = self.world.maps.get(&map)?;
        Some((map, held.def.grid, self.known_position(id)?))
    }

    /// Where `mover` can go from `start`, by what is so: every wall, every
    /// token, and no fog. `target`, what is chased, is not in the way.
    fn reach_of(
        &self,
        mover: EntityId,
        map: EntityId,
        grid: Grid,
        start: Point,
        target: Option<EntityId>,
    ) -> Result<charming_rpg_dsl::paths::Reach> {
        let mut known = KnownMap {
            grid,
            diagonals: self.game.diagonals().to_vec(),
            walls: self.walls_of(map, STOPS_MOVE)?,
            blocked: BTreeSet::new(),
            crowded: BTreeSet::new(),
            size: maps::token_size(self, mover)?,
            cells: None,
        };
        for (other, token) in maps::tokens_on(self, map, Some(mover))? {
            // What is being chased is not in the way of chasing it.
            if Some(other) == target {
                continue;
            }
            if maps::in_the_way(self, other, mover, false)? {
                known.blocked.extend(grid.footprint(token));
            } else if maps::in_the_way(self, other, mover, true)? {
                known.crowded.extend(grid.footprint(token));
            }
        }
        search(&known, start, None, |step| {
            Ok::<_, EvalError>(step.distance)
        })
    }

    /// Where something is on `e`'s map: a point, or an entity on it.
    fn point_on(
        &self,
        span: Option<Span>,
        name: &str,
        map: EntityId,
        v: &Value,
    ) -> Result<Option<Point>> {
        match v {
            Value::Null => Ok(None),
            Value::Point(p) => Ok(Some(*p)),
            Value::Entity(id) if self.world.map_of(self.game, *id) == Some(map) => {
                Ok(self.known_position(*id))
            }
            Value::Entity(_) => Ok(None),
            other => Err(EvalError::new(
                span,
                format!(
                    "`{name}` needs a point or an entity, not {}",
                    other.type_name()
                ),
            )),
        }
    }

    /// A number of steps: a whole number, 0 or more.
    fn steps(&self, span: Option<Span>, name: &str, v: &Value) -> Result<u64> {
        let steps = match v {
            Value::Number(n) => n.to_int().and_then(|n| u64::try_from(n).ok()),
            _ => None,
        };
        steps.ok_or_else(|| {
            EvalError::new(
                span,
                format!("`{name}` needs a number of steps, a whole number of 0 or more"),
            )
        })
    }

    /// `away_from(e, from, steps)` and `towards(e, to, steps)`: the cells
    /// along a straight line, for a walk (see `away_from(e, from, steps)`
    /// in docs/dsl/maps.md).
    fn line_path(&self, span: Option<Span>, builtin: Builtin, values: &[Value]) -> Result<Value> {
        let name = builtin.name();
        let none = Ok(Value::List(Vec::new()));
        // A line of more steps than twice a map's widest side is off any
        // map, and a path of each of them could be more than memory holds
        let steps = self
            .steps(span, name, &values[2])?
            .min(MAX_MAP_SIDE.saturating_mul(2));
        let Some(mover) = self.mover(span, name, &values[0])? else {
            return none;
        };
        let Some((map, grid, at)) = self.standing(mover) else {
            return none;
        };
        let Some(other) = self.point_on(span, name, map, &values[1])? else {
            return none;
        };
        if steps == 0 || other == at {
            return none;
        }
        let away = builtin == Builtin::AwayFrom;
        let cells = match grid {
            // One point, along the line from where it stands: away, as far
            // past it as `other` is short of it.
            Grid::Measured { .. } => {
                let through = if away {
                    let mirror = |a: Decimal, b: Decimal| a.checked_add(a)?.checked_sub(b);
                    match (mirror(at.x, other.x), mirror(at.y, other.y)) {
                        (Some(x), Some(y)) => Point::new(x, y),
                        _ => return none,
                    }
                } else {
                    other
                };
                let last = if away {
                    steps
                } else {
                    steps.min(steps_along(&grid, at, other))
                };
                line_cells(&grid, at, through, last, last)
            }
            _ if away => {
                let n = steps_along(&grid, other, at);
                line_cells(&grid, other, at, n + 1, n.saturating_add(steps))
            }
            _ => {
                let n = steps_along(&grid, at, other);
                line_cells(&grid, at, other, 1, steps.min(n.saturating_sub(1)))
            }
        };
        Ok(Value::List(cells.into_iter().map(Value::Point).collect()))
    }

    /// `route_away(e, from, steps)`: the route to the cell furthest from
    /// `from` which `e` can reach and stop on in `steps` steps (see
    /// `route_away(e, from, steps)` in docs/dsl/maps.md).
    fn route_away(&self, span: Option<Span>, values: &[Value]) -> Result<Value> {
        let none = Ok(Value::List(Vec::new()));
        let steps = self.steps(span, "route_away", &values[2])?;
        let Some(mover) = self.mover(span, "route_away", &values[0])? else {
            return none;
        };
        let Some((map, grid, start)) = self.standing(mover) else {
            return none;
        };
        let Some(from) = self.point_on(span, "route_away", map, &values[1])? else {
            return none;
        };
        if matches!(grid, Grid::Measured { .. }) {
            return self.line_path(span, Builtin::AwayFrom, values);
        }
        let measure = Measure {
            grid,
            diagonals: self.game.diagonals(),
        };
        let size = maps::token_size(self, mover)?;
        let far = |at: Point| {
            let them = Token::grounded(from, Decimal::from_thousandths(1000));
            measure.between(them, Token::grounded(at, size))
        };
        let reach = self.reach_of(mover, map, grid, start, None)?;
        let mut best: Option<(Decimal, u32, Point)> = None;
        for (at, cell) in &reach.cells {
            if !cell.can_stop || u64::from(cell.steps) > steps {
                continue;
            }
            let Some(distance) = far(*at) else { continue };
            // Further first, then fewer steps, then the lowest `y`, then `x`.
            let key = |d: Decimal, s: u32, p: Point| (std::cmp::Reverse(d), s, p.y, p.x);
            let better = best.is_none_or(|(d, s, p)| key(distance, cell.steps, *at) < key(d, s, p));
            if better {
                best = Some((distance, cell.steps, *at));
            }
        }
        let Some((distance, _, goal)) = best else {
            return none;
        };
        if far(start).is_some_and(|here| distance <= here) {
            return none;
        }
        let route = reach.route_to(goal).unwrap_or_default();
        Ok(Value::List(route.into_iter().map(Value::Point).collect()))
    }

    /// `distance` and the other functions which read a map.
    fn on_a_map(
        &self,
        span: Option<Span>,
        builtin: Builtin,
        values: &[Value],
        scope: &Scope,
    ) -> Result<Value> {
        use Builtin as B;
        let name = builtin.name();
        if matches!(builtin, B::TerrainAt | B::RegionsAt) {
            return self.names_at(span, builtin, &values[0], scope);
        }
        let Some((id, map, a, b)) =
            self.tokens_on_one_map(span, name, &values[0], &values[1], scope)?
        else {
            return Ok(match builtin {
                B::Distance | B::Direction => Value::Null,
                // Not on one map: not adjacent, nor `in_range`, nor seen
                _ => Value::Bool(false),
            });
        };
        let grid = map.def.grid;
        let measure = Measure {
            grid,
            diagonals: self.game.diagonals(),
        };
        Ok(match builtin {
            B::Distance => measure.between(a, b).map_or(Value::Null, Value::Number),
            B::Adjacent => Value::Bool(measure.adjacent(a, b).unwrap_or(false)),
            B::InRange => {
                let limit = match &values[2] {
                    Value::Number(n) => *n,
                    other => return Err(null_aware(span, other, "`in_range` needs a number")),
                };
                Value::Bool(measure.between(a, b).is_some_and(|d| d <= limit))
            }
            B::Direction => direction(&grid, a.at, b.at).map_or(Value::Null, Value::whole),
            B::LineClear => {
                let walls = self.walls_of(id, STOPS_MOVE)?;
                Value::Bool(clear_between(&grid, &walls, a, b))
            }
            _ => {
                let sense = match values.get(2) {
                    Some(Value::String(s)) => s.as_str(),
                    _ => DEFAULT_SENSE,
                };
                let walls = self.walls_of(id, sense)?;
                Value::Bool(clear_between(&grid, &walls, a, b))
            }
        })
    }

    /// `along(e, distance)`: a `line` area beside each stretch of a
    /// barrier's line, `distance` either side, measured between the cells
    /// at its corners; on a hex map, a circle round each cell beside it. An
    /// empty list for what is not a barrier on a map (see Zones in docs/dsl/maps.md).
    fn along(&self, span: Option<Span>, values: &[Value]) -> Result<Value> {
        let (Value::Entity(id), distance) = (&values[0], &values[1]) else {
            return Ok(Value::List(Vec::new()));
        };
        let Value::Number(distance) = distance else {
            return Err(EvalError::new(span, "`along` needs a distance, a number"));
        };
        let Some(map) = self.world.map_of(self.game, *id) else {
            return Ok(Value::List(Vec::new()));
        };
        let barriers = maps::barriers_on(self, map)?;
        let Some(barrier) = barriers.into_iter().find(|b| b.entity == *id) else {
            return Ok(Value::List(Vec::new()));
        };
        let width = distance
            .checked_add(*distance)
            .ok_or_else(|| EvalError::new(span, "that distance is too large"))?;
        let areas = match &barrier.line {
            WallLine::Points(points) => points
                .windows(2)
                .map(|pair| {
                    Value::Area(Area::Line {
                        from: pair[0],
                        to: pair[1],
                        width,
                    })
                })
                .collect(),
            WallLine::Edges(edges) => edges
                .iter()
                .filter_map(|e| {
                    let centre = Point::new(Decimal::from_int(e.q)?, Decimal::from_int(e.r)?);
                    Some(Value::Area(Area::Circle {
                        centre,
                        radius: *distance,
                    }))
                })
                .collect(),
        };
        Ok(Value::List(areas))
    }

    /// `ring_line(centre, radius)`: the corners of a closed wall round the
    /// circle, for a barrier's `at` (see Walls in docs/dsl/maps.md).
    fn ring_line(&self, span: Option<Span>, values: &[Value], scope: &Scope) -> Result<Value> {
        let Value::Number(radius) = &values[1] else {
            return Err(EvalError::new(span, "`ring_line` needs a radius, a number"));
        };
        let Some(place) = self.place(span, "ring_line", &values[0])? else {
            return Ok(Value::List(Vec::new()));
        };
        let map = place.map.or_else(|| self.map_in_scope(scope));
        let Some(map) = map.and_then(|m| self.world.maps.get(&m)) else {
            return Err(EvalError::new(
                span,
                "`ring_line` needs a map: its centre is not on one",
            ));
        };
        let measure = Measure {
            grid: map.def.grid,
            diagonals: self.game.diagonals(),
        };
        match measure.ring_line(place.at, *radius) {
            Some(points) => Ok(Value::List(points.into_iter().map(Value::Point).collect())),
            None if matches!(map.def.grid, Grid::Hex { .. }) => Err(EvalError::new(
                span,
                "on a hex map a wall follows cell edges, so `ring_line` makes none: list the edges",
            )),
            None => Err(EvalError::new(
                span,
                "`ring_line` found no circle there: it needs a centre on the map and a radius of at least a cell",
            )),
        }
    }

    /// `terrain_at` and `regions_at`.
    fn names_at(
        &self,
        span: Option<Span>,
        builtin: Builtin,
        v: &Value,
        scope: &Scope,
    ) -> Result<Value> {
        let name = builtin.name();
        let Some(place) = self.place(span, name, v)? else {
            return Ok(Value::List(Vec::new()));
        };
        let map = place.map.or_else(|| self.map_in_scope(scope));
        let Some((id, map)) = map.and_then(|m| Some((m, self.world.maps.get(&m)?))) else {
            return Ok(Value::List(Vec::new()));
        };
        let measure = Measure {
            grid: map.def.grid,
            diagonals: self.game.diagonals(),
        };
        let known = self.known_of(id);
        Ok(Value::List(if builtin == Builtin::TerrainAt {
            // And zones': all of them to the rules, and those a viewer is
            // shown to what they know (see Zones in docs/dsl/maps.md).
            match known {
                Some(k) => maps::terrain_at(&measure, &k.terrain_with_zones(), place.at),
                None => {
                    let mut names = maps::terrain_at(&measure, &map.def.terrain, place.at);
                    let zones = crate::zones::terrain_at(self, id, &measure, place.at)?;
                    names.extend(zones.into_iter().map(Value::String));
                    names
                }
            }
        } else {
            let regions = known.map_or(&map.def.regions, |k| &k.regions);
            maps::regions_at(&measure, regions, place.at)
        }))
    }

    /// The argument whose value `switch` or `threshold` gives, worked out
    /// from what decides it, so that only it is worked out: for `switch`,
    /// the case equal to the value as text, or the fallback; for
    /// `threshold`, the result of the last step the value reaches, or what
    /// it gives below the first.
    pub(crate) fn branch<'e>(
        &self,
        span: Option<Span>,
        builtin: Builtin,
        args: &'e [Expr],
        scope: &Scope,
    ) -> Result<&'e Expr> {
        let value = self.eval(&args[0], scope)?;
        if builtin == Builtin::Switch {
            let ExprKind::Object(cases) = &args[1].kind else {
                return Err(EvalError::new(
                    args[1].span,
                    "`switch`'s cases are written `{ STR = ..., DEX = ... }`",
                ));
            };
            let key = match &value {
                Value::String(s) => Some(s.clone()),
                Value::Number(n) => Some(n.to_string()),
                Value::Bool(b) => Some(b.to_string()),
                Value::Block { name, .. } => Some(name.clone()),
                Value::Null => None,
                other => {
                    return Err(EvalError::new(
                        args[0].span,
                        format!(
                            "`switch` finds its case by text, a number, true or false, or a block's name, and this is {}",
                            other.type_name()
                        ),
                    ));
                }
            };
            let found = key
                .as_ref()
                .and_then(|k| cases.iter().find(|(case, _)| case == k));
            return match (found, args.get(2)) {
                (Some((_, e)), _) => Ok(e),
                (None, Some(fallback)) => Ok(fallback),
                (None, None) => Err(EvalError::new(
                    span,
                    format!(
                        "`switch` has no case for {}, and nothing for any other",
                        key.map_or("nothing".to_string(), |k| format!("`{k}`"))
                    ),
                )),
            };
        }
        let Value::Number(n) = value else {
            return Err(EvalError::new(
                args[0].span,
                format!(
                    "`threshold` steps by a number, and this is {}",
                    value.type_name()
                ),
            ));
        };
        let mut chosen = &args[1];
        for step in &args[2..] {
            let ExprKind::Array(pair) = &step.kind else {
                return Err(EvalError::new(
                    step.span,
                    "each step of `threshold` is `[from, result]`",
                ));
            };
            let [from, result] = pair.as_slice() else {
                return Err(EvalError::new(
                    step.span,
                    "each step of `threshold` is `[from, result]`",
                ));
            };
            match self.eval(from, scope)? {
                Value::Number(from) if n >= from => chosen = result,
                Value::Number(_) => {}
                other => {
                    return Err(EvalError::new(
                        from.span,
                        format!(
                            "a step of `threshold` starts at a number, and this is {}",
                            other.type_name()
                        ),
                    ));
                }
            }
        }
        Ok(chosen)
    }

    pub(super) fn call(
        &self,
        span: Option<Span>,
        name: &str,
        args: &[Expr],
        scope: &Scope,
    ) -> Result<Value> {
        if let Some(f) = self.game.function(name) {
            let at = self.function_scope(f, args, scope)?;
            return self.deeper(span, || self.eval(&f.value, &at));
        }
        let Some(builtin) = Builtin::named(name) else {
            return Err(EvalError::new(span, format!("unknown function `{name}`")));
        };
        // The checker says so first. This keeps content it has not passed
        // from reading past the arguments there are.
        if let Some(why) = builtin.wrong_count(args.len()) {
            return Err(EvalError::new(span, why));
        }
        use Builtin as B;
        // These evaluate their arguments themselves.
        match builtin {
            // The row of a table whose range holds a number (see Tables in docs/dsl/tables.md).
            B::Lookup => return self.lookup(span, args, scope),
            // The key is worked out for each item, as `each`; ties keep the
            // list's order, and what gives `null` is last, or never chosen
            B::SortBy | B::MinBy | B::MaxBy => {
                return self.keyed_choice(builtin, name, args, scope);
            }
            // A condition read for each item, as `each` (see Expressions in
            // DSL.md); with one argument they take a list of conditions
            B::Any | B::All | B::Count if args.len() == 2 => {
                return self.each_condition(builtin, args, scope);
            }
            B::Filter => return self.each_condition(builtin, args, scope),
            // Only the branch taken is worked out (see `switch` and
            // `threshold` in MVP36.md).
            B::Switch | B::Threshold => {
                let chosen = self.branch(span, builtin, args, scope)?;
                return self.eval(chosen, scope);
            }
            B::Try => {
                return match self.eval(&args[0], scope) {
                    Ok(v) => Ok(v),
                    Err(_) => self.eval(&args[1], scope),
                };
            }
            B::Default => {
                return match self.eval(&args[0], scope)? {
                    Value::Null => self.eval(&args[1], scope),
                    v => Ok(v),
                };
            }
            // The value as stored or derived, beneath every status, as
            // `underlying(e).X` reads it (see Modified values in docs/dsl/language-rules.md).
            B::Base => return self.base_value(span, args, scope),
            B::Floor | B::Ceil | B::Round => return self.round(span, builtin, &args[0], scope),
            // Made from that definition: written in full, as a definition's
            // name reads as text, as an entity type's does.
            B::IsA if definition_named(args).is_some() => {
                return self.is_a_definition(span, args, scope);
            }
            _ => {}
        }
        let values: Vec<Value> = args
            .iter()
            .map(|a| self.eval(a, scope))
            .collect::<Result<_>>()?;
        match builtin {
            B::Point | B::Circle | B::Ring | B::Square | B::Line | B::Cone => {
                self.shape(span, builtin, &values)
            }
            B::Along => self.along(span, &values),
            B::RingLine => self.ring_line(span, &values, scope),
            B::Distance
            | B::Adjacent
            | B::InRange
            | B::Direction
            | B::LineClear
            | B::CanSee
            | B::TerrainAt
            | B::RegionsAt => self.on_a_map(span, builtin, &values, scope),
            // Written directly in a message, which reads it (see `interpolated`)
            B::ForGm => Err(EvalError::new(
                span,
                "`for_gm` is written directly in a message, as `${for_gm(\"...\")}`, so only the GM reads it",
            )),
            B::Perceives => self.perceives(span, &values),
            B::LightAt => self.light_at(span, &values[0], scope),
            B::HasStatus | B::HasAnyStatus if !STATUSES_RUN => Ok(Value::Bool(false)),
            B::Statuses | B::StatusesFrom if !STATUSES_RUN => Ok(Value::List(Vec::new())),
            B::Sustaining if !STATUSES_RUN => Ok(Value::List(Vec::new())),
            B::Route if DECKS => self.route(span, &values),
            B::AwayFrom | B::Towards if DECKS => self.line_path(span, builtin, &values),
            B::RouteAway if DECKS => self.route_away(span, &values),
            B::Inside if DECKS => self.inside(span, &values, scope),
            B::Used | B::CapacityOf | B::Over => self.size_call(span, builtin, &values),
            B::Contents
            | B::IsA
            | B::InEncounter
            | B::HasTurn
            | B::Seated
            | B::PreviousEnding
            | B::LastEncounterLabel
            | B::LastEncounterWorth
            | B::Present
            | B::TimeText
            | B::SessionsPlayed
            | B::PlayedBy
            | B::SeatPlaying
            | B::CommandedBy
            | B::Commanding => self.entity_call(span, builtin, name, &values),
            B::StatusesFrom
            | B::Statuses
            | B::HasAnyStatus
            | B::Sustaining
            | B::ImmuneTo
            | B::HasStatus => self.status_call(span, builtin, name, &values),
            B::Definitions
            | B::Abilities
            | B::ReadyAbilities
            | B::UsesLeft
            | B::Holder
            | B::AbilitySource
            | B::HasAbility
            | B::IsReady => self.ability_call(span, builtin, name, &values),
            B::Underlying
            | B::Contains
            | B::Join
            | B::Compact
            | B::Concat
            | B::Any
            | B::All
            | B::Count
            | B::Union
            | B::Without
            | B::Flatten
            | B::IndexOf
            | B::Sum
            | B::First
            | B::Slice
            | B::Insert
            | B::Length
            | B::Range
            | B::Min
            | B::Max => self.list_call(span, builtin, name, &values),
            B::ToNumber | B::Lower | B::Upper | B::RollTagNamed | B::Clamp | B::Dice => {
                self.text_call(span, builtin, name, &values)
            }
            // Worked out above, from their arguments unevaluated
            B::Lookup
            | B::Try
            | B::Default
            | B::Switch
            | B::Threshold
            | B::SortBy
            | B::MinBy
            | B::MaxBy
            | B::Filter
            | B::Base
            | B::Floor
            | B::Ceil
            | B::Round => Err(EvalError::new(span, format!("`{name}` was not worked out"))),
            // Left out of the module for the browser (see What the module leaves out in
            // docs/page/module.md)
            B::Route | B::AwayFrom | B::Towards | B::RouteAway | B::Inside => {
                Err(EvalError::new(span, format!("unknown function `{name}`")))
            }
        }
    }
    /// `lookup`: the row of a table whose range holds the number (see Tables in docs/dsl/tables.md).
    fn lookup(&self, span: Option<Span>, args: &[Expr], scope: &Scope) -> Result<Value> {
        let table = args
            .first()
            .and_then(|a| super::table_named(a, scope))
            .ok_or_else(|| EvalError::new(span, "`lookup` needs a table, e.g. `table.damage`"))?;
        let table = self.table(span, table)?;
        let n = match args.get(1).map(|a| self.eval(a, scope)).transpose()? {
            Some(Value::Number(n)) => n,
            Some(other) => {
                return Err(EvalError::new(
                    span,
                    format!(
                        "`lookup` finds a row by a number, and this is {}",
                        other.type_name()
                    ),
                ));
            }
            None => return Err(EvalError::new(span, "`lookup` needs a number")),
        };
        match table.row_in_range(n) {
            Some(row) => self.row_value(table, row, scope),
            None => Err(EvalError::new(
                span,
                format!(
                    "no row of table `{}` covers {n}; use `try(...)` for a number which may be outside them",
                    table.name
                ),
            )),
        }
    }

    /// `sort_by`, `min_by` and `max_by`. The key is worked out for each item, as `each`;
    /// ties keep the list's order, and what gives `null` is last, or never chosen.
    fn keyed_choice(
        &self,
        builtin: Builtin,
        name: &str,
        args: &[Expr],
        scope: &Scope,
    ) -> Result<Value> {
        use Builtin as B;
        let items = match self.eval(&args[0], scope)? {
            Value::List(items) => items,
            Value::Null => Vec::new(),
            other => {
                return Err(EvalError::new(
                    args[0].span,
                    format!("`{name}` needs a list, not {}", other.type_name()),
                ));
            }
        };
        let mut keyed = self.keyed(name, &items, &args[1], scope)?;
        if builtin == B::SortBy {
            keyed.sort_by(|(a, _), (b, _)| a.cmp(b));
            return Ok(Value::List(keyed.into_iter().map(|(_, v)| v).collect()));
        }
        keyed.retain(|(k, _)| *k != super::OrderKey::Nothing);
        let mut chosen: Option<(super::OrderKey, Value)> = None;
        for (k, v) in keyed {
            let better = chosen.as_ref().is_none_or(|(best, _)| {
                if builtin == B::MinBy {
                    k < *best
                } else {
                    k > *best
                }
            });
            if better {
                chosen = Some((k, v));
            }
        }
        Ok(chosen.map_or(Value::Null, |(_, v)| v))
    }

    /// `any`, `all` and `count` with a condition, and `filter`: the condition
    /// is worked out for each item, as `each`, and must be true or false.
    fn each_condition(&self, builtin: Builtin, args: &[Expr], scope: &Scope) -> Result<Value> {
        let name = builtin.name();
        let items = match self.eval(&args[0], scope)? {
            Value::List(items) => items,
            Value::Null => Vec::new(),
            other => {
                return Err(EvalError::new(
                    args[0].span,
                    format!("`{name}` needs a list, not {}", other.type_name()),
                ));
            }
        };
        let mut held = Vec::with_capacity(items.len());
        for item in &items {
            let inner = scope.clone().with("each", item.clone());
            held.push(Value::Bool(self.condition(&args[1], &inner)?));
        }
        if builtin == Builtin::Filter {
            return Ok(Value::List(
                items
                    .into_iter()
                    .zip(&held)
                    .filter(|(_, h)| **h == Value::Bool(true))
                    .map(|(v, _)| v)
                    .collect(),
            ));
        }
        any_or_all(args[1].span, builtin, &held)
    }

    /// Entities, the seats which play them and who commands them.
    fn entity_call(
        &self,
        span: Option<Span>,
        builtin: Builtin,
        name: &str,
        values: &[Value],
    ) -> Result<Value> {
        use Builtin as B;
        match builtin {
            B::Contents => match &values[0] {
                Value::Entity(id) => Ok(Value::List(
                    self.world
                        .contents(*id)
                        .filter(|e| !self.unseen(e.id) && !self.put_away(e))
                        .map(|e| Value::Entity(e.id))
                        .collect(),
                )),
                Value::Null => Ok(Value::List(Vec::new())),
                other => Err(EvalError::new(
                    span,
                    format!("`contents` needs an entity, not {}", other.type_name()),
                )),
            },
            B::IsA => match (&values[0], &values[1]) {
                (Value::Entity(id), Value::Block { kind, name }) => {
                    let entity = self.world.entity(*id);
                    match kind {
                        BlockKind::EntityType => Ok(Value::Bool(
                            entity.is_some_and(|e| self.game.is_a(&e.entity_type, name)),
                        )),
                        BlockKind::Definition => Ok(Value::Bool(
                            entity.is_some_and(|e| e.definition.as_ref() == Some(name)),
                        )),
                        _ => Err(EvalError::new(
                            span,
                            "`is_a` needs an entity and an entity type or a definition",
                        )),
                    }
                }
                (Value::Null, _) => Ok(Value::Bool(false)),
                _ => Err(EvalError::new(
                    span,
                    "`is_a` needs an entity and an entity type or a definition",
                )),
            },
            // Whether an entity takes part in the order of turns, while
            // there is one (see Expressions in docs/dsl/expressions.md).
            B::InEncounter => match &values[0] {
                Value::Entity(id) => Ok(Value::Bool(self.world.in_encounter(*id))),
                Value::Null => Ok(Value::Bool(false)),
                _ => Err(EvalError::new(span, "`in_encounter` needs an entity")),
            },
            // Whether it is the entity's own turn: the slot up is its own
            // (see Expressions in docs/dsl/expressions.md).
            B::HasTurn => match &values[0] {
                Value::Entity(id) => Ok(Value::Bool(self.world.has_turn(*id))),
                Value::Null => Ok(Value::Bool(false)),
                _ => Err(EvalError::new(span, "`has_turn` needs an entity")),
            },
            // The characters the seats play, in seat order (see Endings in
            // DSL.md)
            // An amount of Game Time in the game's units, "8 hours" (see
            // Time in docs/dsl/time.md)
            B::TimeText => match &values[0] {
                Value::Number(n) => n
                    .to_int()
                    .and_then(|n| u64::try_from(n).ok())
                    .map(|n| Value::String(crate::words::time_said(self.game, n, false, 2)))
                    .ok_or_else(|| {
                        EvalError::new(span, "`time_text` needs a whole number, not below 0")
                    }),
                Value::Null => Ok(Value::Null),
                _ => Err(EvalError::new(span, "`time_text` needs a number")),
            },
            // The sessions the GM has counted for it (see Sessions in docs/engine/seats.md)
            B::SessionsPlayed => match &values[0] {
                Value::Entity(id) => self
                    .world
                    .entity(*id)
                    .and_then(|e| Decimal::from_int(i64::from(e.sessions)))
                    .map(Value::Number)
                    .ok_or_else(|| {
                        EvalError::new(span, "`sessions_played` needs an entity in the world")
                    }),
                Value::Null => Ok(Value::Number(Decimal::ZERO)),
                _ => Err(EvalError::new(span, "`sessions_played` needs an entity")),
            },
            // The key of the ending this chapter follows from, or `null`
            // (see Endings in docs/dsl/scenarios.md)
            B::PreviousEnding => Ok(self
                .world
                .previous_ending
                .clone()
                .map_or(Value::Null, Value::String)),
            // What the fight which ended last was, if prepared encounters
            // began it (see Commands in docs/dsl/commands.md)
            B::LastEncounterLabel => Ok(crate::game::last_encounter_label(self.game, self.world)
                .map_or(Value::Null, Value::String)),
            B::LastEncounterWorth => Ok(crate::game::last_encounter_worth(self.game, self.world)
                .map_or(Value::Null, Value::Number)),
            B::Seated => Ok(Value::List(
                self.world
                    .seats()
                    .into_iter()
                    .filter_map(|seat| self.world.playing(seat).map(Value::Entity))
                    .collect(),
            )),
            // The characters of the seats in play at the table at the
            // session being played, or the last: their players came, or
            // the GM or another player played them; every one where no
            // attendance was said (see Attendance in docs/engine/seats.md)
            B::Present => {
                let said = self
                    .world
                    .attendance
                    .last()
                    .filter(|a| !a.people.is_empty());
                let came: Option<Vec<EntityId>> = said.map(|a| {
                    (a.people.iter())
                        .filter(|p| p.at_table())
                        .filter_map(|p| p.seat)
                        .collect()
                });
                Ok(Value::List(
                    self.world
                        .seats()
                        .into_iter()
                        .filter(|s| came.as_ref().is_none_or(|c| c.contains(s)))
                        .filter_map(|seat| self.world.playing(seat).map(Value::Entity))
                        .collect(),
                ))
            }
            B::PlayedBy => match &values[0] {
                Value::Entity(id) if self.world.seats().contains(id) => {
                    Ok(self.world.playing(*id).map_or(Value::Null, Value::Entity))
                }
                Value::Entity(_) | Value::Null => Ok(Value::Null),
                _ => Err(EvalError::new(span, "`played_by` needs a seat")),
            },
            B::SeatPlaying => match &values[0] {
                Value::Entity(id) => Ok(self
                    .world
                    .seat_playing(*id)
                    .map_or(Value::Null, Value::Entity)),
                Value::Null => Ok(Value::Null),
                _ => Err(EvalError::new(span, "`seat_playing` needs an entity")),
            },
            // Who commands what (see Commanded entities in docs/dsl/maps.md)
            B::CommandedBy => match &values[0] {
                Value::Entity(id) => {
                    Ok(crate::commanders::commander_of(self.game, self.world, *id)
                        .map_or(Value::Null, Value::Entity))
                }
                Value::Null => Ok(Value::Null),
                _ => Err(EvalError::new(span, "`commanded_by` needs an entity")),
            },
            B::Commanding => match &values[0] {
                Value::Entity(id) => Ok(Value::List(
                    self.world
                        .things()
                        .filter(|e| {
                            crate::commanders::commander_of(self.game, self.world, e.id)
                                == Some(*id)
                        })
                        .map(|e| Value::Entity(e.id))
                        .collect(),
                )),
                Value::Null => Ok(Value::List(Vec::new())),
                _ => Err(EvalError::new(span, "`commanding` needs an entity")),
            },
            _ => Err(EvalError::new(span, format!("`{name}` was not worked out"))),
        }
    }

    /// The statuses an entity has, and what it is immune to.
    fn status_call(
        &self,
        span: Option<Span>,
        builtin: Builtin,
        name: &str,
        values: &[Value],
    ) -> Result<Value> {
        use Builtin as B;
        let list = |v| list_of(span, name, v);
        match builtin {
            // Those a source keeps up, on any target, in the order they
            // started, as one side of a pair reads the other (see Pairs kept
            // by statuses in MVP36.md)
            B::StatusesFrom => {
                let source = match &values[0] {
                    Value::Entity(id) => *id,
                    Value::Null => return Ok(Value::List(Vec::new())),
                    _ => {
                        return Err(EvalError::new(
                            span,
                            "`statuses_from` needs a source, an entity",
                        ));
                    }
                };
                let Value::Block {
                    kind: BlockKind::Status,
                    name: status,
                } = &values[1]
                else {
                    return Err(EvalError::new(
                        span,
                        "`statuses_from` takes a status after the source, e.g. `status.chased`",
                    ));
                };
                Ok(Value::List(
                    self.world
                        .instances
                        .iter()
                        .filter(|i| {
                            i.source == Some(source)
                                && self.game.status_counts_as(&i.status, status)
                        })
                        .filter(|i| !self.unseen(i.id))
                        .map(|i| Value::Entity(i.id))
                        .collect(),
                ))
            }
            // All of them, or only those of one status, or one which counts
            // as it (see `counts_as` in MVP36.md)
            B::Statuses => {
                let only = match values.get(1) {
                    None => None,
                    Some(Value::Block {
                        kind: BlockKind::Status,
                        name,
                    }) => Some(name.as_str()),
                    Some(_) => {
                        return Err(EvalError::new(
                            span,
                            "`statuses` takes a status after the entity, e.g. `status.poisoned`",
                        ));
                    }
                };
                match &values[0] {
                    Value::Entity(id) => Ok(Value::List(
                        self.instances(*id)
                            .iter()
                            .filter(|(l, _)| {
                                only.is_none_or(|s| self.game.status_counts_as(&l.status, s))
                            })
                            .map(|(l, _)| Value::Entity(l.id))
                            .collect(),
                    )),
                    Value::Null => Ok(Value::List(Vec::new())),
                    _ => Err(EvalError::new(span, "`statuses` needs an entity")),
                }
            }
            B::HasAnyStatus => {
                let id = match &values[0] {
                    Value::Entity(id) => *id,
                    Value::Null => return Ok(Value::Bool(false)),
                    _ => return Err(EvalError::new(span, "`has_any_status` needs an entity")),
                };
                let mut asked = Vec::new();
                for v in list(&values[1])? {
                    let Value::Block {
                        kind: BlockKind::Status,
                        name,
                    } = v
                    else {
                        return Err(EvalError::new(
                            span,
                            "`has_any_status` needs a list of statuses, e.g. `[status.paralyzed, status.stunned]`",
                        ));
                    };
                    asked.push(name.as_str());
                }
                Ok(Value::Bool(self.instances(id).iter().any(|(l, _)| {
                    asked
                        .iter()
                        .any(|s| self.game.status_counts_as(&l.status, s))
                })))
            }
            _ => self.status_held(span, builtin, name, values),
        }
    }

    /// What an entity keeps up, and what it is immune to.
    fn status_held(
        &self,
        span: Option<Span>,
        builtin: Builtin,
        name: &str,
        values: &[Value],
    ) -> Result<Value> {
        use Builtin as B;
        match builtin {
            // The uses an entity keeps up, oldest first, each with its
            // fields (see Uses in docs/engine/statuses.md).
            B::Sustaining => match (&values[0], values.get(1)) {
                (Value::Entity(id), kind) => {
                    let kind = match kind {
                        None => None,
                        Some(Value::Block {
                            kind: BlockKind::Sustain,
                            name,
                        }) => Some(name.as_str()),
                        Some(_) => {
                            return Err(EvalError::new(
                                span,
                                "`sustaining` needs a sustain, e.g. `sustain.concentration`",
                            ));
                        }
                    };
                    let uses = self.world.uses_by(*id, |u| {
                        u.sustain.is_some_and(|s| kind.is_none_or(|k| k == s))
                    });
                    Ok(Value::List(uses.iter().map(use_value).collect()))
                }
                (Value::Null, _) => Ok(Value::List(Vec::new())),
                _ => Err(EvalError::new(span, "`sustaining` needs an entity")),
            },
            B::ImmuneTo => match (&values[0], &values[1]) {
                (
                    Value::Entity(id),
                    Value::Block {
                        kind: BlockKind::Status,
                        name,
                    },
                ) => Ok(Value::Bool(self.immunity(*id, name)?.is_some())),
                (Value::Null, _) => Ok(Value::Bool(false)),
                _ => Err(EvalError::new(
                    span,
                    "`immune_to` needs an entity and a status",
                )),
            },
            B::HasStatus => match (&values[0], &values[1]) {
                (
                    Value::Entity(id),
                    Value::Block {
                        kind: BlockKind::Status,
                        name,
                    },
                ) => {
                    // A third argument asks for one from that source.
                    let from = match values.get(2) {
                        Some(Value::Entity(s)) => Some(Some(*s)),
                        Some(Value::Null) => Some(None),
                        _ => None,
                    };
                    Ok(Value::Bool(self.instances(*id).iter().any(|(l, _)| {
                        self.game.status_counts_as(&l.status, name)
                            && from.is_none_or(|f| l.source == f)
                    })))
                }
                (Value::Null, _) => Ok(Value::Bool(false)),
                _ => Err(EvalError::new(
                    span,
                    "`has_status` needs an entity and a status",
                )),
            },
            _ => Err(EvalError::new(span, format!("`{name}` was not worked out"))),
        }
    }

    /// The abilities an entity has, and what they have left.
    fn ability_call(
        &self,
        span: Option<Span>,
        builtin: Builtin,
        name: &str,
        values: &[Value],
    ) -> Result<Value> {
        use Builtin as B;
        match builtin {
            // The game's definitions of a type, or of a type extending it,
            // in order of key (see Expressions in docs/dsl/expressions.md)
            B::Definitions => {
                let Some(Value::Block {
                    kind: BlockKind::EntityType,
                    name: of,
                }) = values.first()
                else {
                    return Err(EvalError::new(
                        span,
                        format!("`{name}` needs an entity type, e.g. `entity_type.cantrip`"),
                    ));
                };
                let mut keys: Vec<&str> = self
                    .game
                    .definitions
                    .iter()
                    .filter(|d| self.game.is_a(&d.entity_type, of))
                    .map(|d| d.name.as_str())
                    .collect();
                keys.sort_unstable();
                Ok(Value::List(
                    keys.into_iter()
                        .map(|k| Value::block(BlockKind::Definition, k))
                        .collect(),
                ))
            }
            // The abilities an entity has, in the order gained, all or one
            // kind's (see Abilities in docs/dsl/abilities.md). The module for the browser reads them
            // too, as a draft can learn them (see Abilities chosen as a character is made in docs/engine/characters.md).
            B::Abilities | B::ReadyAbilities => {
                let kind = match values.get(1) {
                    None => None,
                    Some(Value::Block {
                        kind: BlockKind::EntityType,
                        name,
                    }) => Some(name.as_str()),
                    Some(_) => {
                        return Err(EvalError::new(
                            span,
                            format!("`{name}` needs an Ability Kind, e.g. `entity_type.spell`"),
                        ));
                    }
                };
                let holder = match &values[0] {
                    Value::Entity(id) => *id,
                    Value::Null => return Ok(Value::List(Vec::new())),
                    _ => return Err(EvalError::new(span, format!("`{name}` needs an entity"))),
                };
                let ready_only = builtin == B::ReadyAbilities;
                Ok(Value::List(
                    self.world
                        .abilities_of(holder)
                        .filter(|k| k.ready || !ready_only)
                        .filter(|k| {
                            kind.is_none_or(|kind| {
                                self.world
                                    .entity(k.id)
                                    .is_some_and(|e| self.game.is_a(&e.entity_type, kind))
                            })
                        })
                        .map(|k| Value::Entity(k.id))
                        .collect(),
                ))
            }
            B::UsesLeft | B::Holder | B::AbilitySource => {
                let known = match &values[0] {
                    Value::Entity(id) => self.world.ability(*id),
                    Value::Null => return Ok(Value::Null),
                    _ => None,
                };
                let Some(known) = known else {
                    return Err(EvalError::new(span, format!("`{name}` needs an ability")));
                };
                Ok(match builtin {
                    B::UsesLeft => crate::game::uses_left(self.game, self.world, known)?
                        .map_or(Value::Null, |n| {
                            i64::try_from(n).map_or(Value::Null, Value::whole)
                        }),
                    B::Holder => Value::Entity(known.holder),
                    _ => known.source.map_or(Value::Null, Value::Entity),
                })
            }
            B::HasAbility | B::IsReady => {
                let Value::Block {
                    kind: BlockKind::Definition,
                    name: ability,
                } = &values[1]
                else {
                    return Err(EvalError::new(
                        span,
                        format!(
                            "`{name}` needs an ability's definition, e.g. `definition.second_wind`"
                        ),
                    ));
                };
                let holder = match &values[0] {
                    Value::Entity(id) => *id,
                    Value::Null => return Ok(Value::Bool(false)),
                    _ => return Err(EvalError::new(span, format!("`{name}` needs an entity"))),
                };
                let ready_only = builtin == B::IsReady;
                Ok(Value::Bool(self.world.abilities_of(holder).any(|k| {
                    k.ability == *ability && (k.ready || !ready_only)
                })))
            }
            _ => Err(EvalError::new(span, format!("`{name}` was not worked out"))),
        }
    }

    /// Lists, and text read as one.
    fn list_call(
        &self,
        span: Option<Span>,
        builtin: Builtin,
        name: &str,
        values: &[Value],
    ) -> Result<Value> {
        use Builtin as B;
        let list = |v| list_of(span, name, v);
        match builtin {
            B::Underlying => Ok(values[0].clone()),
            B::Contains => Ok(Value::Bool(list(&values[0])?.contains(&values[1]))),
            B::Join => {
                let separator = self.value_text(&values[1]);
                let items: Vec<String> = list(&values[0])?
                    .iter()
                    .map(|v| self.value_text(v))
                    .collect();
                Ok(Value::String(items.join(&separator)))
            }
            B::Compact => Ok(Value::List(
                list(&values[0])?
                    .iter()
                    .filter(|v| **v != Value::Null)
                    .cloned()
                    .collect(),
            )),
            B::Concat => {
                let mut out = Vec::new();
                for v in values {
                    out.extend_from_slice(list(v)?);
                }
                Ok(Value::List(out))
            }
            // Lists' own functions, which sheets and drafts read too, are in
            // every build (see Sheets in the module in docs/page/module.md).
            B::Any | B::All | B::Count => any_or_all(span, builtin, list(&values[0])?),
            // `a`'s items, then `b`'s not in `a`, each once
            B::Union => {
                let mut out: Vec<Value> = Vec::new();
                for v in list(&values[0])?.iter().chain(list(&values[1])?) {
                    if !out.contains(v) {
                        out.push(v.clone());
                    }
                }
                Ok(Value::List(out))
            }
            B::Without => {
                let leave = list(&values[1])?;
                Ok(Value::List(
                    list(&values[0])?
                        .iter()
                        .filter(|v| !leave.contains(v))
                        .cloned()
                        .collect(),
                ))
            }
            // A list of lists as one; an item which is not a list is refused,
            // as `compact` is how to drop `null` first
            B::Flatten => {
                let mut out = Vec::new();
                for item in list(&values[0])? {
                    match item {
                        Value::List(inner) => out.extend_from_slice(inner),
                        other => {
                            return Err(EvalError::new(
                                span,
                                format!(
                                    "`flatten` needs a list of lists, and this has {}",
                                    other.type_name()
                                ),
                            ));
                        }
                    }
                }
                Ok(Value::List(out))
            }
            B::IndexOf => {
                let found = list(&values[0])?.iter().position(|v| *v == values[1]);
                Ok(found.map_or(Value::Null, count))
            }
            B::Sum => sum(span, list(&values[0])?),
            B::First => Ok(list(&values[0])?.first().cloned().unwrap_or(Value::Null)),
            B::Slice => {
                let items = list(&values[0])?;
                let to = list_index(span, "slice", &values[2])?.min(items.len());
                let from = list_index(span, "slice", &values[1])?.min(to);
                Ok(Value::List(items[from..to].to_vec()))
            }
            B::Insert => {
                let mut items = list(&values[0])?.to_vec();
                let at = list_index(span, "insert", &values[1])?;
                if at > items.len() {
                    return Err(EvalError::new(
                        span,
                        format!(
                            "this list has {} items, so nothing can go in at {at}",
                            items.len()
                        ),
                    ));
                }
                items.insert(at, values[2].clone());
                Ok(Value::List(items))
            }
            B::Length => match &values[0] {
                Value::String(s) => Ok(count(s.chars().count())),
                v => Ok(count(list(v)?.len())),
            },
            // The whole numbers from `from` up to, not including, `to`, at
            // most a thousand of them, so a mistake cannot fill memory
            B::Range => {
                let whole = |v: &Value| match v {
                    Value::Number(n) => n.to_int(),
                    _ => None,
                };
                let (Some(from), Some(to)) = (whole(&values[0]), whole(&values[1])) else {
                    return Err(EvalError::new(
                        span,
                        "`range` takes two whole numbers, from and to",
                    ));
                };
                if to.saturating_sub(from) > 1000 {
                    return Err(EvalError::new(
                        span,
                        format!("`range({from}, {to})` would be over a thousand numbers"),
                    ));
                }
                Ok(Value::List((from..to).map(Value::whole).collect()))
            }
            B::Min | B::Max => min_or_max(span, builtin, values),
            _ => Err(EvalError::new(span, format!("`{name}` was not worked out"))),
        }
    }

    /// Text and numbers.
    fn text_call(
        &self,
        span: Option<Span>,
        builtin: Builtin,
        name: &str,
        values: &[Value],
    ) -> Result<Value> {
        use Builtin as B;
        match builtin {
            // The case of text, e.g. "Frightened" as "frightened" in a
            // message. Unicode's own case mapping, the same everywhere
            // The number written in text, as a GM types one, or nothing
            B::ToNumber => match &values[0] {
                Value::String(s) => Ok(Decimal::parse(s.trim()).map_or(Value::Null, Value::Number)),
                Value::Number(n) => Ok(Value::Number(*n)),
                Value::Null => Ok(Value::Null),
                other => Err(EvalError::new(
                    span,
                    format!("`to_number` needs text, but this is {}", other.type_name()),
                )),
            },
            B::Lower | B::Upper => match &values[0] {
                Value::String(s) if builtin == B::Lower => Ok(Value::String(s.to_lowercase())),
                Value::String(s) => Ok(Value::String(s.to_uppercase())),
                Value::Null => Ok(Value::Null),
                other => Err(EvalError::new(
                    span,
                    format!("`{name}` needs text, but this is {}", other.type_name()),
                )),
            },
            // A declared roll tag from its name as text (see A roll's parts in docs/dsl/rolls.md).
            B::RollTagNamed => match &values[0] {
                Value::String(s) if self.game.roll_tags.iter().any(|t| &t.name == s) => {
                    Ok(Value::block(BlockKind::RollTag, s))
                }
                Value::String(s) => Err(EvalError::new(
                    span,
                    format!(
                        "there is no roll tag called `{s}`; a game declares its roll tags with `roll_tag` blocks"
                    ),
                )),
                Value::Null => Ok(Value::Null),
                other => Err(EvalError::new(
                    span,
                    format!(
                        "`roll_tag_named` needs text, but this is {}",
                        other.type_name()
                    ),
                )),
            },
            // The shorter forms of MVP 36 (see Smaller functions there)
            B::Clamp => {
                let number = |v: &Value| match v {
                    Value::Number(n) => Ok(*n),
                    other => Err(null_aware(span, other, "`clamp` needs numbers")),
                };
                let (x, low, high) = (
                    number(&values[0])?,
                    number(&values[1])?,
                    number(&values[2])?,
                );
                if low > high {
                    return Err(EvalError::new(
                        span,
                        format!("`clamp` was given a least, {low}, above its most, {high}"),
                    ));
                }
                Ok(Value::Number(x.max(low).min(high)))
            }
            B::Dice => {
                let whole = |v: &Value| match v {
                    Value::Number(n) => n.to_int().filter(|n| *n >= 0),
                    _ => None,
                };
                match (whole(&values[0]), whole(&values[1])) {
                    // Rolled, it is held to what notation allows
                    (Some(count), Some(sides)) if sides > 0 => {
                        Ok(Value::String(format!("{count}d{sides}")))
                    }
                    _ => Err(EvalError::new(
                        span,
                        "`dice` needs how many dice, a whole number, and their sides, a whole number above 0",
                    )),
                }
            }
            _ => Err(EvalError::new(span, format!("`{name}` was not worked out"))),
        }
    }

    /// `base(e.X)`, the value as stored or derived, beneath every status.
    fn base_value(&self, span: Option<Span>, args: &[Expr], scope: &Scope) -> Result<Value> {
        let ExprKind::GetAttr(inner, attr) = &args[0].kind else {
            return self.eval(&args[0], scope);
        };
        if matches!(&inner.kind, ExprKind::Var(root) if !scope.has(root)) {
            return self.eval(&args[0], scope);
        }
        let owner = self.eval(inner, scope)?;
        self.get_beneath(span, &owner, attr)
    }

    /// `attr` of `owner` with no instances counting: how both `base(e.X)` and
    /// `underlying(e).X` read it.
    pub(super) fn get_beneath(
        &self,
        span: Option<Span>,
        owner: &Value,
        attr: &str,
    ) -> Result<Value> {
        match owner {
            Value::Entity(id) if STATUSES_RUN => {
                self.with_ceiling(*id, 0, || self.get(span, owner, attr))
            }
            _ => self.get(span, owner, attr),
        }
    }

    /// `is_a(e, definition.X)`: whether the entity was made from that definition.
    fn is_a_definition(&self, span: Option<Span>, args: &[Expr], scope: &Scope) -> Result<Value> {
        let wanted = definition_named(args);
        match self.eval(&args[0], scope)? {
            Value::Entity(id) => Ok(Value::Bool(
                self.world
                    .entity(id)
                    .is_some_and(|e| e.definition.as_deref() == wanted),
            )),
            Value::Null => Ok(Value::Bool(false)),
            _ => Err(EvalError::new(
                span,
                "`is_a` needs an entity and a definition",
            )),
        }
    }

    /// `floor`, `ceil` and `round`. Of a division written directly inside
    /// them, they round the exact quotient (see Division and rounding in
    /// docs/engine/numbers.md).
    fn round(
        &self,
        span: Option<Span>,
        builtin: Builtin,
        arg: &Expr,
        scope: &Scope,
    ) -> Result<Value> {
        let name = builtin.name();
        let rounding = match builtin {
            Builtin::Floor => Rounding::Floor,
            Builtin::Ceil => Rounding::Ceil,
            _ => Rounding::HalfAwayFromZero,
        };
        let number = |e: &Expr| -> Result<Decimal> {
            match self.eval(e, scope)? {
                Value::Number(n) => Ok(n),
                other => {
                    Err(self.wrong_kind(e, scope, &other, "a number", &format!("in `{name}`")))
                }
            }
        };
        let overflow = || EvalError::new(span, super::TOO_LARGE);
        let result = match &arg.kind {
            ExprKind::Binary(BinaryOp::Div, a, b) => {
                let (x, y) = (number(a)?, number(b)?);
                if y == Decimal::ZERO {
                    return Err(divide_by_zero(b.span));
                }
                x.div_whole(y, rounding).ok_or_else(overflow)?
            }
            _ => number(arg)?.round_whole(rounding).ok_or_else(overflow)?,
        };
        Ok(Value::Number(result))
    }

    /// The scope of a call to a function written in the DSL: only its
    /// parameters, from the arguments in order, or their defaults.
    pub(super) fn function_scope(
        &self,
        f: &FunctionDef,
        args: &[Expr],
        scope: &Scope,
    ) -> Result<Scope> {
        let mut params = BTreeMap::new();
        for (i, p) in f.params.iter().enumerate() {
            let value = match (args.get(i), &p.default) {
                (Some(a), _) => self.eval(a, scope)?,
                (None, Some(d)) => self.eval(d, &Scope::new())?,
                (None, None) => {
                    return Err(EvalError::new(
                        f.span,
                        format!("`{}` needs `{}`", f.name, p.name),
                    ));
                }
            };
            params.insert(p.name.clone(), value);
        }
        let mut inner = Scope::new().with("param", Value::Object(params));
        // A function reads only its parameters, but a bare point it is given
        // is still on the map of whoever called it.
        if !self.world.maps.is_empty()
            && let Some(map) = self.map_in_scope(scope)
        {
            inner.set(MAP_IN_SCOPE, Value::Entity(map));
        }
        Ok(inner)
    }

    /// The calls to functions written in the DSL in an expression, as
    /// Timeline reads, e.g. `bonk_of(Stone, "throwable") = 1`, each after
    /// what the function read.
    pub(super) fn function_reads(&self, e: &Expr, scope: &Scope, out: &mut Vec<String>) {
        let mut calls = Vec::new();
        e.walk(&mut |x| {
            if let ExprKind::Call(name, args) = &x.kind
                && self.game.function(name).is_some()
            {
                calls.push((name.clone(), args.clone()));
            }
        });
        for (name, args) in calls {
            let Some(f) = self.game.function(&name) else {
                continue;
            };
            // The arguments are worked out once, into the scope of the call
            let Ok(at) = self.function_scope(f, &args, scope) else {
                continue;
            };
            let Ok(value) = self.deeper(None, || self.eval(&f.value, &at)) else {
                continue;
            };
            for read in self.reads(&f.value, &at) {
                // The parameters themselves are shown in the call.
                if !read.starts_with("param.") && !out.contains(&read) {
                    out.push(read);
                }
            }
            let params = match at.get("param") {
                Some(Value::Object(fields)) => Some(fields),
                _ => None,
            };
            let shown: Vec<String> = args
                .iter()
                .enumerate()
                .filter_map(
                    |(i, a)| match f.params.get(i).and_then(|p| params?.get(&p.name)) {
                        Some(given) => Some(given.clone()),
                        None => self.eval(a, scope).ok(),
                    },
                )
                .map(|v| self.read_text(&v))
                .collect();
            let text = format!("{name}({}) = {}", shown.join(", "), self.read_text(&value));
            if !out.contains(&text) {
                out.push(text);
            }
        }
    }

    pub(super) fn perceives(&self, span: Option<Span>, values: &[Value]) -> Result<Value> {
        let entity = |v: &Value| match v {
            Value::Entity(id) => Ok(Some(*id)),
            Value::Null => Ok(None),
            other => Err(EvalError::new(
                span,
                format!("`perceives` needs an entity, not {}", other.type_name()),
            )),
        };
        let (Some(a), Some(b)) = (entity(&values[0])?, entity(&values[1])?) else {
            return Ok(Value::Bool(false));
        };
        let sense = match values.get(2) {
            Some(Value::String(s)) => Some(s.as_str()),
            _ => None,
        };
        let map = self.world.map_of(self.game, a);
        let unseen = self.asking_after(a) || self.asking_after(b);
        if unseen || map.is_none() || map != self.world.map_of(self.game, b) {
            return Ok(Value::Bool(false));
        }
        let Some(field) = map
            .map(|m| crate::sight::Field::new(self, m))
            .transpose()?
            .flatten()
        else {
            return Ok(Value::Bool(sense.is_none_or(|s| s == DEFAULT_SENSE)));
        };
        self.known_finds(map, b, &field, a, sense).map(Value::Bool)
    }

    /// `light_at`. What is taken as known says nothing of a cell it does not
    /// know, so light there is 0.
    fn light_at(&self, span: Option<Span>, v: &Value, scope: &Scope) -> Result<Value> {
        let Some(place) = self.place(span, "light_at", v)? else {
            return Ok(Value::Number(Decimal::ZERO));
        };
        let map = place.map.or_else(|| self.map_in_scope(scope));
        let Some(id) = map else {
            return Ok(Value::Number(Decimal::ZERO));
        };
        if self.known_of(id).is_some_and(|k| !k.knows_cell(place.at)) {
            return Ok(Value::Number(Decimal::ZERO));
        }
        let field = crate::sight::Field::new(self, id)?;
        let level = field.map(|f| f.light_at(place.at)).transpose()?;
        Ok(Value::Number(level.unwrap_or(Decimal::ZERO)))
    }
}

/// A place in a list, for `slice` and `insert`.
fn list_index(span: Option<Span>, function: &str, value: &Value) -> Result<usize> {
    let index = match value {
        Value::Number(n) => n.to_int().and_then(|n| usize::try_from(n).ok()),
        _ => None,
    };
    index.ok_or_else(|| {
        EvalError::new(
            span,
            format!("`{function}` needs a whole number, 0 or more, for a place in the list"),
        )
    })
}

/// The items of a function's list argument. Null is an empty list.
fn list_of<'v>(span: Option<Span>, name: &str, v: &'v Value) -> Result<&'v [Value]> {
    match v {
        Value::List(items) => Ok(items),
        Value::Null => Ok(&[]),
        other => Err(EvalError::new(
            span,
            format!("`{name}` needs a list, not {}", other.type_name()),
        )),
    }
}

/// `any`, `all` and `count`. Every item must be true or false, even after the
/// answer is known.
fn any_or_all(span: Option<Span>, builtin: Builtin, items: &[Value]) -> Result<Value> {
    let name = builtin.name();
    let mut any = false;
    let mut all = true;
    let mut trues = 0;
    for item in items {
        let Value::Bool(b) = item else {
            return Err(EvalError::new(
                span,
                format!(
                    "`{name}` needs a list of true or false, and this has {}",
                    item.type_name()
                ),
            ));
        };
        any |= *b;
        all &= *b;
        trues += usize::from(*b);
    }
    Ok(match builtin {
        Builtin::Any => Value::Bool(any),
        Builtin::Count => count(trues),
        _ => Value::Bool(all),
    })
}

fn sum(span: Option<Span>, items: &[Value]) -> Result<Value> {
    let mut total = Decimal::ZERO;
    for item in items {
        let Value::Number(n) = item else {
            return Err(EvalError::new(
                span,
                format!(
                    "`sum` needs a list of numbers, and this has {}",
                    item.type_name()
                ),
            ));
        };
        total = total
            .checked_add(*n)
            .ok_or_else(|| EvalError::new(span, "`sum` gives a number too large"))?;
    }
    Ok(Value::Number(total))
}

/// `min` and `max`, of numbers and lists of numbers, one level deep.
fn min_or_max(span: Option<Span>, builtin: Builtin, values: &[Value]) -> Result<Value> {
    let name = builtin.name();
    let mut numbers = Vec::new();
    for v in values {
        let items = match v {
            Value::List(items) => items.as_slice(),
            one => std::slice::from_ref(one),
        };
        for item in items {
            let Value::Number(n) = item else {
                return Err(null_aware(span, item, &format!("`{name}` needs numbers")));
            };
            numbers.push(*n);
        }
    }
    let result = if builtin == Builtin::Min {
        numbers.iter().min()
    } else {
        numbers.iter().max()
    };
    result
        .map(|n| Value::Number(*n))
        .ok_or_else(|| EvalError::new(span, format!("`{name}` needs at least one number")))
}

/// The definition `is_a`'s second argument names, if it names one, e.g.
/// `definition.medic`.
fn definition_named(args: &[Expr]) -> Option<&str> {
    match args.get(1)?.path()? {
        ("definition", rest) if rest.len() == 1 => rest.first().copied(),
        _ => None,
    }
}

/// A use as a record, with fixed fields (see Uses in docs/engine/statuses.md). `id` is
/// what `end_status` and `end_sustain` find it by.
pub(crate) fn use_value(u: &Use<'_>) -> Value {
    let number = |n: u64| i64::try_from(n).map_or(Value::Null, Value::whole);
    Value::Object(BTreeMap::from([
        ("id".to_string(), number(u.id)),
        (
            "sustain".to_string(),
            u.sustain
                .map_or(Value::Null, |n| Value::block(BlockKind::Sustain, n)),
        ),
        (
            "source".to_string(),
            u.source.map_or(Value::Null, Value::Entity),
        ),
        ("started".to_string(), number(u.started)),
        ("due".to_string(), u.due.map_or(Value::Null, number)),
        (
            "instances".to_string(),
            Value::List(u.instances.iter().map(|i| Value::Entity(i.id)).collect()),
        ),
        (
            "made".to_string(),
            Value::List(u.made.iter().map(|m| Value::Entity(m.id)).collect()),
        ),
    ]))
}
