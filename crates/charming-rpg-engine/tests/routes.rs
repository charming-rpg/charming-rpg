//! Paths: finding a route, what a client can send, and `reach` (see Paths in
//! docs/engine/maps.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::{BTreeMap, BTreeSet};

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::{Area, Grid, Orientation, Point};
use charming_rpg_dsl::paths::{KnownMap, MAX_STEPS, RouteStep, search};
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind};
use charming_rpg_engine::world::{EntityId, Input, Inputs, TickStart, Value};
use charming_rpg_engine::{Game, Outcome, Viewer};

mod support;
use support::{content, id, p, read, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
  space {
    unit      = "foot"
    diagonals = [1, 2]
  }
}
entity_type "place" {
  is_map = true
}
entity_type "being" {
  attribute "MOVE" {
    type    = number
    default = 30
  }
  attribute "WHY" {
    type    = string
    default = ""
  }
  attribute "MARK" {
    type    = point
    default = null
  }
  attribute "SHAPE" {
    type    = string
    default = ""
  }
  attribute "FRIEND" {
    type    = bool
    default = true
  }
  token {
    blocks = !mover.FRIEND || !self.FRIEND
  }
}
entity_type "lurker" {
  extends = being
  visible = viewer == self
}
function "terrain_cost" {
  param "names" {}
  value = contains(param.names, "mud") ? 3 : 1
}
event "arrived" {}
rule "note" {
  applies_to = being
  on         = arrived
  effect "set" {
    attribute = self.WHY
    value     = default(trigger.stopped, "arrived")
  }
}
action "walk" {
  label = "Walk"
  actor = being
  free  = true
  when  = self.position != null
  input "route" {
    path {
      limit = self.MOVE
      cost  = terrain_cost(each.terrain) * each.distance
    }
  }
  require {
    condition = input.route == null || length(input.route) != 3
    reason    = "Not three steps"
  }
  effect "walk" {
    entity = self
    path   = input.route
    spends = self.MOVE
    then   = arrived
  }
}
action "sneak" {
  label = "Sneak"
  actor = being
  input "route" {
    path {
      limit   = self.MOVE
      through = false
    }
  }
  effect "walk" {
    entity = self
    path   = input.route
    then   = arrived
  }
}
action "blink" {
  label = "Blink"
  actor = being
  input "there" {
    point {
      from  = self
      range = 15
      where = each == null
    }
  }
  effect "move" {
    entity = self
    at     = input.there
  }
}
action "blast" {
  label = "Blast"
  actor = being
  input "where" {
    area {
      shape = circle(each, 5)
      from  = self
      range = 20
      needs = "sight"
    }
  }
  effect "set" {
    attribute = self.SHAPE
    value     = "${input.where}"
  }
}
# An area which reads the input chosen before it, as Confusion's Sphere
# grows with its slot
action "grow" {
  label = "Grow"
  actor = being
  input "size" {
    label   = "How big?"
    options = [1, 2, 3]
  }
  input "where" {
    area {
      shape = circle(each, input.size * 5)
      from  = self
      range = 10 + input.size * 5
      ask   = "A ${input.size * 5}-foot circle. Go on?"
    }
  }
  effect "set" {
    attribute = self.SHAPE
    value     = "${input.where}"
  }
}
# A point which reads the inputs chosen before it, as a wall's end is
# within its length of its start
action "span" {
  label = "Span"
  actor = being
  input "long" {
    label   = "How long?"
    options = [1, 2]
  }
  input "start" {
    point {
      range = 20
    }
  }
  input "end" {
    point {
      from  = input.start
      range = input.long * 5
      where = each == null || input.long > 1
    }
  }
  effect "set" {
    attribute = self.SHAPE
    value     = "${input.start} to ${input.end}"
  }
}
action "bomb" {
  label = "Bomb"
  actor = being
  input "where" {
    area {
      shape = circle(each, 15)
      from  = self
      range = 60
      ask   = length(caught) == 0 ? "" : "${join([for e in caught : e.name], " and ")} would be caught. Go on?"
    }
  }
  effect "set" {
    attribute = self.SHAPE
    value     = "boom"
  }
}
map "field" {
  type    = place
  name    = "Field"
  grid    = "square"
  columns = 8
  rows    = 8
  scale   = 5
  wall {
    points = [point(3, 0), point(3, 2)]
  }
  terrain "mud" {
    cells = [point(1, 3), point(2, 3)]
  }
}
entity "uugh" {
  type     = being
  name     = "Uugh"
  location = field
  at       = point(1, 1)
}
entity "wall_of_ugg" {
  type     = being
  name     = "Ugg"
  location = field
  at       = point(5, 5)
  FRIEND   = false
}
entity "grue" {
  type     = lurker
  name     = "Grue"
  location = field
  at       = point(1, 5)
  FRIEND   = false
}
scenario "t" {
  name   = "T"
  system = s
  player = uugh
}
"#;

