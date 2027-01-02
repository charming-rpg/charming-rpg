//! Exact geometry for maps (see Maps in docs/engine/maps.md). Nothing here uses floating point,
//! and hex maps work on whole axial coordinates, so results are the same on
//! every computer. It has no dependencies, so the browser can use it too.
//!
//! Lengths on a hex map come from `q*q + q*r + r*r`, and whether lines cross
//! is worked out on axial coordinates times 3, as the corners of a cell are at
//! thirds. Neither needs where a cell is on the screen. Numbers are compared
//! by their squares, so nothing is rounded but the distance itself. Everything
//! here is about points on a map, whose limits keep sums well inside `i128`.
//! Beyond those a sum stops at the largest value, and never fails.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::decimal::{Decimal, Rounding};

/// A position on a map: a column and row, axial `q` and `r`, or a measured
/// `x` and `y`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Point {
    pub x: Decimal,
    pub y: Decimal,
}

impl Point {
    pub fn new(x: Decimal, y: Decimal) -> Self {
        Point { x, y }
    }

    /// A point on whole numbers, e.g. a cell.
    pub fn whole(x: i64, y: i64) -> Option<Self> {
        Some(Point {
            x: Decimal::from_int(x)?,
            y: Decimal::from_int(y)?,
        })
    }
}

/// A shape on a map, in the game's units (see Reading a map in docs/dsl/maps.md).
/// It is stored as `{"Circle": {...}}`, and the API's form is `{"kind":
/// "circle", ...}` (see `crate::wire`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    Circle {
        centre: Point,
        radius: Decimal,
    },
    /// Beyond `inner` and at most `outer` from the centre: a circle with a
    /// round hole in it, e.g. a ring of fire.
    Ring {
        centre: Point,
        outer: Decimal,
        inner: Decimal,
    },
    Square {
        centre: Point,
        side: Decimal,
        /// Where it starts, where that is not its middle: e.g. beside whoever
        /// makes it, so a wall cuts off what is past it from there.
        start: Option<Point>,
    },
    Line {
        from: Point,
        to: Point,
        width: Decimal,
    },
    /// As wide as `spread` times the distance along it.
    Cone {
        from: Point,
        towards: Point,
        length: Decimal,
        spread: Decimal,
    },
}

/// The form an area is stored in.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Serialize, Deserialize)]
#[serde(remote = "Area", rename = "Area")]
enum StoredArea {
    Circle {
        centre: Point,
        radius: Decimal,
    },
    Ring {
        centre: Point,
        outer: Decimal,
        inner: Decimal,
    },
    Square {
        centre: Point,
        side: Decimal,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start: Option<Point>,
    },
    Line {
        from: Point,
        to: Point,
        width: Decimal,
    },
    Cone {
        from: Point,
        towards: Point,
        length: Decimal,
        spread: Decimal,
    },
}

/// The API's form of an area, tagged by `kind`.
#[derive(Serialize, Deserialize)]
#[serde(
    remote = "Area",
    tag = "kind",
    rename_all = "snake_case",
    deny_unknown_fields
)]
enum WireArea {
    Circle {
        #[serde(with = "api::sent_point")]
        centre: Point,
        radius: Decimal,
    },
    Ring {
        #[serde(with = "api::sent_point")]
        centre: Point,
        outer: Decimal,
        inner: Decimal,
    },
    Square {
        #[serde(with = "api::sent_point")]
        centre: Point,
        side: Decimal,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[serde(with = "api::sent_point_if_any")]
        start: Option<Point>,
    },
    Line {
        #[serde(with = "api::sent_point")]
        from: Point,
        #[serde(with = "api::sent_point")]
        to: Point,
        width: Decimal,
    },
    Cone {
        #[serde(with = "api::sent_point")]
        from: Point,
        #[serde(with = "api::sent_point")]
        towards: Point,
        length: Decimal,
        spread: Decimal,
    },
}

impl Serialize for Area {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // The module speaks only the API's form (see Module budget in
        // docs/page/module.md).
        #[cfg(not(target_arch = "wasm32"))]
        if !crate::wire::on() {
            return StoredArea::serialize(self, serializer);
        }
        WireArea::serialize(self, serializer)
    }
}

impl<'de> Deserialize<'de> for Area {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[cfg(not(target_arch = "wasm32"))]
        if !crate::wire::on() {
            return StoredArea::deserialize(deserializer);
        }
        WireArea::deserialize(deserializer)
    }
}

impl Area {
    /// Where it spreads from: the middle of a round or square one, unless the
    /// square says where it starts, and the start of a line or cone.
    pub fn origin(&self) -> Point {
        match *self {
            Area::Circle { centre, .. } | Area::Ring { centre, .. } => centre,
            Area::Square { centre, start, .. } => start.unwrap_or(centre),
            Area::Line { from, .. } | Area::Cone { from, .. } => from,
        }
    }
}

/// Which way up a hex map's cells are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Orientation {
    Flat,
    Pointy,
}

/// The kind of a map with positions, and its size. A map with none has no
/// `Grid` (see Coordinates in docs/engine/maps.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Grid {
    Square {
        columns: u32,
        rows: u32,
        /// Units per cell.
        scale: Decimal,
    },
    Hex {
        columns: u32,
        rows: u32,
        /// Units per cell.
        scale: Decimal,
        orientation: Orientation,
    },
    Measured {
        width: Decimal,
        height: Decimal,
        /// The length of one step of a walk, and of a fog cell.
        step: Decimal,
    },
}

impl Grid {
    /// How many cells it is across and down. A measured map's are those of
    /// its hidden lattice, with any part of a cell counting as one.
    pub fn cells_across(&self) -> Option<(u64, u64)> {
        match *self {
            Grid::Square { columns, rows, .. } | Grid::Hex { columns, rows, .. } => {
                Some((u64::from(columns), u64::from(rows)))
            }
            Grid::Measured {
                width,
                height,
                step,
            } => {
                let cells = |side: Decimal| {
                    let whole = side.div_whole(step, Rounding::Ceil)?.to_int()?;
                    u64::try_from(whole).ok()
                };
                Some((cells(width)?, cells(height)?))
            }
        }
    }

    /// Whether a point is a position on this map.
    pub fn contains(&self, p: Point) -> bool {
        let in_cells = |column: i64, row: i64, columns: u32, rows: u32| {
            (0..i64::from(columns)).contains(&column) && (0..i64::from(rows)).contains(&row)
        };
        match *self {
            Grid::Square { columns, rows, .. } => {
                whole(p).is_some_and(|(x, y)| in_cells(x, y, columns, rows))
            }
            Grid::Hex {
                columns,
                rows,
                orientation,
                ..
            } => whole(p).is_some_and(|(q, r)| {
                let (column, row) = offset(q, r, orientation);
                in_cells(column, row, columns, rows)
            }),
            Grid::Measured { width, height, .. } => within_size(p, width, height),
        }
    }

    /// Whether a point can be a corner of a wall on this map.
    pub fn contains_corner(&self, p: Point) -> bool {
        match *self {
            Grid::Square { columns, rows, .. } => whole(p).is_some_and(|(x, y)| {
                (0..=i64::from(columns)).contains(&x) && (0..=i64::from(rows)).contains(&y)
            }),
            Grid::Hex { .. } => false,
            Grid::Measured { width, height, .. } => within_size(p, width, height),
        }
    }
}

