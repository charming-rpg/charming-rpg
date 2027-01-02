//! Exact geometry, on its own (see Maps in docs/engine/maps.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::{
    Area, Grid, HexEdge, Lattice, Measure, Orientation, Point, Segment, Token, WallLine, blocked,
    crosses, cut, floor_sqrt, hex_centre, hex_corner, hex_edge, hex_neighbours, hex_steps,
    line_cells, round_sqrt, same_segment, steps_along,
};

fn d(text: &str) -> Decimal {
    Decimal::parse(text).unwrap()
}

fn p(x: i64, y: i64) -> Point {
    Point::whole(x, y).unwrap()
}

fn m(x: &str, y: &str) -> Point {
    Point::new(d(x), d(y))
}

fn token(at: Point, size: &str) -> Token {
    Token::grounded(at, d(size))
}

/// Up in the air: `height` above the ground.
fn up(at: Point, size: &str, height: &str) -> Token {
    Token {
        height: d(height),
        ..token(at, size)
    }
}

const SQUARE: Grid = Grid::Square {
    columns: 500,
    rows: 500,
    scale: Decimal::from_thousandths(5000),
};

fn hex(orientation: Orientation) -> Grid {
    Grid::Hex {
        columns: 40,
        rows: 40,
        scale: d("5"),
        orientation,
    }
}

fn measured() -> Grid {
    Grid::Measured {
        width: d("1000"),
        height: d("1000"),
        step: d("5"),
    }
}

fn on(grid: Grid) -> Measure<'static> {
    Measure {
        grid,
        diagonals: &[1],
    }
}

fn lat(x: i64, y: i64) -> Lattice {
    Lattice { x, y }
}

fn seg(a: (i64, i64), b: (i64, i64)) -> Segment {
    Segment {
        from: lat(a.0, a.1),
        to: lat(b.0, b.1),
    }
}

#[test]
fn the_square_root_is_whole_and_rounded_to_the_nearest() {
    for (n, floor, rounded) in [
        (0, 0, 0),
        (1, 1, 1),
        (2, 1, 1),
        (3, 1, 2),
        (6, 2, 2),
        (7, 2, 3),
        (12, 3, 3),
        (13, 3, 4),
        (25, 5, 5),
        (24, 4, 5),
        (9_999_999_999, 99_999, 100_000),
    ] {
        assert_eq!(floor_sqrt(n), floor, "{n}");
        assert_eq!(round_sqrt(n), rounded, "{n}");
    }
    let large = (1u128 << 64) - 1;
    assert_eq!(floor_sqrt(large * large), large);
    assert_eq!(floor_sqrt(u128::MAX), large);
    assert_eq!(round_sqrt(u128::MAX), large + 1);
}

#[test]
fn rounding_a_root_never_meets_a_half() {
    // The square of a half is a quarter past a whole number.
    for root in 0u128..2000 {
        let halfway = root * root + root;
        assert_eq!(round_sqrt(halfway), root, "just below {root}.5");
        assert_eq!(round_sqrt(halfway + 1), root + 1, "just above {root}.5");
    }
}

#[test]
fn distance_on_a_square_map_counts_diagonals_as_the_game_says() {
    let with = |diagonals: &'static [u64]| Measure {
        grid: SQUARE,
        diagonals,
    };
    for (diagonals, expected) in [
        (&[1][..], ["15", "15", "25", "0"]),
        (&[1, 2], ["15", "20", "30", "0"]),
        (&[2], ["15", "30", "35", "0"]),
    ] {
        let g = with(diagonals);
        assert_eq!(g.distance(p(0, 0), p(3, 0)), Some(d(expected[0])));
        assert_eq!(g.distance(p(3, 3), p(0, 0)), Some(d(expected[1])));
        assert_eq!(g.distance(p(0, 0), p(5, 2)), Some(d(expected[2])));
        assert_eq!(g.distance(p(4, 4), p(4, 4)), Some(d(expected[3])));
    }
    // Five diagonals of [1, 2] cost 1, 2, 1, 2, 1.
    assert_eq!(with(&[1, 2]).distance(p(0, 0), p(5, 5)), Some(d("35")));
    // No position, no distance.
    assert_eq!(on(SQUARE).distance(m("1.5", "0"), p(0, 0)), None);
}

#[test]
fn distance_on_a_hex_map_is_steps_times_scale() {
    let g = on(hex(Orientation::Flat));
    assert_eq!(g.distance(p(0, 0), p(2, 1)), Some(d("15")));
    assert_eq!(g.distance(p(0, 0), p(3, -1)), Some(d("15")));
    assert_eq!(g.distance(p(-2, 3), p(-2, 3)), Some(d("0")));
    assert_eq!(hex_steps((0, 0), (-3, 1)), 3);
    assert_eq!(hex_steps((1, 1), (-1, -1)), 4);
}

#[test]
fn distance_on_a_measured_map_is_the_straight_line_to_3_places() {
    let g = on(measured());
    assert_eq!(g.distance(p(0, 0), p(3, 4)), Some(d("5")));
    assert_eq!(g.distance(p(0, 0), p(1, 1)), Some(d("1.414")));
    assert_eq!(g.distance(p(0, 0), p(1, 2)), Some(d("2.236")));
    assert_eq!(g.distance(m("1.5", "0"), p(0, 0)), Some(d("1.5")));
    assert_eq!(g.distance(p(0, 0), m("0.001", "0.001")), Some(d("0.001")));
    assert_eq!(g.distance(p(0, 0), m("0.002", "0.002")), Some(d("0.003")));
}

