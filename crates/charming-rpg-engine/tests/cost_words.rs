//! A cost's own words: an attribute's `unpaid`, said in place of "<Label>:
//! needs N, has M" when a cost of it cannot be paid (see Costs in docs/dsl/abilities.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::Game;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::Answerer;
use charming_rpg_engine::world::{Edit, Value};

mod support;
use support::{id, rejected, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "caster" {
  attribute "SPELL_LEFT" {
    type    = number
    default = 1
    label   = "Spell"
    unpaid  = "${self.name} has cast a spell this turn, and can cast only one."
  }
  attribute "SLOTS" {
    type    = list(number)
    default = [0, 1]
    label   = "Spell slots"
    unpaid  = "${self.name} has no slot of that level."
  }
  attribute "MANA" {
    type    = number
    default = 3
    label   = "Mana"
  }
}
action "cast" {
  label = "Cast"
  actor = caster
  costs {
    SPELL_LEFT = 1
  }
}
action "slot" {
  label = "Slot"
  actor = caster
  costs {
    SLOTS = { at = 0, by = 1 }
  }
}
action "drain" {
  label = "Drain"
  actor = caster
  costs {
    MANA = 4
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

fn listed(g: &Game<MemoryStorage>, action: &str) -> Option<String> {
    let mage = id(g, "mage");
    let found = g
        .actions_for(mage)
        .into_iter()
        .find(|o| o.action == action)
        .unwrap();
    found.unavailable
}

#[test]
fn an_unpaid_cost_says_the_attributes_words_listed_and_refused() {
    let mut g = world(GAME, 0);
    let mage = id(&g, "mage");
    assert_eq!(listed(&g, "cast"), None);
    let set = Edit::Set {
        entity: mage,
        attribute: "SPELL_LEFT".into(),
        value: Value::whole(0),
    };
    g.edit(set, None).unwrap();
    let words = "Mage has cast a spell this turn, and can cast only one.";
    assert_eq!(listed(&g, "cast").as_deref(), Some(words));
    let out = g
        .submit_as(Some(mage), "cast", &BTreeMap::new(), Answerer::Player)
        .unwrap();
    assert_eq!(rejected(out), words);
}

#[test]
fn a_slot_of_a_list_uses_the_lists_words_and_one_without_keeps_the_engines() {
    let g = world(GAME, 0);
    assert_eq!(
        listed(&g, "slot").as_deref(),
        Some("Mage has no slot of that level.")
    );
    assert_eq!(listed(&g, "drain").as_deref(), Some("Mana: needs 4, has 3"));
}
