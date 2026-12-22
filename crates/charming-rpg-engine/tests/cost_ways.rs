//! An action paid for in another way when its own costs cannot be: an
//! `instead` block, whose name an action's effects read as `paid` (see Costs
//! in docs/dsl/abilities.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::Game;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::Answerer;
use charming_rpg_engine::world::{Edit, Value};

mod support;
use support::{accepted, id, read, rejected, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "runner" {
  attribute "ACTIONS" {
    type    = number
    default = 1
    label   = "Actions"
  }
  attribute "SPARE" {
    type    = number
    default = 0
    label   = "Hasted action"
  }
  attribute "PAID_BY" {
    type    = string
    default = "nothing"
  }
  attribute "LAPS" {
    type    = number
    default = 0
  }
}
action "dash" {
  label = "Dash"
  actor = runner
  costs {
    ACTIONS = 1
  }
  instead "hasted" {
    SPARE = 1
  }
  effect "set" {
    attribute = self.PAID_BY
    value     = paid == "" ? "its own" : paid
  }
}
# An action with no way instead
action "rest" {
  label = "Rest"
  actor = runner
  costs {
    ACTIONS = 1
  }
}
scenario "t" {
  name   = "T"
  system = s
  player = runner_a
}
entity "track" {
  type = place
  name = "Track"
}
entity "runner_a" {
  type     = runner
  name     = "Ana"
  location = track
}
"#;

fn set(g: &mut Game<MemoryStorage>, attribute: &str, to: i64) {
    let ana = id(g, "runner_a");
    let edit = Edit::Set {
        entity: ana,
        attribute: attribute.into(),
        value: Value::whole(to),
    };
    g.edit(edit, None).unwrap();
}

fn listing(g: &Game<MemoryStorage>, action: &str) -> charming_rpg_engine::ActionOption {
    let ana = id(g, "runner_a");
    g.actions_for(ana)
        .into_iter()
        .find(|o| o.action == action)
        .unwrap()
}

fn take(g: &mut Game<MemoryStorage>, action: &str) -> charming_rpg_engine::Outcome {
    let ana = id(g, "runner_a");
    g.submit_as(Some(ana), action, &BTreeMap::new(), Answerer::Player)
        .unwrap()
}

#[test]
fn the_costs_pay_first_and_the_other_way_is_left_alone() {
    let mut g = world(GAME, 0);
    set(&mut g, "SPARE", 1);
    let option = listing(&g, "dash");
    assert_eq!(option.unavailable, None);
    assert_eq!(option.costs[0].attribute, "ACTIONS");
    accepted(take(&mut g, "dash"));
    assert_eq!(read(&g, "runner_a", "ACTIONS"), Value::whole(0));
    assert_eq!(read(&g, "runner_a", "SPARE"), Value::whole(1));
    assert_eq!(
        read(&g, "runner_a", "PAID_BY"),
        Value::String("its own".into())
    );
}

#[test]
fn when_they_cannot_be_paid_the_other_way_is_listed_and_paid_and_named() {
    let mut g = world(GAME, 0);
    set(&mut g, "ACTIONS", 0);
    set(&mut g, "SPARE", 1);
    let option = listing(&g, "dash");
    assert_eq!(option.unavailable, None);
    assert_eq!(option.costs.len(), 1);
    assert_eq!(option.costs[0].attribute, "SPARE");
    assert_eq!(option.costs[0].label, "Hasted action");
    accepted(take(&mut g, "dash"));
    assert_eq!(read(&g, "runner_a", "SPARE"), Value::whole(0));
    assert_eq!(read(&g, "runner_a", "ACTIONS"), Value::whole(0));
    assert_eq!(
        read(&g, "runner_a", "PAID_BY"),
        Value::String("hasted".into())
    );
}

#[test]
fn when_no_way_can_be_paid_it_says_the_costs_own_words_and_is_refused() {
    let mut g = world(GAME, 0);
    set(&mut g, "ACTIONS", 0);
    let words = "Actions: needs 1, has 0";
    assert_eq!(listing(&g, "dash").unavailable.as_deref(), Some(words));
    assert_eq!(rejected(take(&mut g, "dash")), words);
}

#[test]
fn an_action_with_no_other_way_is_paid_as_before() {
    let mut g = world(GAME, 0);
    set(&mut g, "ACTIONS", 0);
    set(&mut g, "SPARE", 1);
    assert_eq!(
        listing(&g, "rest").unavailable.as_deref(),
        Some("Actions: needs 1, has 0")
    );
}