fn within_size(p: Point, width: Decimal, height: Decimal) -> bool {
    Decimal::ZERO <= p.x && p.x <= width && Decimal::ZERO <= p.y && p.y <= height
}

/// Adds a corner to a wall's line, leaving out the one before it if the
/// three lie on a straight, level or upright line.
fn add(out: &mut Vec<Point>, p: Option<Point>) -> Option<()> {
    let p = p?;
    let n = out.len();
    if n >= 2 {
        let (a, b) = (out[n - 2], out[n - 1]);
        if (a.x == b.x && b.x == p.x) || (a.y == b.y && b.y == p.y) {
            out.pop();
        }
    }
    if out.last() != Some(&p) {
        out.push(p);
    }
    Some(())
}

/// A point's two whole numbers, if they are whole.
fn whole(p: Point) -> Option<(i64, i64)> {
    Some((p.x.to_int()?, p.y.to_int()?))
}

/// Where axial `q` and `r` fall in the rectangle of a hex map: odd rows are
/// shifted on a pointy map, and odd columns on a flat one.
fn offset(q: i64, r: i64, orientation: Orientation) -> (i64, i64) {
    match orientation {
        Orientation::Pointy => (q + (r - (r & 1)) / 2, r),
        Orientation::Flat => (q, r + (q - (q & 1)) / 2),
    }
}

/// One side of a hex cell, from 0 to 5, clockwise. Side 0 faces `q + 1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HexEdge {
    pub q: i64,
    pub r: i64,
    pub side: u8,
}

/// Where a wall runs: through corners, or along the edges of hex cells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WallLine {
    Points(Vec<Point>),
    Edges(Vec<HexEdge>),
}

/// The largest whole number whose square is at most `n`.
pub fn floor_sqrt(n: u128) -> u128 {
    let mut root = 0;
    let mut rest = n;
    let mut bit = 1u128 << 126;
    while bit > n {
        bit >>= 2;
    }
    while bit != 0 {
        if rest >= root + bit {
            rest -= root + bit;
            root = (root >> 1) + bit;
        } else {
            root >>= 1;
        }
        bit >>= 2;
    }
    root
}

/// The square root of `n` to the nearest whole number, half away from zero.
/// The root of a whole number is never exactly a half, so the root rounds up
/// when `n` is past the square of the halfway point, `r*r + r + 1/4`.
pub fn round_sqrt(n: u128) -> u128 {
    let root = floor_sqrt(n);
    if n - root * root > root {
        root + 1
    } else {
        root
    }
}

/// `a * b` as a high and low half, so products of products can be compared.
fn wide(a: u128, b: u128) -> (u128, u128) {
    const LOW: u128 = u64::MAX as u128;
    let (a_high, a_low) = (a >> 64, a & LOW);
    let (b_high, b_low) = (b >> 64, b & LOW);
    let low = a_low * b_low;
    let (across_a, across_b) = (a_low * b_high, a_high * b_low);
    let middle = (low >> 64) + (across_a & LOW) + (across_b & LOW);
    (
        a_high * b_high + (across_a >> 64) + (across_b >> 64) + (middle >> 64),
        (low & LOW) | (middle << 64),
    )
}

/// Whether `a * b <= c * d`, exactly.
fn product_le(a: u128, b: u128, c: u128, d: u128) -> bool {
    wide(a, b) <= wide(c, d)
}

/// The square of the difference in height of two tokens, in thousandths.
fn rise_square(a: Token, b: Token) -> u128 {
    square(i128::from(a.height.thousandths()) - i128::from(b.height.thousandths()))
}

fn square(n: i128) -> u128 {
    let n = n.unsigned_abs();
    n.saturating_mul(n)
}

/// A point on a map's lattice, where a line is worked out in whole numbers:
/// thousandths of a cell or unit, or, on a hex map, thirds of `q` and `r`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Lattice {
    pub x: i64,
    pub y: i64,
}

/// A line between two points of a map's lattice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Segment {
    pub from: Lattice,
    pub to: Lattice,
}

/// Which side of the line from `a` to `b` a point is on. Going from axial
/// coordinates to the screen skews lines and never moves a point across one,
/// so whether two points are on opposite sides is the same in both.
fn side_of(a: Lattice, b: Lattice, p: Lattice) -> Ordering {
    let delta = |from: i64, to: i64| i128::from(to) - i128::from(from);
    let one = delta(a.x, b.x).saturating_mul(delta(a.y, p.y));
    let other = delta(a.y, b.y).saturating_mul(delta(a.x, p.x));
    one.cmp(&other)
}

/// Whether `p`, which is on the line of `s`, is strictly between its ends.
fn strictly_between(s: Segment, p: Lattice) -> bool {
    p != s.from
        && p != s.to
        && s.from.x.min(s.to.x) <= p.x
        && p.x <= s.from.x.max(s.to.x)
        && s.from.y.min(s.to.y) <= p.y
        && p.y <= s.from.y.max(s.to.y)
}

/// Whether two lines cross at a point inside both.
pub fn crosses(line: Segment, wall: Segment) -> bool {
    let opposite =
        |a: Ordering, b: Ordering| a != Ordering::Equal && b != Ordering::Equal && a != b;
    opposite(
        side_of(line.from, line.to, wall.from),
        side_of(line.from, line.to, wall.to),
    ) && opposite(
        side_of(wall.from, wall.to, line.from),
        side_of(wall.from, wall.to, line.to),
    )
}

/// Whether a wall has an end on a line, strictly between the line's ends, so
/// that it can count for `blocked` without crossing.
pub fn touches(line: Segment, wall: Segment) -> bool {
    [wall.from, wall.to].into_iter().any(|end| {
        side_of(line.from, line.to, end) == Ordering::Equal && strictly_between(line, end)
    })
}

/// Whether walls stop a line (see Walls and sight in docs/engine/maps.md). It is stopped
/// by one it crosses. A line touching only the end of a wall goes on, unless
/// walls leave that point on both sides of the line, so that nothing sees
/// through a corner. Nor does a wall stop a line which runs along it, or which
/// starts or ends on it.
pub fn blocked(line: Segment, walls: &[Segment]) -> bool {
    let mut touched: BTreeMap<Lattice, [bool; 2]> = BTreeMap::new();
    let mut touch = |end: Lattice, other: Lattice| {
        let on_line = side_of(line.from, line.to, end) == Ordering::Equal;
        if !on_line || !strictly_between(line, end) {
            return false;
        }
        let sides = touched.entry(end).or_default();
        match side_of(line.from, line.to, other) {
            Ordering::Less => sides[0] = true,
            Ordering::Greater => sides[1] = true,
            Ordering::Equal => {}
        }
        sides[0] && sides[1]
    };
    walls.iter().any(|w| {
        // Both ends are always looked at, so each leaves its mark.
        let from = touch(w.from, w.to);
        let to = touch(w.to, w.from);
        crosses(line, *w) || from || to
    })
}

