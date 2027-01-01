//! Routes on a map (see Paths in docs/engine/maps.md): cutting one into steps, and what
//! can be entered. This works on a [`KnownMap`], which is all it knows of a
//! map, so a server and a browser given the same one find the same routes.
//! Nothing here uses floating point.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use crate::decimal::Decimal;
use crate::geometry::{
    Grid, Lattice, Measure, Point, Segment, Token, blocked, hex_neighbours, hex_steps,
};

/// The most steps a walk can have, so that a walk always ends.
pub const MAX_STEPS: usize = 200;

/// One step of a route, as a path's `cost` reads it, with `each`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteStep {
    pub from: Point,
    pub to: Point,
    /// In the game's units, by the map's kind and the game's `diagonals`.
    pub distance: Decimal,
}

/// The part of a map a route is worked out on, for one mover. For a player,
/// it holds only what that player may know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownMap {
    pub grid: Grid,
    /// The cost of each diagonal step along a line, repeating.
    pub diagonals: Vec<u64>,
    /// What stops movement.
    pub walls: Vec<Segment>,
    /// Cells the mover cannot enter.
    pub blocked: BTreeSet<Point>,
    /// Cells the mover cannot stop on.
    pub crowded: BTreeSet<Point>,
    /// The mover's size.
    pub size: Decimal,
    /// The cells the mover may set foot on, where a fog limits them. `None`
    /// is all of the map.
    pub cells: Option<BTreeSet<Point>>,
}

impl KnownMap {
    fn token(&self, at: Point) -> Token {
        Token::grounded(at, self.size)
    }

    /// What the mover covers, standing at `at`. Only there is cell by cell on
    /// a grid; on a measured map it is where it stands.
    pub fn covered(&self, at: Point) -> Vec<Point> {
        self.grid.footprint(self.token(at))
    }

    /// Whether walls stop the mover going from `from` to `to`. On a grid, each
    /// cell it covers makes the same move.
    pub fn walled(&self, from: Point, to: Point) -> bool {
        walled(&self.grid, &self.walls, &self.covered(from), from, to)
    }

    /// The same, with the walls indexed, for many steps of a search.
    fn walled_near(&self, index: &WallIndex, covering: &[Point], from: Point, to: Point) -> bool {
        moves_blocked(&self.grid, covering, from, to, |line| index.blocked(line))
    }

    /// Whether the mover can stand on `to`, as far as the edge of the map,
    /// and what it cannot enter, say.
    pub fn enterable(&self, to: Point) -> bool {
        let covered = self.covered(to);
        covered
            .iter()
            .all(|c| self.grid.contains(*c) && !self.blocked.contains(c))
            && self
                .cells
                .as_ref()
                .is_none_or(|known| covered.iter().all(|c| known.contains(c)))
    }

    /// Whether the mover can end a walk on `to`.
    pub fn can_stop(&self, to: Point) -> bool {
        self.covered(to).iter().all(|c| !self.crowded.contains(c))
    }
}

/// Walls by where they are, so that a short line looks only at those near it.
/// A wall can only touch a line if their boxes overlap, so this gives the same
/// answer as looking at them all.
#[derive(Debug, Clone)]
pub struct WallIndex<'a> {
    walls: &'a [Segment],
    /// The width of a bucket, on the map's lattice.
    size: i64,
    buckets: BTreeMap<(i64, i64), Vec<u32>>,
    /// Those which would take up too many buckets, and are always looked at.
    long: Vec<u32>,
}

/// The most buckets a wall goes into before it counts as long.
const WALL_BUCKETS: i64 = 64;