#[test]
fn within_on_a_measured_map_compares_squares_without_rounding() {
    let g = on(measured());
    assert_eq!(g.within(p(0, 0), p(3, 4), d("5")), Some(true));
    assert_eq!(g.within(p(0, 0), p(3, 4), d("4.999")), Some(false));
    // The distance rounds to 1.414, which is less than the root of 2.
    assert_eq!(g.distance(p(0, 0), p(1, 1)), Some(d("1.414")));
    assert_eq!(g.within(p(0, 0), p(1, 1), d("1.414")), Some(false));
    assert_eq!(g.within(p(0, 0), p(1, 1), d("1.415")), Some(true));
    assert_eq!(g.within(p(0, 0), p(0, 0), d("-1")), Some(false));
}

#[test]
fn between_square_tokens_is_between_their_nearest_cells() {
    let g = on(SQUARE);
    let one = |at| token(at, "1");
    let two = |at| token(at, "2");
    let three = |at| token(at, "3");
    assert_eq!(g.between(one(p(0, 0)), one(p(3, 0))), Some(d("15")));
    assert_eq!(g.between(two(p(0, 0)), one(p(3, 0))), Some(d("10")));
    assert_eq!(g.between(one(p(3, 0)), two(p(0, 0))), Some(d("10")));
    assert_eq!(g.between(three(p(0, 0)), one(p(3, 0))), Some(d("5")));
    assert_eq!(g.between(three(p(1, 1)), one(p(2, 2))), Some(d("0")));
    assert_eq!(g.between(two(p(0, 0)), two(p(4, 4))), Some(d("15")));
    // The same as the nearest of all the pairs of cells.
    let (a, b) = (three(p(2, 5)), two(p(9, 1)));
    let nearest = SQUARE
        .footprint(a)
        .iter()
        .flat_map(|x| SQUARE.footprint(b).into_iter().map(move |y| (*x, y)))
        .map(|(x, y)| g.distance(x, y).unwrap())
        .min();
    assert_eq!(g.between(a, b), nearest);
}

#[test]
fn between_hex_tokens_is_between_their_nearest_cells() {
    let g = on(hex(Orientation::Pointy));
    let grid = g.grid;
    assert_eq!(grid.footprint(token(p(3, 3), "1")).len(), 1);
    assert_eq!(grid.footprint(token(p(3, 3), "2")).len(), 3);
    assert_eq!(grid.footprint(token(p(3, 3), "3")).len(), 7);
    assert_eq!(grid.footprint(token(p(3, 3), "4")).len(), 7);
    // Each cell of size 2 is next to the others, always the same way up.
    let cells = grid.footprint(token(p(3, 3), "2"));
    assert_eq!(cells, [p(3, 3), p(4, 3), p(3, 4)]);
    assert_eq!(g.distance(cells[1], cells[2]), Some(d("5")));

    assert_eq!(
        g.between(token(p(0, 0), "1"), token(p(4, 0), "1")),
        Some(d("20"))
    );
    assert_eq!(
        g.between(token(p(0, 0), "2"), token(p(4, 0), "1")),
        Some(d("15"))
    );
    assert_eq!(
        g.between(token(p(0, 0), "2"), token(p(4, 0), "3")),
        Some(d("10"))
    );
    assert_eq!(
        g.between(token(p(0, 0), "3"), token(p(4, 0), "3")),
        Some(d("10"))
    );
    assert_eq!(
        g.between(token(p(0, 0), "3"), token(p(1, 0), "1")),
        Some(d("0"))
    );
}

#[test]
fn between_measured_tokens_is_between_their_edges() {
    let g = on(measured());
    let at = |x, size| token(p(x, 0), size);
    assert_eq!(g.between(at(0, "2"), at(10, "4")), Some(d("7")));
    assert_eq!(g.between(at(0, "1"), at(10, "2")), Some(d("8.5")));
    assert_eq!(
        g.between(at(0, "20"), at(5, "4")),
        Some(d("0")),
        "at least 0"
    );
    // 5 less half a thousandth is a half, which goes away from zero.
    let thin = token(p(0, 0), "0.001");
    assert_eq!(g.between(thin, token(p(3, 4), "0")), Some(d("5")));
    // The root of 2, 1.41421, less the same, is 1.41371.
    assert_eq!(g.between(thin, token(p(1, 1), "0")), Some(d("1.414")));
    // Less two of them, for the odd thousandths to be even again.
    assert_eq!(g.between(thin, token(p(1, 1), "0.001")), Some(d("1.413")));
}

