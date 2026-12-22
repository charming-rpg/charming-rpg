//! The cells of a map, and the lines between them which walls block.

use std::collections::{BTreeMap, BTreeSet};

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::{
    Grid, Lattice, Measure, Point, Segment, Token, blocked, crosses, touches,
};

use crate::maps::lattice_cell;

/// Cells as runs of their numbers in `Grid::cells`, each a start and a length,
/// as a large map would be many thousands of points.
pub type Runs = Vec<(u32, u32)>;

/// A set of a map's cells, by their numbers in `Grid::cells`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellSet {
    bits: Vec<u64>,
    size: usize,
}

impl CellSet {
    pub fn empty(size: usize) -> Self {
        CellSet {
            bits: vec![0; size.div_ceil(64)],
            size,
        }
    }

    pub fn all(size: usize) -> Self {
        let mut set = CellSet::empty(size);
        (0..size).for_each(|i| set.insert(i));
        set
    }

    pub fn insert(&mut self, i: usize) {
        if let Some(word) = self.bits.get_mut(i / 64) {
            *word |= 1 << (i % 64);
        }
    }

    pub fn remove(&mut self, i: usize) {
        if let Some(word) = self.bits.get_mut(i / 64) {
            *word &= !(1 << (i % 64));
        }
    }

    pub fn contains(&self, i: usize) -> bool {
        self.bits
            .get(i / 64)
            .is_some_and(|w| w >> (i % 64) & 1 == 1)
    }

    pub fn union(&mut self, other: &CellSet) {
        for (a, b) in self.bits.iter_mut().zip(&other.bits) {
            *a |= b;
        }
    }

    pub fn intersect(&mut self, other: &CellSet) {
        for (a, b) in self.bits.iter_mut().zip(&other.bits) {
            *a &= b;
        }
    }

    pub fn remove_all(&mut self, other: &CellSet) {
        for (a, b) in self.bits.iter_mut().zip(&other.bits) {
            *a &= !b;
        }
    }

    pub fn is_empty(&self) -> bool {
        self.bits.iter().all(|w| *w == 0)
    }

    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.bits.iter().enumerate().flat_map(|(w, word)| {
            let mut left = *word;
            std::iter::from_fn(move || {
                (left != 0).then(|| {
                    let bit = left.trailing_zeros() as usize;
                    left &= left - 1;
                    w * 64 + bit
                })
            })
        })
    }

    pub fn runs(&self) -> Runs {
        let mut runs: Runs = Vec::new();
        for i in self.iter() {
            let Ok(i) = u32::try_from(i) else {
                continue;
            };
            match runs.last_mut() {
                Some((start, length)) if *start + *length == i => *length += 1,
                _ => runs.push((i, 1)),
            }
        }
        runs
    }

    pub fn from_runs(size: usize, runs: &[(u32, u32)]) -> Self {
        let mut set = CellSet::empty(size);
        for (start, length) in runs {
            let (Ok(start), Ok(length)) = (usize::try_from(*start), usize::try_from(*length))
            else {
                continue;
            };
            let end = start.saturating_add(length).min(size);
            let mut i = start;
            while i < end {
                // A whole word at once, where the run covers one.
                if i % 64 == 0 && end - i >= 64 {
                    set.bits[i / 64] = u64::MAX;
                    i += 64;
                } else {
                    set.insert(i);
                    i += 1;
                }
            }
        }
        set
    }
}

/// A map's cells, with where each one's middle is.
#[derive(Debug, Clone, PartialEq)]
pub struct Board {
    pub grid: Grid,
    pub cells: Vec<Point>,
    centres: Vec<Lattice>,
    numbers: BTreeMap<Point, usize>,
}

impl Board {
    pub fn of(grid: Grid) -> Self {
        let cells = grid.cells();
        let centres = cells.iter().filter_map(|c| grid.centre(*c)).collect();
        let numbers = cells.iter().enumerate().map(|(i, c)| (*c, i)).collect();
        Board {
            grid,
            cells,
            centres,
            numbers,
        }
    }