impl<'a> WallIndex<'a> {
    pub fn new(grid: &Grid, walls: &'a [Segment]) -> Self {
        let across = |a: Option<Lattice>, b: Option<Lattice>| {
            a.zip(b)
                .map(|(a, b)| (b.x - a.x).abs().max((b.y - a.y).abs()))
        };
        let (one, two) = (
            Point::whole(0, 0).and_then(|p| grid.centre(p)),
            Point::whole(1, 0).and_then(|p| grid.centre(p)),
        );
        let size = match grid {
            Grid::Measured { step, .. } => step.thousandths(),
            _ => across(one, two).unwrap_or(1000),
        }
        .max(1);
        let mut index = WallIndex {
            walls,
            size,
            buckets: BTreeMap::new(),
            long: Vec::new(),
        };
        for (i, wall) in walls.iter().enumerate() {
            let Ok(i) = u32::try_from(i) else {
                continue;
            };
            let ((x0, y0), (x1, y1)) = index.span(*wall);
            let many = (x1 - x0 + 1).saturating_mul(y1 - y0 + 1);
            if many > WALL_BUCKETS {
                index.long.push(i);
                continue;
            }
            for x in x0..=x1 {
                for y in y0..=y1 {
                    index.buckets.entry((x, y)).or_default().push(i);
                }
            }
        }
        index
    }

    /// The buckets a line's box covers, from one corner to the other.
    fn span(&self, s: Segment) -> ((i64, i64), (i64, i64)) {
        let bucket = |n: i64| n.div_euclid(self.size);
        (
            (bucket(s.from.x.min(s.to.x)), bucket(s.from.y.min(s.to.y))),
            (bucket(s.from.x.max(s.to.x)), bucket(s.from.y.max(s.to.y))),
        )
    }

    /// Whether walls stop a line, as `blocked` says.
    pub fn blocked(&self, line: Segment) -> bool {
        let ((x0, y0), (x1, y1)) = self.span(line);
        if (x1 - x0 + 1).saturating_mul(y1 - y0 + 1) > WALL_BUCKETS {
            return blocked(line, self.walls);
        }
        let mut near = self.long.clone();
        for x in x0..=x1 {
            for y in y0..=y1 {
                if let Some(found) = self.buckets.get(&(x, y)) {
                    near.extend_from_slice(found);
                }
            }
        }
        if near.is_empty() {
            return false;
        }
        near.sort_unstable();
        near.dedup();
        let near: Vec<Segment> = near
            .into_iter()
            .filter_map(|i| self.walls.get(usize::try_from(i).ok()?).copied())
            .collect();
        blocked(line, &near)
    }
}

/// Whether walls stop what covers `cells` moving as `from` to `to` does.
pub fn walled(grid: &Grid, walls: &[Segment], cells: &[Point], from: Point, to: Point) -> bool {
    moves_blocked(grid, cells, from, to, |line| blocked(line, walls))
}

fn moves_blocked(
    grid: &Grid,
    cells: &[Point],
    from: Point,
    to: Point,
    stops: impl Fn(Segment) -> bool,
) -> bool {
    let shifted = |p: Point| {
        Some(Point::new(
            p.x.checked_add(to.x.checked_sub(from.x)?)?,
            p.y.checked_add(to.y.checked_sub(from.y)?)?,
        ))
    };
    cells.iter().any(|cell| {
        let line = shifted(*cell).and_then(|end| {
            Some(Segment {
                from: grid.centre(*cell)?,
                to: grid.centre(end)?,
            })
        });
        line.is_none_or(&stops)
    })
}

/// Whether a line runs clear between two tokens: from any cell of one to any
/// cell of the other, past these walls.
pub fn clear_between(grid: &Grid, walls: &[Segment], a: Token, b: Token) -> bool {
    let ends = grid.footprint(b);
    grid.footprint(a).iter().any(|from| {
        ends.iter().any(|to| {
            grid.centre(*from)
                .zip(grid.centre(*to))
                .is_some_and(|(from, to)| !blocked(Segment { from, to }, walls))
        })
    })
}

/// Whether a place is cut off from where an area starts: every one of `walls`,
/// the lines which stop each thing its `blocked_by` names, stops the line to
/// it. Nothing named cuts nothing off.
pub fn cut_off(grid: &Grid, walls: &[Vec<Segment>], origin: Point, to: Point) -> bool {
    let [from, to] = [origin, to].map(|at| Token::grounded(at, Decimal::ZERO));
    !walls.is_empty() && walls.iter().all(|w| !clear_between(grid, w, from, to))
}

