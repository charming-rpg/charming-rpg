//! A rule's `remind` effect is read, and `charming-rpg check` holds the command it
//! offers to one there is, which runs once (see Reminders in docs/dsl/effects.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;
use charming_rpg_dsl::model::EffectKind;

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {}
entity_type "place" {}
event "heard" {}
command "decide" {
  label = "Decide"
  for   = being
  one   = true
}
command "all_decide" {
  label = "Everyone decides"
  for   = being
  party = true
}
rule "noise" {
  applies_to = being
  on         = heard
  effect "remind" {
    note    = "Something is near."
    title   = "Noise"
    command = "COMMAND"
    label   = "Decide"
    ON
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

fn text(command: &str, on: &str) -> String {
    GAME.replace("COMMAND", command).replace("ON", on)
}

fn errors(text: &str) -> String {
    load_sources(&[("game.charmrpg", text)], true)
        .err()
        .map(|f| f.render())
        .unwrap_or_default()
}

#[test]
fn a_remind_is_read_with_the_command_it_offers() {
    let source = text("decide", "on = [self]");
    assert_eq!(errors(&source), "");
    let game = load_sources(&[("game.charmrpg", &source)], true).unwrap();
    let effect = &game.rules[0].effects[0];
    assert!(
        matches!(&effect.kind, EffectKind::Remind { command: Some(c), .. } if c == "decide"),
        "{:?}",
        effect.kind
    );
}

#[test]
fn a_command_which_is_not_there_or_runs_for_the_whole_party_is_refused() {
    let out = errors(&text("decid", ""));
    assert!(
        out.contains("a `remind` offers command `decid`, and there is no such command"),
        "{out}"
    );
    assert!(out.contains("did you mean `decide`?"), "{out}");
    let out = errors(&text("all_decide", ""));
    assert!(out.contains("which is for the whole party"), "{out}");
}

#[test]
fn a_label_or_on_without_a_command_is_refused() {
    let source = GAME
        .replace("    command = \"COMMAND\"\n", "")
        .replace("ON", "");
    let out = errors(&source);
    assert!(
        out.contains("`label` and `on` are for a `command` the note offers"),
        "{out}"
    );
}
