//! Shorter forms for setting, changing and putting back several values of one
//! entity (see Effects in docs/dsl/effects.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::Value;

mod support;
use support::{act, id, read, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "UP" {
    type    = number
    default = 1
  }
  attribute "DOWN" {
    type    = number
    default = 2
  }
  attribute "READY" {
    type    = bool
    default = true
  }
  attribute "FOE" {
    type    = being
    default = null
  }
}
entity_type "place" {}
action "swap" {
  label = "Swap"
  actor = being
  effect "set" {
    values {
      UP   = self.DOWN
      DOWN = self.UP
    }
  }
}
action "spend" {
  label = "Spend"
  actor = being
  effect "change" {
    entity = entity.bo
    values {
      UP   = 5
      DOWN = -1
    }
  }
}
action "pick" {
  label = "Pick"
  actor = being
  effect "set" {
    values {
      READY = false
      FOE   = entity.bo
    }
  }
}
action "rest" {
  label = "Rest"
  actor = being
  effect "reset" {
    attributes = [UP, READY, FOE]
  }
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = al
}
entity "home" {
  type = place
}
entity "al" {
  type     = being
  location = home
  UP       = 7
}
entity "bo" {
  type     = being
  location = home
}
"#;

#[test]
fn values_are_all_worked_out_before_any_is_set() {
    let mut game = world(GAME, 0);
    act(&mut game, "swap");
    assert_eq!(read(&game, "al", "UP"), Value::whole(2));
    assert_eq!(read(&game, "al", "DOWN"), Value::whole(7));
    // Each is on the Timeline as a change of its own.
    let changes = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::AttributeChanged { .. }))
        .count();
    assert_eq!(changes, 2);
}

#[test]
fn a_values_block_can_name_another_entity() {
    let mut game = world(GAME, 0);
    act(&mut game, "spend");
    assert_eq!(read(&game, "bo", "UP"), Value::whole(6));
    assert_eq!(read(&game, "bo", "DOWN"), Value::whole(1));
    assert_eq!(read(&game, "al", "UP"), Value::whole(7));
}

#[test]
fn reset_puts_attributes_back_to_their_defaults() {
    let mut game = world(GAME, 0);
    act(&mut game, "pick");
    act(&mut game, "swap");
    assert_eq!(read(&game, "al", "READY"), Value::Bool(false));
    assert_eq!(read(&game, "al", "FOE"), Value::Entity(id(&game, "bo")));
    act(&mut game, "rest");
    assert_eq!(read(&game, "al", "UP"), Value::whole(1));
    assert_eq!(read(&game, "al", "READY"), Value::Bool(true));
    assert_eq!(read(&game, "al", "FOE"), Value::Null);
    // What it does not name stays as it is.
    assert_eq!(read(&game, "al", "DOWN"), Value::whole(7));
}

#[test]
fn the_checker_holds_the_shorter_forms_to_their_shape() {
    let errors = |from: &str, to: &str| {
        assert!(GAME.contains(from), "test setup: {from:?}");
        match charming_rpg_dsl::load_sources(&[("game.charmrpg", &GAME.replace(from, to))], true) {
            Ok(_) => String::new(),
            Err(f) => f.render(),
        }
    };
    let out = errors("UP   = self.DOWN", "UPP  = self.DOWN");
    assert!(out.contains("unknown attribute `UPP`"), "{out}");
    let out = errors("FOE   = entity.bo", "FOE   = 3");
    assert!(out.contains("FOE"), "{out}");
    let out = errors("attributes = [UP, READY, FOE]", "attributes = [UP, NOPE]");
    assert!(out.contains("unknown attribute `NOPE`"), "{out}");
    let out = errors(
        "attribute \"UP\" {\n    type    = number\n    default = 1\n  }",
        "attribute \"UP\" {\n    type    = number\n  }",
    );
    assert!(
        out.contains("`UP` has no default, so `reset` has nothing to put it back to"),
        "{out}"
    );
    let out = errors(
        "  effect \"set\" {\n    values {\n      READY",
        "  effect \"set\" {\n    attribute = self.UP\n    values {\n      READY",
    );
    assert!(
        out.contains("has a `values` block, so it has no `attribute`"),
        "{out}"
    );
}