/// What is left of `wall` once each part of it which lies along one of
/// `by` is taken out, in order from `wall.from`: none if it is all taken,
/// itself if nothing is. A line counts only where it runs along the wall,
/// not where it crosses it or touches it at a point. It is how a door put
/// in a wall takes the wall out from under it (see Doors are entities in
/// docs/engine/maps.md).
pub fn cut(wall: Segment, by: &[Segment]) -> Vec<Segment> {
    let delta = |from: i64, to: i64| i128::from(to) - i128::from(from);
    // How far along the wall a point is, scaled by its length squared
    let along = |p: Lattice| {
        delta(wall.from.x, wall.to.x) * delta(wall.from.x, p.x)
            + delta(wall.from.y, wall.to.y) * delta(wall.from.y, p.y)
    };
    let on = |p: Lattice| side_of(wall.from, wall.to, p) == Ordering::Equal;
    let end = along(wall.to);
    if wall.from == wall.to {
        return vec![wall];
    }
    // The stretches taken out, each from and to a point, in order
    let mut taken: Vec<((i128, Lattice), (i128, Lattice))> = by
        .iter()
        .filter(|b| b.from != b.to && on(b.from) && on(b.to))
        .filter_map(|b| {
            let mut ends = [(along(b.from), b.from), (along(b.to), b.to)];
            ends.sort_by_key(|e| e.0);
            let lo = if ends[0].0 < 0 {
                (0, wall.from)
            } else {
                ends[0]
            };
            let hi = if ends[1].0 > end {
                (end, wall.to)
            } else {
                ends[1]
            };
            (lo.0 < hi.0).then_some((lo, hi))
        })
        .collect();
    taken.sort_by_key(|(lo, _)| lo.0);
    let mut left = Vec::new();
    let mut from = (0, wall.from);
    for (lo, hi) in taken {
        if lo.0 > from.0 {
            left.push(Segment {
                from: from.1,
                to: lo.1,
            });
        }
        if hi.0 > from.0 {
            from = hi;
        }
    }
    if from.0 < end {
        left.push(Segment {
            from: from.1,
            to: wall.to,
        });
    }
    left
}

/// Whether two lines are the same, whichever way each runs, as a hex
/// cell's edge is the same as its neighbour's.
pub fn same_segment(a: Segment, b: Segment) -> bool {
    (a.from == b.from && a.to == b.to) || (a.from == b.to && a.to == b.from)
}

/// The cells next to a hex cell, clockwise, as offsets of `q` and `r`.
const HEX_NEIGHBOURS: [(i64, i64); 6] = [(1, 0), (0, 1), (-1, 1), (-1, 0), (0, -1), (1, -1)];

/// The corners of a hex cell from its centre, in thirds of `q` and `r`. Corner
/// `i` is where the cell meets neighbours `i` and `i + 1`, and so the middle
/// of the three: each is a sum of two neighbours.
const HEX_CORNERS: [(i64, i64); 6] = [(1, 1), (-1, 2), (-2, 1), (-1, -1), (1, -2), (2, -1)];

/// The cells next to a hex cell, clockwise, with side 0 first.
pub fn hex_neighbours(q: i64, r: i64) -> [(i64, i64); 6] {
    HEX_NEIGHBOURS.map(|(dq, dr)| (q + dq, r + dr))
}

/// The steps between two hex cells.
pub fn hex_steps(a: (i64, i64), b: (i64, i64)) -> u64 {
    let (q, r) = (
        i128::from(a.0) - i128::from(b.0),
        i128::from(a.1) - i128::from(b.1),
    );
    let steps = q
        .unsigned_abs()
        .max(r.unsigned_abs())
        .max((q + r).unsigned_abs());
    u64::try_from(steps).unwrap_or(u64::MAX)
}

/// The lattice point at the centre of a hex cell.
pub fn hex_centre(q: i64, r: i64) -> Lattice {
    Lattice {
        x: q.saturating_mul(3),
        y: r.saturating_mul(3),
    }
}

/// Corner `i` of a hex cell, from 0 to 5.
pub fn hex_corner(q: i64, r: i64, i: usize) -> Lattice {
    let centre = hex_centre(q, r);
    let (x, y) = HEX_CORNERS[i % 6];
    Lattice {
        x: centre.x.saturating_add(x),
        y: centre.y.saturating_add(y),
    }
}

/// The line along one side of a hex cell, which faces its neighbour `side`.
pub fn hex_edge(edge: HexEdge) -> Segment {
    let side = usize::from(edge.side);
    Segment {
        from: hex_corner(edge.q, edge.r, side + 5),
        to: hex_corner(edge.q, edge.r, side),
    }
}

impl Grid {
    /// Units per cell, or the length of a step.
    pub fn scale(&self) -> Decimal {
        match *self {
            Grid::Square { scale, .. } | Grid::Hex { scale, .. } => scale,
            Grid::Measured { step, .. } => step,
        }
    }

    /// The lattice point at the middle of a cell, or at a measured point.
    pub fn centre(&self, p: Point) -> Option<Lattice> {
        match self {
            Grid::Square { .. } => {
                let (x, y) = whole(p)?;
                Some(Lattice {
                    x: x.checked_mul(1000)?.checked_add(500)?,
                    y: y.checked_mul(1000)?.checked_add(500)?,
                })
            }
            Grid::Hex { .. } => {
                let (q, r) = whole(p)?;
                Some(hex_centre(q, r))
            }
            Grid::Measured { .. } => Some(raw(p)),
        }
    }

    /// A barrier with nowhere given to run, stood at a cell: along its north
    /// side, or side 0 on a hex map.
    pub fn short_line(&self, at: Point) -> WallLine {
        match *self {
            Grid::Hex { .. } => {
                let (q, r) = whole(at).unwrap_or((0, 0));
                WallLine::Edges(vec![HexEdge { q, r, side: 0 }])
            }
            Grid::Square { .. } => {
                let along =
                    at.x.checked_add(Decimal::from_int(1).unwrap_or(Decimal::ZERO));
                let end = Point::new(along.unwrap_or(at.x), at.y);
                WallLine::Points(vec![at, end])
            }
            Grid::Measured { step, .. } => {
                let end = Point::new(at.x.checked_add(step).unwrap_or(at.x), at.y);
                WallLine::Points(vec![at, end])
            }
        }
    }

    /// Two or three lines across what a token covers, meeting at each cell's
    /// middle: what stops a line going through, which still reaches the
    /// middle, as a line ending on a wall is not stopped.
    pub fn crossing(&self, token: Token) -> Vec<Segment> {
        let mut out = Vec::new();
        for cell in self.footprint(token) {
            match *self {
                Grid::Square { .. } => {
                    let Some((x, y)) = whole(cell) else {
                        continue;
                    };
                    let corner = |a: i64, b: i64| Lattice {
                        x: (x + a) * 1000,
                        y: (y + b) * 1000,
                    };
                    out.push(Segment {
                        from: corner(0, 0),
                        to: corner(1, 1),
                    });
                    out.push(Segment {
                        from: corner(1, 0),
                        to: corner(0, 1),
                    });
                }
                Grid::Hex { .. } => {
                    let Some((q, r)) = whole(cell) else {
                        continue;
                    };
                    out.extend((0..3).map(|i| Segment {
                        from: hex_corner(q, r, i),
                        to: hex_corner(q, r, i + 3),
                    }));
                }
                Grid::Measured { .. } => {
                    let Some(middle) = self.centre(cell) else {
                        continue;
                    };
                    let half = token.size.thousandths() / 2;
                    let at = |a: i64, b: i64| Lattice {
                        x: middle.x + a * half,
                        y: middle.y + b * half,
                    };
                    out.push(Segment {
                        from: at(-1, -1),
                        to: at(1, 1),
                    });
                    out.push(Segment {
                        from: at(1, -1),
                        to: at(-1, 1),
                    });
                }
            }
        }
        out
    }