#[test]
fn tokens_are_adjacent_within_one_scale() {
    let g = on(SQUARE);
    assert_eq!(
        g.adjacent(token(p(0, 0), "1"), token(p(1, 1), "1")),
        Some(true)
    );
    assert_eq!(
        g.adjacent(token(p(0, 0), "1"), token(p(2, 0), "1")),
        Some(false)
    );
    let two = Measure {
        grid: SQUARE,
        diagonals: &[2],
    };
    assert_eq!(
        two.adjacent(token(p(0, 0), "1"), token(p(1, 1), "1")),
        Some(false),
        "a diagonal here is two steps"
    );
    let m = on(measured());
    assert_eq!(
        m.adjacent(token(p(0, 0), "2"), token(p(6, 0), "2")),
        Some(true),
        "4 between their edges, and a step of 5"
    );
    assert_eq!(
        m.tokens_within(token(p(0, 0), "2"), token(p(6, 0), "2"), d("3.999")),
        Some(false)
    );
    assert_eq!(
        m.tokens_within(token(p(0, 0), "20"), token(p(6, 0), "2"), d("0")),
        Some(true),
        "they overlap"
    );
}

#[test]
fn lines_cross_only_inside_both() {
    assert!(crosses(seg((0, 0), (10, 10)), seg((0, 10), (10, 0))));
    assert!(
        !crosses(seg((0, 0), (4, 4)), seg((0, 10), (10, 0))),
        "short"
    );
    assert!(
        !crosses(seg((0, 0), (10, 0)), seg((0, 5), (10, 5))),
        "parallel"
    );
    assert!(
        !crosses(seg((0, 0), (10, 0)), seg((5, 0), (5, 5))),
        "touching"
    );
    assert!(!crosses(seg((0, 0), (10, 0)), seg((2, 0), (8, 0))), "along");
}

#[test]
fn a_wall_blocks_what_crosses_it() {
    let line = seg((0, 0), (10, 0));
    assert!(blocked(line, &[seg((5, -5), (5, 5))]));
    assert!(!blocked(line, &[seg((5, 1), (5, 5))]), "it stops short");
    assert!(!blocked(line, &[]));
}

#[test]
fn touching_the_end_of_a_wall_does_not_block_unless_both_sides_are_walled() {
    let line = seg((0, 0), (10, 0));
    let up = seg((5, 0), (5, 5));
    let down = seg((5, 0), (5, -5));
    let up_left = seg((4, 5), (5, 0));
    assert!(!blocked(line, &[up]));
    assert!(!blocked(line, &[up, up_left]), "both on one side");
    assert!(blocked(line, &[up, down]), "a corner where two walls meet");
    assert!(blocked(line, &[down, up_left]));
    // A wall which ends on an end of the line is not in its way.
    assert!(!blocked(line, &[seg((0, 0), (0, 5)), seg((0, 0), (0, -5))]));
    assert!(!blocked(
        line,
        &[seg((10, 0), (10, 5)), seg((10, 0), (10, -5))]
    ));
    // Nor is one which the line runs along, or which it stops on.
    assert!(!blocked(line, &[seg((2, 0), (8, 0))]));
    assert!(!blocked(seg((0, 0), (5, 0)), &[seg((5, -5), (5, 5))]));
}

#[test]
fn a_hex_corner_is_at_thirds_of_its_neighbours() {
    for (i, (q, r)) in hex_neighbours(0, 0).into_iter().enumerate() {
        // Each corner is the middle of the cell and two next to each other.
        let (nq, nr) = hex_neighbours(0, 0)[(i + 1) % 6];
        assert_eq!(hex_corner(0, 0, i), lat(q + nq, r + nr), "corner {i}");
        assert_eq!(hex_steps((q, r), (nq, nr)), 1, "they touch");
    }
    assert_eq!(hex_centre(2, -1), lat(6, -3));
    // Three cells meet at each corner, whichever of them it is worked from.
    assert_eq!(hex_corner(0, 0, 0), hex_corner(1, 0, 2));
    assert_eq!(hex_corner(0, 0, 0), hex_corner(0, 1, 4));
}

#[test]
fn a_hex_side_faces_its_neighbour() {
    for side in 0u8..6 {
        let edge = hex_edge(HexEdge { q: 0, r: 0, side });
        let (q, r) = hex_neighbours(0, 0)[usize::from(side)];
        let between = seg((0, 0), (q * 3, r * 3));
        assert!(crosses(between, edge), "side {side}");
        let (fq, fr) = hex_neighbours(0, 0)[(usize::from(side) + 3) % 6];
        assert!(!crosses(seg((0, 0), (fq * 3, fr * 3)), edge));
        // From the far side it is the opposite side of the neighbour.
        let far = hex_edge(HexEdge {
            q,
            r,
            side: (side + 3) % 6,
        });
        assert_eq!((far.from, far.to), (edge.to, edge.from));
    }
}

#[test]
fn a_wall_of_hex_edges_blocks_sight_between_cells() {
    let grid = hex(Orientation::Flat);
    let wall = WallLine::Edges(vec![
        HexEdge {
            q: 1,
            r: 0,
            side: 0,
        },
        HexEdge {
            q: 1,
            r: 0,
            side: 1,
        },
        HexEdge {
            q: 1,
            r: 0,
            side: 5,
        },
    ]);
    let walls = grid.segments(&wall);
    assert_eq!(walls.len(), 3);
    let between = |a: Point, b: Point| Segment {
        from: grid.centre(a).unwrap(),
        to: grid.centre(b).unwrap(),
    };
    assert!(blocked(between(p(1, 0), p(3, 0)), &walls));
    assert!(blocked(between(p(0, 0), p(3, 0)), &walls));
    assert!(!blocked(between(p(0, 0), p(1, 0)), &walls));
    assert!(!blocked(between(p(0, 2), p(3, 2)), &walls));
}

