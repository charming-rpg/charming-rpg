//! A roll's `label`: what a player reads it as (see A roll's label in DSL.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {}
action "swing" {
  label = "Swing"
  actor = being
  roll "hit" {
    label = LABEL
    dice  = "1d20"
  }
  roll "plain" {
    dice = "1d6"
  }
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
}
entity "hero" {
  type = being
}
"#;

fn load(label: &str) -> Result<charming_rpg_dsl::model::GameDefinition, String> {
    let text = GAME.replace("LABEL", label);
    load_sources(&[("test.charmrpg", &text)], true).map_err(|f| f.render())
}

#[test]
fn a_roll_has_the_label_it_is_given_and_none_otherwise() {
    let game = load("\"your attack\"").unwrap();
    let rolls = &game.action("swing").unwrap().rolls;
    assert_eq!(rolls[0].label.as_deref(), Some("your attack"));
    assert_eq!(rolls[1].label, None);
}

#[test]
fn a_label_which_is_not_text_in_quotes_is_refused() {
    let err = load("5").unwrap_err();
    assert!(err.contains("expected text in quotes"), "{err}");
}
