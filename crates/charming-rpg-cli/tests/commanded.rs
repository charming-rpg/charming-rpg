//! What a seat commands, in the TTY: its actions listed under its name, and
//! taken by number or by name (see Commanded entities in docs/dsl/maps.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::io::Write;
use std::process::{Command, Stdio};

const SYSTEM: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {
  attribute "HOWLS" {
    type    = number
    default = 0
  }
  attribute "MASTER" {
    type    = being
    default = null
  }
}
entity_type "wolf" {
  extends      = being
  commanded_by = self.MASTER
}
definition "wolf" {
  type = wolf
  name = "Wolf"
}
action "call" {
  label = "Call a wolf"
  actor = being
  when  = !is_a(self, entity_type.wolf) && length(commanding(self)) == 0
  effect "create" {
    definition = definition.wolf
    to         = self.location
    values {
      MASTER = self
    }
  }
}
action "howl" {
  label = "Howl"
  actor = wolf
  effect "change" {
    attribute = self.HOWLS
    by        = 1
  }
}
panel "status" {
  kind  = "summary"
  title = subject.name
  text  = "Howls ${sum([for w in commanding(subject) : w.HOWLS])}."
}
panel "actions" {
  kind  = "actions"
  actor = subject
}
view "play" {
  subject = viewer
  panels  = [panel.status, panel.actions]
}
"#;

const SCENARIO: &str = r#"entity "field" {
  type = place
  name = "Field"
}
entity "hero" {
  type     = being
  name     = "Hero"
  location = field
}
scenario "s" {
  name   = "S"
  system = s
  player = hero
}
"#;

/// Plays the game through the TTY with these lines typed.
fn play(input: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let (system, scenario) = (dir.path().join("sys"), dir.path().join("scn"));
    std::fs::create_dir_all(&system).unwrap();
    std::fs::create_dir_all(&scenario).unwrap();
    std::fs::write(system.join("system.charmrpg"), SYSTEM).unwrap();
    std::fs::write(scenario.join("scenario.charmrpg"), SCENARIO).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_charming-rpg"))
        .arg("new")
        .args([&system, &scenario, &dir.path().join("world.db")])
        .env("CHARMING_FIXED_TIME", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn the_tty_lists_and_takes_what_the_seat_commands() {
    // Call the wolf, then take its howl by its number, and by its name.
    let out = play("1\n1\nwolf: howl\nquit\n");
    assert!(out.contains("1. Wolf: Howl"), "{out}");
    assert!(out.contains("Howls 1."), "{out}");
    assert!(out.contains("Howls 2."), "{out}");
}
