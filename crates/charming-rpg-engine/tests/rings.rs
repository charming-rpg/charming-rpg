//! A ring: an area with a hole in it, and a wall closed round a circle (see
//! Areas in Reading a map, and Walls, in docs/dsl/maps.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::Answerer;
use charming_rpg_engine::world::Value;
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{accepted, id, world};

const GAME: &str = r##"
system "s" {
  name    = "S"
  version = "0.1.0"
  space {
    unit  = "foot"
    units = "feet"
  }
}

entity_type "place" {
  is_map = true
}

entity_type "being" {
  attribute "SAW" {
    type    = bool
    default = false
  }
  attribute "IN_RING" {
    type    = bool
    default = false
  }
  attribute "NEAR" {
    type    = bool
    default = false
  }
}

# A ring of force: nothing passes it, and no one sees through it
entity_type "ring_of_force" {
  barrier {
    stops = ["move", "senses"]
  }
}

definition "ring_of_force" {
  type = ring_of_force
  name = "Ring of force"
}

action "raise" {
  label = "Raise a ring of force"
  actor = being
  effect "create" {
    definition = definition.ring_of_force
    to         = self.location
    at         = ring_line(entity.mid, 10)
  }
}

action "look" {
  label = "Look at Out"
  actor = being
  effect "set" {
    attribute = self.SAW
    value     = can_see(self, entity.out)
  }
}

# Inside a ring, not in its hole nor beyond it
action "measure" {
  label = "Measure"
  actor = being
  effect "set" {
    attribute = self.IN_RING
    value     = inside(entity.edge, ring(entity.mid, 15, 5)) && !inside(entity.mid, ring(entity.mid, 15, 5)) && !inside(entity.out, ring(entity.mid, 15, 5))
  }
}

scenario "t" {
  name    = "T"
  system  = s
  players = [mid]
}

map "field" {
  type    = place
  name    = "Field"
  grid    = "square"
  columns = 24
  rows    = 24
  scale   = 5
}

entity "mid" {
  type     = being
  name     = "Mid"
  location = field
  at       = point(10, 10)
}

entity "out" {
  type     = being
  name     = "Out"
  location = field
  at       = point(18, 10)
}

entity "edge" {
  type     = being
  name     = "Edge"
  location = field
  at       = point(10, 12)
}
"##;

fn game() -> Game<MemoryStorage> {
    world(GAME, 7)
}

fn as_one(g: &mut Game<MemoryStorage>, who: &str, action: &str) -> Outcome {
    let actor = id(g, who);
    g.submit_as(Some(actor), action, &BTreeMap::new(), Answerer::Player)
        .unwrap()
}

#[test]
fn a_ring_wall_made_in_play_shuts_what_is_inside_from_what_is_out() {
    let mut g = game();
    as_one(&mut g, "mid", "look");
    assert_eq!(
        g.attribute(id(&g, "mid"), "SAW").unwrap(),
        Value::Bool(true),
        "before the ring, Mid sees Out"
    );
    accepted(as_one(&mut g, "mid", "raise"));
    as_one(&mut g, "mid", "look");
    assert_eq!(
        g.attribute(id(&g, "mid"), "SAW").unwrap(),
        Value::Bool(false),
        "the ring is opaque"
    );
    let walls = g
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| format!("{:?}", e.kind).contains("MapChanged"))
        .count();
    assert!(walls >= 1, "the map says where the ring runs");
}

#[test]
fn a_ring_area_is_a_circle_with_a_hole() {
    let mut g = game();
    accepted(as_one(&mut g, "mid", "measure"));
    // Edge is 10 feet off, in the ring; Mid is in its hole; Out is 40 off
    assert_eq!(
        g.attribute(id(&g, "mid"), "IN_RING").unwrap(),
        Value::Bool(true)
    );
}
