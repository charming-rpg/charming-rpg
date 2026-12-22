//! A `roll` step with `times` keeps its totals in the order thrown with `order = "rolled"`, and an
//! `assign` step which hands out `values` asks each option's `require` of the draft as the
//! value would leave it, so a game can allow one swap and refuse a rotation (see Choice
//! processes in docs/dsl/choice-processes.md), in a small game written here.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::draft::{self, Choice, Draft, Request};

const SYSTEM: &str = r#"
system "scores" {
  name    = "Scores"
  version = "1"
}
entity_type "hero" {
  attribute "ROLLED" {
    type    = list(number)
    default = []
  }
  attribute "A" {
    type    = number
    default = 0
  }
  attribute "B" {
    type    = number
    default = 0
  }
  attribute "C" {
    type    = number
    default = 0
  }
}
function "moved" {
  param "who" {}
  param "a" {}
  param "b" {}
  param "c" {}

  value = length(param.who.ROLLED) < 3 ? 0 : (param.a != null && param.a != param.who.ROLLED[0] ? 1 : 0) + (param.b != null && param.b != param.who.ROLLED[1] ? 1 : 0) + (param.c != null && param.c != param.who.ROLLED[2] ? 1 : 0)
}
sheet "hero_sheet" {
  subject_type = hero
  page "main" {
    label = "Main"
    group "scores" {
      label = "Scores"
      row "a" {
        value = subject.A
      }
    }
  }
}
choice_process "making" {
  label   = "Make one"
  creates = hero
  sheet   = hero_sheet
  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.name
  }
  step "roll" {
    kind      = "roll"
    label     = "Roll"
    dice      = "1d20"
    times     = 3
    order     = ORDER
    attribute = self.ROLLED
  }
  step "give" {
    kind   = "assign"
    label  = "Give"
    values = self.ROLLED
    min    = 1
    max    = 20

    option "A" {
      short = "First."
      require {
        condition = moved(self, self.A, self.B, self.C) <= 2
        reason    = "Swap only two."
      }
    }
    option "B" {
      short = "Second."
      require {
        condition = moved(self, self.A, self.B, self.C) <= 2
        reason    = "Swap only two."
      }
    }
    option "C" {
      short = "Third."
      require {
        condition = moved(self, self.A, self.B, self.C) <= 2
        reason    = "Swap only two."
      }
    }
  }
}
"#;

fn game(order: &str) -> GameDefinition {
    let text = SYSTEM.replace("ORDER", order);
    charming_rpg_dsl::load_sources(&[("system.charmrpg", &text)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()))
}

fn int(n: i64) -> Decimal {
    Decimal::from_int(n).unwrap()
}

/// A draft with the three rolled, and the totals as thrown
fn rolled(game: &GameDefinition, seed: u64) -> (Draft, Vec<i64>) {
    let mut d = draft::new_draft(game, seed).unwrap();
    draft::roll(game, &mut d, "roll", false).unwrap();
    let thrown = d.rolls["roll"]
        .each
        .iter()
        .map(|e| e.total.to_int().unwrap())
        .collect();
    (d, thrown)
}

fn give(game: &GameDefinition, d: &mut Draft, option: &str, n: i64) -> Result<(), String> {
    let request = Request::Value {
        id: option.into(),
        value: int(n),
    };
    draft::choose(game, d, "give", &request)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn given(d: &Draft) -> Vec<i64> {
    let Some(Choice::Values(v)) = d.choices.get("give") else {
        panic!("nothing given")
    };
    ["A", "B", "C"]
        .iter()
        .map(|a| v[*a].unwrap().to_int().unwrap())
        .collect()
}

#[test]
fn the_totals_are_kept_in_the_order_thrown_with_order_rolled() {
    let ordered = game("\"rolled\"");
    let sorted = game("\"highest\"");
    let mut unsorted_once = false;
    for seed in 1..40 {
        let (d, thrown) = rolled(&ordered, seed);
        // As thrown: the totals are what the first attribute, the second and the third are given
        let mut by_hand = thrown.clone();
        by_hand.sort_by(|a, b| b.cmp(a));
        unsorted_once |= by_hand != thrown;
        let view = draft::view(&ordered, &d).unwrap();
        assert!(
            view.steps
                .iter()
                .find(|s| s.id == "roll")
                .unwrap()
                .roll
                .as_ref()
                .unwrap()
                .ordered
        );
        // The same seed, with the default order, hands out the same totals highest first
        let (d2, thrown2) = rolled(&sorted, seed);
        assert_eq!(thrown, thrown2);
        let view = draft::view(&sorted, &d2).unwrap();
        assert!(
            !view
                .steps
                .iter()
                .find(|s| s.id == "roll")
                .unwrap()
                .roll
                .as_ref()
                .unwrap()
                .ordered
        );
    }
    assert!(unsorted_once, "no seed threw them out of order");
}

#[test]
fn order_is_for_a_step_which_rolls_times() {
    let text = SYSTEM
        .replace("ORDER", "\"rolled\"")
        .replace("    times     = 3\n", "");
    let e = charming_rpg_dsl::load_sources(&[("system.charmrpg", &text)], false)
        .err()
        .map(|f| f.render())
        .unwrap_or_default();
    assert!(
        e.contains("`order` is for a step which rolls `times`"),
        "{e}"
    );
    let text = SYSTEM.replace("ORDER", "\"sideways\"");
    let e = charming_rpg_dsl::load_sources(&[("system.charmrpg", &text)], false)
        .err()
        .map(|f| f.render())
        .unwrap_or_default();
    assert!(e.contains("\"highest\" (the default) or \"rolled\""), "{e}");
}

#[test]
fn a_handed_out_value_is_asked_its_options_require_so_a_swap_goes_and_a_rotation_does_not() {
    let g = game("\"rolled\"");
    let seed = (1..2000)
        .find(|s| {
            let t = rolled(&g, *s).1;
            t[0] != t[1] && t[1] != t[2] && t[0] != t[2]
        })
        .unwrap();
    let (mut d, t) = rolled(&g, seed);
    for (option, n) in ["A", "B", "C"].iter().zip(&t) {
        give(&g, &mut d, option, *n).unwrap();
    }
    // A takes B's value: they swap, two moved
    give(&g, &mut d, "A", t[1]).unwrap();
    assert_eq!(given(&d), [t[1], t[0], t[2]]);
    // C taking A's old value would move all three: refused, and nothing changes
    let why = give(&g, &mut d, "C", t[0]).unwrap_err();
    assert!(why.contains("Swap only two."), "{why}");
    assert_eq!(given(&d), [t[1], t[0], t[2]]);
}
