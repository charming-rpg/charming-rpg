//! A path straight away or towards, and fleeing: `away_from`, `towards`
//! and `route_away` (see `away_from(e, from, steps)` in docs/dsl/maps.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::Point;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::world::Value;
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{act, id, p, world};

const SQUARE: &str = r#"
  grid    = "square"
  columns = 10
  rows    = 10
  scale   = 5
"#;

const HEX: &str = r#"
  grid        = "hex"
  orientation = "flat"
  columns     = 10
  rows        = 10
  scale       = 5
"#;

const MEASURED: &str = r#"
  grid   = "measured"
  width  = 100
  height = 100
  step   = 5
"#;

/// A game on a map of `grid`, with the mover and the other where they say,
/// and anything `extra` adds to the map, whose action sets `SEEN` to
/// `expression`.
fn game_on(
    grid: &str,
    extra: &str,
    mover: (i64, i64),
    other: (i64, i64),
    expression: &str,
) -> String {
    format!(
        r#"
system "s" {{
  name    = "S"
  version = "1"
}}
entity_type "place" {{
  is_map = true
}}
entity_type "being" {{
  attribute "SOLID" {{
    type    = bool
    default = false
  }}
  attribute "SEEN" {{
    type    = list(point)
    default = []
  }}
  token {{
    blocks = self.SOLID
  }}
}}
action "ask" {{
  label = "Ask"
  actor = being
  effect "set" {{
    attribute = self.SEEN
    value     = {expression}
  }}
}}
scenario "t" {{
  name   = "T"
  system = s
  player = mover
}}
map "field" {{
  type    = place
  name    = "Field"
{grid}
{extra}
}}
entity "mover" {{
  type     = being
  name     = "Mover"
  location = field
  at       = point({}, {})
}}
entity "other" {{
  type     = being
  name     = "Other"
  location = field
  at       = point({}, {})
}}
"#,
        mover.0, mover.1, other.0, other.1
    )
}

fn seen_in(text: &str) -> Vec<Point> {
    let mut game = world(text, 1);
    let outcome = act(&mut game, "ask");
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    let Value::List(items) = game.attribute(id(&game, "mover"), "SEEN").unwrap() else {
        panic!("not a list")
    };
    items
        .into_iter()
        .map(|v| match v {
            Value::Point(p) => p,
            other => panic!("{other:?}"),
        })
        .collect()
}

fn seen(grid: &str, mover: (i64, i64), other: (i64, i64), expression: &str) -> Vec<Point> {
    seen_in(&game_on(grid, "", mover, other, expression))
}

fn away(grid: &str, mover: (i64, i64), other: (i64, i64), steps: u32) -> Vec<Point> {
    seen(
        grid,
        mover,
        other,
        &format!("away_from(self, entity.other, {steps})"),
    )
}

/// Whether each point is a neighbour of the one before, from `start`.
fn hex_steps_of_one(start: Point, path: &[Point]) -> bool {
    let whole = |p: Point| (p.x.to_int().unwrap(), p.y.to_int().unwrap());
    let mut at = whole(start);
    path.iter().all(|next| {
        let next = whole(*next);
        let (q, r) = (next.0 - at.0, next.1 - at.1);
        at = next;
        q.abs().max(r.abs()).max((q + r).abs()) == 1
    })
}

#[test]
fn away_on_a_square_map_goes_straight_back() {
    // Along a row, a diagonal, and a line in between them.
    assert_eq!(away(SQUARE, (3, 2), (2, 2), 2), vec![p(4, 2), p(5, 2)]);
    assert_eq!(away(SQUARE, (3, 3), (2, 2), 2), vec![p(4, 4), p(5, 5)]);
    assert_eq!(away(SQUARE, (3, 2), (1, 1), 2), vec![p(4, 3), p(5, 3)]);
    // Back the other way, the line from the other side.
    assert_eq!(away(SQUARE, (1, 1), (3, 2), 2), vec![p(0, 0), p(-1, 0)]);
}

#[test]
fn towards_stops_short_of_what_it_goes_to() {
    let path = seen(SQUARE, (1, 1), (5, 1), "towards(self, entity.other, 10)");
    assert_eq!(path, vec![p(2, 1), p(3, 1), p(4, 1)]);
    let path = seen(SQUARE, (1, 1), (5, 1), "towards(self, entity.other, 2)");
    assert_eq!(path, vec![p(2, 1), p(3, 1)]);
    let path = seen(SQUARE, (1, 1), (5, 1), "towards(self, point(5, 5), 1)");
    assert_eq!(path, vec![p(2, 2)]);
}

