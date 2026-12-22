//! What an action says it costs as it is listed, so a client can group the
//! list by what each costs in a turn (see Actions listed by what they cost in
//! docs/engine/worlds.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

mod support;
use support::{id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "caster" {
  attribute "ACTIONS" {
    type    = number
    default = 1
    label   = "Actions"
    refill {
      on = engine.turn_started
    }
  }
  attribute "BONUS" {
    type    = number
    default = 1
    label   = "Bonus actions"
    refill {
      on = engine.turn_started
    }
  }
  attribute "SLOTS" {
    type    = list(number)
    default = [2, 1]
    label   = "Spell slots"
  }
  attribute "MANA" {
    type    = number
    default = 3
  }
  attribute "STRIDE" {
    type    = number
    default = 30
    label   = "Movement left"
    refill {
      on = engine.turn_started
    }
  }
  attribute "FIGHTING" {
    type    = bool
    default = true
  }
}
action "cast" {
  label = "Cast at level ${input.level}"
  actor = caster
  input "level" {
    options = [1, 2]
  }
  costs {
    BONUS = 1
    SLOTS = { at = input.level - 1, by = 1 }
    MANA  = 0
  }
}
action "dash" {
  label = "Dash"
  actor = caster
  costs {
    ACTIONS = 1
  }
}
# Walks, whose budget is spent as the path is walked, not written as a cost
action "stride" {
  label = "Stride"
  actor = caster
  input "route" {
    path {
      limit = self.STRIDE
    }
  }
  effect "walk" {
    when   = self.FIGHTING
    entity = self
    path   = input.route
    spends = self.STRIDE
  }
  effect "walk" {
    when   = !self.FIGHTING
    entity = self
    path   = input.route
  }
}
action "push" {
  label = "Push"
  actor = caster
  input "route" {
    path {
      limit = 5
    }
  }
  effect "walk" {
    entity = self
    path   = input.route
    forced = true
    spends = self.STRIDE
  }
}
action "wave" {
  label = "Wave"
  actor = caster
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
entity "idler" {
  type     = caster
  name     = "Idler"
  location = tower
  FIGHTING = false
}
"#;

fn costs(action: &str, label: Option<&str>) -> serde_json::Value {
    let game = world(GAME, 0);
    let mage = id(&game, "mage");
    let option = game
        .actions_for(mage)
        .into_iter()
        .find(|o| o.action == action && label.is_none_or(|l| o.label == l))
        .unwrap();
    serde_json::to_value(&option).unwrap()["costs"].clone()
}

#[test]
fn a_cost_says_its_label_amount_and_place_among_the_turns_budgets() {
    assert_eq!(
        costs("dash", None),
        serde_json::json!([{"attribute": "ACTIONS", "label": "Actions", "amount": "1", "turn": 0}])
    );
}

#[test]
fn costs_come_in_the_order_written_a_slot_by_its_by_and_nothing_is_left_out() {
    // A cost of nothing (MANA = 0) is left out; a slot has no place in a turn
    assert_eq!(
        costs("cast", Some("Cast at level 2")),
        serde_json::json!([
            {"attribute": "BONUS", "label": "Bonus actions", "amount": "1", "turn": 1},
            {"attribute": "SLOTS", "label": "Spell slots", "amount": "1"},
        ])
    );
}

#[test]
fn an_action_with_no_cost_has_none() {
    assert!(costs("wave", None).is_null());
}

#[test]
fn a_walk_which_spends_a_budget_costs_it_by_what_the_path_takes_so_no_amount_is_said() {
    // Its budget is the fourth the game lists; the amount waits for the path
    assert_eq!(
        costs("stride", None),
        serde_json::json!([{"attribute": "STRIDE", "label": "Movement left", "amount": "0", "turn": 2}])
    );
}

#[test]
fn a_walk_whose_when_is_false_or_which_is_forced_costs_nothing() {
    let game = world(GAME, 0);
    let idler = id(&game, "idler");
    let option = game
        .actions_for(idler)
        .into_iter()
        .find(|o| o.action == "stride")
        .unwrap();
    assert!(option.costs.is_empty());
    assert!(costs("push", None).is_null());
}
