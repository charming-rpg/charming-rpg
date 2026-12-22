//! How long an action takes on a large map (see Speed in docs/engine/maps.md): a 200 by
//! 200 map with 200 tokens must keep an action under 50 ms on the server. It
//! only means anything optimised, so it is ignored otherwise:
//! `cargo test --release -p charming-rpg-engine --test speed -- --nocapture`.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

mod support;

use std::collections::BTreeMap;
use std::fmt::Write;
use std::time::{Duration, Instant};

use charming_rpg_dsl::geometry::Point;
use charming_rpg_engine::timeline::Answerer;
use charming_rpg_engine::world::Input;
use charming_rpg_engine::{Outcome, Viewer};
use support::{id, world};

fn large_game() -> String {
    let mut text = String::from(
        r##"
system "s" {
  name    = "S"
  version = "0.1.0"
  space {
    unit      = "foot"
    units     = "feet"
    diagonals = [1, 2]
  }
}

entity_type "place" {
  is_map = true
}

entity_type "being" {
  attribute "SIDE" {
    type    = number
    default = 2
  }
  token {
    blocks = mover.SIDE != self.SIDE
    crowds = true
  }
}

action "walk" {
  label = "Walk"
  actor = being
  when  = self.position != null
  input "route" {
    path {
      limit = 250
      cost  = contains(each.terrain, "mud") ? each.distance * 2 : each.distance
    }
  }
  effect "walk" {
    entity = self
    path   = input.route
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
  columns = 200
  rows    = 200
  scale   = 5
"##,
    );
    // Short walls all over, with gaps, which a search has to go round.
    for x in (5..195).step_by(6) {
        for y in (5..195).step_by(6) {
            writeln!(
                text,
                "  wall {{\n    points = [point({x}, {y}), point({}, {y})]\n  }}",
                x + 3
            )
            .unwrap();
        }
    }
    text.push_str(
        "  terrain \"mud\" {\n    cells = [point(1, 1), point(2, 1), point(3, 1)]\n  }\n}\n",
    );
    text.push_str(
        "entity \"red\" {\n  type     = being\n  SIDE     = 1\n  location = m\n  at       = point(100, 100)\n}\n",
    );
    for i in 0..199 {
        let (x, y) = (3 + (i % 20) * 9, 4 + (i / 20) * 18);
        writeln!(
            text,
            "entity \"t{i}\" {{\n  type     = being\n  location = m\n  at       = point({x}, {y})\n}}"
        )
        .unwrap();
    }
    text
}

#[test]
#[cfg_attr(debug_assertions, ignore = "only means anything optimised")]
fn an_action_on_a_large_map_is_quick() {
    let text = large_game();
    let mut game = world(&text, 1);
    let red = id(&game, "red");
    let viewer = Viewer::player(Some(red));
    let started = Instant::now();
    let reach = game.reach(red, "walk", viewer).unwrap().unwrap();
    let searched = started.elapsed();
    println!("reach: {searched:?}, {} cells", reach.cells.len());

    let started = Instant::now();
    let listed = game.actions().len();
    println!("listing {listed} actions: {:?}", started.elapsed());

    let goal = Point::whole(120, 110).unwrap();
    let route = reach.route_to(goal).unwrap();
    let steps = route.len();
    let input = Input::Path {
        path: route,
        version: None,
    };
    let inputs = BTreeMap::from([("route".to_string(), input)]);
    let started = Instant::now();
    let outcome = game.submit("walk", &inputs).unwrap();
    let taken = started.elapsed();
    println!("a walk of {steps} steps: {taken:?}");
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert!(taken < Duration::from_millis(50), "{taken:?}");
    // A preview is not an action, and is worked out once for each drag. It
    // is here so that it cannot get much slower unnoticed.
    assert!(searched < Duration::from_millis(250), "{searched:?}");
}

/// The same map with eight senses, each with its own walls, ten seats and
/// fog, in the dark, where lights matter (see Speed in docs/engine/maps.md).
fn foggy_game() -> String {
    let mut senses = String::new();
    let mut sees = String::new();
    for i in 0..8 {
        write!(
            senses,
            "    sense \"s{i}\" {{\n      label = \"S{i}\"\n      light = {}\n    }}\n",
            i == 0
        )
        .unwrap();
        writeln!(
            sees,
            "    sees \"s{i}\" {{\n      range = {}\n    }}",
            50 + i * 100
        )
        .unwrap();
    }
    let mut text = large_game()
        .replace("    diagonals = [1, 2]\n", &format!("    diagonals = [1, 2]\n{senses}"))
        .replace(
            "    crowds = true\n",
            &format!(
                "    crowds = true\n{sees}    light {{\n      level  = 2\n      radius = 30\n    }}\n"
            ),
        )
        .replace("  scale   = 5\n", "  scale   = 5\n  ambient = 0\n  fog     = \"sight\"\n");
    let seats: Vec<String> = (0..10).map(|i| format!("t{i}")).collect();
    text = text.replace(
        "  player = red\n",
        &format!("  players = [red, {}]\n", seats.join(", ")),
    );
    // Walls which stop one sense each, so no two senses share their lines.
    let extra: String = (0..8)
        .map(|i| {
            format!(
                "  wall {{\n    points = [point({0}, 2), point({0}, 4)]\n    stops  = [\"s{i}\"]\n  }}\n",
                i * 20 + 10
            )
        })
        .collect();
    text.replace("  terrain \"mud\"", &format!("{extra}  terrain \"mud\""))
}

#[test]
#[cfg_attr(debug_assertions, ignore = "only means anything optimised")]
fn sight_on_a_large_map_is_quick() {
    let started = Instant::now();
    let mut game = world(&foggy_game(), 1);
    println!("making the world, with all sight: {:?}", started.elapsed());
    let red = id(&game, "red");
    let viewer = Viewer::player(Some(red));
    let map = id(&game, "m");
    let reach = game.reach(red, "walk", viewer).unwrap().unwrap();
    let goal = reach
        .cells
        .keys()
        .rfind(|c| reach.cells[c].can_stop && reach.cells[c].steps >= 3);
    let route = reach.route_to(*goal.unwrap()).unwrap();
    let steps = route.len();
    let input = Input::Path {
        path: route,
        version: None,
    };
    let inputs = BTreeMap::from([("route".to_string(), input)]);
    let started = Instant::now();
    let outcome = game
        .submit_as(Some(red), "walk", &inputs, Answerer::Player)
        .unwrap();
    let taken = started.elapsed();
    println!("a walk of {steps} steps, sight and memory for all: {taken:?}");
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");

    let started = Instant::now();
    let mut seen = 0;
    for e in &game.world().entities {
        seen += usize::from(game.can_see(e.id, viewer));
    }
    let looked = started.elapsed();
    println!(
        "can_see of all {} entities: {looked:?}",
        game.world().entities.len()
    );
    assert!(seen > 0);

    let started = Instant::now();
    let model = game.map_for(map, viewer).unwrap().unwrap();
    println!(
        "the map for a player, {} tokens and {} walls: {:?}",
        model.tokens.len(),
        model.walls.len(),
        started.elapsed()
    );
    assert!(taken < Duration::from_millis(50), "{taken:?}");
    assert!(looked < Duration::from_millis(5), "{looked:?}");
}