/// Whether two tokens take up the same ground. Circles which only touch
/// leave room.
pub fn overlap(grid: &Grid, a: Token, b: Token) -> bool {
    if let Grid::Measured { .. } = grid {
        let measure = Measure {
            grid: *grid,
            diagonals: &[],
        };
        let apart = measure.distance(a.at, b.at).unwrap_or(Decimal::ZERO);
        let twice = apart.checked_add(apart);
        let widths = a.size.checked_add(b.size);
        return twice.zip(widths).is_some_and(|(t, w)| t < w);
    }
    let own = grid.footprint(a);
    grid.footprint(b).iter().any(|c| own.contains(c))
}

/// Whether a step counts as a diagonal, on a square map.
fn is_diagonal(grid: &Grid, from: Point, to: Point) -> bool {
    matches!(grid, Grid::Square { .. }) && from.x != to.x && from.y != to.y
}

/// Whether `to` is next to `from` on a grid. On a measured map any two points
/// are, as it has no cells.
fn next_to(grid: &Grid, from: Point, to: Point) -> bool {
    let whole = |p: Point| Some((p.x.to_int()?, p.y.to_int()?));
    match (grid, whole(from), whole(to)) {
        (Grid::Measured { .. }, _, _) => true,
        (Grid::Square { .. }, Some(a), Some(b)) => {
            a != b && (a.0 - b.0).abs() <= 1 && (a.1 - b.1).abs() <= 1
        }
        (Grid::Hex { .. }, Some(a), Some(b)) => hex_steps(a, b) == 1,
        _ => false,
    }
}

/// The steps of a route, and how far along the `diagonals` each leaves it:
/// on a grid each point is the next cell, and on a measured map each is a
/// corner, and a leg is cut into steps of `step`, the last one shorter. Says
/// what is wrong with a route which is not one.
pub fn route_steps(
    grid: &Grid,
    diagonals: &[u64],
    start: Point,
    points: &[Point],
) -> Result<Vec<RouteStep>, String> {
    if let Some(off) = points.iter().find(|p| !grid.contains(**p)) {
        return Err(format!("({}, {}) is not on this map", off.x, off.y));
    }
    route_to_edge(grid, diagonals, start, points).map(|(steps, _)| steps)
}

/// The steps of a route as far as the edge of the map, and whether it goes
/// on past it, as a push straight away may (see `away_from(e, from, steps)`
/// in docs/dsl/maps.md). On a measured map the last is the last whole step
/// before the edge, as a wall stops a step it would cross.
pub fn route_to_edge(
    grid: &Grid,
    diagonals: &[u64],
    start: Point,
    points: &[Point],
) -> Result<(Vec<RouteStep>, bool), String> {
    let mut cells = Vec::new();
    let mut at = start;
    let mut off = false;
    for point in points {
        if !next_to(grid, at, *point) {
            return Err(format!(
                "({}, {}) is not next to ({}, {})",
                point.x, point.y, at.x, at.y
            ));
        }
        off = !grid.contains(*point);
        match grid {
            // No more than can be walked of a leg with no end to it
            Grid::Measured { step, .. } => cells.extend(
                leg(grid, at, *point, *step)
                    .take_while(|p| grid.contains(*p))
                    .take(if off { MAX_STEPS + 1 } else { usize::MAX }),
            ),
            _ if !off => cells.push(*point),
            _ => {}
        }
        if off {
            break;
        }
        at = *point;
    }
    if cells.len() > MAX_STEPS {
        return Err(format!(
            "that route has {} steps, and a walk has at most {MAX_STEPS}",
            cells.len()
        ));
    }
    let mut steps = Vec::new();
    let mut at = start;
    let mut along = 0;
    for to in cells {
        let (distance, next) = step_distance(grid, diagonals, at, to, along);
        along = next;
        steps.push(RouteStep {
            from: at,
            to,
            distance,
        });
        at = to;
    }
    Ok((steps, off))
}