    /// The edges of a cell, all the way round, so any line into it, out of
    /// it or across it crosses them: what a zone which stops a sense or
    /// movement puts round each cell it covers (see Zones in docs/dsl/maps.md).
    pub fn outline(&self, cell: Point) -> Vec<Segment> {
        let ring = |corners: Vec<Lattice>| {
            let n = corners.len();
            (0..n)
                .map(|i| Segment {
                    from: corners[i],
                    to: corners[(i + 1) % n],
                })
                .collect()
        };
        match *self {
            Grid::Square { .. } => {
                let Some((x, y)) = whole(cell) else {
                    return Vec::new();
                };
                let corner = |a: i64, b: i64| Lattice {
                    x: (x + a) * 1000,
                    y: (y + b) * 1000,
                };
                ring(vec![corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)])
            }
            Grid::Hex { .. } => {
                let Some((q, r)) = whole(cell) else {
                    return Vec::new();
                };
                ring((0..6).map(|i| hex_corner(q, r, i)).collect())
            }
            Grid::Measured { step, .. } => {
                let Some(middle) = self.centre(cell) else {
                    return Vec::new();
                };
                let half = step.thousandths() / 2;
                let at = |a: i64, b: i64| Lattice {
                    x: middle.x + a * half,
                    y: middle.y + b * half,
                };
                ring(vec![at(-1, -1), at(1, -1), at(1, 1), at(-1, 1)])
            }
        }
    }

    /// The lines of a wall, on this map's lattice. A corner which is not whole
    /// on a square map is left out, with the lines either side of it.
    pub fn segments(&self, line: &WallLine) -> Vec<Segment> {
        match line {
            WallLine::Edges(edges) => edges.iter().map(|e| hex_edge(*e)).collect(),
            WallLine::Points(points) => {
                let corner = |p: Point| match self {
                    Grid::Square { .. } => {
                        let (x, y) = whole(p)?;
                        Some(Lattice {
                            x: x.checked_mul(1000)?,
                            y: y.checked_mul(1000)?,
                        })
                    }
                    _ => Some(raw(p)),
                };
                points
                    .windows(2)
                    .filter_map(|pair| {
                        Some(Segment {
                            from: corner(pair[0])?,
                            to: corner(pair[1])?,
                        })
                    })
                    .collect()
            }
        }
    }

    /// Every cell of the map, by `y`, then `x`. A measured map's are the
    /// middles of the cells of its hidden lattice.
    pub fn cells(&self) -> Vec<Point> {
        let mut cells = Vec::new();
        let Some((across, down)) = self.cells_across() else {
            return cells;
        };
        let (Ok(across), Ok(down)) = (i64::try_from(across), i64::try_from(down)) else {
            return cells;
        };
        for row in 0..down {
            for column in 0..across {
                let cell = match *self {
                    Grid::Square { .. } => Point::whole(column, row),
                    Grid::Hex { orientation, .. } => {
                        let (q, r) = axial(column, row, orientation);
                        Point::whole(q, r)
                    }
                    Grid::Measured { step, .. } => {
                        let middle = |n: i64| {
                            let step = step.thousandths();
                            n.checked_mul(step)?.checked_add(step / 2)
                        };
                        middle(column).zip(middle(row)).map(|(x, y)| {
                            Point::new(Decimal::from_thousandths(x), Decimal::from_thousandths(y))
                        })
                    }
                };
                cells.extend(cell.filter(|c| self.contains(*c)));
            }
        }
        cells.sort_by_key(|c| (c.y, c.x));
        cells
    }

    /// The cells a token covers (see Footprints in docs/engine/maps.md). A hex token is
    /// always the same way up, and a size past 3 counts as 3. On a measured
    /// map a token is a circle, and this is only where it stands.
    pub fn footprint(&self, token: Token) -> Vec<Point> {
        let Some((x, y)) = whole(token.at) else {
            return vec![token.at];
        };
        let size = cells_wide(token.size);
        let cells: Vec<(i64, i64)> = match self {
            Grid::Square { .. } => (0..size)
                .flat_map(|dy| (0..size).map(move |dx| (x + dx, y + dy)))
                .collect(),
            Grid::Hex { .. } if size <= 1 => vec![(x, y)],
            Grid::Hex { .. } if size == 2 => vec![(x, y), (x + 1, y), (x, y + 1)],
            Grid::Hex { .. } => {
                let mut cells = vec![(x, y)];
                cells.extend(hex_neighbours(x, y));
                cells
            }
            Grid::Measured { .. } => return vec![token.at],
        };
        cells
            .into_iter()
            .filter_map(|(x, y)| Point::whole(x, y))
            .collect()
    }
}

/// Whole degrees clockwise from north, from `a` to `b` on the screen, by a
/// fixed table of exact tests (see Reading a map in docs/dsl/maps.md). `None` for one
/// point, as it has no direction, or if these are not positions of this map.
pub fn direction(grid: &Grid, a: Point, b: Point) -> Option<i64> {
    let square = |n: i128| n.unsigned_abs().saturating_mul(n.unsigned_abs());
    let (east, south, east_root, south_root) = match grid {
        Grid::Hex { orientation, .. } => {
            let (a, b) = (whole(a)?, whole(b)?);
            let (dq, dr) = (i128::from(b.0 - a.0), i128::from(b.1 - a.1));
            // On the screen these are multiples of the root of 3, which is
            // left out, and put back by multiplying its square by 3.
            match orientation {
                Orientation::Pointy => (2 * dq + dr, 3 * dr, true, false),
                Orientation::Flat => (3 * dq, 2 * dr + dq, false, true),
            }
        }
        _ => {
            let (a, b) = (raw(a), raw(b));
            let delta = |from: i64, to: i64| i128::from(to) - i128::from(from);
            (delta(a.x, b.x), delta(a.y, b.y), false, false)
        }
    };
    if east == 0 && south == 0 {
        return None;
    }
    let times_three = |n: u128, root: bool| if root { n.saturating_mul(3) } else { n };
    let degrees = degrees_of(
        times_three(square(east), east_root),
        times_three(square(south), south_root),
    );
    Some(
        match (east >= 0, south > 0) {
            (true, false) => degrees,
            (true, true) => 180 - degrees,
            (false, true) => 180 + degrees,
            (false, false) => 360 - degrees,
        }
        .rem_euclid(360),
    )
}

/// `n / d` to the nearest whole number, half away from zero, for `d` above 0.
fn divide_round(n: i128, d: i128) -> i128 {
    let (whole, rest) = (n / d, n % d);
    if 2 * rest.abs() >= d {
        whole + n.signum()
    } else {
        whole
    }
}

