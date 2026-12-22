//! Choosing an action's inputs one after another in the TTY (see Several inputs in docs/dsl/actions.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::io::Write;
use std::process::{Command, Stdio};

#[path = "../../charming-rpg-engine/tests/support/field_game.rs"]
mod field_game;

/// What this adds to the shared game system: a roll and a reaction to it.
const SYSTEM_MORE: &str = r#"
roll_tag "dare" {}
action "dare" {
  label = "Dare"
  actor = being
  roll "dare" {
    dice = "1d6"
    tags = [dare]
  }
}
reaction "boast" {
  actor = being
  on    = engine.roll_resolved
  rolls = [dare]
  when  = trigger.roll.roller == self
  label = "Boast?"
  input "how" {
    label   = "How?"
    options = ["loudly", "softly"]
  }
  effect "set" {
    attribute = self.HOW
    value     = input.how
  }
}
panel "status" {
  kind  = "summary"
  title = subject.name
  text  = "HP ${subject.HP}. Mana ${subject.MANA}. Goblin ${entity.goblin.HP}, Orc ${entity.orc.HP}. How ${subject.HOW}."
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

/// Plays the game through the TTY with these lines typed.
fn play(input: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let (system, scenario) = (dir.path().join("sys"), dir.path().join("scn"));
    std::fs::create_dir_all(&system).unwrap();
    std::fs::create_dir_all(&scenario).unwrap();
    std::fs::write(
        system.join("system.charmrpg"),
        format!("{}{SYSTEM_MORE}", field_game::SYSTEM_START),
    )
    .unwrap();
    std::fs::write(scenario.join("scenario.charmrpg"), field_game::SCENARIO).unwrap();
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
fn the_tty_asks_for_each_input_in_turn() {
    let out = play("2\n1\n2 9 1\n2 2 1\nquit\n");
    let asked = "Missile (level 2): Where do the darts go?\n  1. Goblin\n  2. Orc\n\
                 Type 3 numbers, separated by spaces; a number can be used more than once, or cancel.";
    assert!(out.contains(asked), "{out}");
    // Asked again until it fits, then taken.
    assert!(out.contains("Error: Choose 3, not 1."), "{out}");
    assert!(out.contains("Error: There is no such choice."), "{out}");
    assert!(out.contains("HP 10. Mana 1. Goblin 9, Orc 1."), "{out}");
}

#[test]
fn a_choice_can_be_cancelled_and_an_unavailable_action_asks_nothing() {
    let out = play("4\ncancel\n8\nquit\n");
    assert!(out.contains("Bless: who\n  1. Hero\n  2. Ally"), "{out}");
    assert!(out.contains("Type 1 to 2 numbers"), "{out}");
    assert!(out.contains("Cancelled."), "{out}");
    assert!(out.contains("Error: Nothing to choose for who"), "{out}");
    assert!(!out.contains("Rally: who"), "{out}");
}

/// A choice in a reaction (see A choice in a reaction in docs/engine/rolls.md): the Prompt numbers its options,
/// and `yes 2` chooses the second.
#[test]
fn the_tty_answers_a_reaction_with_a_choice() {
    let out = play("dare\nyes 3\nyes 2\nquit\n");
    assert!(
        out.contains("Boast?\nHow?\n  1. loudly\n  2. softly\n"),
        "{out}"
    );
    assert!(
        out.contains("Type yes and the numbers of your choice"),
        "{out}"
    );
    assert!(out.contains("Error: There is no choice 3."), "{out}");
    assert!(out.contains("How softly."), "{out}");
}
