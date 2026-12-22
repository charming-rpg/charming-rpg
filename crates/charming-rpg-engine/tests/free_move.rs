//! Free move: a player's token moved with no action, which is told of what
//! the rules would have said, and sets nothing off (see Free move in docs/engine/maps.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_dsl::geometry::Point;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind};
use charming_rpg_engine::world::{Edit, EntityId, Input};
use charming_rpg_engine::{Game, Outcome, Viewer};

mod support;
use support::{id, p, world};

const SYSTEM: &str = r##"
system "s" {
  name    = "S"
  version = "0.1.0"
  space {
    unit      = "foot"
    units     = "feet"
    free_move = SYSTEM_SAYS
  }
}

event "tick_tock" {}

entity_type "place" {
  is_map = true
}

entity_type "being" {
  attribute "HEARD" {
    type    = number
    default = 0
  }
  attribute "ROLLED" {
    type    = number
    default = 0
  }
  attribute "READY" {
    type    = bool
    default = true
  }
  token {
    blocks = true
  }
}

entity_type "lurker" {
  extends = being
  visible = false
}

action "walk" {
  label = "Walk"
  actor = being
  when  = self.position != null
  input "route" {
    path {
      limit = 15
    }
  }
  require {
    condition = self.READY
    reason    = "${self.name} is not ready."
  }
  effect "walk" {
    entity = self
    path   = input.route
  }
}

reaction "strike" {
  on    = engine.moved
  actor = being
  label = "Strike?"
  when  = trigger.target != self
  effect "change" {
    attribute = self.HEARD
    by        = 1
  }
}

rule "heard_a_step" {
  applies_to = being
  on         = engine.moved
  effect "change" {
    attribute = self.ROLLED
    by        = 1
  }
}

map "field" {
  type    = place
  name    = "Field"
  grid    = "square"
  columns = 10
  rows    = 4
  scale   = 5
  wall {
    points = [point(3, 0), point(3, 4)]
  }
}

map "beyond" {
  type    = place
  name    = "Beyond"
  grid    = "square"
  columns = 3
  rows    = 3
  scale   = 5
}

entity "red" {
  type     = being
  name     = "Red"
  location = field
  at       = point(1, 1)
}

entity "hidden" {
  type     = lurker
  name     = "Ghost"
  location = field
  at       = point(2, 2)
}

entity "tray_one" {
  type     = being
  name     = "Waiting"
  location = field
}

"##;

fn scenario(line: &str) -> String {
    format!(
        "scenario \"t\" {{\n  name   = \"T\"\n  system = s\n  players = [red, tray_one]\n  {line}\n}}\n"
    )
}

fn game(system_says: bool, line: &str) -> Game<MemoryStorage> {
    let text = SYSTEM.replace("SYSTEM_SAYS", if system_says { "true" } else { "false" });
    world(&format!("{text}{}", scenario(line)), 1)
}

fn set_by(game: &Game<MemoryStorage>) -> (bool, String) {
    let free = game.free_move_is();
    (free.on, free.set_by)
}

fn free(game: &mut Game<MemoryStorage>, mover: EntityId, to: Point) -> Outcome {
    game.free_move(mover, to, Answerer::Player).unwrap()
}

#[test]
fn it_is_settled_by_the_gm_then_the_scenario_then_the_system() {
    let g = game(false, "");
    assert_eq!(set_by(&g), (false, "system".to_string()));
    let g = game(true, "");
    assert_eq!(set_by(&g), (true, "system".to_string()));
    let mut g = game(true, "free_move = false");
    assert_eq!(set_by(&g), (false, "scenario".to_string()));
    g.edit(Edit::FreeMove { on: Some(true) }, None).unwrap();
    assert_eq!(set_by(&g), (true, "gm".to_string()));
    g.edit(Edit::FreeMove { on: None }, None).unwrap();
    assert_eq!(set_by(&g), (false, "scenario".to_string()));
    let said = g
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::FreeMoveSet { .. }))
        .count();
    assert_eq!(said, 2);
}