/// The cells along the line from `start` through `through`, beyond it or
/// short of it, for a walk (see `away_from(e, from, steps)` in docs/dsl/maps.md).
/// Counting `through` as `n` steps along, it gives the cells at `first` to
/// `last` steps along, in order. On a grid each is the cell nearest the line
/// there, a coordinate exactly half way going away from `start`; on a hex
/// map, each is the neighbour of the one before nearest the line. So each is
/// the next cell to the one before it. On a measured map it is one point,
/// `last` steps of the map's `step` along from `start`. Empty for one point.
pub fn line_cells(grid: &Grid, start: Point, through: Point, first: u64, last: u64) -> Vec<Point> {
    let along = |n: u64| i128::from(n);
    match *grid {
        Grid::Square { .. } => {
            let (Some(a), Some(b)) = (whole(start), whole(through)) else {
                return Vec::new();
            };
            let (dx, dy) = (i128::from(b.0 - a.0), i128::from(b.1 - a.1));
            let n = dx.abs().max(dy.abs());
            if n == 0 {
                return Vec::new();
            }
            (first..=last)
                .filter_map(|i| {
                    let x = i128::from(a.0) + divide_round(dx * along(i), n);
                    let y = i128::from(a.1) + divide_round(dy * along(i), n);
                    Point::whole(i64::try_from(x).ok()?, i64::try_from(y).ok()?)
                })
                .collect()
        }
        Grid::Hex { .. } => {
            let (Some(a), Some(b)) = (whole(start), whole(through)) else {
                return Vec::new();
            };
            let n = i128::from(hex_steps(a, b));
            if n == 0 {
                return Vec::new();
            }
            let (dq, dr) = (i128::from(b.0 - a.0), i128::from(b.1 - a.1));
            // A step at a time from `start`, each to the neighbour nearest
            // the line's point there, so each is next to the one before. A
            // tie goes to the first neighbour, clockwise from side 0.
            let mut at = a;
            let mut cells = Vec::new();
            for i in 1..=last {
                let (q, r) = (dq * along(i), dr * along(i));
                let off = |cell: (i64, i64)| {
                    let x = (i128::from(cell.0 - a.0)) * n - q;
                    let z = (i128::from(cell.1 - a.1)) * n - r;
                    x * x + z * z + (x + z) * (x + z)
                };
                let Some(next) = hex_neighbours(at.0, at.1)
                    .into_iter()
                    .min_by_key(|c| off(*c))
                else {
                    break;
                };
                at = next;
                if i >= first {
                    cells.extend(Point::whole(at.0, at.1));
                }
            }
            cells
        }
        Grid::Measured { step, .. } => {
            let (a, b) = (raw(start), raw(through));
            let (dx, dy) = (
                i128::from(b.x) - i128::from(a.x),
                i128::from(b.y) - i128::from(a.y),
            );
            let length = round_sqrt(sum_of_squares(dx, dy));
            let Ok(length) = i128::try_from(length) else {
                return Vec::new();
            };
            if length == 0 || last < first {
                return Vec::new();
            }
            let far = i128::from(step.thousandths()) * along(last);
            let at = |from: i64, d: i128| {
                let n = i128::from(from) + divide_round(d.checked_mul(far)?, length);
                i64::try_from(n).ok().map(Decimal::from_thousandths)
            };
            match (at(a.x, dx), at(a.y, dy)) {
                (Some(x), Some(y)) => vec![Point::new(x, y)],
                _ => Vec::new(),
            }
        }
    }
}

/// The steps along the line from `a` to `b` on a grid, as `line_cells`
/// counts them, or the distance in steps of the map's `step` on a measured
/// map, rounded down.
pub fn steps_along(grid: &Grid, a: Point, b: Point) -> u64 {
    match *grid {
        Grid::Square { .. } => match (whole(a), whole(b)) {
            (Some(a), Some(b)) => (a.0 - b.0).unsigned_abs().max((a.1 - b.1).unsigned_abs()),
            _ => 0,
        },
        Grid::Hex { .. } => match (whole(a), whole(b)) {
            (Some(a), Some(b)) => hex_steps(a, b),
            _ => 0,
        },
        Grid::Measured { step, .. } => {
            let (a, b) = (raw(a), raw(b));
            let (dx, dy) = (
                i128::from(b.x) - i128::from(a.x),
                i128::from(b.y) - i128::from(a.y),
            );
            let length = floor_sqrt(sum_of_squares(dx, dy));
            let step = u128::try_from(step.thousandths()).unwrap_or(0);
            length
                .checked_div(step)
                .map_or(0, |n| u64::try_from(n).unwrap_or(u64::MAX))
        }
    }
}

/// `dx * dx + dy * dy`, as far as a `u128` goes.
fn sum_of_squares(dx: i128, dy: i128) -> u128 {
    let square = |n: i128| n.unsigned_abs().saturating_mul(n.unsigned_abs());
    square(dx).saturating_add(square(dy))
}

/// A point's raw thousandths.
fn raw(p: Point) -> Lattice {
    Lattice {
        x: p.x.thousandths(),
        y: p.y.thousandths(),
    }
}

/// The column and row of a hex map's rectangle, as axial `q` and `r`.
fn axial(column: i64, row: i64, orientation: Orientation) -> (i64, i64) {
    match orientation {
        Orientation::Pointy => (column - (row - (row & 1)) / 2, row),
        Orientation::Flat => (column, row - (column - (column & 1)) / 2),
    }
}

/// `tan` of 0.5, 1.5, ... 44.5 degrees, in thousand millionths: where one
/// whole degree gives way to the next. These numbers are the table, and are
/// never worked out, so a direction is the same everywhere.
const DEGREE_EDGES: [u128; 45] = [
    8_726_868,
    26_185_922,
    43_660_943,
    61_162_620,
    78_701_707,
    96_289_048,
    113_935_608,
    131_652_498,
    149_451_001,
    167_342_609,
    185_339_045,
    203_452_299,
    221_694_663,
    240_078_759,
    258_617_584,
    277_324_544,
    296_213_495,
    315_298_789,
    334_595_320,
    354_118_573,
    373_884_679,
    393_910_476,
    414_213_562,
    434_812_375,
    455_726_256,
    476_975_533,
    498_581_608,
    520_567_051,
    542_955_700,
    565_772_778,
    589_045_016,
    612_800_788,
    637_070_261,
    661_885_561,
    687_280_959,
    713_293_068,
    739_961_075,
    767_326_988,
    795_435_917,
    824_336_386,
    854_080_685,
    884_725_265,
    916_331_174,
    948_964_567,
    982_697_263,
];

/// The whole degrees of a slope, from 0 to 90, given the squares of how far
/// across and along it goes, so that it can be compared with the table
/// exactly. Half a degree is never reached exactly, so nothing needs rounding.
fn degrees_of(across: u128, along: u128) -> i64 {
    const SCALE: u128 = 1_000_000_000;
    let below = |short: u128, long: u128| {
        DEGREE_EDGES
            .iter()
            .position(|edge| short.saturating_mul(SCALE * SCALE) < long.saturating_mul(edge * edge))
            .unwrap_or(45)
    };
    let degrees = if across <= along {
        below(across, along)
    } else {
        90 - below(along, across)
    };
    i64::try_from(degrees).unwrap_or(0)
}

/// How many cells wide a size is, at least 1.
fn cells_wide(size: Decimal) -> i64 {
    size.round_whole(Rounding::Ceil)
        .and_then(Decimal::to_int)
        .unwrap_or(1)
        .max(1)
}

/// Something standing on a map, by where it is, how large, and how far above
/// the ground (see The `token` block in docs/dsl/maps.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    pub at: Point,
    pub size: Decimal,
    /// On a grid, the height of its lowest cell; on a measured map, of its
    /// centre. 0 for what has none, as a point has none.
    pub height: Decimal,
}

impl Token {
    /// On the ground, as a point is.
    pub fn grounded(at: Point, size: Decimal) -> Self {
        Token {
            at,
            size,
            height: Decimal::ZERO,
        }
    }
}

/// A map, and how a game counts steps on it. The answers are `None` for a
/// point which is not a position of this kind of map.
#[derive(Debug, Clone, Copy)]
pub struct Measure<'a> {
    pub grid: Grid,
    /// The cost of each diagonal step along a line, repeating.
    pub diagonals: &'a [u64],
}