    pub fn size(&self) -> usize {
        self.cells.len()
    }

    /// The number of the cell a point is in.
    pub fn number(&self, p: Point) -> Option<usize> {
        self.numbers.get(&lattice_cell(self.grid, p)).copied()
    }

    pub fn set_of(&self, points: impl IntoIterator<Item = Point>) -> CellSet {
        let mut set = CellSet::empty(self.size());
        for p in points {
            if let Some(i) = self.number(p) {
                set.insert(i);
            }
        }
        set
    }

    pub fn points(&self, set: &CellSet) -> BTreeSet<Point> {
        set.iter()
            .filter_map(|i| self.cells.get(i).copied())
            .collect()
    }

    /// The cells a token is on: its footprint, or on a measured map the cell
    /// of the hidden lattice it stands in.
    pub fn under(&self, token: Token) -> Vec<usize> {
        self.grid
            .footprint(token)
            .into_iter()
            .filter_map(|c| self.number(c))
            .collect()
    }

    /// Corners of a box nothing within `range` of a token can be outside, so
    /// that most of a large map costs one comparison. No distance on any kind
    /// of map is less than the steps along either of its coordinates.
    fn box_around(&self, token: Token, range: Decimal) -> (Point, Point) {
        let (whole, scale) = match self.grid {
            Grid::Measured { .. } => (false, 1000),
            grid => (true, grid.scale().thousandths().max(1)),
        };
        let units = range.thousandths().saturating_mul(1000) / scale;
        let margin = token.size.thousandths().abs().saturating_add(2000);
        let reach = if whole { units } else { range.thousandths() }.saturating_add(margin);
        let at =
            |d: Decimal, by: i64| Decimal::from_thousandths(d.thousandths().saturating_add(by));
        (
            Point::new(at(token.at.x, -reach), at(token.at.y, -reach)),
            Point::new(at(token.at.x, reach), at(token.at.y, reach)),
        )
    }

    fn centres_under(&self, token: Token) -> Vec<Lattice> {
        // On a measured map a line starts where the token really stands.
        let cells = self.grid.footprint(token);
        cells.iter().filter_map(|c| self.grid.centre(*c)).collect()
    }
}

/// How wide a bucket of `Lines` is, in cells.
const BUCKET_CELLS: i64 = 8;

/// The walls which stop one thing, by where they are, so that a line of any
/// length looks only at those along it, from its start, and a line stopped
/// early costs little (see Speed in docs/engine/maps.md).
#[derive(Debug, PartialEq)]
pub struct Lines {
    pub walls: Vec<Segment>,
    /// The width of a bucket, on the map's lattice.
    size: i64,
    origin: Lattice,
    across: i64,
    down: i64,
    buckets: Vec<Vec<u32>>,
}

fn floor_div(a: i128, b: i128) -> i128 {
    a.div_euclid(b)
}

impl Lines {
    pub fn new(board: &Board, walls: Vec<Segment>) -> Self {
        let step = match board.grid {
            Grid::Measured { step, .. } => step.thousandths(),
            _ => {
                let at = |x| Point::whole(x, 0).and_then(|p| board.grid.centre(p));
                at(0)
                    .zip(at(1))
                    .map_or(1000, |(a, b)| (b.x - a.x).abs().max((b.y - a.y).abs()))
            }
        };
        let size = step.max(1).saturating_mul(BUCKET_CELLS);
        let ends = walls.iter().flat_map(|w| [w.from, w.to]);
        let spots: Vec<Lattice> = ends.chain(board.centres.iter().copied()).collect();
        let least = |f: fn(&Lattice) -> i64| spots.iter().map(f).min().unwrap_or(0);
        let most = |f: fn(&Lattice) -> i64| spots.iter().map(f).max().unwrap_or(0);
        let origin = Lattice {
            x: least(|p| p.x).saturating_sub(size),
            y: least(|p| p.y).saturating_sub(size),
        };
        let across = (most(|p| p.x) - origin.x) / size + 2;
        let down = (most(|p| p.y) - origin.y) / size + 2;
        let count = usize::try_from(across.saturating_mul(down)).unwrap_or(0);
        let mut lines = Lines {
            walls,
            size,
            origin,
            across,
            down,
            buckets: vec![Vec::new(); count],
        };
        for i in 0..lines.walls.len() {
            let wall = lines.walls[i];
            let number = u32::try_from(i).unwrap_or(u32::MAX);
            let mut cells = Vec::new();
            lines.along(wall, |bucket| {
                cells.push(bucket);
                false
            });
            for bucket in cells {
                lines.buckets[bucket].push(number);
            }
        }
        lines
    }