#[test]
fn a_line_along_a_hex_corner_is_stopped_by_walls_both_sides_of_it() {
    // From a cell to the one past the corner of two others.
    let line = Segment {
        from: hex_centre(0, 0),
        to: hex_centre(1, 1),
    };
    let side = |side| hex_edge(HexEdge { q: 0, r: 0, side });
    // Sides 0 and 1 meet at corner 0, on the line, going either way from it.
    assert!(blocked(line, &[side(0), side(1)]));
    assert!(!blocked(line, &[side(0)]));
    assert!(!blocked(line, &[side(1)]));
}

#[test]
fn square_walls_run_along_the_corners_of_cells() {
    let walls = SQUARE.segments(&WallLine::Points(vec![p(2, 0), p(2, 3), p(4, 3)]));
    assert_eq!(walls.len(), 2);
    let between = |a: Point, b: Point| Segment {
        from: SQUARE.centre(a).unwrap(),
        to: SQUARE.centre(b).unwrap(),
    };
    assert!(blocked(between(p(1, 1), p(3, 1)), &walls));
    assert!(blocked(between(p(3, 2), p(3, 4)), &walls));
    assert!(!blocked(between(p(1, 4), p(3, 4)), &walls));
    assert!(!blocked(between(p(3, 1), p(3, 2)), &walls));
}

fn sorted(mut cells: Vec<Point>) -> Vec<Point> {
    cells.sort_by_key(|c| (c.y, c.x));
    cells
}

#[test]
fn a_circle_on_a_grid_is_what_distance_says() {
    let g = on(SQUARE);
    let area = Area::Circle {
        centre: p(2, 2),
        radius: d("5"),
    };
    assert_eq!(g.covered(&area).len(), 9, "with diagonals of one step");
    let by_twos = Measure {
        grid: SQUARE,
        diagonals: &[2],
    };
    assert_eq!(by_twos.covered(&area).len(), 5, "a diamond");
    let h = on(hex(Orientation::Flat));
    let area = Area::Circle {
        centre: p(5, 5),
        radius: d("10"),
    };
    assert_eq!(h.covered(&area).len(), 19, "two rings");
}

#[test]
fn a_circle_on_a_measured_map_compares_squares() {
    let g = on(measured());
    let area = Area::Circle {
        centre: p(0, 0),
        radius: d("5"),
    };
    assert_eq!(g.covers(&area, p(3, 4)), Some(true));
    assert_eq!(g.covers(&area, m("3", "4.001")), Some(false));
    // A hidden lattice of 5, whose cell middles start at 2.5.
    assert_eq!(g.covered(&area), [m("2.5", "2.5")]);
}

#[test]
fn a_ring_is_a_circle_with_a_hole() {
    let g = on(SQUARE);
    let ring = Area::Ring {
        centre: p(5, 5),
        outer: d("10"),
        inner: d("5"),
    };
    // 5 by 5 cells within two, less the 3 by 3 within one
    assert_eq!(g.covered(&ring).len(), 16);
    assert_eq!(g.covers(&ring, p(5, 5)), Some(false), "the hole");
    assert_eq!(g.covers(&ring, p(6, 5)), Some(false), "on the inner edge");
    assert_eq!(g.covers(&ring, p(7, 5)), Some(true));
    assert_eq!(g.covers(&ring, p(8, 5)), Some(false), "beyond it");
    let m = on(measured());
    let ring = Area::Ring {
        centre: p(10, 10),
        outer: d("5"),
        inner: d("3"),
    };
    assert_eq!(m.covers(&ring, p(10, 12)), Some(false));
    assert_eq!(m.covers(&ring, p(10, 14)), Some(true));
    assert_eq!(m.covers(&ring, p(10, 16)), Some(false));
}

#[test]
fn a_ring_wall_holds_the_cells_of_a_circle() {
    let g = on(SQUARE);
    let line = g.ring_line(p(5, 5), d("5")).expect("a ring");
    assert_eq!(line.first(), line.last(), "it closes");
    assert!(line.len() > 4);
    // Every segment runs along cell edges, and what it holds is the circle
    let walls = SQUARE.segments(&WallLine::Points(line));
    let inside = |a: Point| {
        let at = SQUARE.centre(a).unwrap();
        let middle = SQUARE.centre(p(5, 5)).unwrap();
        // A line from the middle to the cell is stopped by the wall if the
        // cell is outside it
        !blocked(
            Segment {
                from: middle,
                to: at,
            },
            &walls,
        )
    };
    let circle = g.covered(&Area::Circle {
        centre: p(5, 5),
        radius: d("5"),
    });
    assert_eq!(circle.len(), 9);
    assert!(circle.iter().all(|c| inside(*c)));
    assert!(!inside(p(5, 8)));
    assert!(!inside(p(8, 5)));
    // On a hex map, a wall is along edges
    assert_eq!(on(hex(Orientation::Flat)).ring_line(p(3, 3), d("10")), None);
    // On a measured map, a polygon about the centre
    let m = on(measured()).ring_line(p(10, 10), d("8")).expect("a ring");
    assert_eq!(m.first(), m.last());
    assert!(m.contains(&p(2, 10)) && m.contains(&p(18, 10)));
    assert!(m.contains(&p(10, 2)) && m.contains(&p(10, 18)));
}

