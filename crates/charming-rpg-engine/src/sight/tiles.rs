//! How walls cover cells, and the tiles fog is sent in.

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::{Grid, Point, WallLine, hex_neighbours};
use charming_rpg_dsl::model::WallDef;

use super::{Board, CellSet};

/// The pieces of a wall's line, each with the cells it borders, so that only
/// what borders a known cell is sent.
pub(crate) fn pieces(board: &Board, line: &WallLine) -> Vec<(WallLine, Vec<Point>)> {
    let grid = &board.grid;
    match line {
        WallLine::Edges(edges) => edges
            .iter()
            .map(|e| {
                let one = WallLine::Edges(vec![*e]);
                let side = usize::from(e.side) % 6;
                let (dq, dr) = hex_neighbours(0, 0)[side];
                let next = Point::whole(e.q + dq, e.r + dr);
                let cells = Point::whole(e.q, e.r).into_iter().chain(next).collect();
                (one, cells)
            })
            .collect(),
        WallLine::Points(points) => points
            .windows(2)
            .flat_map(|ends| match grid {
                Grid::Measured { .. } => measured_pieces(board, ends[0], ends[1]),
                _ => square_pieces(ends[0], ends[1]),
            })
            .collect(),
    }
}

/// A stretch of a wall on a measured map, cut into lengths of about a `step`,
/// each with the cells along it and beside those, so a viewer is told it only
/// as far as they know.
fn measured_pieces(board: &Board, a: Point, b: Point) -> Vec<(WallLine, Vec<Point>)> {
    let Grid::Measured { step, .. } = board.grid else {
        return vec![(WallLine::Points(vec![a, b]), Vec::new())];
    };
    let step = step.thousandths().max(1);
    let (from, to) = (
        (a.x.thousandths(), a.y.thousandths()),
        (b.x.thousandths(), b.y.thousandths()),
    );
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let count = ((dx.abs().max(dy.abs()) + step - 1) / step).max(1);
    // In halves, so a length also looks from its middle.
    let along = |half: i64| {
        let at = |start: i64, by: i64| Decimal::from_thousandths(start + by * half / (count * 2));
        Point::new(at(from.0, dx), at(from.1, dy))
    };
    (0..count)
        .map(|n| {
            let mut cells = Vec::new();
            for spot in [along(2 * n), along(2 * n + 1), along(2 * n + 2)] {
                for (i, j) in [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let beside =
                        |d: Decimal, k: i64| Decimal::from_thousandths(d.thousandths() + k * step);
                    cells.push(Point::new(beside(spot.x, i), beside(spot.y, j)));
                }
            }
            let end = if n + 1 == count { b } else { along(2 * n + 2) };
            let start = if n == 0 { a } else { along(2 * n) };
            (WallLine::Points(vec![start, end]), cells)
        })
        .collect()
}

/// A stretch of a wall on a square map, cut at each whole step along it.
fn square_pieces(a: Point, b: Point) -> Vec<(WallLine, Vec<Point>)> {
    let whole = |p: Point| Some((p.x.to_int()?, p.y.to_int()?));
    let (Some((ax, ay)), Some((bx, by))) = (whole(a), whole(b)) else {
        return vec![(WallLine::Points(vec![a, b]), Vec::new())];
    };
    let (dx, dy) = (bx - ax, by - ay);
    let mut parts = gcd(dx.abs(), dy.abs());
    if parts == 0 {
        parts = 1;
    }
    let (sx, sy) = (dx / parts, dy / parts);
    if sx.abs() > 1 || sy.abs() > 1 {
        return slanted_pieces((ax, ay), (dx, dy), sx.abs().max(sy.abs()) * parts, (a, b));
    }
    (0..parts)
        .filter_map(|n| {
            let from = Point::whole(ax + sx * n, ay + sy * n)?;
            let to = Point::whole(ax + sx * (n + 1), ay + sy * (n + 1))?;
            // Twice the middle, so that a half can be told from a whole.
            let (mx, my) = (2 * ax + sx * (2 * n + 1), 2 * ay + sy * (2 * n + 1));
            let sides = |m: i64| {
                if m.rem_euclid(2) == 0 {
                    vec![m / 2 - 1, m / 2]
                } else {
                    vec![m.div_euclid(2)]
                }
            };
            let mut cells = Vec::new();
            for x in sides(mx) {
                for y in sides(my) {
                    cells.extend(Point::whole(x, y));
                }
            }
            Some((WallLine::Points(vec![from, to]), cells))
        })
        .collect()
}

