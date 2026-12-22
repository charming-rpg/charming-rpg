//! The server's log (see Errors in actions in docs/engine/worlds.md):
//! a rule of the game which fails as it runs is written whole, with its file
//! and line, though a GM reads the sentence alone; and one which fails again
//! and again is said again now and then, with how often, not every time.
//! Here, as the server builds the engine with its `trace` feature, which
//! writes the log.
//!
//! The log is collected for the whole process, so this file has one test.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::sync::Mutex;

use charming_rpg_engine::Game;
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "STR" {
    type    = number
    default = 1
  }
  slot "hand" {
    holds = being
  }
  derived "REACH" {
    value = self.STR + self.hand.STR
  }
}
panel "attributes" {
  kind = "attributes"
}
view "sheet" {
  subject = viewer
  panels  = [attributes]
}
entity_type "place" {}
event "ping" {}
event "pong" {}
rule "ping_pong" {
  on = ping
  effect "emit" {
    event = pong
  }
}
rule "pong_ping" {
  on = pong
  effect "emit" {
    event = ping
  }
}
action "loop" {
  label = "Loop"
  actor = being
  effect "change" {
    attribute = self.STR
    by        = 1
  }
  effect "emit" {
    event = ping
  }
}
action "oops" {
  label = "Oops"
  actor = being
  effect "change" {
    attribute = self.STR
    by        = 1
  }
  effect "set" {
    attribute = self.STR
    value     = self.STR + self.hand.STR
  }
}
action "bad_set" {
  label = "Bad set"
  actor = being
  effect "set" {
    attribute = self.STR
    value     = self.location.name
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
}
"#;

fn game_with(extra: &str) -> Game<MemoryStorage> {
    let text = format!("{GAME}{extra}");
    let defs = charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    Game::create(defs, MemoryStorage::default(), Box::new(FixedClock(0))).unwrap()
}

/// A rule of the game which fails as it runs is written whole to the server's
/// log, with its file and line, though a GM reads the sentence alone (see
/// Errors in actions in docs/engine/worlds.md). The log is the
/// engine's `trace` feature, which a server builds with.
#[test]
fn a_rule_which_fails_is_logged_whole_with_its_file_and_line() {
    #[derive(Default)]
    struct Said(String);
    impl Visit for Said {
        fn record_debug(&mut self, _: &Field, value: &dyn std::fmt::Debug) {
            self.0 = format!("{value:?}");
        }
    }
    struct Lines(&'static Mutex<Vec<(String, String)>>);
    impl Subscriber for Lines {
        fn enabled(&self, _: &Metadata<'_>) -> bool {
            true
        }
        fn new_span(&self, _: &Attributes<'_>) -> Id {
            Id::from_u64(1)
        }
        fn record(&self, _: &Id, _: &Record<'_>) {}
        fn record_follows_from(&self, _: &Id, _: &Id) {}
        fn event(&self, event: &Event<'_>) {
            let mut said = Said::default();
            event.record(&mut said);
            self.0
                .lock()
                .unwrap()
                .push((event.metadata().target().to_string(), said.0));
        }
        fn enter(&self, _: &Id) {}
        fn exit(&self, _: &Id) {}
    }
    // One for the process, as the tests run side by side and a call met with
    // none would be remembered as nobody listening
    static LINES: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
    let _ = tracing::subscriber::set_global_default(Lines(&LINES));
    // Its own failing panel, as each text is logged once in a process
    let game = game_with(
        r#"
# Lines of its own, so the place is its own, as each text is logged once in a process
#
#
panel "logged_acts" {
  kind  = "actions"
  actor = subject.hand.STR > 0 ? subject : null
}
view "logging" {
  subject = viewer
  panels  = [logged_acts]
}
"#,
    );
    let view = game.view("logging", None).unwrap();
    assert_eq!(view.errors.len(), 1, "{:?}", view.errors);
    let lines = LINES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    // Whole, as the view has it: the sentence and its file, line and column
    let whole = &view.errors[0];
    assert!(whole.contains("(at game.charmrpg:"), "{whole}");
    assert!(
        lines
            .iter()
            .any(|(target, line)| target == "charming::content" && line.ends_with(whole.as_str())),
        "{whole}: {lines:?}"
    );
    // Said once, not again each time it fails, until its hundredth time,
    // which says how often
    for _ in 1..100 {
        game.view("logging", None).unwrap();
    }
    let lines = LINES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    let said: Vec<&String> = lines
        .iter()
        .filter(|(target, line)| target == "charming::content" && line.ends_with(whole.as_str()))
        .map(|(_, line)| line)
        .collect();
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[1].contains("100 times now"), "{said:?}");
}