impl Measure<'_> {
    /// The distance between two points, rounded to 3 decimal places if the
    /// map is measured (see Distance in docs/engine/maps.md).
    pub fn distance(&self, a: Point, b: Point) -> Option<Decimal> {
        match self.grid {
            Grid::Measured { .. } => {
                let root = round_sqrt(self.flat_square(raw(a), raw(b)));
                Some(Decimal::from_thousandths(i64::try_from(root).ok()?))
            }
            _ => self.in_units(self.steps(whole(a)?, whole(b)?)),
        }
    }

    /// The distance between two tokens: between their nearest cells, or the
    /// edges of their circles, and at least 0.
    pub fn between(&self, a: Token, b: Token) -> Option<Decimal> {
        match self.grid {
            Grid::Measured { .. } => {
                let centres = self
                    .flat_square(raw(a.at), raw(b.at))
                    .saturating_add(rise_square(a, b));
                let widths = i128::from(a.size.thousandths()) + i128::from(b.size.thousandths());
                let half = widths.div_euclid(2);
                // With an odd number of thousandths the radii end in a half,
                // and the root only needs rounding down to land on the answer,
                // half away from zero.
                let root = if widths.rem_euclid(2) == 0 {
                    round_sqrt(centres)
                } else {
                    floor_sqrt(centres)
                };
                let gap = i128::try_from(root).ok()?.saturating_sub(half).max(0);
                Some(Decimal::from_thousandths(i64::try_from(gap).ok()?))
            }
            Grid::Square { .. } => {
                let (ax, ay) = whole(a.at)?;
                let (bx, by) = whole(b.at)?;
                let (a_size, b_size) = (cells_wide(a.size), cells_wide(b.size));
                let gap = |a: i64, b: i64| (b - (a + a_size - 1)).max(a - (b + b_size - 1)).max(0);
                let across = self.in_units(
                    self.square_steps(gap(ax, bx).unsigned_abs(), gap(ay, by).unsigned_abs()),
                )?;
                Some(across.max(self.vertical_gap(a, b)))
            }
            Grid::Hex { .. } => {
                let (a_cells, b_cells) = (self.grid.footprint(a), self.grid.footprint(b));
                let nearest = a_cells
                    .iter()
                    .flat_map(|p| b_cells.iter().map(move |q| (*p, *q)))
                    .filter_map(|(p, q)| Some(self.steps(whole(p)?, whole(q)?)))
                    .min()?;
                Some(self.in_units(nearest)?.max(self.vertical_gap(a, b)))
            }
        }
    }

    /// Whether two points are at most `limit` apart. On a measured map this
    /// compares squares, so it needs no rounding.
    pub fn within(&self, a: Point, b: Point, limit: Decimal) -> Option<bool> {
        match self.grid {
            Grid::Measured { .. } => {
                Some(self.circles_within(a, b, i128::from(limit.thousandths()), 0, 0))
            }
            _ => Some(self.distance(a, b)? <= limit),
        }
    }

    /// Whether two tokens are at most `limit` apart.
    pub fn tokens_within(&self, a: Token, b: Token, limit: Decimal) -> Option<bool> {
        match self.grid {
            Grid::Measured { .. } => {
                let widths = i128::from(a.size.thousandths()) + i128::from(b.size.thousandths());
                Some(self.circles_within(
                    a.at,
                    b.at,
                    i128::from(limit.thousandths()),
                    widths,
                    rise_square(a, b),
                ))
            }
            _ => Some(self.between(a, b)? <= limit),
        }
    }

    /// Whether two tokens are at most one `scale` apart.
    pub fn adjacent(&self, a: Token, b: Token) -> Option<bool> {
        self.tokens_within(a, b, self.grid.scale())
    }

    /// Whether an area covers a point: on a grid, a cell by its centre. All of
    /// it is in whole numbers, comparing squares (see Reading a map in docs/dsl/maps.md).
    pub fn covers(&self, area: &Area, p: Point) -> Option<bool> {
        match *area {
            Area::Circle { centre, radius } => match self.grid {
                Grid::Measured { .. } => self.within(centre, p, radius),
                _ => Some(self.distance(centre, p)? <= radius),
            },
            Area::Ring {
                centre,
                outer,
                inner,
            } => {
                let reach = |limit: Decimal| match self.grid {
                    Grid::Measured { .. } => self.within(centre, p, limit),
                    _ => Some(self.distance(centre, p)? <= limit),
                };
                Some(reach(outer)? && !reach(inner)?)
            }
            Area::Square { centre, side, .. } => {
                let v = self.relative(centre, p)?;
                Some(self.in_square(v, i128::from(side.thousandths())))
            }
            Area::Line { from, to, width } => {
                let v = self.relative(from, p)?;
                let d = self.relative(from, to)?;
                Some(self.on_line(v, d, i128::from(width.thousandths())))
            }
            Area::Cone {
                from,
                towards,
                length,
                spread,
            } => {
                let v = self.relative(from, p)?;
                let d = self.relative(from, towards)?;
                Some(self.in_cone(v, d, length, spread))
            }
        }
    }

    /// The cells an area covers, by `y`, then `x`.
    pub fn covered(&self, area: &Area) -> Vec<Point> {
        let mut cells = self.grid.cells();
        cells.retain(|c| self.covers(area, *c) == Some(true));
        cells
    }

    /// The corners of a closed wall round the cells of `circle(centre,
    /// radius)`, the first repeated at the end, as a barrier's `at` takes
    /// them (see Walls in docs/dsl/maps.md). On a square map it follows the edges of
    /// the cells the circle covers, so it holds exactly them; on a measured
    /// map it is a polygon of 32 corners inside the circle. None on a hex
    /// map, whose walls follow edges, and for a circle which covers no cell.
    pub fn ring_line(&self, centre: Point, radius: Decimal) -> Option<Vec<Point>> {
        match self.grid {
            Grid::Square { .. } => {
                let cells = self.covered(&Area::Circle { centre, radius });
                // Each row's first and last column: a circle's cells are
                // whole in a row
                let mut rows: Vec<(i64, i64, i64)> = Vec::new();
                for c in &cells {
                    let (x, y) = whole(*c)?;
                    match rows.last_mut() {
                        Some((row, from, to)) if *row == y => {
                            *from = (*from).min(x);
                            *to = (*to).max(x);
                        }
                        _ => rows.push((y, x, x)),
                    }
                }
                let corner = |x: i64, y: i64| Point::whole(x, y);
                let mut out: Vec<Point> = Vec::new();
                for &(y, _, to) in &rows {
                    add(&mut out, corner(to + 1, y))?;
                    add(&mut out, corner(to + 1, y + 1))?;
                }
                for &(y, from, _) in rows.iter().rev() {
                    add(&mut out, corner(from, y + 1))?;
                    add(&mut out, corner(from, y))?;
                }
                let first = *out.first()?;
                add(&mut out, Some(first))?;
                (out.len() >= 4).then_some(out)
            }
            Grid::Measured { .. } => {
                const SIDES: i64 = 8;
                let r = radius.thousandths();
                if r <= 0 {
                    return None;
                }
                // Corners (i, j) of a lattice 8 across a radius, nearest the
                // circle without leaving it
                let at = |i: i64, j: i64| {
                    let off = |n: i64| Some(Decimal::from_thousandths(r.checked_mul(n)? / SIDES));
                    Some(Point::new(
                        centre.x.checked_add(off(i)?)?,
                        centre.y.checked_add(off(j)?)?,
                    ))
                };
                let height = |i: i64| {
                    i64::try_from(floor_sqrt(u128::try_from(SIDES * SIDES - i * i).ok()?)).ok()
                };
                let mut out = Vec::new();
                for i in -SIDES..=SIDES {
                    out.push(at(i, -height(i)?)?);
                }
                for i in (-SIDES..=SIDES).rev() {
                    out.push(at(i, height(i)?)?);
                }
                let first = *out.first()?;
                out.push(first);
                out.dedup();
                Some(out)
            }
            Grid::Hex { .. } => None,
        }
    }

    fn in_units(&self, steps: u64) -> Option<Decimal> {
        Decimal::from_int(i64::try_from(steps).ok()?)?.checked_mul(self.grid.scale())
    }

    fn steps(&self, a: (i64, i64), b: (i64, i64)) -> u64 {
        match self.grid {
            Grid::Hex { .. } => hex_steps(a, b),
            _ => self.square_steps(a.0.abs_diff(b.0), a.1.abs_diff(b.1)),
        }
    }

    fn square_steps(&self, dx: u64, dy: u64) -> u64 {
        let (long, short) = (dx.max(dy), dx.min(dy));
        (long - short).saturating_add(self.diagonal_cost(short))
    }

    /// What `count` diagonal steps along a line cost.
    fn diagonal_cost(&self, count: u64) -> u64 {
        let pattern = if self.diagonals.is_empty() {
            &[1][..]
        } else {
            self.diagonals
        };
        let length = pattern.len() as u64;
        // Saturating, as a stored pattern is not held to the loader's limits.
        let sum = |costs: &[u64]| costs.iter().fold(0u64, |a, n| a.saturating_add(*n));
        let round = sum(pattern);
        let rest = sum(&pattern[..usize::try_from(count % length).unwrap_or(0)]);
        (count / length).saturating_mul(round).saturating_add(rest)
    }

    fn flat_square(&self, a: Lattice, b: Lattice) -> u128 {
        let dx = i128::from(a.x) - i128::from(b.x);
        let dy = i128::from(a.y) - i128::from(b.y);
        square(dx).saturating_add(square(dy))
    }

    /// Whether circles `widths` across in all are at most `limit` apart.
    /// That is `2 * root(d) <= 2 * limit + widths`, or on a measured map
    /// `4 * d <= (2 * limit + widths) ^ 2`.
    /// `rise` is the square of the difference in height, in thousandths, to
    /// add to the square across the map (0 for points).
    fn circles_within(&self, a: Point, b: Point, limit: i128, widths: i128, rise: u128) -> bool {
        if limit < 0 {
            return false;
        }
        let reach = (limit * 2).saturating_add(widths);
        let apart = self.flat_square(raw(a), raw(b)).saturating_add(rise);
        reach >= 0 && product_le(4, apart, square(reach), 1)
    }

    /// How far apart two tokens are in height on a grid: from the top of the
    /// lower to the foot of the higher, counted as the cells across are, so
    /// one standing on another is one `scale` apart, and 0 where they share
    /// a space (see Distance in docs/engine/maps.md).
    fn vertical_gap(&self, a: Token, b: Token) -> Decimal {
        let scale = self.grid.scale();
        let top = |t: Token| {
            let cells = Decimal::from_int(cells_wide(t.size) - 1).unwrap_or(Decimal::ZERO);
            cells
                .checked_mul(scale)
                .and_then(|n| t.height.checked_add(n))
                .unwrap_or(t.height)
        };
        let up = b.height.checked_sub(top(a)).unwrap_or(Decimal::ZERO);
        let down = a.height.checked_sub(top(b)).unwrap_or(Decimal::ZERO);
        up.max(down).max(Decimal::ZERO)
    }

    /// `p` from `origin`, in thousandths of the game's units.
    fn relative(&self, origin: Point, p: Point) -> Option<(i128, i128)> {
        match self.grid {
            Grid::Measured { .. } => {
                let (a, b) = (raw(origin), raw(p));
                Some((
                    i128::from(b.x) - i128::from(a.x),
                    i128::from(b.y) - i128::from(a.y),
                ))
            }
            _ => {
                let (ax, ay) = whole(origin)?;
                let (bx, by) = whole(p)?;
                let scale = i128::from(self.grid.scale().thousandths());
                Some((
                    i128::from(bx - ax).saturating_mul(scale),
                    i128::from(by - ay).saturating_mul(scale),
                ))
            }
        }
    }

    /// Twice the dot product of two vectors. On a hex map the axes are 60
    /// degrees apart, which adds half of each cross term, so twice it is whole.
    fn dot(&self, u: (i128, i128), v: (i128, i128)) -> i128 {
        let flat =
            u.0.saturating_mul(v.0)
                .saturating_add(u.1.saturating_mul(v.1));
        let doubled = flat.saturating_mul(2);
        match self.grid {
            Grid::Hex { .. } => doubled
                .saturating_add(u.0.saturating_mul(v.1))
                .saturating_add(u.1.saturating_mul(v.0)),
            _ => doubled,
        }
    }

    fn in_square(&self, v: (i128, i128), side: i128) -> bool {
        match self.grid {
            Grid::Hex { orientation, .. } => {
                // Twice the distance along the axis which is lined up with
                // the cells, and across it, whose length has a root of 3.
                let (along, other) = match orientation {
                    Orientation::Pointy => (v.0, v.1),
                    Orientation::Flat => (v.1, v.0),
                };
                let twice = along.saturating_mul(2).saturating_add(other);
                side >= 0 && twice.abs() <= side && square(other).saturating_mul(3) <= square(side)
            }
            _ => v.0.saturating_mul(2).abs() <= side && v.1.saturating_mul(2).abs() <= side,
        }
    }

    /// `v` lies on the line along `d`, within half `width` of it. With `D`
    /// and `P` the doubled dots of `d` with itself and with `v`, and `N` of
    /// `v`, its distance `h` from the line has `h^2 = (N - P^2 / D) / 2`.
    fn on_line(&self, v: (i128, i128), d: (i128, i128), width: i128) -> bool {
        if width < 0 {
            return false;
        }
        let n = self.dot(v, v).unsigned_abs();
        let length = self.dot(d, d);
        let along = self.dot(v, d);
        let wide_enough = n.saturating_mul(2) <= square(width);
        if length == 0 {
            return wide_enough;
        }
        if along < 0 || along > length {
            return false;
        }
        let rest = n.saturating_mul(2).saturating_sub(square(width));
        wide_enough || product_le(rest, length.unsigned_abs(), square(along), 2)
    }

    /// `v` lies in the cone along `d`: not past `length` along it, and at
    /// most half of `spread` times that from its middle. Each is a comparison
    /// of squares, as in `on_line`.
    fn in_cone(&self, v: (i128, i128), d: (i128, i128), length: Decimal, spread: Decimal) -> bool {
        // A spread of 1 is 1000 here, whose square goes with a scale of 10^6.
        const SCALE: u128 = 4_000_000;
        let limit = length.thousandths();
        if limit < 0 || spread < Decimal::ZERO {
            return false;
        }
        if v == (0, 0) {
            return true;
        }
        let run = self.dot(d, d);
        let along = self.dot(v, d);
        if run == 0 || along <= 0 {
            return false;
        }
        let run = run.unsigned_abs();
        let reach = square(i128::from(limit)).saturating_mul(2);
        let n = self.dot(v, v).unsigned_abs();
        let spread = square(i128::from(spread.thousandths())).saturating_add(SCALE);
        product_le(square(along), 1, reach, run)
            && product_le(n.saturating_mul(SCALE), run, spread, square(along))
    }
}