    fn bucket(&self, x: i64, y: i64) -> Option<usize> {
        let in_range = (0..self.across).contains(&x) && (0..self.down).contains(&y);
        in_range
            .then(|| usize::try_from(y * self.across + x).ok())
            .flatten()
    }

    /// Calls `visit` with each bucket a line can be in, from its start, until
    /// it says stop. Two lines which meet are both in the bucket they meet
    /// in, as each slice takes in its far edge and a little to each side.
    fn along(&self, line: Segment, mut visit: impl FnMut(usize) -> bool) -> bool {
        let (ax, ay) = (line.from.x - self.origin.x, line.from.y - self.origin.y);
        let (bx, by) = (line.to.x - self.origin.x, line.to.y - self.origin.y);
        let wide = (bx - ax).abs() >= (by - ay).abs();
        let (from_major, from_minor, to_major, to_minor) = if wide {
            (ax, ay, bx, by)
        } else {
            (ay, ax, by, bx)
        };
        let size = self.size;
        let (first, last) = (from_major.div_euclid(size), to_major.div_euclid(size));
        let step = if last >= first { 1 } else { -1 };
        let spread = i128::from(to_major - from_major);
        let rise = i128::from(to_minor - from_minor);
        let minor_at = |major: i64| {
            if spread == 0 {
                return (from_minor.min(to_minor), from_minor.max(to_minor));
            }
            let across = rise * i128::from(major - from_major);
            let low = floor_div(across, spread);
            let low = i64::try_from(low).unwrap_or(0) + from_minor;
            (low - 1, low + 2)
        };
        let mut slice = first;
        loop {
            let (low, high) = (slice * size, (slice + 1) * size);
            let low = low.clamp(from_major.min(to_major), from_major.max(to_major));
            let high = high.clamp(from_major.min(to_major), from_major.max(to_major));
            let (a0, a1) = minor_at(low);
            let (b0, b1) = minor_at(high);
            let start = a0.min(b0).div_euclid(size);
            let end = a1.max(b1).div_euclid(size);
            let (start, end, reverse) = if from_minor <= to_minor {
                (start, end, false)
            } else {
                (start, end, true)
            };
            let count = end - start;
            for n in 0..=count {
                let minor = if reverse { end - n } else { start + n };
                let (x, y) = if wide { (slice, minor) } else { (minor, slice) };
                if let Some(bucket) = self.bucket(x, y)
                    && visit(bucket)
                {
                    return true;
                }
            }
            if slice == last {
                return false;
            }
            slice += step;
        }
    }

    /// Whether these walls change anything for a line clear of the others,
    /// `all` being those and these. Only a line touching the end of one of
    /// these needs the rule for corners, which can take in both.
    fn stops_past(&self, line: Segment, all: &Lines) -> bool {
        let mut touched = false;
        let crossed = self.along(line, |bucket| {
            self.buckets[bucket].iter().any(|i| {
                let wall = self.walls[*i as usize];
                touched = touched || touches(line, wall);
                crosses(line, wall)
            })
        });
        crossed || (touched && all.blocked(line))
    }