/// How far one step is, and how far along the `diagonals` it leaves a route.
pub fn step_distance(
    grid: &Grid,
    diagonals: &[u64],
    from: Point,
    to: Point,
    along: usize,
) -> (Decimal, usize) {
    match grid {
        Grid::Measured { .. } => {
            let measure = Measure {
                grid: *grid,
                diagonals,
            };
            (measure.distance(from, to).unwrap_or(Decimal::ZERO), along)
        }
        _ if is_diagonal(grid, from, to) && !diagonals.is_empty() => {
            let cost = diagonals[along % diagonals.len()];
            let cost = i64::try_from(cost).ok().and_then(Decimal::from_int);
            let distance = cost.and_then(|c| c.checked_mul(grid.scale()));
            (distance.unwrap_or(Decimal::ZERO), along + 1)
        }
        _ => (grid.scale(), along),
    }
}

/// A leg of a measured route, as the points at the end of each step.
fn leg(grid: &Grid, from: Point, to: Point, step: Decimal) -> impl Iterator<Item = Point> {
    let measure = Measure {
        grid: *grid,
        diagonals: &[],
    };
    let length = measure.distance(from, to).unwrap_or(Decimal::ZERO);
    let length = i128::from(length.thousandths());
    let step = i128::from(step.thousandths());
    let steps = if length == 0 || step <= 0 {
        1
    } else {
        length.div_euclid(step) + i128::from(length.rem_euclid(step) != 0)
    };
    let along = move |a: Decimal, b: Decimal, k: i128| {
        let (a, b) = (i128::from(a.thousandths()), i128::from(b.thousandths()));
        // Half away from zero, as everywhere.
        let twice = 2 * (b - a) * k * step;
        let part = (twice + twice.signum() * length) / (2 * length);
        Decimal::from_thousandths(i64::try_from(a + part).unwrap_or(i64::MAX))
    };
    (1..steps)
        .map(move |k| Point::new(along(from.x, to.x, k), along(from.y, to.y, k)))
        .chain(std::iter::once(to))
}

/// The cells next to a cell of a grid. Nothing, on a measured map.
pub fn neighbours(grid: &Grid, at: Point) -> Vec<Point> {
    let Some((x, y)) = at.x.to_int().zip(at.y.to_int()) else {
        return Vec::new();
    };
    let cells: Vec<(i64, i64)> = match grid {
        Grid::Square { .. } => (-1..=1)
            .flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)))
            .filter(|d| *d != (0, 0))
            .map(|(dx, dy)| (x + dx, y + dy))
            .collect(),
        Grid::Hex { .. } => hex_neighbours(x, y).to_vec(),
        Grid::Measured { .. } => Vec::new(),
    };
    let mut cells: Vec<Point> = cells
        .into_iter()
        .filter_map(|(x, y)| Point::whole(x, y))
        .filter(|p| grid.contains(*p))
        .collect();
    cells.sort_by_key(|p| (p.y, p.x));
    cells
}

/// How a cell can be reached (see `search`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reached {
    pub cost: Decimal,
    pub steps: u32,
    /// The cell before it, on the way there.
    pub previous: Option<Point>,
    /// The whole route, only where following `previous` back from here would
    /// give another one. On a map whose `diagonals` have several entries, the
    /// best way here may not go by the best way to the cell before, which
    /// holds only one `previous`. With this, a client draws the same route
    /// as `Reach::route_to`, with no further calls.
    pub route: Option<Vec<Point>>,
    /// Whether the mover can end a walk here, and not only pass through.
    pub can_stop: bool,
}

/// One way of getting to a cell, part way along the `diagonals`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Label {
    cell: Point,
    cost: Decimal,
    steps: u32,
    /// How many times the route changes direction, to prefer a straighter one.
    turns: u32,
    /// The way of its last step.
    heading: Option<(Decimal, Decimal)>,
    parent: Option<usize>,
}