#[test]
fn it_sets_nothing_off_and_the_generator_does_not_move() {
    let mut g = game(true, "");
    let red = id(&g, "red");
    let rng = g.world().rng;
    let before = g.timeline().unwrap().len();
    assert!(matches!(
        free(&mut g, red, p(2, 1)),
        Outcome::Accepted { .. }
    ));
    assert_eq!(g.world().position(red), Some(p(2, 1)));
    assert_eq!(g.world().rng, rng);
    let new = &g.timeline().unwrap()[before..];
    assert_eq!(new.len(), 1, "{new:?}");
    let EntryKind::Moved { free: true, .. } = new[0].kind else {
        panic!("{:?}", new[0]);
    };
    assert_eq!(new[0].actor, "red");
    assert_eq!(g.world().reminders, Vec::new());
    assert_eq!(g.world().stopped, None);
}

#[test]
fn it_goes_through_walls_and_the_gm_is_told_what_it_broke() {
    let mut g = game(true, "");
    let red = id(&g, "red");
    assert_eq!(
        g.free_move_warnings(red, p(5, 1), Viewer::player(Some(red)))
            .unwrap(),
        ["That is 20 feet, and Red has 15 left."]
    );
    assert_eq!(
        g.free_move_warnings(red, p(3, 3), Viewer::player(Some(red)))
            .unwrap(),
        ["That is through a wall."],
    );
    free(&mut g, red, p(5, 1));
    assert_eq!(g.world().position(red), Some(p(5, 1)));
    let notes = &g.world().reminders;
    assert_eq!(notes.len(), 1);
    assert_eq!(
        notes[0].note,
        "Red made a free move to (5, 1). That is 20 feet, and Red has 15 left."
    );
    let id = notes[0].id;
    assert!(g.timeline().unwrap().iter().any(|e| e.id == id));
    let entries = g.timeline().unwrap().len();
    assert!(g.clear_reminder(id).unwrap());
    assert!(!g.clear_reminder(id).unwrap());
    assert!(g.world().reminders.is_empty());
    assert_eq!(g.timeline().unwrap().len(), entries);
}

#[test]
fn a_warning_to_the_mover_comes_only_from_what_they_know() {
    let mut g = game(true, "");
    let red = id(&g, "red");
    let goal = p(2, 2);
    assert!(
        g.free_move_warnings(red, goal, Viewer::player(Some(red)))
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        g.free_move_warnings(red, goal, Viewer::gm(Some(red)))
            .unwrap(),
        ["Something is in the way there."],
    );
    free(&mut g, red, goal);
    assert!(g.world().reminders[0].note.contains("in the way"));
}

#[test]
fn what_stops_an_action_is_a_warning_too() {
    let mut g = game(true, "");
    let red = id(&g, "red");
    let set = Edit::Set {
        entity: red,
        attribute: "READY".into(),
        value: charming_rpg_engine::world::Value::Bool(false),
    };
    g.edit(set, None).unwrap();
    assert_eq!(
        g.free_move_warnings(red, p(2, 1), Viewer::player(Some(red)))
            .unwrap(),
        ["Red is not ready."],
    );
}

#[test]
fn it_is_refused_what_a_walk_is_refused_and_says_nothing_of_why() {
    let mut g = game(true, "");
    let red = id(&g, "red");
    let waiting = id(&g, "tray_one");
    // Off the map, as an unseen cell will be.
    let Outcome::Rejected { reason } = free(&mut g, red, p(50, 1)) else {
        panic!();
    };
    assert_eq!(reason, "There is nothing there to aim at.");
    // Not standing anywhere.
    let Outcome::Rejected { reason } = free(&mut g, waiting, p(5, 1)) else {
        panic!();
    };
    assert_eq!(reason, "Waiting is not standing on a map.");
    assert!(g.timeline().unwrap().iter().any(|e| matches!(
        &e.kind,
        EntryKind::RejectedAction { action, .. } if action == "free move"
    )));
}