fn path(points: &[Point]) -> Inputs {
    BTreeMap::from([(
        "route".to_string(),
        Input::Path {
            path: points.to_vec(),
            version: None,
        },
    )])
}

fn take(game: &mut Game<MemoryStorage>, action: &str, inputs: &Inputs) -> Outcome {
    let uugh = id(game, "uugh");
    game.submit_as(Some(uugh), action, inputs, Answerer::Player)
        .unwrap()
}

fn refused(outcome: Outcome) -> String {
    match outcome {
        Outcome::Rejected { reason } => reason,
        other => panic!("{other:?}"),
    }
}

fn as_uugh(game: &Game<MemoryStorage>) -> Viewer {
    Viewer::player(Some(id(game, "uugh")))
}

#[test]
fn an_action_with_a_path_is_listed_once_and_says_what_it_wants() {
    let game = world(GAME, 1);
    let actions = game.actions();
    let walk = actions.iter().find(|o| o.action == "walk").unwrap();
    assert!(walk.inputs.is_empty());
    assert_eq!(walk.wants["route"].kind, "path");
    assert_eq!(walk.unavailable, None);
    let text = serde_json::to_value(walk).unwrap();
    assert_eq!(text["wants"]["route"]["kind"], "path");
    let blink = actions.iter().find(|o| o.action == "blink").unwrap();
    assert_eq!(blink.wants["there"].kind, "point");
}

#[test]
fn a_route_is_taken_and_recorded_in_full_with_the_maps_version() {
    let mut game = world(GAME, 1);
    let route = [p(2, 1), p(2, 2)];
    assert!(matches!(
        take(&mut game, "walk", &path(&route)),
        Outcome::Accepted { .. }
    ));
    assert_eq!(game.world().position(id(&game, "uugh")), Some(p(2, 2)));
    assert_eq!(read(&game, "uugh", "MOVE"), Value::whole(20));
    let recorded = game.timeline().unwrap().iter().find_map(|e| match &e.kind {
        EntryKind::Action { inputs, .. } => Some(inputs.clone()),
        _ => None,
    });
    assert_eq!(
        recorded.unwrap()["route"],
        Input::Path {
            path: route.to_vec(),
            version: Some(0)
        }
    );
}

#[test]
fn a_cost_reads_the_terrain_and_the_limit_refuses_and_says_why() {
    let mut game = world(GAME, 1);
    // Mud costs 15 a step, so two of them and a step on the grass is 35.
    let route = [p(1, 2), p(1, 3), p(2, 3)];
    let reason = refused(take(&mut game, "sneak", &path(&[p(9, 9)])));
    assert!(reason.contains("(9, 9) is not on this map"), "{reason}");
    let reason = refused(take(
        &mut game,
        "walk",
        &path(&[route[0], route[1], p(2, 3), p(3, 3)]),
    ));
    assert!(reason.contains("costs 40"), "{reason}");
    assert!(reason.contains("Uugh can go 30"), "{reason}");
    let reason = refused(take(&mut game, "walk", &path(&[p(3, 3)])));
    assert!(reason.contains("is not next to"), "{reason}");
    let rejected = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::RejectedAction { .. }))
        .count();
    assert_eq!(rejected, 3);
}

#[test]
fn a_requirement_can_read_the_route() {
    let mut game = world(GAME, 1);
    let reason = refused(take(&mut game, "walk", &path(&[p(1, 2), p(1, 3), p(1, 2)])));
    assert_eq!(reason, "Not three steps");
}