/// A stretch which crosses cells at a slant, cut at each cell along its longer
/// side, or a whole stretch of it could border a cell known. A corner in the
/// middle of a cell is to the nearest thousandth, which is all a client needs
/// of it, and no route depends on.
fn slanted_pieces(
    (ax, ay): (i64, i64),
    (dx, dy): (i64, i64),
    count: i64,
    (a, b): (Point, Point),
) -> Vec<(WallLine, Vec<Point>)> {
    // In thousandths, each half of a piece along.
    let along = |half: i64| {
        (
            ax * 1000 + dx * 1000 * half / (count * 2),
            ay * 1000 + dy * 1000 * half / (count * 2),
        )
    };
    let cell = |n: i64| n.div_euclid(1000);
    (0..count)
        .map(|n| {
            let mut cells = Vec::new();
            for (x, y) in [along(2 * n), along(2 * n + 1), along(2 * n + 2)] {
                // A point on the line between two cells is beside both.
                for cx in [cell(x), cell(x - 1)] {
                    for cy in [cell(y), cell(y - 1)] {
                        cells.extend(Point::whole(cx, cy));
                    }
                }
            }
            let at = |(x, y): (i64, i64)| {
                Point::new(Decimal::from_thousandths(x), Decimal::from_thousandths(y))
            };
            let start = if n == 0 { a } else { at(along(2 * n)) };
            let end = if n + 1 == count {
                b
            } else {
                at(along(2 * n + 2))
            };
            (WallLine::Points(vec![start, end]), cells)
        })
        .collect()
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// Whether anything of a line borders a cell in `known`.
pub(crate) fn borders(board: &Board, line: &WallLine, known: &CellSet) -> bool {
    pieces(board, line).iter().any(|(_, cells)| {
        cells
            .iter()
            .any(|c| board.number(*c).is_some_and(|i| known.contains(i)))
    })
}

/// The parts of a wall which border a known cell, as one wall for each run of
/// them, so that nothing says how far it goes on.
pub(crate) fn known_parts(board: &Board, wall: &WallDef, known: &CellSet) -> Vec<WallDef> {
    let mut out: Vec<WallDef> = Vec::new();
    let mut open = false;
    for (piece, cells) in pieces(board, &wall.line) {
        if !cells
            .iter()
            .any(|c| board.number(*c).is_some_and(|i| known.contains(i)))
        {
            open = false;
            continue;
        }
        let joined =
            out.last_mut()
                .filter(|_| open)
                .is_some_and(|last| match (&mut last.line, &piece) {
                    (WallLine::Points(have), WallLine::Points(next))
                        if have.last() == next.first() =>
                    {
                        have.extend(next.iter().skip(1));
                        true
                    }
                    (WallLine::Edges(have), WallLine::Edges(next)) => {
                        have.extend(next.iter().copied());
                        true
                    }
                    _ => false,
                });
        if !joined {
            out.push(WallDef {
                id: wall.id,
                line: piece,
                stops: wall.stops.clone(),
                look: wall.look.clone(),
                span: None,
            });
        }
        open = true;
    }
    out
}

/// How many cells a side of a tile of a picture is. Small, as a tile shows
/// what is on all its cells (see Pictures on layers in docs/server/api-server.md).
pub const TILE_CELLS: u32 = 2;

/// How a map's pictures are cut: tiles across and down.
pub fn tiling(grid: &Grid) -> (u32, u32) {
    let (across, down) = match *grid {
        Grid::Square { columns, rows, .. } | Grid::Hex { columns, rows, .. } => (columns, rows),
        Grid::Measured { .. } => grid.cells_across().map_or((1, 1), |(a, d)| {
            (u32::try_from(a).unwrap_or(1), u32::try_from(d).unwrap_or(1))
        }),
    };
    (across.div_ceil(TILE_CELLS), down.div_ceil(TILE_CELLS))
}

/// Where a cell is on the picture: its box, and the size of the whole, all in
/// one whole unit, so no floating point comes near this. A hex's box runs
/// past its neighbours', as its corners do.
fn cell_box(grid: &Grid, cell: Point) -> Option<[i64; 6]> {
    let whole = |d: Decimal| d.to_int();
    Some(match *grid {
        Grid::Square { columns, rows, .. } => {
            let (c, r) = (whole(cell.x)?, whole(cell.y)?);
            [c, r, c + 1, r + 1, i64::from(columns), i64::from(rows)]
        }
        Grid::Hex {
            columns,
            rows,
            orientation,
            ..
        } => {
            let (q, r) = (whole(cell.x)?, whole(cell.y)?);
            let (cols, rows) = (i64::from(columns), i64::from(rows));
            // In quarters of a cell's width along, and halves of its height
            // across, as cells overlap along and are staggered across.
            let wide = 3 * cols + 1;
            let high = 2 * rows + i64::from(cols > 1);
            let high_pointy = 2 * cols + i64::from(rows > 1);
            let wide_pointy = 3 * rows + 1;
            match orientation {
                charming_rpg_dsl::geometry::Orientation::Flat => {
                    let (c, row) = (q, r + (q - (q & 1)) / 2);
                    let y = 2 * row + (c & 1);
                    [3 * c, y, 3 * c + 4, y + 2, wide, high]
                }
                charming_rpg_dsl::geometry::Orientation::Pointy => {
                    let (c, row) = (q + (r - (r & 1)) / 2, r);
                    let x = 2 * c + (row & 1);
                    [x, 3 * row, x + 2, 3 * row + 4, high_pointy, wide_pointy]
                }
            }
        }
        Grid::Measured {
            width,
            height,
            step,
        } => {
            let half = step.thousandths() / 2;
            let (x, y) = (cell.x.thousandths(), cell.y.thousandths());
            [
                x - half,
                y - half,
                x + half,
                y + half,
                width.thousandths(),
                height.thousandths(),
            ]
        }
    })
}

/// The tiles a set of cells touches, as a set of their numbers.
pub fn tiles_of(board: &Board, cells: &CellSet) -> CellSet {
    let (across, down) = tiling(&board.grid);
    let size = usize::try_from(u64::from(across) * u64::from(down)).unwrap_or(0);
    let mut tiles = CellSet::empty(size);
    for cell in cells.iter().filter_map(|i| board.cells.get(i)) {
        let Some([x0, y0, x1, y1, wide, high]) = cell_box(&board.grid, *cell) else {
            continue;
        };
        let (across, down) = (i64::from(across), i64::from(down));
        let first = |n: i64, of: i64, by: i64| (n * by).div_euclid(of.max(1)).clamp(0, by - 1);
        let last = |n: i64, of: i64, by: i64| ((n * by - 1).div_euclid(of.max(1))).clamp(0, by - 1);
        for y in first(y0, high, down)..=last(y1, high, down) {
            for x in first(x0, wide, across)..=last(x1, wide, across) {
                if let Ok(number) = usize::try_from(y * across + x) {
                    tiles.insert(number);
                }
            }
        }
    }
    tiles
}