    /// Whether walls stop a line, as `blocked` says of them all.
    pub fn blocked(&self, line: Segment) -> bool {
        let mut touching = Vec::new();
        let crossed = self.along(line, |bucket| {
            self.buckets[bucket].iter().any(|i| {
                let wall = self.walls[*i as usize];
                let crossed = crosses(line, wall);
                if !crossed && touches(line, wall) {
                    touching.push(wall);
                }
                crossed
            })
        });
        crossed || (!touching.is_empty() && blocked(line, &touching))
    }
}

/// Whether a cell is in `range` of a token, with the box around the token to
/// rule most cells out cheaply.
fn in_range(
    measure: &Measure,
    token: Token,
    cell: Point,
    range: Option<Decimal>,
    box_of: Option<(Point, Point)>,
) -> bool {
    let Some(range) = range else {
        return true;
    };
    let outside = box_of.is_some_and(|(low, high)| {
        cell.x < low.x || cell.x > high.x || cell.y < low.y || cell.y > high.y
    });
    let there = Token::grounded(cell, Decimal::ZERO);
    !outside && measure.tokens_within(token, there, range).unwrap_or(false)
}

/// Every cell a token has a clear line to, in `range` of it.
pub(super) fn lines_from(
    board: &Board,
    measure: &Measure,
    walls: &Lines,
    token: Token,
    range: Option<Decimal>,
) -> CellSet {
    let starts = board.centres_under(token);
    let mut set = CellSet::empty(board.size());
    let box_of = range.map(|r| board.box_around(token, r));
    for (i, cell) in board.cells.iter().enumerate() {
        if !in_range(measure, token, *cell, range, box_of) {
            continue;
        }
        let Some(to) = board.centres.get(i) else {
            continue;
        };
        if starts.iter().any(|from| {
            let line = Segment {
                from: *from,
                to: *to,
            };
            !walls.blocked(line)
        }) {
            set.insert(i);
        }
    }
    set
}

/// Every cell a token has a clear line to, worked out from the walls all
/// senses share and those of one sense, as sight does (see `narrowed`). It is
/// public so a test can hold it to `lines_from`, which looks at them together.
pub fn by_shared_walls(
    board: &Board,
    measure: &Measure,
    (shared, extra): (Vec<Segment>, Vec<Segment>),
    token: Token,
) -> (CellSet, CellSet) {
    let all: Vec<Segment> = shared.iter().chain(&extra).copied().collect();
    let all = Lines::new(board, all);
    let base = lines_from(board, measure, &Lines::new(board, shared), token, None);
    let extra = Lines::new(board, extra);
    let quick = narrowed(board, measure, (&extra, &all), &base, token, None);
    (quick, lines_from(board, measure, &all, token, None))
}

/// What `lines_from` gives for `token`, from what is clear of the walls shared
/// by all senses, leaving out what `extra` stops and what is out of `range`.
pub(super) fn narrowed(
    board: &Board,
    measure: &Measure,
    walls: (&Lines, &Lines),
    base: &CellSet,
    token: Token,
    range: Option<Decimal>,
) -> CellSet {
    let (extra, all) = walls;
    let starts = board.centres_under(token);
    let box_of = range.map(|r| board.box_around(token, r));
    let mut set = CellSet::empty(board.size());
    for i in base.iter() {
        let (Some(cell), Some(to)) = (board.cells.get(i), board.centres.get(i)) else {
            continue;
        };
        if !in_range(measure, token, *cell, range, box_of) {
            continue;
        }
        // With one start, `base` already says it is clear of the others.
        let alone = starts.len() == 1;
        let clear = extra.walls.is_empty()
            || starts.iter().any(|from| {
                let line = Segment {
                    from: *from,
                    to: *to,
                };
                !extra.stops_past(line, all) && (alone || !all.blocked(line))
            });
        if clear {
            set.insert(i);
        }
    }
    set
}