#[test]
fn asking_with_nothing_is_refused() {
    let mut game = world(GAME, 1);
    let reason = refused(take(&mut game, "walk", &BTreeMap::new()));
    assert_eq!(reason, "This action needs a path.");
}

#[test]
fn through_false_refuses_what_is_known_and_through_lets_it_be_tried() {
    let mut game = world(GAME, 1);
    // The wall at x = 3.
    let route = [p(2, 1), p(3, 1), p(4, 1)];
    let reason = refused(take(&mut game, "sneak", &path(&route)));
    assert!(reason.contains("in the way"), "{reason}");
    // Tried anyway, the walk stops at it, and pays for what it did.
    assert!(matches!(
        take(&mut game, "walk", &path(&route[..2])),
        Outcome::Accepted { .. }
    ));
    assert_eq!(game.world().position(id(&game, "uugh")), Some(p(2, 1)));
    assert_eq!(read(&game, "uugh", "WHY"), Value::String("blocked".into()));
    assert_eq!(read(&game, "uugh", "MOVE"), Value::whole(25));
}

#[test]
fn a_walk_meets_something_unseen_and_stops_without_a_refusal() {
    let mut game = world(GAME, 1);
    let uugh = id(&game, "uugh");
    // The Grue at (1, 5) cannot be seen, so it is not on the map as Uugh
    // knows it, and even a walk which will not go through what is known of
    // is taken up to it.
    let route = [p(1, 2), p(1, 3), p(1, 4), p(1, 5)];
    let known = game.known_map(uugh, as_uugh(&game)).unwrap().unwrap();
    assert!(known.enterable(p(1, 5)));
    assert!(!known.enterable(p(5, 5)));
    let outcome = take(&mut game, "sneak", &path(&route));
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(game.world().position(uugh), Some(p(1, 4)));
    assert_eq!(read(&game, "uugh", "WHY"), Value::String("blocked".into()));
    // The GM's map knows it is there.
    let known = game
        .known_map(uugh, Viewer::gm(Some(uugh)))
        .unwrap()
        .unwrap();
    assert!(!known.enterable(p(1, 5)));
}

#[test]
fn a_route_is_searched_on_what_the_viewer_knows() {
    let game = world(GAME, 1);
    let uugh = id(&game, "uugh");
    let reach = game.reach(uugh, "walk", as_uugh(&game)).unwrap().unwrap();
    assert!(reach.cells.contains_key(&p(1, 4)));
    // Past the hidden Grue, and only there, which gives away nothing.
    assert!(reach.cells.contains_key(&p(1, 5)));
    assert!(!reach.cells.contains_key(&p(5, 5)));
    let gm = game
        .reach(uugh, "walk", Viewer::gm(Some(uugh)))
        .unwrap()
        .unwrap();
    assert!(!gm.cells.contains_key(&p(1, 5)));
    // By the mud, at 15 a step, costs more than around it.
    let cell = &reach.cells[&p(2, 4)];
    assert_eq!(cell.cost, Decimal::from_int(20).unwrap());
    let route = game
        .find_route(uugh, "walk", p(4, 1), as_uugh(&game))
        .unwrap();
    assert!(route.is_some());
    let route = route.unwrap();
    assert_eq!(route.last(), Some(&p(4, 1)));
    assert!(!route.contains(&p(3, 0)));
    assert!(reach.cells.values().all(|c| c.cost <= reach.limit.unwrap()));
    assert_eq!(game.reach(uugh, "blink", as_uugh(&game)).unwrap(), None);
    // A route found is one the server takes.
    let mut game = game;
    let found = game
        .find_route(uugh, "walk", p(0, 3), as_uugh(&game))
        .unwrap()
        .unwrap();
    let outcome = take(&mut game, "walk", &path(&found));
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(game.world().position(uugh), Some(p(0, 3)));
}

fn open_map(columns: u32, rows: u32, diagonals: &[u64]) -> KnownMap {
    KnownMap {
        grid: Grid::Square {
            columns,
            rows,
            scale: Decimal::from_int(5).unwrap(),
        },
        diagonals: diagonals.to_vec(),
        walls: Vec::new(),
        blocked: Default::default(),
        crowded: Default::default(),
        size: Decimal::from_int(1).unwrap(),
        cells: None,
    }
}