/// Every cell reachable from `start`, each by its best route. A measured map
/// has no search, and so no cells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reach {
    pub start: Point,
    pub limit: Option<Decimal>,
    pub cells: BTreeMap<Point, Reached>,
    labels: Vec<Label>,
    best: BTreeMap<Point, usize>,
}

impl Reach {
    /// The route to a cell, not counting where it starts.
    pub fn route_to(&self, to: Point) -> Option<Vec<Point>> {
        Some(route_of(&self.labels, *self.best.get(&to)?))
    }

    /// The route to a cell as a client works it out from `cells` alone: its
    /// `route`, or else by following each `previous` back. It is always what
    /// `route_to` gives.
    pub fn drawn_route(&self, to: Point) -> Option<Vec<Point>> {
        let cell = self.cells.get(&to)?;
        match &cell.route {
            Some(route) => Some(route.clone()),
            None => following_previous(&self.cells, to),
        }
    }
}

/// The route of a label, not counting where it starts.
fn route_of(labels: &[Label], mut at: usize) -> Vec<Point> {
    let mut route = Vec::new();
    while let Some(parent) = labels[at].parent {
        route.push(labels[at].cell);
        at = parent;
    }
    route.reverse();
    route
}

/// The route to a cell by each `previous` in turn, not counting where it
/// starts. `None` if they go round in a circle, as steps which cost nothing
/// can make them.
fn following_previous(cells: &BTreeMap<Point, Reached>, to: Point) -> Option<Vec<Point>> {
    let mut route = Vec::new();
    let mut at = to;
    while let Some(previous) = cells.get(&at)?.previous {
        if route.len() > MAX_STEPS {
            return None;
        }
        route.push(at);
        at = previous;
    }
    route.reverse();
    Some(route)
}

/// Which of two routes of the same length comes first: by the lowest `y`,
/// then the lowest `x`, of the first step at which they differ. Each only
/// needs looking at back to where they meet.
fn earlier(labels: &[Label], mut a: usize, mut b: usize) -> Ordering {
    let mut order = Ordering::Equal;
    while a != b {
        let (x, y) = (&labels[a], &labels[b]);
        let by_place = (x.cell.y, x.cell.x).cmp(&(y.cell.y, y.cell.x));
        if by_place != Ordering::Equal {
            order = by_place;
        }
        match (x.parent, y.parent) {
            (Some(p), Some(q)) => {
                a = p;
                b = q;
            }
            _ => break,
        }
    }
    order
}

/// Whether route `a` is better than route `b`: by lowest cost, then fewest
/// steps, then fewest changes of direction, so a straight line is kept to,
/// then `earlier`, so the same route is always found.
fn better(labels: &[Label], a: usize, b: usize) -> bool {
    let (x, y) = (&labels[a], &labels[b]);
    (x.cost, x.steps, x.turns)
        .cmp(&(y.cost, y.steps, y.turns))
        .then_with(|| earlier(labels, a, b))
        == Ordering::Less
}

