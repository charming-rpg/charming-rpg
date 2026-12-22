//! Loading the "Uugh!" content, and the errors authors see for common mistakes.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see Worlds in docs/engine/worlds.md, Engine Behaviour)

use std::path::PathBuf;

use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_dsl::{load_game, load_sources};

// Its tests, by what they are of; what several use is below
#[path = "load/commands.rs"]
mod commands;
#[path = "load/rolls.rs"]
mod rolls;
#[path = "load/scenarios.rs"]
mod scenarios;
#[path = "load/statuses.rs"]
mod statuses;
#[path = "load/steps.rs"]
mod steps;
#[path = "load/turns.rs"]
mod turns;
#[path = "load/values.rs"]
mod values;

fn content(dir: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(dir)
}

/// A small but complete game system, with one line replaced, so each test
/// shows the error for one mistake.
const BASE: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "STR" {
    type = number
  }
  attribute "LIF" {
    type    = number
    default = 3
  }
  derived "HIT" {
    value = self.STR + 1
  }
  slot "hand" {
    holds = item
  }
}
entity_type "item" {
  attribute "BONK" {
    type    = number
    default = 0
  }
}
entity_type "place" {}
action "punch" {
  label = "Punch"
  actor = being
  effect "change" {
    attribute = self.LIF
    by        = -1
  }
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
}
entity "home" {
  type = place
}
entity "hero" {
  type     = being
  location = home
  STR      = 2
}
"#;

fn errors(replace: &str, with: &str) -> String {
    assert!(BASE.contains(replace), "test setup: {replace:?} not found");
    let text = BASE.replace(replace, with);
    match load_sources(&[("test.charmrpg", &text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}