fn distance_only(step: &RouteStep) -> Result<Decimal, ()> {
    Ok(step.distance)
}

#[test]
fn ties_are_broken_by_steps_then_turns_then_y_then_x_of_the_first_step_that_differs() {
    let known = open_map(6, 6, &[1]);
    let reach = search(&known, p(0, 0), None, distance_only).unwrap();
    // Three steps, by any order of two diagonals and a straight one. The
    // first step with the lowest `y`, then `x`, goes along the top.
    assert_eq!(
        reach.route_to(p(3, 2)).unwrap(),
        vec![p(1, 0), p(2, 1), p(3, 2)]
    );
    // Three ways turn once, so the one which is straight along the row for
    // as long as it can goes first (see a_tie_keeps_to_the_straight_line)
    let reach = search(&known, p(2, 2), None, distance_only).unwrap();
    assert_eq!(
        reach.route_to(p(5, 3)).unwrap(),
        vec![p(3, 2), p(4, 2), p(5, 3)]
    );
    assert_eq!(reach.route_to(p(2, 2)).unwrap(), Vec::<Point>::new());
}

/// A walk along a row or a diagonal where every way costs the same keeps to
/// the line, not a zigzag up and down it (a play-test of a fifth edition scenario, where
/// A fifth edition game's 5-foot diagonals made a four-square walk bend three times).
#[test]
fn a_tie_keeps_to_the_straight_line() {
    let known = open_map(8, 8, &[1]);
    let reach = search(&known, p(1, 4), None, distance_only).unwrap();
    assert_eq!(
        reach.route_to(p(5, 4)).unwrap(),
        vec![p(2, 4), p(3, 4), p(4, 4), p(5, 4)]
    );
    let reach = search(&known, p(0, 0), None, distance_only).unwrap();
    assert_eq!(
        reach.route_to(p(4, 4)).unwrap(),
        vec![p(1, 1), p(2, 2), p(3, 3), p(4, 4)]
    );
    // One turn at least, but no more, along the top
    assert_eq!(
        reach.route_to(p(5, 2)).unwrap(),
        vec![p(1, 0), p(2, 0), p(3, 0), p(4, 1), p(5, 2)]
    );
}

#[test]
fn what_a_client_draws_from_reach_is_the_route_which_is_taken() {
    // On a pattern of diagonals, the best way to some cells goes by a cell
    // reached the worse way, which `previous` alone cannot say.
    let mut known = open_map(7, 7, &[1, 2]);
    known.blocked = BTreeSet::from([p(1, 1), p(1, 2), p(1, 3), p(2, 1), p(3, 2), p(4, 2)]);
    let reach = search(&known, p(0, 0), None, distance_only).unwrap();
    assert!(
        reach.cells.values().any(|c| c.route.is_some()),
        "this map no longer needs `route`"
    );
    for cell in reach.cells.keys() {
        assert_eq!(reach.drawn_route(*cell), reach.route_to(*cell), "{cell:?}");
    }
    // One entry never needs it.
    let plain = open_map(9, 9, &[1]);
    let reach = search(&plain, p(0, 0), None, distance_only).unwrap();
    assert!(reach.cells.values().all(|c| c.route.is_none()));
}

#[test]
fn a_diagonal_pattern_is_part_of_the_search() {
    let known = open_map(10, 10, &[1, 2]);
    let reach = search(&known, p(0, 0), None, distance_only).unwrap();
    // 5, then 10, then 5: 20, in either order of the steps.
    assert_eq!(reach.cells[&p(3, 3)].cost, Decimal::from_int(20).unwrap());
    assert_eq!(reach.cells[&p(4, 4)].cost, Decimal::from_int(30).unwrap());
    // With a straight step first the pattern does not move.
    assert_eq!(reach.cells[&p(4, 3)].cost, Decimal::from_int(25).unwrap());
}

#[test]
fn a_route_past_the_step_limit_is_not_found() {
    let known = open_map(300, 1, &[1]);
    let reach = search(&known, p(0, 0), None, distance_only).unwrap();
    let last = i64::try_from(MAX_STEPS).unwrap();
    assert!(reach.cells.contains_key(&p(last, 0)));
    assert!(!reach.cells.contains_key(&p(last + 1, 0)));
}

