//! An advancement with no `advance` step: the character itself gains the
//! level, with its own rolls and choices, and a level attribute it raises (see
//! Advancement in docs/dsl/choice-processes.md), in a small game written here.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::draft::{self, Draft, Finished, Request};
use charming_rpg_engine::edit::{self, Current};
use charming_rpg_engine::world::Value;

const SYSTEM: &str = r#"
system "burrow" {
  name    = "Burrow"
  version = "1"
}
entity_type "place" {}
entity_type "mouse" {
  attribute "LEVEL" {
    type    = number
    default = 1
  }
  attribute "HIT_DICE" {
    type    = number
    default = 1
  }
  attribute "GRIT" {
    type    = number
    default = 0
  }
  attribute "STR" {
    type    = number
    default = 8
  }
  container "gifts" {
    holds = gift
  }
}
entity_type "gift" {}
definition "tough" {
  type        = gift
  name        = "Tough"
  description = "Hard to stop."
}
definition "quick" {
  type        = gift
  name        = "Quick"
  description = "Hard to catch."
}
sheet "mouse_sheet" {
  subject_type = mouse
  page "main" {
    label = "Main"
    group "scores" {
      label = "Scores"
      row "level" {
        value = subject.LEVEL
      }
    }
  }
}
view "mouse_view" {
  subject = viewer
  sheet   = mouse_sheet
}
choice_process "making" {
  label   = "Make one"
  creates = mouse
  sheet   = mouse_view
  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.name
  }
}
choice_process "growing" {
  label    = "Level up"
  advances = mouse
  sheet    = mouse_view

  step "strength" {
    kind      = "roll"
    label     = "Strength"
    short     = "Roll 1d20: over your Strength, it goes up."
    dice      = "1d20"
    attribute = self.GRIT
    revisit   = "never"
  }
  step "gift" {
    kind  = "choose"
    label = "Gift"
    short = "A gift for a level."
    from  = gift
    to    = self.gifts
    min   = 1
  }
  finish {
    LEVEL    = self.LEVEL + 1
    HIT_DICE = self.HIT_DICE + 1
  }
}
"#;

fn game() -> GameDefinition {
    charming_rpg_dsl::load_sources(&[("system.charmrpg", SYSTEM)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()))
}

fn pick(game: &GameDefinition, d: &mut Draft, step: &str, chosen: &[&str]) {
    let chosen = chosen.iter().map(|c| c.to_string()).collect();
    draft::choose(game, d, step, &Request::Picked { chosen })
        .unwrap_or_else(|e| panic!("{step}: {e}"));
}

fn pip(game: &GameDefinition) -> Draft {
    let mut d = draft::new_draft(game, 1).unwrap();
    let name = Request::Text { text: "Pip".into() };
    draft::choose(game, &mut d, "name", &name).unwrap();
    d
}

fn number(f: &Finished, attr: &str) -> i64 {
    match &f.attributes[attr] {
        Value::Number(n) => n.to_string().parse().unwrap(),
        other => panic!("{attr} is {other:?}"),
    }
}

#[test]
fn a_level_of_a_character_with_no_class_asks_its_steps_at_once() {
    let game = game();
    let made = pip(&game);
    assert_eq!(number(&draft::finish(&game, &made).unwrap(), "LEVEL"), 1);
    let mut level = draft::new_level(&game, &made).unwrap();
    // No step chooses a class first: the level's own steps are all there
    let steps: Vec<String> = draft::view(&game, &level)
        .unwrap()
        .steps
        .into_iter()
        .map(|s| s.id)
        .collect();
    assert_eq!(steps, ["strength", "gift", "review"]);
    draft::roll(&game, &mut level, "strength", false).unwrap();
    pick(&game, &mut level, "gift", &["tough"]);
    let f = draft::finish(&game, &level).unwrap();
    assert_eq!(number(&f, "LEVEL"), 2);
    assert_eq!(number(&f, "HIT_DICE"), 2);
    assert!((1..=20).contains(&number(&f, "GRIT")));
    assert!(
        f.items
            .iter()
            .any(|i| i.holder == "gifts" && i.definition == "tough")
    );
}

#[test]
fn levels_are_kept_in_order_and_said_by_their_number() {
    let game = game();
    let mut made = pip(&game);
    for gift in ["tough", "quick"] {
        let mut level = edit::start_level(&game, &made, "pip", "Pip", None).unwrap();
        draft::roll(&game, &mut level, "strength", false).unwrap();
        pick(&game, &mut level, "gift", &[gift]);
        made = edit::made_from(&level);
    }
    assert_eq!(made.levels.len(), 2);
    // No class to say a level by
    assert_eq!(edit::levels_gained(&game, &made), ["", ""]);
    let f = draft::finish(&game, &made).unwrap();
    assert_eq!(number(&f, "LEVEL"), 3);
    // Applied as an edit, on a mouse which play has changed: the level is added
    let mut now = Current::from(draft::finish(&game, &pip(&game)).unwrap());
    now.attributes.insert("HIT_DICE".into(), Value::whole(1));
    let mut level = edit::start_level(&game, &pip(&game), "pip", "Pip", None).unwrap();
    draft::roll(&game, &mut level, "strength", false).unwrap();
    pick(&game, &mut level, "gift", &["tough"]);
    let change = edit::change(&game, &level, &now).unwrap();
    assert!(change.problems.is_empty(), "{:?}", change.problems);
    let after = edit::apply(&change, &now);
    assert_eq!(after.attributes["LEVEL"], Value::whole(2));
}

#[test]
fn the_last_level_is_taken_back() {
    let game = game();
    let made = pip(&game);
    let mut level = edit::start_level(&game, &made, "pip", "Pip", None).unwrap();
    draft::roll(&game, &mut level, "strength", false).unwrap();
    pick(&game, &mut level, "gift", &["tough"]);
    let kept = edit::made_from(&level);
    let taken = edit::take_back_level(&game, &kept, "pip", "Pip", None).unwrap();
    let f = draft::finish(&game, &edit::made_from(&taken)).unwrap();
    assert_eq!(number(&f, "LEVEL"), 1);
}

#[test]
fn an_advance_step_must_be_first_and_a_class_is_read_only_with_one() {
    let text = SYSTEM.replace(
        "  step \"strength\" {",
        "  step \"calling\" {\n    kind  = \"advance\"\n    label = \"Calling\"\n    short = \"Which?\"\n    from  = gift\n    to    = self.gifts\n  }\n  step \"strength\" {",
    );
    // With an advance step it is a class advancement as before
    assert!(charming_rpg_dsl::load_sources(&[("system.charmrpg", &text)], false).is_ok());
    let text = SYSTEM.replace(
        "    LEVEL    = self.LEVEL + 1",
        "    LEVEL    = this.class.LEVEL + 1",
    );
    let e = charming_rpg_dsl::load_sources(&[("system.charmrpg", &text)], false)
        .err()
        .map(|f| f.render())
        .unwrap_or_default();
    assert!(e.contains("class"), "{e}");
}
