//! `route(from, to)`: the route search, for rules (see Decks and making entities in docs/engine/decks.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::geometry::Point;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::world::{EntityId, Value};
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{act, id, p, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {
  is_map = true
}
entity_type "being" {
  attribute "SOLID" {
    type    = bool
    default = false
  }
  attribute "SEEN" {
    type    = list(point)
    default = []
  }
  token {
    blocks = self.SOLID
  }
}
entity_type "lurker" {
  extends = being
  visible = false
}
action "to_goal" {
  label = "Plan a way to the goal"
  actor = being
  effect "set" {
    attribute = self.SEEN
    value     = route(self, point(5, 1))
  }
}
action "to_rock" {
  label = "Plan a way to the rock"
  actor = being
  effect "set" {
    attribute = self.SEEN
    value     = route(self, entity.rock)
  }
}
action "to_elsewhere" {
  label = "Plan a way to the far side"
  actor = being
  effect "set" {
    attribute = self.SEEN
    value     = route(self, entity.far)
  }
}
action "to_sealed" {
  label = "Plan a way into the box"
  actor = being
  effect "set" {
    attribute = self.SEEN
    value     = route(self, point(9, 9))
  }
}
action "chase" {
  label = "Chase the rock"
  actor = being
  effect "walk" {
    entity = entity.hunter
    path   = route(entity.hunter, entity.rock)
  }
}
scenario "t" {
  name   = "T"
  system = s
  player = hunter
}
map "field" {
  type    = place
  name    = "Field"
  grid    = "square"
  columns = 10
  rows    = 10
  scale   = 5
  # A wall across the way, with a gap at the bottom
  wall {
    points = [point(3, 0), point(3, 4)]
  }
  # A box around the corner cell
  wall {
    points = [point(9, 9), point(9, 10), point(10, 10), point(10, 9), point(9, 9)]
  }
}
map "other" {
  type    = place
  name    = "Other"
  grid    = "square"
  columns = 4
  rows    = 4
  scale   = 5
}
entity "hunter" {
  type     = being
  name     = "Hunter"
  location = field
  at       = point(1, 1)
}
entity "rock" {
  type     = being
  name     = "Rock"
  location = field
  at       = point(5, 1)
  SOLID    = true
}
entity "far" {
  type     = being
  name     = "Far"
  location = other
  at       = point(1, 1)
}
"#;

fn planned(game: &Game<MemoryStorage>, who: EntityId) -> Vec<Point> {
    let Value::List(items) = game.attribute(who, "SEEN").unwrap() else {
        panic!("not a list")
    };
    let points = items.into_iter().map(|v| match v {
        Value::Point(p) => p,
        other => panic!("{other:?}"),
    });
    points.collect()
}

fn plan(text: &str, action: &str) -> Vec<Point> {
    let mut game = world(text, 1);
    let outcome = act(&mut game, action);
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    let hunter = id(&game, "hunter");
    planned(&game, hunter)
}

#[test]
fn a_route_goes_round_a_wall_and_starts_at_the_next_cell() {
    let route = plan(GAME, "to_rock");
    assert_eq!(route.last(), Some(&p(5, 1)));
    let mut from = p(1, 1);
    for cell in &route {
        let apart = |a: charming_rpg_dsl::decimal::Decimal,
                     b: charming_rpg_dsl::decimal::Decimal| {
            (a.to_int().unwrap() - b.to_int().unwrap()).abs()
        };
        assert!(apart(from.x, cell.x) <= 1, "{route:?}");
        assert!(apart(from.y, cell.y) <= 1, "{route:?}");
        assert_ne!(from, *cell);
        from = *cell;
    }
    // Through the gap under the wall, which ends at y = 4.
    assert!(route.iter().any(|c| c.y >= p(0, 4).y), "{route:?}");
}

#[test]
fn what_blocks_is_gone_round_unless_it_is_what_is_being_chased() {
    // Rock stands on the goal, so a point there cannot be reached ...
    assert!(plan(GAME, "to_goal").is_empty());
    // ... and it can as the entity, which is not in its own way.
    assert_eq!(plan(GAME, "to_rock").last(), Some(&p(5, 1)));
}

#[test]
fn a_route_goes_by_what_is_so_and_not_by_what_anyone_knows() {
    // A blocker nobody can see still changes the route: the hunter's player
    // cannot see it, and a rule's route does not ask what they know.
    let open = plan(GAME, "to_rock");
    let cell = open[1];
    let hidden = format!(
        "entity \"ghost\" {{\n type = lurker\n location = field\n at = point({}, {})\n SOLID = true\n}}\n",
        cell.x, cell.y
    );
    let around = plan(&format!("{GAME}{hidden}"), "to_rock");
    assert!(!around.contains(&cell), "{around:?}");
    assert_eq!(around.last(), Some(&p(5, 1)));
}

#[test]
fn no_way_there_gives_an_empty_route() {
    assert!(plan(GAME, "to_sealed").is_empty());
    assert!(plan(GAME, "to_elsewhere").is_empty());
}

#[test]
fn a_walk_can_take_a_route_and_stops_beside_what_it_chases() {
    let mut game = world(GAME, 1);
    let outcome = act(&mut game, "chase");
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    let hunter = id(&game, "hunter");
    let there = game.world().position(hunter).unwrap();
    assert_ne!(there, p(1, 1), "it did not set off");
    assert_ne!(there, p(5, 1), "it walked onto what blocks");
}

#[test]
fn the_same_route_every_run() {
    assert_eq!(plan(GAME, "to_rock"), plan(GAME, "to_rock"));
}

/// What a true or false expression gives, read by the hunter.
fn holds(condition: &str) -> bool {
    let text = format!(
        "{GAME}action \"ask\" {{\n label = \"Ask\"\n actor = being\n let {{\n x = {condition}\n }}\n}}\n"
    );
    let mut game = world(&text, 1);
    act(&mut game, "ask");
    let values = game
        .timeline_after(0)
        .unwrap()
        .iter()
        .find_map(|e| match &e.kind {
            charming_rpg_engine::timeline::EntryKind::Value { value, .. } => Some(value.clone()),
            _ => None,
        });
    values.unwrap() == Value::Bool(true)
}

#[test]
fn inside_asks_of_an_entity_or_a_point() {
    assert!(holds("inside(self, circle(point(2, 1), 10))"));
    assert!(!holds("inside(self, circle(point(8, 8), 10))"));
    assert!(holds("inside(point(3, 3), square(point(3, 3), 15))"));
    // Far is on another map, so its circle is not the one on the hunter's.
    assert!(holds("inside(entity.far, circle(point(1, 1), 5))"));
    assert!(!holds("inside(null, circle(point(1, 1), 45))"));
    assert!(!holds("inside(self, null)"));
}

#[test]
fn inside_a_cone_is_what_is_in_front() {
    assert!(holds("inside(point(4, 1), cone(self, point(9, 1), 30, 1))"));
    assert!(!holds(
        "inside(point(0, 1), cone(self, point(9, 1), 30, 1))"
    ));
}

#[test]
fn the_checker_counts_its_arguments() {
    let text = format!(
        "{GAME}action \"bad\" {{\n label = \"Bad\"\n actor = being\n let {{\n x = route(self)\n }}\n}}\n"
    );
    let found = charming_rpg_dsl::load_sources(&[("game.charmrpg", text.as_str())], true)
        .err()
        .unwrap()
        .render();
    assert!(found.contains("`route` takes 2 arguments"), "{found}");
}