#[test]
fn a_large_token_needs_room_along_the_whole_route() {
    let mut known = open_map(6, 6, &[1]);
    known.size = Decimal::from_int(2).unwrap();
    known.blocked.insert(p(3, 1));
    let reach = search(&known, p(0, 0), None, distance_only).unwrap();
    // Standing at (2, 0) or (2, 1), or anywhere covering (3, 1), is no good,
    // and it cannot hang over the edge.
    assert!(!reach.cells.contains_key(&p(2, 0)));
    assert!(!reach.cells.contains_key(&p(3, 1)));
    assert!(!reach.cells.contains_key(&p(5, 0)));
    assert!(reach.cells.contains_key(&p(4, 0)));
}

#[test]
fn a_cell_someone_crowds_is_passed_through_and_not_stopped_on() {
    let mut known = open_map(5, 1, &[1]);
    known.crowded.insert(p(2, 0));
    let reach = search(&known, p(0, 0), None, distance_only).unwrap();
    assert!(!reach.cells[&p(2, 0)].can_stop);
    assert!(reach.cells[&p(3, 0)].can_stop);
}

#[test]
fn hex_routes_go_by_neighbours() {
    let known = KnownMap {
        grid: Grid::Hex {
            columns: 6,
            rows: 6,
            scale: Decimal::from_int(5).unwrap(),
            orientation: Orientation::Flat,
        },
        ..open_map(1, 1, &[1])
    };
    let reach = search(&known, p(2, 2), None, distance_only).unwrap();
    assert_eq!(reach.cells[&p(3, 3)].steps, 2);
    assert_eq!(reach.cells[&p(3, 3)].cost, Decimal::from_int(10).unwrap());
}

#[test]
fn a_point_input_keeps_to_its_range_and_where() {
    let mut game = world(GAME, 1);
    let there = |point: Point| {
        BTreeMap::from([(
            "there".to_string(),
            Input::Point {
                point,
                version: None,
            },
        )])
    };
    let reason = refused(take(&mut game, "blink", &there(p(7, 7))));
    assert!(reason.contains("further than 15"), "{reason}");
    let outcome = take(&mut game, "blink", &there(p(3, 3)));
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    let reason = refused(take(&mut game, "blink", &there(p(5, 5))));
    assert_eq!(reason, "That cannot be chosen.");
    // The Grue is not known of, so `each` is null there, and it is allowed.
    let outcome = take(&mut game, "blink", &there(p(1, 5)));
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
}

#[test]
fn an_area_input_is_worked_out_from_the_point_chosen_and_recorded() {
    let mut game = world(GAME, 1);
    let blast = |area: Point| {
        BTreeMap::from([(
            "where".to_string(),
            Input::Area {
                area,
                shape: None,
                version: None,
            },
        )])
    };
    let reason = refused(take(&mut game, "blast", &blast(p(4, 1))));
    assert!(reason.contains("no clear line for sight"), "{reason}");
    let outcome = take(&mut game, "blast", &blast(p(2, 2)));
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    let recorded = game.timeline().unwrap().iter().find_map(|e| match &e.kind {
        EntryKind::Action { inputs, .. } => Some(inputs.clone()),
        _ => None,
    });
    assert_eq!(
        recorded.unwrap()["where"],
        Input::Area {
            area: p(2, 2),
            shape: Some(Area::Circle {
                centre: p(2, 2),
                radius: Decimal::from_int(5).unwrap(),
            }),
            version: Some(0),
        }
    );
    assert_eq!(read(&game, "uugh", "SHAPE"), Value::String("(area)".into()));
}