/// Finds the best route to every cell a mover can reach, of those at most
/// `limit`, with at most `MAX_STEPS` steps. `cost` says what a step costs,
/// which must not be below 0. How far along the `diagonals` a route has got
/// is part of what is being searched, as the same cell can cost more or less
/// to leave. Every step adds a step, so a route is final once it is the
/// lowest left.
pub fn search<E>(
    known: &KnownMap,
    start: Point,
    limit: Option<Decimal>,
    mut cost: impl FnMut(&RouteStep) -> Result<Decimal, E>,
) -> Result<Reach, E> {
    let pattern = known.diagonals.len().max(1);
    let walls = WallIndex::new(&known.grid, &known.walls);
    let mut labels = vec![Label {
        cell: start,
        cost: Decimal::ZERO,
        steps: 0,
        turns: 0,
        heading: None,
        parent: None,
    }];
    let mut states: BTreeMap<(Point, usize), usize> = BTreeMap::from([((start, 0), 0)]);
    let mut waiting: BTreeSet<(Decimal, u32, usize, usize)> =
        BTreeSet::from([(Decimal::ZERO, 0, 0, 0)]);
    while let Some((so_far, steps, along, index)) = waiting.pop_first() {
        let cell = labels[index].cell;
        if states.get(&(cell, along)) != Some(&index) {
            continue;
        }
        let too_far = usize::try_from(steps).map_or(true, |s| s >= MAX_STEPS);
        if too_far {
            continue;
        }
        // What the mover covers where it stands, the same for every step from it
        let covering = known.covered(cell);
        for to in neighbours(&known.grid, cell) {
            let (distance, next) = step_distance(&known.grid, &known.diagonals, cell, to, along);
            let next = next % pattern;
            // A step costs 0 or more, so this cannot beat what is there.
            let settled = states.get(&(to, next));
            if settled.is_some_and(|held| labels[*held].cost < so_far) {
                continue;
            }
            if !known.enterable(to) || known.walled_near(&walls, &covering, cell, to) {
                continue;
            }
            let step = RouteStep {
                from: cell,
                to,
                distance,
            };
            let Some(total) = so_far.checked_add(cost(&step)?) else {
                continue;
            };
            if limit.is_some_and(|l| total > l) {
                continue;
            }
            let candidate = labels.len();
            let heading = to.x.checked_sub(cell.x).zip(to.y.checked_sub(cell.y));
            let turned = labels[index].heading.is_some() && labels[index].heading != heading;
            labels.push(Label {
                cell: to,
                cost: total,
                steps: steps + 1,
                turns: labels[index].turns + u32::from(turned),
                heading,
                parent: Some(index),
            });
            let beaten = states
                .get(&(to, next))
                .is_some_and(|held| !better(&labels, candidate, *held));
            if beaten {
                labels.pop();
                continue;
            }
            states.insert((to, next), candidate);
            waiting.insert((total, steps + 1, next, candidate));
        }
    }
    let mut best: BTreeMap<Point, usize> = BTreeMap::new();
    for ((cell, _), label) in &states {
        let beats = best
            .get(cell)
            .is_none_or(|held| better(&labels, *label, *held));
        if beats {
            best.insert(*cell, *label);
        }
    }
    // A measured map has no cells to give, not even the one it starts on.
    let searched = !matches!(known.grid, Grid::Measured { .. });
    let mut cells: BTreeMap<Point, Reached> = best
        .iter()
        .filter(|_| searched)
        .map(|(cell, label)| {
            let l = &labels[*label];
            let reached = Reached {
                cost: l.cost,
                steps: l.steps,
                previous: l.parent.map(|p| labels[p].cell),
                route: None,
                can_stop: known.can_stop(*cell),
            };
            (*cell, reached)
        })
        .collect();
    // With one entry a cell has one state, so `previous` is the whole story.
    if pattern > 1 {
        // A cell whose route goes by the best way to the cell before, all the
        // way back, follows `previous`. Only the others need looking at.
        let mut in_order: Vec<(u32, Point, usize)> = best
            .iter()
            .map(|(cell, label)| (labels[*label].steps, *cell, *label))
            .collect();
        in_order.sort_unstable();
        let mut plain: BTreeSet<Point> = BTreeSet::new();
        for (_, cell, label) in in_order {
            let follows = labels[label].parent.is_none_or(|parent| {
                let before = labels[parent].cell;
                best.get(&before) == Some(&parent) && plain.contains(&before)
            });
            if follows {
                plain.insert(cell);
                continue;
            }
            let route = route_of(&labels, label);
            if Some(&route) != following_previous(&cells, cell).as_ref()
                && let Some(entry) = cells.get_mut(&cell)
            {
                entry.route = Some(route);
            }
        }
    }
    Ok(Reach {
        start,
        limit,
        cells,
        labels,
        best,
    })
}
