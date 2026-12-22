//! A roll step rolled several times at once, whose totals an `assign` step
//! hands out, as ability scores rolled 4d6 dropping the lowest (see Choice
//! processes in docs/dsl/choice-processes.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::draft::{self, Draft, DraftError, Request};
use charming_rpg_engine::world::Value;

const SYSTEM: &str = r#"
system "rolled" {
  name    = "Rolled"
  version = "1"
}
entity_type "hero" {
  attribute "ROLLED" {
    type    = list(number)
    default = []
  }
  attribute "BRAWN" {
    type    = number
    default = 0
    short   = "Strong."
  }
  attribute "GRACE" {
    type    = number
    default = 0
    short   = "Quick."
  }
  attribute "WITS" {
    type    = number
    default = 0
    short   = "Clever."
  }
}
sheet "hero_sheet" {
  subject_type = hero
  page "main" {
    label = "Main"
    group "scores" {
      label = "Scores"
      row "brawn" {
        value = subject.BRAWN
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
    dice      = "2d4kh1"
    times     = 3
    rerolls   = 1
    attribute = self.ROLLED
  }
  step "scores" {
    kind   = "assign"
    label  = "Scores"
    values = self.ROLLED
    min    = 1
    max    = 4
    option "BRAWN" {}
    option "GRACE" {}
    option "WITS" {}
  }
}
"#;

fn game(text: &str) -> Result<GameDefinition, String> {
    charming_rpg_dsl::load_sources(&[("system.charmrpg", text)], false).map_err(|f| f.render())
}

fn give(game: &GameDefinition, d: &mut Draft, id: &str, value: Decimal) -> Result<(), DraftError> {
    let request = Request::Value {
        id: id.into(),
        value,
    };
    draft::choose(game, d, "scores", &request).map(|_| ())
}

/// What each score has been given.
fn scores(game: &GameDefinition, d: &Draft) -> Vec<Option<String>> {
    draft::options(game, d, "scores", None, None, 1)
        .unwrap()
        .options
        .into_iter()
        .map(|o| o.value)
        .collect()
}

/// A draft rolled with a seed whose totals have the same number twice.
fn rolled_with_a_pair(game: &GameDefinition) -> (Draft, Vec<Decimal>) {
    for seed in 1..200 {
        let mut d = draft::new_draft(game, seed).unwrap();
        draft::roll(game, &mut d, "roll", false).unwrap();
        let view = draft::view(game, &d).unwrap();
        let values: Vec<Decimal> = view
            .steps
            .iter()
            .find(|s| s.id == "scores")
            .and_then(|s| s.values.clone())
            .unwrap()
            .iter()
            .map(|v| Decimal::parse(v).unwrap())
            .collect();
        if values[0] == values[1] && values[1] != values[2] {
            return (d, values);
        }
    }
    panic!("no seed gave a pair");
}

#[test]
fn a_step_rolled_several_times_gives_each_total_highest_first() {
    let game = game(SYSTEM).unwrap();
    let mut d = draft::new_draft(&game, 7).unwrap();
    draft::roll(&game, &mut d, "roll", false).unwrap();
    let roll = &d.rolls["roll"];
    assert_eq!(roll.each.len(), 3);
    for each in &roll.each {
        // Two dice, the higher kept
        assert_eq!(each.shown.len(), 2);
        assert_eq!(each.kept.iter().filter(|k| **k).count(), 1);
    }
    let view = draft::view(&game, &d).unwrap();
    let values = view
        .steps
        .iter()
        .find(|s| s.id == "scores")
        .and_then(|s| s.values.clone())
        .unwrap();
    let mut sorted = values.clone();
    sorted.sort_by(|a, b| b.cmp(a));
    assert_eq!(values, sorted);
    let mut rolled: Vec<String> = roll.each.iter().map(|e| e.total.to_string()).collect();
    rolled.sort_by(|a, b| b.cmp(a));
    assert_eq!(values, rolled);
    // The log says each throw, with the die dropped in brackets
    let log = d.log.last().unwrap();
    assert!(log.starts_with("Rolled 2d4kh1 3 times: "), "{log}");
    assert!(log.contains('(') && log.matches(';').count() == 2, "{log}");
}

#[test]
fn a_value_rolled_twice_can_be_given_twice() {
    let game = game(SYSTEM).unwrap();
    let (mut d, values) = rolled_with_a_pair(&game);
    let (pair, other) = (values[0], values[2]);
    give(&game, &mut d, "BRAWN", pair).unwrap();
    give(&game, &mut d, "GRACE", pair).unwrap();
    // Both kept: there are two of it
    let p = Some(pair.to_string());
    assert_eq!(scores(&game, &d), [p.clone(), p.clone(), None]);
    // A third is a swap, with the one of them it takes it from
    give(&game, &mut d, "WITS", other).unwrap();
    give(&game, &mut d, "WITS", pair).unwrap();
    assert_eq!(scores(&game, &d), [Some(other.to_string()), p.clone(), p]);
    // Only a value with no copy left is said to be taken
    let options = draft::options(&game, &d, "scores", None, None, 1).unwrap();
    assert_eq!(options.options[0].taken, Some(vec![pair.to_string()]));
    assert_eq!(options.options[1].taken, Some(vec![other.to_string()]));
    let name = Request::Text {
        text: "Wren".into(),
    };
    draft::choose(&game, &mut d, "name", &name).unwrap();
    let done = draft::finish(&game, &d).unwrap();
    assert_eq!(done.attributes["WITS"], Value::Number(pair));

    // Rolling again leaves what is given, which no longer matches, as a
    // problem until it is given again.
    draft::roll(&game, &mut d, "roll", false).unwrap();
    let now = draft::view(&game, &d).unwrap();
    let given = [other, pair, pair];
    let list: Vec<Decimal> = now
        .steps
        .iter()
        .find(|s| s.id == "scores")
        .and_then(|s| s.values.clone())
        .unwrap()
        .iter()
        .map(|v| Decimal::parse(v).unwrap())
        .collect();
    let mut left = list.clone();
    let mut unmatched = 0;
    for v in given {
        match left.iter().position(|x| *x == v) {
            Some(i) => {
                left.remove(i);
            }
            None => unmatched += 1,
        }
    }
    let problems = now
        .problems
        .iter()
        .filter(|p| p.text.contains("is not one of the values to give now"))
        .count();
    assert_eq!(problems, unmatched, "{list:?} {:?}", now.problems);
}

#[test]
fn times_is_checked() {
    let e = game(&SYSTEM.replace(
        "type    = list(number)\n    default = []",
        "type    = number\n    default = 0",
    ))
    .unwrap_err();
    assert!(
        e.contains("`ROLLED` is a number, so this step cannot set it"),
        "{e}"
    );
    let e = game(&SYSTEM.replace("times     = 3", "times     = 0")).unwrap_err();
    assert!(e.contains("`times` must be from 1 to 100"), "{e}");
    let e = game(&SYSTEM.replace(
        "    attribute = self.name\n",
        "    attribute = self.name\n    times     = 2\n",
    ))
    .unwrap_err();
    assert!(e.contains("only a `roll` step has it"), "{e}");
}

/// An option may say what the step calls it, and its line, in place of its
/// attribute's (see Choice processes in docs/dsl/choice-processes.md).
#[test]
fn an_option_says_its_own_label_and_line() {
    let game = game(&SYSTEM.replace(
        "    option \"WITS\" {}",
        "    option \"WITS\" {\n      label = \"Cunning\"\n      short = \"Clever, ${self.name}.\"\n    }",
    ))
    .unwrap();
    let mut d = draft::new_draft(&game, 7).unwrap();
    let name = Request::Text {
        text: "Wren".into(),
    };
    draft::choose(&game, &mut d, "name", &name).unwrap();
    let options = draft::options(&game, &d, "scores", None, None, 1).unwrap();
    let wits = &options.options[2];
    assert_eq!(wits.label, "Cunning");
    assert_eq!(wits.short.as_deref(), Some("Clever, Wren."));
    // The others keep their attribute's
    assert_eq!(options.options[0].short.as_deref(), Some("Strong."));
    // A roll not made says so, not "Roll for roll"
    let view = draft::view(&game, &d).unwrap();
    assert!(
        view.problems.iter().any(|p| p.text == "Not rolled yet"),
        "{:?}",
        view.problems
    );
}
