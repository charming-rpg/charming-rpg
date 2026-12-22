//! A rule's `remind`: a note waiting for the GM, as a map trigger's is, with
//! the command it offers (see Reminders in docs/dsl/effects.md), in a small
//! game of its own.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::{Reminder, Value};
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{act, id, number, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "NOISE" {
    type    = number
    default = 0
  }
}
entity_type "place" {}

# Listening for a roll of the dice: a 1 or a 2 is for the GM to act on
action "listen" {
  label = "Listen"
  actor = being
  effect "change" {
    attribute = self.NOISE
    by        = 1
  }
  effect "remind" {
    when    = self.NOISE >= 1
    title   = "${self.name} hears something."
    note    = "Something is near: decide what it is."
    entity  = self
    command = "decide"
    label   = "Decide what it is"
  }
  effect "remind" {
    when = self.NOISE >= 2
    note = "Nothing offered, for the GM alone."
  }
}

command "decide" {
  label = "Decide"
  for   = being
  one   = true
  message = "It is decided."
}

scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
  gm     = "manual"
}
entity "home" {
  type = place
}
entity "hero" {
  type     = being
  name     = "Hero"
  location = home
}
"#;

fn game() -> Game<MemoryStorage> {
    world(GAME, 0)
}

fn notes(game: &Game<MemoryStorage>) -> Vec<Reminder> {
    game.world().reminders.clone()
}

#[test]
fn a_rule_leaves_a_note_for_the_gm_only_when_it_says_so() {
    let mut game = game();
    assert!(matches!(act(&mut game, "listen"), Outcome::Accepted { .. }));
    assert!(notes(&game).is_empty(), "the first listen has no note");
    act(&mut game, "listen");
    let found = notes(&game);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].title, "Hero hears something.");
    assert_eq!(found[0].note, "Something is near: decide what it is.");
    assert_eq!(found[0].entity, Some(id(&game, "hero")));
    // Nothing in the world changed but what the action changed
    assert_eq!(
        game.attribute(id(&game, "hero"), "NOISE").unwrap(),
        Value::Number(number(2))
    );
}

#[test]
fn it_offers_the_command_with_its_words_and_who_it_runs_on() {
    let mut game = game();
    act(&mut game, "listen");
    act(&mut game, "listen");
    let offered = notes(&game)[0].command.clone().unwrap();
    assert_eq!(offered.name, "decide");
    assert_eq!(offered.label, "Decide what it is");
    assert_eq!(offered.on, vec![id(&game, "hero")]);
    // A third, with no command, says none, and the command's own label is not made up
    act(&mut game, "listen");
    let found = notes(&game);
    assert_eq!(found.len(), 3);
    assert!(found[2].command.is_none());
    assert_eq!(found[2].title, "");
}

#[test]
fn it_is_on_the_timeline_with_its_cause_and_is_cleared_by_the_gm() {
    let mut game = game();
    act(&mut game, "listen");
    act(&mut game, "listen");
    let id_of_note = notes(&game)[0].id;
    let entries = game.timeline().unwrap();
    let said = entries
        .iter()
        .find(|e| e.id == id_of_note)
        .expect("the note is an entry of the Timeline");
    assert!(matches!(&said.kind, EntryKind::Reminded { note } if note.starts_with("Something")));
    let cause = said.cause.expect("it has a cause");
    assert!(
        entries.iter().any(|e| e.id == cause),
        "its cause is on the Timeline too"
    );
    assert!(game.clear_reminder(id_of_note).unwrap());
    assert!(notes(&game).is_empty());
}