#[test]
fn nothing_to_go_by_gives_an_empty_path() {
    assert!(away(SQUARE, (3, 2), (2, 2), 0).is_empty());
    assert!(seen(SQUARE, (3, 2), (2, 2), "away_from(self, point(3, 2), 2)").is_empty());
    assert!(seen(SQUARE, (3, 2), (2, 2), "away_from(self, null, 2)").is_empty());
    assert!(seen(SQUARE, (3, 2), (2, 2), "away_from(null, entity.other, 2)").is_empty());
    assert!(seen(SQUARE, (3, 2), (3, 3), "towards(self, entity.other, 2)").is_empty());
}

#[test]
fn a_line_goes_no_further_than_off_any_map() {
    // Twice the widest a map may be, rather than a path of a billion cells
    let path = away(SQUARE, (3, 2), (2, 2), 1_000_000_000);
    assert_eq!(path.len(), 1000);
    assert_eq!(path[..2], [p(4, 2), p(5, 2)]);
    assert_eq!(path.last(), Some(&p(1003, 2)));
}

#[test]
fn a_number_of_steps_must_be_whole() {
    for steps in ["-1", "1.5"] {
        let text = game_on(
            SQUARE,
            "",
            (3, 2),
            (2, 2),
            &format!("away_from(self, entity.other, {steps})"),
        );
        let mut game = world(&text, 1);
        let Outcome::Halted { reason } = act(&mut game, "ask") else {
            panic!("not halted")
        };
        assert!(reason.contains("a whole number of 0 or more"), "{reason}");
    }
}

#[test]
fn away_on_a_hex_map_goes_a_step_at_a_time() {
    assert_eq!(away(HEX, (2, 2), (1, 2), 2), vec![p(3, 2), p(4, 2)]);
    assert_eq!(away(HEX, (2, 3), (2, 2), 2), vec![p(2, 4), p(2, 5)]);
    // Between two sides: each step is still next to the one before.
    for other in [(1, 1), (0, 3), (1, 3), (4, 0), (3, 4)] {
        let path = away(HEX, (2, 2), other, 4);
        assert_eq!(path.len(), 4, "from {other:?}");
        assert!(hex_steps_of_one(p(2, 2), &path), "from {other:?}: {path:?}");
    }
}

#[test]
fn away_on_a_measured_map_is_one_point() {
    let path = away(MEASURED, (20, 20), (10, 20), 2);
    assert_eq!(path, vec![p(30, 20)]);
    // Three, four, five: 10 along the line is 6 and 8.
    let path = away(MEASURED, (13, 14), (10, 10), 2);
    assert_eq!(path, vec![p(19, 22)]);
    let path = seen(
        MEASURED,
        (10, 10),
        (13, 14),
        "towards(self, entity.other, 3)",
    );
    assert_eq!(path, vec![p(13, 14)]);
    let path = seen(
        MEASURED,
        (10, 10),
        (40, 50),
        "towards(self, entity.other, 1)",
    );
    let half = |n: i64| Decimal::from_thousandths(n);
    assert_eq!(path, vec![Point::new(half(13_000), half(14_000))]);
}

#[test]
fn route_away_goes_to_the_furthest_cell_it_can_reach() {
    // Two steps from (5, 5), away from (4, 5). A diagonal counts as one, so
    // (7, 3) to (7, 7) are all 3 away, and the lowest `y` wins.
    let path = seen(SQUARE, (5, 5), (4, 5), "route_away(self, entity.other, 2)");
    assert_eq!(path, vec![p(6, 4), p(7, 3)]);
    // Round a wall in its way: a wall to its right sends it up and round.
    let wall = r#"
  wall {
    points = [point(6, 0), point(6, 10)]
  }"#;
    let path = seen_in(&game_on(
        SQUARE,
        wall,
        (5, 5),
        (4, 5),
        "route_away(self, entity.other, 2)",
    ));
    assert!(
        path.iter().all(|c| c.x <= Decimal::from_thousandths(5000)),
        "{path:?}"
    );
    assert_eq!(path.len(), 2);
}

#[test]
fn route_away_in_a_corner_goes_nowhere() {
    // In the corner, with what it flees between it and the rest.
    let path = seen(SQUARE, (0, 0), (1, 1), "route_away(self, entity.other, 3)");
    assert!(!path.is_empty(), "it can still slip along a side: {path:?}");
    let walls = r#"
  wall {
    points = [point(0, 1), point(1, 1), point(1, 0)]
  }"#;
    let path = seen_in(&game_on(
        SQUARE,
        walls,
        (0, 0),
        (1, 1),
        "route_away(self, entity.other, 3)",
    ));
    assert!(path.is_empty(), "{path:?}");
}