#[test]
fn an_area_asks_who_it_catches_of_those_the_viewer_knows_and_none_where_it_catches_no_one() {
    let game = world(GAME, 1);
    let (uugh, player) = (id(&game, "uugh"), as_uugh(&game));
    let asked = |viewer: Viewer, at: Point| {
        game.area_for(uugh, "bomb", at, viewer, &Default::default())
            .unwrap()
            .unwrap()
            .ask
    };
    // Uugh sees itself and Ugg, not the Grue, which only it sees
    assert_eq!(
        asked(player, p(3, 3)).as_deref(),
        Some("Uugh and Ugg would be caught. Go on?")
    );
    // The GM is told of all of them
    let everyone = Viewer::gm(Some(uugh));
    let said = asked(everyone, p(3, 3)).unwrap();
    assert!(said.contains("Grue"), "{said}");
    // Where it catches no one, or an action asks nothing, there is none
    assert_eq!(asked(player, p(7, 0)), None);
    let blast = game
        .area_for(uugh, "blast", p(2, 2), player, &Default::default())
        .unwrap();
    assert_eq!(blast.unwrap().ask, None);
    // The browser's preview of the same area carries no question
    let text = serde_json::to_string(
        &game
            .area_for(uugh, "blast", p(2, 2), player, &Default::default())
            .unwrap(),
    )
    .unwrap();
    assert!(!text.contains("\"ask\""), "{text}");
}

#[test]
fn a_measured_map_takes_corners_and_no_leg_crosses_a_wall() {
    let measured = GAME
        .replace(
            "  grid    = \"square\"\n  columns = 8\n  rows    = 8\n  scale   = 5",
            "  grid    = \"measured\"\n  width   = 40\n  height  = 40\n  step    = 5",
        )
        .replace(
            "  wall {\n    points = [point(3, 0), point(3, 2)]\n  }\n  terrain \"mud\" {\n    cells = [point(1, 3), point(2, 3)]\n  }",
            "  wall {\n    points = [point(20, 0), point(20, 10)]\n  }",
        )
        .replace("at       = point(1, 1)", "at       = point(11, 5)");
    let mut game = world(&measured, 1);
    let uugh = id(&game, "uugh");
    let reach = game.reach(uugh, "walk", as_uugh(&game)).unwrap().unwrap();
    assert!(reach.cells.is_empty());
    assert_eq!(reach.limit, Decimal::from_int(30));
    let reason = refused(take(&mut game, "walk", &path(&[p(25, 5)])));
    assert!(reason.contains("in the way"), "{reason}");
    let outcome = take(&mut game, "walk", &path(&[p(11, 15), p(14, 15)]));
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(game.world().position(uugh), Some(p(14, 15)));
    // 10 straight down, in two steps, and 3 across, in one shorter step.
    assert_eq!(read(&game, "uugh", "MOVE"), Value::whole(17));
    let steps = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::Moved { .. }))
        .count();
    assert_eq!(steps, 3);
}

#[test]
fn a_stopped_tick_holds_a_path_and_runs_it_again() {
    let prompting = GAME.replace(
        "scenario \"t\" {",
        r#"reaction "shout" {
  actor = being
  on    = engine.moved
  label = "Shout?"
}
scenario "t" {"#,
    );
    let mut game = world(&prompting, 1);
    let route = [p(1, 2)];
    let outcome = take(&mut game, "walk", &path(&route));
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    let stopped = game.world().stopped.clone().unwrap();
    let text = serde_json::to_string(&stopped).unwrap();
    let read: charming_rpg_engine::world::Stopped = serde_json::from_str(&text).unwrap();
    assert_eq!(read, stopped);
    let TickStart::Action {
        inputs, recorded, ..
    } = &read.start
    else {
        panic!();
    };
    assert_eq!(inputs["route"], Value::List(vec![Value::Point(p(1, 2))]));
    assert!(matches!(recorded["route"], Input::Path { .. }));
    game.answer(false, Answerer::Player).unwrap();
    assert_eq!(game.world().position(id(&game, "uugh")), Some(p(1, 2)));
}