#[test]
fn a_square_covers_cells_whose_centres_are_inside_it() {
    let g = on(SQUARE);
    let area = Area::Square {
        centre: p(5, 5),
        side: d("15"),
        start: None,
    };
    assert_eq!(g.covered(&area).len(), 9);
    assert_eq!(g.covers(&area, p(6, 6)), Some(true));
    assert_eq!(g.covers(&area, p(7, 5)), Some(false));
    let area = Area::Square {
        centre: p(0, 0),
        side: d("10"),
        start: None,
    };
    let m_ = on(measured());
    assert_eq!(m_.covers(&area, p(5, 5)), Some(true));
    assert_eq!(m_.covers(&area, m("5.001", "0")), Some(false));
}

/// Where it starts changes what walls cut off, and not what it covers. It is
/// kept and sent only when it is given.
#[test]
fn a_square_may_start_away_from_its_middle() {
    let g = on(SQUARE);
    let square = |start| Area::Square {
        centre: p(5, 5),
        side: d("15"),
        start,
    };
    assert_eq!(square(None).origin(), p(5, 5));
    assert_eq!(square(Some(p(3, 5))).origin(), p(3, 5));
    assert_eq!(g.covered(&square(Some(p(3, 5)))), g.covered(&square(None)));

    for start in [None, Some(p(3, 5))] {
        let area = square(start);
        let stored = serde_json::to_value(area).unwrap();
        assert_eq!(stored["Square"].get("start").is_some(), start.is_some());
        assert_eq!(serde_json::from_value::<Area>(stored).unwrap(), area);
        let sent = charming_rpg_dsl::wire::to_value(area).unwrap();
        assert_eq!(sent.get("start").is_some(), start.is_some(), "{sent}");
        let read = charming_rpg_dsl::wire::wire(|| serde_json::from_value::<Area>(sent));
        assert_eq!(read.unwrap(), area);
    }
}

#[test]
fn a_square_on_a_hex_map_is_square_on_the_screen() {
    // Pointy: rows are level, and one row down is a root of 3 over 2.
    let pointy = on(hex(Orientation::Pointy));
    let area = Area::Square {
        centre: p(0, 0),
        side: d("10"),
        start: None,
    };
    assert_eq!(pointy.covers(&area, p(1, 0)), Some(true), "exactly at 5");
    assert_eq!(pointy.covers(&area, p(0, 1)), Some(true));
    assert_eq!(pointy.covers(&area, p(2, 0)), Some(false));
    // Two rows down is 8.66, and half the side is 5.
    assert_eq!(pointy.covers(&area, p(-1, 2)), Some(false));
    let area = Area::Square {
        centre: p(0, 0),
        side: d("18"),
        start: None,
    };
    assert_eq!(pointy.covers(&area, p(-1, 2)), Some(true));
    let area = Area::Square {
        centre: p(0, 0),
        side: d("17"),
        start: None,
    };
    assert_eq!(pointy.covers(&area, p(-1, 2)), Some(false), "just short");
    // Flat: the same, a quarter turn round.
    let flat = on(hex(Orientation::Flat));
    let area = Area::Square {
        centre: p(0, 0),
        side: d("10"),
        start: None,
    };
    assert_eq!(flat.covers(&area, p(0, 1)), Some(true));
    assert_eq!(flat.covers(&area, p(0, 2)), Some(false));
    assert_eq!(flat.covers(&area, p(2, -1)), Some(false));
}

#[test]
fn a_line_has_width_and_ends() {
    let g = on(SQUARE);
    let area = Area::Line {
        from: p(1, 5),
        to: p(5, 5),
        width: d("5"),
    };
    assert_eq!(
        g.covered(&area),
        [p(1, 5), p(2, 5), p(3, 5), p(4, 5), p(5, 5)]
    );
    let area = Area::Line {
        from: p(1, 5),
        to: p(5, 5),
        width: d("15"),
    };
    assert_eq!(g.covered(&area).len(), 15);
    assert_eq!(g.covers(&area, p(0, 5)), Some(false), "before it starts");
    assert_eq!(g.covers(&area, p(6, 5)), Some(false), "after it ends");
    let area = Area::Line {
        from: p(0, 0),
        to: p(4, 4),
        width: d("0"),
    };
    assert_eq!(
        g.covers(&area, p(2, 2)),
        Some(true),
        "a centre exactly on it"
    );
    assert_eq!(g.covers(&area, p(2, 3)), Some(false));
    let area = Area::Line {
        from: p(3, 3),
        to: p(3, 3),
        width: d("5"),
    };
    assert_eq!(g.covered(&area), [p(3, 3)], "a line of no length");
}

#[test]
fn a_line_on_a_measured_map_compares_exactly() {
    let g = on(measured());
    let area = Area::Line {
        from: p(0, 0),
        to: p(10, 10),
        width: d("2"),
    };
    // One away from it, along the diagonal, is the root of 2 over 2 from each.
    assert_eq!(g.covers(&area, m("5", "6.414")), Some(true));
    assert_eq!(g.covers(&area, m("5", "6.415")), Some(false));
}