/// Points and cells as a client sends and reads them (see Numbers in
/// docs/API.md): a point is `{"x": "3", "y": "4"}`, of a game's values as
/// text, and may gain fields, so it is an object, never a pair. Each also
/// reads the pair it was written as before, `["3", "4"]` or `[3, 4]`, as
/// worlds kept points so.
pub mod api {
    use serde::de::{self, IgnoredAny, MapAccess, SeqAccess, Visitor};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::{HexEdge, Point};
    use crate::decimal::Decimal;

    const A_POINT: &str = "a point, such as {\"x\": \"3\", \"y\": \"4\"}";

    struct PointVisitor;

    impl<'de> Visitor<'de> for PointVisitor {
        type Value = Point;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str(A_POINT)
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Point, A::Error> {
            let x: Decimal = seq
                .next_element()?
                .ok_or_else(|| de::Error::invalid_length(0, &self))?;
            let y: Decimal = seq
                .next_element()?
                .ok_or_else(|| de::Error::invalid_length(1, &self))?;
            if seq.next_element::<IgnoredAny>()?.is_some() {
                return Err(de::Error::invalid_length(3, &self));
            }
            Ok(Point::new(x, y))
        }

        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Point, A::Error> {
            Point::deserialize(de::value::MapAccessDeserializer::new(map))
        }
    }