#[test]
fn what_was_stored_before_inputs_widened_still_reads() {
    // An action on an old Timeline, with its input a bare id.
    let old = r#"{"Action":{"action":"go_to","inputs":{"target":3}}}"#;
    let kind: EntryKind = serde_json::from_str(old).unwrap();
    let EntryKind::Action { inputs, .. } = &kind else {
        panic!();
    };
    assert_eq!(inputs["target"], Input::Entity(EntityId(3)));
    assert_eq!(
        serde_json::to_value(&kind).unwrap()["Action"]["inputs"]["target"],
        3
    );
    let rejected = r#"{"RejectedAction":{"action":"go_to","inputs":{"target":3},"reason":[]}}"#;
    assert!(serde_json::from_str::<EntryKind>(rejected).is_ok());
    let moved = r#"{"Moved":{"from":1,"from_holder":null,"to":2,"to_holder":null}}"#;
    assert!(serde_json::from_str::<EntryKind>(moved).is_ok());
    // And as it is kept now, with what has no value left out
    let moved = r#"{"Moved":{"from":1,"to":2}}"#;
    assert!(serde_json::from_str::<EntryKind>(moved).is_ok());
    // A client's path, as docs/API.md will say.
    let client = r#"{"route": {"path": [["3", "4"], ["4", "4"]]}}"#;
    let inputs: Inputs = serde_json::from_str(client).unwrap();
    assert_eq!(
        inputs["route"],
        Input::Path {
            path: vec![p(3, 4), p(4, 4)],
            version: None
        }
    );
}

#[test]
fn bonk_field_plays_on_a_map() {
    let defs =
        charming_rpg_dsl::load_game(&content("systems/uugh"), &content("scenarios/bonk_field"))
            .unwrap_or_else(|f| panic!("{}", f.render()));
    let mut game = Game::create_seeded(
        defs,
        MemoryStorage::default(),
        Box::new(charming_rpg_engine::storage::FixedClock(0)),
        1,
    )
    .unwrap();
    let uugh = id(&game, "uugh");
    assert!(!game.actions().iter().any(|o| o.action == "walk"));
    game.submit("wake_up", &BTreeMap::new()).unwrap();
    let walk = game.actions();
    let walk = walk.iter().find(|o| o.action == "walk").unwrap();
    assert_eq!(walk.wants["route"].kind, "path");
    // Out of the cave, by the gap in its wall.
    let viewer = Viewer::player(Some(uugh));
    let route = game
        .find_route(uugh, "walk", p(8, 4), viewer)
        .unwrap()
        .unwrap();
    assert_eq!(route.len(), 6);
    let outcome = game.submit("walk", &path(&route)).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(game.world().position(uugh), Some(p(8, 4)));
    assert_eq!(game.event_log().last().unwrap(), "Uugh walk.");
}

#[test]
fn an_area_reads_the_inputs_chosen_before_it_in_its_shape_range_and_ask() {
    let mut game = world(GAME, 1);
    let (uugh, player) = (id(&game, "uugh"), as_uugh(&game));
    let size = |n: i64| {
        BTreeMap::from([(
            "size".to_string(),
            Input::of(&Value::Number(Decimal::from_int(n).unwrap())),
        )])
    };
    let cells = |n: i64, at: Point| {
        let model = game
            .area_for(uugh, "grow", at, player, &size(n))
            .unwrap()
            .unwrap();
        (model.cells.len(), model.refused, model.ask)
    };
    // The bigger the size, the more the area covers, and the question says it
    let (small, refused_small, ask_small) = cells(1, p(2, 2));
    let (big, refused_big, ask_big) = cells(3, p(2, 2));
    assert!(refused_small.is_none() && refused_big.is_none());
    assert!(small < big, "{small} {big}");
    assert_eq!(ask_small.as_deref(), Some("A 5-foot circle. Go on?"));
    assert_eq!(ask_big.as_deref(), Some("A 15-foot circle. Go on?"));
    // Its range reads it too: further than 15 is refused at size 1 only
    let near = game
        .area_for(uugh, "grow", p(4, 1), player, &size(1))
        .unwrap()
        .unwrap();
    let far = game
        .area_for(uugh, "grow", p(5, 1), player, &size(1))
        .unwrap()
        .unwrap();
    let wide = game
        .area_for(uugh, "grow", p(5, 1), player, &size(3))
        .unwrap()
        .unwrap();
    assert!(near.refused.is_none());
    assert!(
        far.refused
            .as_deref()
            .is_some_and(|r| r.contains("further than 15")),
        "{far:?}"
    );
    assert!(wide.refused.is_none(), "{wide:?}");
    // The cells which can be chosen grow with it
    let lit = |n: i64| {
        game.choices(uugh, "grow", player, &size(n))
            .unwrap()
            .unwrap()
            .len()
    };
    assert!(lit(1) < lit(3), "{} {}", lit(1), lit(3));
    // Chosen with a size no option is, nothing can be chosen, and nothing is covered
    let none = game
        .choices(uugh, "grow", player, &size(9))
        .unwrap()
        .unwrap();
    assert!(none.is_empty());
    let refused = game
        .area_for(uugh, "grow", p(2, 2), player, &size(9))
        .unwrap()
        .unwrap();
    assert!(
        refused.refused.is_some() && refused.cells.is_empty(),
        "{refused:?}"
    );
    // Taking it records the shape which size made
    let mut given = size(2);
    given.insert(
        "where".into(),
        Input::Area {
            area: p(2, 2),
            shape: None,
            version: None,
        },
    );
    let outcome = take(&mut game, "grow", &given);
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    let recorded = game.timeline().unwrap().iter().find_map(|e| match &e.kind {
        EntryKind::Action { inputs, .. } => Some(inputs.clone()),
        _ => None,
    });
    assert_eq!(
        recorded.unwrap()["where"],
        Input::Area {
            area: p(2, 2),
            shape: Some(Area::Circle {
                centre: p(2, 2),
                radius: Decimal::from_int(10).unwrap(),
            }),
            version: Some(0),
        }
    );
}