#[test]
fn a_cone_widens_by_its_spread_and_ends_at_its_length() {
    let g = on(measured());
    let area = Area::Cone {
        from: p(0, 0),
        towards: p(100, 0),
        length: d("10"),
        spread: d("1"),
    };
    assert_eq!(g.covers(&area, p(0, 0)), Some(true), "its point");
    assert_eq!(g.covers(&area, p(4, 2)), Some(true), "exactly at its edge");
    assert_eq!(g.covers(&area, m("4", "2.001")), Some(false));
    assert_eq!(g.covers(&area, p(4, -2)), Some(true));
    assert_eq!(g.covers(&area, p(-1, 0)), Some(false), "behind it");
    assert_eq!(g.covers(&area, p(10, 0)), Some(true));
    assert_eq!(g.covers(&area, m("10.001", "0")), Some(false), "too far");
    // A wider one. Along it 4, it is 8 across at a spread of 2.
    let wide = Area::Cone {
        from: p(0, 0),
        towards: p(1, 1),
        length: d("100"),
        spread: d("2"),
    };
    assert_eq!(g.covers(&wide, p(3, 3)), Some(true));
    assert_eq!(
        g.covers(&wide, p(4, 0)),
        Some(true),
        "45 degrees is its edge"
    );
    assert_eq!(g.covers(&wide, p(0, 4)), Some(true));
    assert_eq!(g.covers(&wide, m("4", "-0.001")), Some(false));
    // With no direction it is only its point.
    let lost = Area::Cone {
        from: p(0, 0),
        towards: p(0, 0),
        length: d("10"),
        spread: d("1"),
    };
    assert_eq!(g.covers(&lost, p(0, 0)), Some(true));
    assert_eq!(g.covers(&lost, p(1, 0)), Some(false));
}

#[test]
fn a_cone_on_a_grid_goes_by_cell_centres() {
    let g = on(SQUARE);
    let area = Area::Cone {
        from: p(10, 10),
        towards: p(11, 10),
        length: d("20"),
        spread: d("1"),
    };
    assert_eq!(
        sorted(g.covered(&area)),
        sorted(vec![
            p(10, 10),
            p(11, 10),
            p(12, 10),
            p(12, 9),
            p(12, 11),
            p(13, 10),
            p(13, 9),
            p(13, 11),
            p(14, 10),
            p(14, 9),
            p(14, 11),
            p(14, 8),
            p(14, 12),
        ])
    );
}

#[test]
fn a_map_lists_its_cells_in_order() {
    let square = Grid::Square {
        columns: 2,
        rows: 2,
        scale: d("5"),
    };
    assert_eq!(square.cells(), [p(0, 0), p(1, 0), p(0, 1), p(1, 1)]);
    let pointy = Grid::Hex {
        columns: 2,
        rows: 3,
        scale: d("5"),
        orientation: Orientation::Pointy,
    };
    assert_eq!(
        pointy.cells(),
        [p(0, 0), p(1, 0), p(0, 1), p(1, 1), p(-1, 2), p(0, 2)]
    );
    let flat = Grid::Hex {
        columns: 3,
        rows: 2,
        scale: d("5"),
        orientation: Orientation::Flat,
    };
    assert_eq!(flat.cells().len(), 6);
    assert!(flat.contains(p(2, -1)));
    assert!(!flat.contains(p(2, 2)));
    for cell in flat.cells().into_iter().chain(pointy.cells()) {
        assert!(flat.contains(cell) || pointy.contains(cell));
    }
    let open = Grid::Measured {
        width: d("11"),
        height: d("5"),
        step: d("5"),
    };
    assert_eq!(open.cells_across(), Some((3, 1)));
    assert_eq!(
        open.cells(),
        [m("2.5", "2.5"), m("7.5", "2.5")],
        "the third cell's middle is off the map"
    );
    assert_eq!(open.scale(), d("5"));
}

/// A sixth of a turn about the origin.
fn turn(point: Point) -> Point {
    let (q, r) = (point.x.to_int().unwrap(), point.y.to_int().unwrap());
    p(-r, q + r)
}

fn turn_lattice(l: Lattice) -> Lattice {
    lat(-l.y, l.x + l.y)
}

fn turn_area(area: Area) -> Area {
    match area {
        Area::Circle { centre, radius } => Area::Circle {
            centre: turn(centre),
            radius,
        },
        Area::Ring {
            centre,
            outer,
            inner,
        } => Area::Ring {
            centre: turn(centre),
            outer,
            inner,
        },
        Area::Square {
            centre,
            side,
            start,
        } => Area::Square {
            centre: turn(centre),
            side,
            start: start.map(turn),
        },
        Area::Line { from, to, width } => Area::Line {
            from: turn(from),
            to: turn(to),
            width,
        },
        Area::Cone {
            from,
            towards,
            length,
            spread,
        } => Area::Cone {
            from: turn(from),
            towards: turn(towards),
            length,
            spread,
        },
    }
}

/// Cells within a few steps of the origin.
fn nearby() -> Vec<Point> {
    let mut cells = Vec::new();
    for q in -6..=6 {
        for r in -6..=6 {
            if hex_steps((0, 0), (q, r)) <= 6 {
                cells.push(p(q, r));
            }
        }
    }
    cells
}