#[test]
fn it_is_refused_while_a_prompt_waits() {
    let mut g = game(true, "");
    let red = id(&g, "red");
    let input = Input::Path {
        path: vec![p(2, 1)],
        version: None,
    };
    let inputs = BTreeMap::from([("route".to_string(), input)]);
    let waiting = g
        .submit_as(Some(red), "walk", &inputs, Answerer::Player)
        .unwrap();
    assert!(matches!(waiting, Outcome::Waiting { .. }), "{waiting:?}");
    let Outcome::Rejected { reason } = free(&mut g, red, p(0, 0)) else {
        panic!();
    };
    assert!(reason.contains("Answer it first"), "{reason}");
}

#[test]
fn a_turn_is_refused_while_a_prompt_waits_saying_what_is_waited_for() {
    let mut g = game(true, "");
    let red = id(&g, "red");
    let input = Input::Path {
        path: vec![p(2, 1)],
        version: None,
    };
    let inputs = BTreeMap::from([("route".to_string(), input)]);
    let waiting = g
        .submit_as(Some(red), "walk", &inputs, Answerer::Player)
        .unwrap();
    assert!(matches!(waiting, Outcome::Waiting { .. }), "{waiting:?}");
    let Outcome::Rejected { reason } = g.rules_take_turn().unwrap() else {
        panic!();
    };
    assert!(reason.contains("'s question waits: "), "{reason}");
    assert!(reason.contains("Answer it first"), "{reason}");
}

#[test]
fn a_moved_token_is_where_a_later_walk_starts_and_the_choice_is_kept() {
    let mut g = game(true, "");
    let red = id(&g, "red");
    free(&mut g, red, p(0, 0));
    let reach = g
        .reach(red, "walk", Viewer::player(Some(red)))
        .unwrap()
        .unwrap();
    assert_eq!(reach.start, p(0, 0));
}

#[test]
fn a_distance_too_far_is_said_in_the_larger_units_of_space() {
    let text = SYSTEM.replace("SYSTEM_SAYS", "true").replace(
        "units     = \"feet\"",
        "units     = \"feet\"\n    larger \"rod\" {\n      of = 10\n    }",
    );
    let g = world(&format!("{text}{}", scenario("")), 1);
    let red = id(&g, "red");
    assert_eq!(
        g.free_move_warnings(red, p(5, 1), Viewer::player(Some(red)))
            .unwrap(),
        ["That is 2 rods, and Red has 15 left."]
    );
    // The map the page is sent carries them, for it to say them as well
    let field = id(&g, "field");
    let map = g
        .map_for(field, Viewer::player(Some(red)))
        .unwrap()
        .unwrap();
    assert_eq!(map.larger.len(), 1);
    assert_eq!(map.larger[0].units, "rods");
    assert_eq!(
        map.words()
            .said(charming_rpg_dsl::decimal::Decimal::parse("25").unwrap()),
        "2 rods and 5 feet"
    );
}

#[test]
fn a_map_may_say_free_move_is_off_for_itself_where_the_gm_has_not_said() {
    let text = SYSTEM.replace("SYSTEM_SAYS", "false");
    let text = text.replace(
        "map \"beyond\" {\n",
        "map \"beyond\" {\n  free_move = false\n",
    );
    let mut g = world(&format!("{text}{}", scenario("free_move = true")), 1);
    let (field, beyond) = (id(&g, "field"), id(&g, "beyond"));
    // The scenario's is on, and the map which says otherwise for itself is told apart
    assert_eq!(set_by(&g), (true, "scenario".to_string()));
    assert!(g.free_move_on(field));
    assert!(!g.free_move_on(beyond));
    assert_eq!(g.free_move_is().maps.get(&beyond.0), Some(&false));
    assert_eq!(g.free_move_is().maps.get(&field.0), None);
    // The GM's switch is the world's, and holds on every map
    g.edit(Edit::FreeMove { on: Some(true) }, None).unwrap();
    assert!(g.free_move_on(beyond));
    assert!(g.free_move_is().maps.is_empty());
    g.edit(Edit::FreeMove { on: Some(false) }, None).unwrap();
    assert!(!g.free_move_on(field));
    // And back to what the map says
    g.edit(Edit::FreeMove { on: None }, None).unwrap();
    assert!(g.free_move_on(field));
    assert!(!g.free_move_on(beyond));
}
