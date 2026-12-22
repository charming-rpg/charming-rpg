//! A roll's `label` in the question a throw by hand asks: "Roll 1d6 for your
//! chance", the roll's name where it has none, and the Prompt's key the same
//! either way (see A roll's label in DSL.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::{Game, Viewer};

mod support;
use support::{accepted, content, id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {}
action "try" {
  label = "Try"
  actor = being
  roll "go" {
    LABEL
    dice = "1d20"
  }
  message = "Ann tries."
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = ann
}
entity "yard" {
  type = place
}
entity "ann" {
  type     = being
  name     = "Ann"
  location = yard
}
"#;

/// The question waiting, and the key of the roll it is for.
fn asked(text: &str) -> (String, String) {
    let mut game = world(text, 1);
    let ann = id(&game, "ann");
    accepted(
        game.set_own_dice(ann, true, Viewer::player(Some(ann)))
            .unwrap(),
    );
    game.submit_as(
        Some(ann),
        "try",
        &BTreeMap::new(),
        charming_rpg_engine::timeline::Answerer::Player,
    )
    .unwrap();
    (
        game.waiting().unwrap(),
        game.prompt().unwrap().key.roll.clone(),
    )
}

#[test]
fn the_question_says_the_label_and_the_key_stays_the_roll_s_name() {
    let (labelled, key) = asked(&GAME.replace("LABEL", "label = \"your try\""));
    assert_eq!(labelled, "Waiting for Ann: Roll 1d20 for your try");
    let (plain, plain_key) = asked(&GAME.replace("LABEL", ""));
    assert_eq!(plain, "Waiting for Ann: Roll 1d20 for go");
    // The stored key is the same, so a world asked before a label was
    // written is answered after it
    assert_eq!(key, plain_key);
    assert_eq!(key, "go: 1d20");
}

/// A game system of `content/` with a prompted roll, with no a fifth edition game: Dicey's
/// chance, "Roll 1d8 + 1d6 for your chance".
#[test]
fn dicey_asks_for_a_roll_by_its_label() {
    let defs =
        charming_rpg_dsl::load_game(&content("systems/dicey"), &content("scenarios/dicey_start"))
            .unwrap_or_else(|f| panic!("{}", f.render()));
    let mut game =
        Game::create_seeded(defs, MemoryStorage::default(), Box::new(FixedClock(0)), 1).unwrap();
    let hero = id(&game, "first_hero");
    accepted(
        game.set_own_dice(hero, true, Viewer::player(Some(hero)))
            .unwrap(),
    );
    game.submit_as(
        Some(hero),
        "chance",
        &BTreeMap::new(),
        charming_rpg_engine::timeline::Answerer::Player,
    )
    .unwrap();
    let question = game.waiting().unwrap();
    assert!(question.contains("for your chance"), "{question}");
    assert!(!question.contains("for chance"), "{question}");
}