#[test]
fn hex_results_are_the_same_turned_round() {
    for orientation in [Orientation::Flat, Orientation::Pointy] {
        let g = on(hex(orientation));
        let cells = nearby();
        for a in &cells {
            for b in &cells {
                assert_eq!(
                    g.distance(*a, *b),
                    g.distance(turn(*a), turn(*b)),
                    "{a:?} {b:?}"
                );
            }
        }
        // A cone of each shape, a line and a circle, and what each covers.
        let areas = [
            Area::Circle {
                centre: p(1, 1),
                radius: d("10"),
            },
            Area::Line {
                from: p(-2, 1),
                to: p(3, 2),
                width: d("7.5"),
            },
            Area::Line {
                from: p(0, 0),
                to: p(4, 0),
                width: d("5"),
            },
            Area::Cone {
                from: p(0, 0),
                towards: p(5, 1),
                length: d("20"),
                spread: d("1"),
            },
            Area::Cone {
                from: p(1, -1),
                towards: p(2, 2),
                length: d("30"),
                spread: d("0.5"),
            },
        ];
        for area in areas {
            let mut turned = area;
            let mut there = cells.clone();
            for sixth in 1..6 {
                turned = turn_area(turned);
                there = there.into_iter().map(turn).collect();
                for (cell, moved) in cells.iter().zip(&there) {
                    assert_eq!(
                        g.covers(&area, *cell),
                        g.covers(&turned, *moved),
                        "{area:?} at {cell:?}, {sixth} sixths round"
                    );
                }
            }
        }
    }
}

#[test]
fn hex_lines_cross_the_same_turned_round() {
    let walls: Vec<Segment> = (0u8..6)
        .map(|side| hex_edge(HexEdge { q: 1, r: 1, side }))
        .take(4)
        .collect();
    let turned_walls: Vec<Segment> = walls
        .iter()
        .map(|w| Segment {
            from: turn_lattice(w.from),
            to: turn_lattice(w.to),
        })
        .collect();
    let cells = nearby();
    let mut blocked_count = 0;
    for a in &cells {
        for b in &cells {
            let (from, to) = (
                on(hex(Orientation::Flat)).grid.centre(*a).unwrap(),
                on(hex(Orientation::Flat)).grid.centre(*b).unwrap(),
            );
            let line = Segment { from, to };
            let turned = Segment {
                from: turn_lattice(from),
                to: turn_lattice(to),
            };
            let here = blocked(line, &walls);
            assert_eq!(here, blocked(turned, &turned_walls), "{a:?} {b:?}");
            blocked_count += usize::from(here);
        }
    }
    assert!(
        blocked_count > 100,
        "the walls were in the way of something"
    );
    // A sixth of a turn moves each corner on to the next.
    for i in 0..6 {
        assert_eq!(turn_lattice(hex_corner(0, 0, i)), hex_corner(0, 0, i + 1));
    }
}

#[test]
fn hex_lengths_are_real_lengths() {
    // Three cells along an axis is 3 by steps, and by the plane.
    let g = on(hex(Orientation::Flat));
    let along = Area::Circle {
        centre: p(0, 0),
        radius: d("15"),
    };
    assert_eq!(g.covers(&along, p(3, 0)), Some(true));
    // The cell at (1, 1) is 3 steps of the root of 3 from the origin along a
    // line between the axes: it is a root of 3 cells away, or 8.66 units.
    let line = Area::Line {
        from: p(0, 0),
        to: p(1, 1),
        width: d("1"),
    };
    assert_eq!(g.covers(&line, p(1, 1)), Some(true));
    let short = Area::Cone {
        from: p(0, 0),
        towards: p(1, 1),
        length: d("8.66"),
        spread: d("1"),
    };
    let long = Area::Cone {
        from: p(0, 0),
        towards: p(1, 1),
        length: d("8.661"),
        spread: d("1"),
    };
    assert_eq!(g.covers(&short, p(1, 1)), Some(false));
    assert_eq!(g.covers(&long, p(1, 1)), Some(true));
}

#[test]
fn no_diagonal_pattern_overflows_a_distance() {
    // A stored world need not have passed the loader's limits.
    let huge = [9_223_372_036_854_775u64; 2100];
    let measure = Measure {
        grid: SQUARE,
        diagonals: &huge,
    };
    let far = measure.distance(p(0, 0), p(2000, 2000));
    assert!(far.is_none() || far.is_some());
    let steps = Measure {
        grid: SQUARE,
        diagonals: &[u64::MAX, u64::MAX],
    };
    let _ = steps.distance(p(0, 0), p(3, 3));
    let _ = steps.distance(
        p(-9_000_000_000_000_000, 0),
        p(9_000_000_000_000_000, 9_000_000_000_000_000),
    );
}

#[test]
fn measuring_the_extremes_of_a_measured_map_does_not_overflow() {
    let low = Point::new(
        Decimal::from_thousandths(i64::MIN),
        Decimal::from_thousandths(i64::MIN),
    );
    let high = Point::new(
        Decimal::from_thousandths(i64::MAX),
        Decimal::from_thousandths(i64::MAX),
    );
    let grid = measured();
    let measure = Measure {
        grid,
        diagonals: &[1],
    };
    let _ = measure.distance(low, high);
    let _ = steps_along(&grid, low, high);
    let _ = line_cells(&grid, low, high, 0, 3);
    let _ = line_cells(&grid, high, low, 1, u64::MAX);
    let _ = steps_along(&SQUARE, low, high);
    // Cells at the ends of what a whole number can be.
    let (lo, hi) = (p(-9_000_000_000_000_000, 0), p(9_000_000_000_000_000, 0));
    let _ = steps_along(&SQUARE, lo, hi);
    let _ = steps_along(&hex(Orientation::Pointy), lo, hi);
    let _ = line_cells(&SQUARE, lo, hi, 0, 2);
}