#[test]
fn a_push_along_away_from_is_stopped_by_a_wall() {
    let wall = r#"
  wall {
    points = [point(5, 0), point(5, 10)]
  }"#;
    let text = game_on(SQUARE, wall, (3, 2), (2, 2), "[]").replace(
        "action \"ask\" {",
        r#"action "shove" {
  label = "Shove"
  actor = being
  effect "walk" {
    entity = self
    path   = away_from(self, entity.other, 3)
    forced = true
  }
}
action "ask" {"#,
    );
    let mut game = world(&text, 1);
    act(&mut game, "shove");
    assert_eq!(game.world().position(id(&game, "mover")), Some(p(4, 2)));
}

/// A game whose mover is shoved by `path`, and hears how the shove ended.
fn shoved(grid: &str, mover: (i64, i64), other: (i64, i64), path: &str) -> Game<MemoryStorage> {
    let text = game_on(grid, "", mover, other, "[]")
        .replace(
            "action \"ask\" {",
            &format!(
                r#"event "stopped" {{}}
rule "says_how" {{
  applies_to = being
  on         = stopped
  effect "set" {{
    attribute = self.WHY
    value     = default(trigger.stopped, "finished")
  }}
  effect "set" {{
    attribute = self.STEPS
    value     = trigger.steps
  }}
}}
action "shove" {{
  label = "Shove"
  actor = being
  effect "walk" {{
    entity = self
    path   = {path}
    forced = true
    then   = stopped
  }}
}}
action "ask" {{"#
            ),
        )
        .replace(
            "  token {",
            r#"  attribute "WHY" {
    type    = string
    default = ""
  }
  attribute "STEPS" {
    type    = number
    default = 99
  }
  token {"#,
        );
    let mut game = world(&text, 1);
    let outcome = act(&mut game, "shove");
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    game
}

/// Where the mover got to, how many steps it took, and why it stopped.
fn stopped(game: &Game<MemoryStorage>) -> (Point, Value, Value) {
    let mover = id(game, "mover");
    (
        game.world().position(mover).unwrap(),
        game.attribute(mover, "STEPS").unwrap(),
        game.attribute(mover, "WHY").unwrap(),
    )
}

/// The edge of the map stops a push as a wall does (see `walk` in
/// docs/dsl/maps.md), where it halted the whole action.
#[test]
fn a_push_off_the_map_stops_at_its_edge() {
    let push = "away_from(self, entity.other, 3)";
    let blocked = || Value::String("blocked".into());
    for (grid, mover, other, at, steps) in [
        // One step short of the edge, and against it already
        (SQUARE, (8, 2), (7, 2), p(9, 2), 1),
        (SQUARE, (1, 1), (2, 2), p(0, 0), 1),
        (SQUARE, (0, 4), (1, 4), p(0, 4), 0),
        (HEX, (1, 4), (2, 4), p(0, 4), 1),
        (HEX, (0, 4), (1, 4), p(0, 4), 0),
        // The last whole step of 5 before the edge, at 100
        (MEASURED, (92, 50), (80, 50), p(97, 50), 1),
        (MEASURED, (98, 50), (80, 50), p(98, 50), 0),
    ] {
        let game = shoved(grid, mover, other, push);
        assert_eq!(
            stopped(&game),
            (at, Value::whole(steps), blocked()),
            "{mover:?}"
        );
    }
    // One which ends on the edge is finished, not stopped by it
    let game = shoved(SQUARE, (6, 2), (5, 2), push);
    assert_eq!(
        stopped(&game),
        (p(9, 2), Value::whole(3), Value::String("finished".into()))
    );
    // However far it would go
    let game = shoved(
        MEASURED,
        (90, 50),
        (80, 50),
        "away_from(self, entity.other, 1000000000)",
    );
    assert_eq!(stopped(&game), (p(100, 50), Value::whole(2), blocked()));
}

#[test]
fn a_route_which_jumps_is_still_refused_off_the_map() {
    let text = game_on(SQUARE, "", (3, 2), (2, 2), "[]").replace(
        "action \"ask\" {",
        r#"action "shove" {
  label = "Shove"
  actor = being
  effect "walk" {
    entity = self
    path   = [point(40, 40)]
  }
}
action "ask" {"#,
    );
    let mut game = world(&text, 1);
    let Outcome::Halted { reason } = act(&mut game, "shove") else {
        panic!("not halted")
    };
    assert!(reason.contains("is not next to"), "{reason}");
}
