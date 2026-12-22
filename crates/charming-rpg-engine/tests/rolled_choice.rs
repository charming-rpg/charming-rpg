//! A creation step "rolled or chosen", written with today's language: a `roll`
//! step into a hidden attribute, then a `choose` step whose `default` is the
//! option matching the roll (see Roll or choose in docs/dsl/choice-processes.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::draft::{self, Draft, Request};

const SYSTEM: &str = r#"
system "signs" {
  name    = "Signs"
  version = "1"
}
entity_type "hero" {
  attribute "SIGN_ROLL" {
    type    = number
    default = 0
  }
  slot "sign" {
    holds = sign
  }
}
entity_type "sign" {
  attribute "ROLL" {
    type    = number
    default = 0
  }
}
definition "star" {
  type        = sign
  name        = "Star"
  description = "Luck."
  ROLL        = 1
}
definition "wheel" {
  type        = sign
  name        = "Wheel"
  description = "Travel."
  ROLL        = 2
}
definition "mother" {
  type        = sign
  name        = "Mother"
  description = "Care."
  ROLL        = 3
}
sheet "hero_sheet" {
  subject_type = hero
  page "main" {
    label = "Main"
    group "sign" {
      label = "Sign"
      row "sign" {
        value = subject.SIGN_ROLL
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
  step "sign_roll" {
    kind      = "roll"
    label     = "Roll for a sign"
    dice      = "1d3"
    attribute = self.SIGN_ROLL
    rerolls   = 1
  }
  step "sign" {
    kind    = "choose"
    label   = "Birthsign"
    short   = "Roll or choose."
    from    = sign
    to      = self.sign
    min     = 1
    default = this.option.ROLL == self.SIGN_ROLL
  }
}
"#;

fn game() -> GameDefinition {
    charming_rpg_dsl::load_sources(&[("system.charmrpg", SYSTEM)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()))
}

fn chosen(game: &GameDefinition, d: &Draft) -> Vec<String> {
    draft::view(game, d)
        .unwrap()
        .steps
        .into_iter()
        .find(|s| s.id == "sign")
        .and_then(|s| s.chosen)
        .unwrap()
}

/// The roll starts the birthsign chosen, rolling again moves it, and the
/// player's own choice replaces it.
#[test]
fn a_roll_starts_a_choice_which_the_player_may_change() {
    let game = game();
    let mut d = draft::new_draft(&game, 7).unwrap();
    let name = Request::Text {
        text: "Pip".to_string(),
    };
    draft::choose(&game, &mut d, "name", &name).unwrap();
    // Before the roll nothing matches
    assert!(chosen(&game, &d).is_empty());
    draft::roll(&game, &mut d, "sign_roll", false).unwrap();
    assert_eq!(chosen(&game, &d).len(), 1);
    // Rolling again picks the sign of the new roll
    draft::roll(&game, &mut d, "sign_roll", false).unwrap();
    assert_eq!(chosen(&game, &d).len(), 1);
    // Choosing another replaces the default, and stays when the roll is kept
    let other = ["star", "wheel", "mother"]
        .into_iter()
        .find(|s| *s != chosen(&game, &d)[0])
        .unwrap();
    draft::choose(
        &game,
        &mut d,
        "sign",
        &Request::Picked {
            chosen: vec![other.to_string()],
        },
    )
    .unwrap();
    assert_eq!(chosen(&game, &d), [other]);
    // And the draft can be finished with it
    let done = draft::finish(&game, &d).unwrap();
    assert!(done.items.iter().any(|i| i.definition == other));
}