    /// A point, for `#[serde(with = "...")]`.
    pub mod point {
        use super::*;

        pub fn serialize<S: Serializer>(p: &Point, serializer: S) -> Result<S::Ok, S::Error> {
            p.serialize(serializer)
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Point, D::Error> {
            deserializer.deserialize_any(PointVisitor)
        }
    }

    /// A list of points, such as a route, for `#[serde(with = "...")]`.
    pub mod points {
        use super::*;

        #[derive(Deserialize)]
        struct One(#[serde(with = "super::point")] Point);

        pub fn serialize<S: Serializer>(
            points: &[Point],
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            points.serialize(serializer)
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Vec<Point>, D::Error> {
            Ok(Vec::<One>::deserialize(deserializer)?
                .into_iter()
                .map(|One(p)| p)
                .collect())
        }
    }

    /// A point a client sends: an object, `{"x": "3", "y": "4"}`, and only
    /// so, as requests are held to one form, where what is stored also
    /// reads the pair a point was kept as (see Requests in docs/API.md).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Sent(pub Point);

    struct ObjectOnly;

    impl<'de> Visitor<'de> for ObjectOnly {
        type Value = Point;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str(A_POINT)
        }

        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Point, A::Error> {
            Point::deserialize(de::value::MapAccessDeserializer::new(map))
        }
    }

    impl<'de> Deserialize<'de> for Sent {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            deserializer.deserialize_map(ObjectOnly).map(Sent)
        }
    }

    /// A point in the API's form, for `#[serde(with = "...")]`: written as
    /// an object, and read as one only, as `Sent` is.
    pub mod sent_point {
        use super::*;

        pub fn serialize<S: Serializer>(p: &Point, serializer: S) -> Result<S::Ok, S::Error> {
            p.serialize(serializer)
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Point, D::Error> {
            Sent::deserialize(deserializer).map(|Sent(p)| p)
        }
    }

    /// A point which may be left out, as `sent_point` when it is not.
    pub mod sent_point_if_any {
        use super::*;

        pub fn serialize<S: Serializer>(
            p: &Option<Point>,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            p.serialize(serializer)
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Option<Point>, D::Error> {
            Ok(Option::<Sent>::deserialize(deserializer)?.map(|Sent(p)| p))
        }
    }

    /// A list of points in the API's form, such as a route, as `sent_point`.
    pub mod sent_points {
        use super::*;

        pub fn serialize<S: Serializer>(
            points: &[Point],
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            points.serialize(serializer)
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Vec<Point>, D::Error> {
            Ok(Vec::<Sent>::deserialize(deserializer)?
                .into_iter()
                .map(|Sent(p)| p)
                .collect())
        }
    }

    /// A side of a hex cell a client sends, as an object only, as `Sent`
    /// is a point.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct SentEdge(pub HexEdge);

    impl<'de> Deserialize<'de> for SentEdge {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            struct SideOnly;

            impl<'de> Visitor<'de> for SideOnly {
                type Value = SentEdge;

                fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    f.write_str(
                        "a side of a hex cell, such as {\"cell\": {\"x\": \"3\", \"y\": \"4\"}, \"side\": 2}",
                    )
                }

                fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<SentEdge, A::Error> {
                    let Side { cell, side } =
                        Side::deserialize(de::value::MapAccessDeserializer::new(map))?;
                    Ok(SentEdge(HexEdge {
                        q: cell.0,
                        r: cell.1,
                        side,
                    }))
                }
            }

            deserializer.deserialize_map(SideOnly)
        }
    }

    /// A cell, a point on whole numbers.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Cell(pub i64, pub i64);

    impl Serialize for Cell {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            match Point::whole(self.0, self.1) {
                Some(p) => p.serialize(serializer),
                None => Err(serde::ser::Error::custom("a cell too far out to write")),
            }
        }
    }

    impl<'de> Deserialize<'de> for Cell {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            let Sent(p) = Sent::deserialize(deserializer)?;
            match (p.x.to_int(), p.y.to_int()) {
                (Some(x), Some(y)) => Ok(Cell(x, y)),
                _ => Err(de::Error::custom(
                    "a cell is a point on whole numbers, such as {\"x\": \"3\", \"y\": \"4\"}",
                )),
            }
        }
    }

    /// One side of a hex cell: `{"cell": {"x": "3", "y": "4"}, "side": 2}`,
    /// the cell's axial `q` and `r` as a point. Also reads `[3, 4, 2]`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Edge(pub HexEdge);

    #[derive(Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Side {
        cell: Cell,
        side: u8,
    }

    impl Serialize for Edge {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            Side {
                cell: Cell(self.0.q, self.0.r),
                side: self.0.side,
            }
            .serialize(serializer)
        }
    }

    impl<'de> Deserialize<'de> for Edge {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            struct EdgeVisitor;

            impl<'de> Visitor<'de> for EdgeVisitor {
                type Value = Edge;

                fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    f.write_str(
                        "a side of a hex cell, such as {\"cell\": {\"x\": \"3\", \"y\": \"4\"}, \"side\": 2}",
                    )
                }

                fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Edge, A::Error> {
                    let mut next = |at| {
                        seq.next_element::<i64>()?
                            .ok_or_else(|| de::Error::invalid_length(at, &self))
                    };
                    let (q, r, side) = (next(0)?, next(1)?, next(2)?);
                    let side = u8::try_from(side)
                        .map_err(|_| de::Error::custom("a side is from 0 to 5"))?;
                    Ok(Edge(HexEdge { q, r, side }))
                }

                fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Edge, A::Error> {
                    let Side { cell, side } =
                        Side::deserialize(de::value::MapAccessDeserializer::new(map))?;
                    Ok(Edge(HexEdge {
                        q: cell.0,
                        r: cell.1,
                        side,
                    }))
                }
            }

            deserializer.deserialize_any(EdgeVisitor)
        }
    }
}
