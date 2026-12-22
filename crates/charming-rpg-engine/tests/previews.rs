//! What a route or a preview may read of a map: only what the viewer knows.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

mod support;

use charming_rpg_dsl::geometry::Point;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::world::{EntityId, Input};
use charming_rpg_engine::{Game, Viewer};
use support::{id, world};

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

entity_type "being" {}

action "walk" {
  label = "Walk"
  actor = being
  when  = self.position != null
  input "route" {
    path {
      cost = length(regions_at(each.to)) > 0 ? 100 : each.distance
    }
  }
  effect "walk" {
    entity = self
    path   = input.route
  }
}

action "aim" {
  label = "Aim"
  actor = being
  when  = self.position != null
  input "there" {
    point {
      where = !line_clear(self, point(5, 1))
    }
  }
}

scenario "t" {
  name   = "T"
  system = s
  player = red
}

map "m" {
  type    = place
  name    = "M"
  grid    = "square"
  columns = 8
  rows    = 3
  scale   = 5
  region "secret" {
    cells   = [point(4, 1)]
    visible = false
  }
}

entity "red" {
  type     = being
  name     = "Red"
  location = m
  at       = point(1, 1)
}
"##;

#[test]
fn a_cost_reading_a_region_the_gm_keeps_tells_a_player_nothing() {
    let game = world(GAME, 1);
    let red = id(&game, "red");
    let there = Point::whole(4, 1).unwrap();
    let cost = |viewer: Viewer| {
        let reach = game.reach(red, "walk", viewer).unwrap().unwrap();
        reach.cells[&there].cost
    };
    let player = cost(Viewer::player(Some(red)));
    let gm = cost(Viewer::gm(Some(red)));
    assert_eq!(player.to_string(), "15");
    assert_eq!(gm.to_string(), "110");
}

const SELECTING: &str = r##"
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
  attribute "LIF" {
    type    = number
    default = 1
  }
}

action "near" {
  label = "Near"
  actor = being
  input "target" {
    select {
      from       = being
      within     = circle(self.position, 15)
      blocked_by = "move"
      exclude    = [self]
      order_by   = distance(each, self)
      descending = true
      limit      = 2
    }
  }
}

action "look" {
  label = "Look"
  actor = being
  input "target" {
    select {
      from       = being
      visible_to = self
      exclude    = [self]
      order_by   = each.LIF
      limit      = 1
    }
  }
}

scenario "t" {
  name   = "T"
  system = s
  player = red
}

map "m" {
  type    = place
  name    = "M"
  grid    = "square"
  columns = 8
  rows    = 3
  scale   = 5
  wall {
    points = [point(3, 0), point(3, 2)]
  }
}

entity "red" {
  type     = being
  location = m
  at       = point(2, 0)
}

entity "near_one" {
  type     = being
  LIF      = 5
  location = m
  at       = point(1, 0)
}

entity "far_one" {
  type     = being
  LIF      = 3
  location = m
  at       = point(0, 1)
}

entity "behind" {
  type     = being
  LIF      = 0
  location = m
  at       = point(4, 0)
}

entity "too_far" {
  type     = being
  LIF      = 0
  location = m
  at       = point(6, 2)
}

entity "beside" {
  type     = being
  LIF      = 1
  location = m
  at       = point(2, 1)
}

entity "off" {
  type = being
}
"##;

/// Whom an action is offered on, in order.
fn offered(game: &Game<MemoryStorage>, action: &str) -> Vec<EntityId> {
    let options = game.actions();
    let on = options.iter().filter(|o| o.action == action);
    on.filter_map(|o| match o.inputs.get("target") {
        Some(Input::Entity(id)) => Some(*id),
        _ => None,
    })
    .collect()
}

#[test]
fn a_selector_takes_an_area_cut_off_by_walls_in_order_and_up_to_a_limit() {
    let game = world(SELECTING, 1);
    let names = ["far_one", "near_one"].map(|k| id(&game, k));
    assert_eq!(offered(&game, "near"), names);
}

#[test]
fn a_selector_takes_what_can_be_seen_and_orders_by_an_attribute() {
    let game = world(SELECTING, 1);
    assert_eq!(offered(&game, "look"), [id(&game, "beside")]);
}

#[test]
fn a_selector_is_checked() {
    let bad = SELECTING.replace("blocked_by = \"move\"", "blocked_by = \"smell\"");
    let failure =
        charming_rpg_dsl::load_sources(&[("game.charmrpg", bad.as_str())], true).unwrap_err();
    assert!(
        failure.render().contains("name of a sense"),
        "{}",
        failure.render()
    );
    let bad = SELECTING.replace("within     = circle(self.position, 15)\n", "");
    let failure =
        charming_rpg_dsl::load_sources(&[("game.charmrpg", bad.as_str())], true).unwrap_err();
    assert!(
        failure.render().contains("add `within`"),
        "{}",
        failure.render()
    );
}