/// A point's `from`, `range` and `where` read the inputs chosen before it,
/// as an area's do, and the map lights the input asked for next, not the
/// first (see Inputs from a client in docs/dsl/actions.md).
#[test]
fn a_point_reads_the_inputs_chosen_before_it_in_its_from_range_and_where() {
    let mut game = world(GAME, 1);
    let (uugh, player) = (id(&game, "uugh"), as_uugh(&game));
    let chosen = |long: i64, start: Option<Point>| {
        let mut given = BTreeMap::from([(
            "long".to_string(),
            Input::of(&Value::Number(Decimal::from_int(long).unwrap())),
        )]);
        if let Some(start) = start {
            given.insert(
                "start".into(),
                Input::Point {
                    point: start,
                    version: None,
                },
            );
        }
        given
    };
    let lit = |given: &Inputs| -> BTreeSet<Point> {
        game.choices(uugh, "span", player, given)
            .unwrap()
            .unwrap()
            .into_iter()
            .collect()
    };
    // The start is lit within 20 of Uugh, whatever the length
    let starts = lit(&chosen(1, None));
    assert_eq!(starts, lit(&chosen(2, None)));
    assert!(starts.contains(&p(4, 4)) && !starts.contains(&p(7, 7)));
    // The end is lit from the start, as far as the length chosen
    let short = lit(&chosen(1, Some(p(4, 4))));
    let long = lit(&chosen(2, Some(p(4, 4))));
    assert!(short.contains(&p(4, 5)), "{short:?}");
    assert!(!short.contains(&p(6, 4)) && long.contains(&p(6, 4)));
    assert!(long.contains(&p(6, 5)) && !long.contains(&p(6, 6)) && !long.contains(&p(1, 1)));
    // Asked what comes next with the start chosen, it is the end
    let next = game
        .choosing(uugh, "span", &chosen(1, Some(p(4, 4))), Answerer::Player)
        .unwrap();
    assert_eq!(next.unavailable, None);
    assert_eq!(next.next.map(|n| n.name).as_deref(), Some("end"));
    // Ugg stands at (5, 5): `where` refuses it at the short length only
    assert!(!short.contains(&p(5, 5)) && long.contains(&p(5, 5)));
    // Taken, the end is judged by the same inputs
    let with_end = |long: i64, end: Point| {
        let mut given = chosen(long, Some(p(4, 4)));
        given.insert(
            "end".into(),
            Input::Point {
                point: end,
                version: None,
            },
        );
        given
    };
    let reason = refused(take(&mut game, "span", &with_end(1, p(6, 4))));
    assert!(reason.contains("further than 5"), "{reason}");
    let reason = refused(take(&mut game, "span", &with_end(1, p(5, 5))));
    assert_eq!(reason, "That cannot be chosen.");
    let outcome = take(&mut game, "span", &with_end(2, p(6, 4)));
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(
        read(&game, "uugh", "SHAPE"),
        Value::String("(4, 4) to (6, 4)".into())
    );
}
