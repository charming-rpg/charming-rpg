//! Slot pools (see Statuses in docs/dsl/statuses.md): a list attribute of counts, spent an item at a
//! time by a cost, `{ at = <index>, by = <number> }`, and `range`.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::Game;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::Answerer;
use charming_rpg_engine::world::Value;

mod support;
use support::{id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "caster" {
  attribute "SLOTS" {
    type    = list(number)
    default = [2, 1]
    label   = "Spell slots"
  }
}
action "cast" {
  label = "Cast at level ${input.level}"
  actor = caster
  input "level" {
    options = [for l in range(1, 3) : l if self.SLOTS[l - 1] > 0]
  }
  costs {
    SLOTS = { at = input.level - 1, by = 1 }
  }
}
scenario "t" {
  name   = "T"
  system = s
  player = mage
}
entity "tower" {
  type = place
  name = "Tower"
}
entity "mage" {
  type     = caster
  name     = "Mage"
  location = tower
}
"#;

fn labels(game: &Game<MemoryStorage>) -> Vec<String> {
    let mage = id(game, "mage");
    game.actions_for(mage)
        .into_iter()
        .filter(|o| o.unavailable.is_none())
        .map(|o| o.label)
        .collect()
}

fn cast(game: &mut Game<MemoryStorage>, label: &str) {
    let mage = id(game, "mage");
    let option = game
        .actions_for(mage)
        .into_iter()
        .find(|o| o.label == label)
        .unwrap_or_else(|| panic!("no {label}"));
    let outcome = game
        .submit_as(Some(mage), "cast", &option.inputs, Answerer::Gm)
        .unwrap();
    assert!(
        matches!(outcome, charming_rpg_engine::Outcome::Accepted { .. }),
        "{outcome:?}"
    );
}

fn slots(game: &Game<MemoryStorage>) -> Value {
    game.attribute(id(game, "mage"), "SLOTS").unwrap()
}

#[test]
fn a_cost_spends_one_item_of_a_list() {
    let mut game = world(GAME, 0);
    assert_eq!(labels(&game), ["Cast at level 1", "Cast at level 2"]);
    cast(&mut game, "Cast at level 2");
    assert_eq!(
        slots(&game),
        Value::List(vec![Value::whole(2), Value::whole(0)])
    );
    // None left at level 2, so it is not offered
    assert_eq!(labels(&game), ["Cast at level 1"]);
    cast(&mut game, "Cast at level 1");
    assert_eq!(
        slots(&game),
        Value::List(vec![Value::whole(1), Value::whole(0)])
    );
}

#[test]
fn a_cost_on_a_list_is_checked() {
    let text = GAME.replace(
        "    SLOTS = { at = input.level - 1, by = 1 }",
        "    SLOTS = 1",
    );
    assert_ne!(text, GAME, "test setup");
    let errors = charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true)
        .err()
        .map(|f| f.render())
        .unwrap_or_default();
    assert!(
        errors.contains("cost `SLOTS` is a list of numbers, so it is spent as `{ at = <index>, by = <number> }`, but this is a number"),
        "{errors}"
    );
}