/// A door put in a wall takes out what of the wall it lies along, and
/// leaves the rest, in order (see Doors are entities in docs/engine/maps.md).
#[test]
fn a_line_along_a_wall_cuts_it() {
    let wall = seg((0, 0), (0, 3000));
    // In the middle: two parts left
    assert_eq!(
        cut(wall, &[seg((0, 2000), (0, 1000))]),
        [seg((0, 0), (0, 1000)), seg((0, 2000), (0, 3000))]
    );
    // At one end, and past it: one part left
    assert_eq!(
        cut(wall, &[seg((0, -1000), (0, 1000))]),
        [seg((0, 1000), (0, 3000))]
    );
    // All of it, by two lines which overlap
    assert_eq!(
        cut(wall, &[seg((0, 0), (0, 2000)), seg((0, 1000), (0, 3000))]),
        Vec::<Segment>::new()
    );
    // Across it, or beside it, or touching it at a point: nothing taken
    for by in [
        seg((-1000, 1000), (1000, 1000)),
        seg((1000, 0), (1000, 3000)),
        seg((0, 3000), (0, 4000)),
    ] {
        assert_eq!(cut(wall, &[by]), [wall], "{by:?}");
    }
    // Along a slope too
    assert_eq!(
        cut(
            seg((0, 0), (3000, 3000)),
            &[seg((1000, 1000), (2000, 2000))]
        ),
        [seg((0, 0), (1000, 1000)), seg((2000, 2000), (3000, 3000))]
    );
    assert!(same_segment(seg((0, 0), (0, 1)), seg((0, 1), (0, 0))));
    assert!(!same_segment(seg((0, 0), (0, 1)), seg((0, 0), (0, 2))));
}

#[test]
fn a_grid_counts_height_as_cells_and_keeps_the_larger() {
    for grid in [SQUARE, hex(Orientation::Flat), hex(Orientation::Pointy)] {
        let measure = on(grid);
        // Straight above: 30 feet up, nothing across
        assert_eq!(
            measure.between(token(p(3, 3), "1"), up(p(3, 3), "1", "30")),
            Some(d("30"))
        );
        // Across 10 and up 5: the larger, as a diagonal is one step
        assert_eq!(
            measure.between(token(p(3, 3), "1"), up(p(5, 3), "1", "5")),
            Some(d("10"))
        );
        // Across 5 and up 20
        assert_eq!(
            measure.between(token(p(3, 3), "1"), up(p(4, 3), "1", "20")),
            Some(d("20"))
        );
        // Standing on another is one cell away; level with it, none
        assert_eq!(
            measure.between(token(p(3, 3), "1"), up(p(3, 3), "1", "5")),
            Some(d("5"))
        );
        // A size of 2 is two cells tall: a token at 5 is inside its space
        assert_eq!(
            measure.between(token(p(3, 3), "2"), up(p(3, 3), "1", "5")),
            Some(d("0"))
        );
        // Either way up
        assert_eq!(
            measure.between(up(p(3, 3), "1", "30"), token(p(3, 3), "1")),
            Some(d("30"))
        );
        assert_eq!(
            measure.adjacent(token(p(3, 3), "1"), up(p(4, 3), "1", "5")),
            Some(true)
        );
        assert_eq!(
            measure.adjacent(token(p(3, 3), "1"), up(p(4, 3), "1", "10")),
            Some(false)
        );
        assert_eq!(
            measure.tokens_within(token(p(3, 3), "1"), up(p(3, 3), "1", "30"), d("29.999")),
            Some(false)
        );
        // Below the ground counts as far as above it
        assert_eq!(
            measure.between(token(p(3, 3), "1"), up(p(3, 3), "1", "-20")),
            Some(d("20"))
        );
    }
}

#[test]
fn a_measured_map_counts_height_in_a_straight_line_in_whole_numbers() {
    let measure = on(measured());
    // A 3, 4, 12 box: 13 from point to point
    assert_eq!(
        measure.between(token(m("0", "0"), "0"), up(m("3", "4"), "0", "12")),
        Some(d("13"))
    );
    // Circles: 13 less their radii
    assert_eq!(
        measure.between(token(m("0", "0"), "2"), up(m("3", "4"), "4", "12")),
        Some(d("10"))
    );
    assert_eq!(
        measure.tokens_within(token(m("0", "0"), "0"), up(m("3", "4"), "0", "12"), d("13")),
        Some(true)
    );
    assert_eq!(
        measure.tokens_within(
            token(m("0", "0"), "0"),
            up(m("3", "4"), "0", "12"),
            d("12.999")
        ),
        Some(false)
    );
    // Points have none
    assert_eq!(measure.distance(m("0", "0"), m("3", "4")), Some(d("5")));
}
