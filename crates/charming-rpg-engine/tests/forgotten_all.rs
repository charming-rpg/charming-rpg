//! A step which takes every option does not learn again what an earlier
//! step of the same level forgot (see Choice processes in docs/dsl/choice-processes.md), in a
//! small game written here.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::draft::{self, Draft, Request};
use charming_rpg_engine::edit;

const SYSTEM: &str = r#"
system "orchard" {
  name    = "Orchard"
  version = "1"
}
entity_type "place" {}
entity_type "hero" {
  attribute "LEVEL" {
    type    = number
    default = 0
  }
  container "paths" {
    holds = path
  }
}
entity_type "path" {}
definition "grower" {
  type        = path
  name        = "Grower"
  description = "Grows."
}
entity_type "fruit" {
  ability {
    holder = hero
    label  = "Fruit"
  }
}
definition "apple" {
  type        = fruit
  name        = "Apple"
  description = "A fruit."
}
definition "pear" {
  type        = fruit
  name        = "Pear"
  description = "A fruit."
}
definition "plum" {
  type        = fruit
  name        = "Plum"
  description = "A fruit."
}
sheet "hero_sheet" {
  subject_type = hero
  page "main" {
    label = "Main"
    group "fruit" {
      label = "Fruit"
      abilities "fruit" {
        kind = fruit
      }
    }
  }
}
view "hero_view" {
  subject = viewer
  sheet   = hero_sheet
}
choice_process "making" {
  label   = "Make one"
  creates = hero
  sheet   = hero_view
  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.name
  }
  step "path" {
    kind  = "choose"
    label = "Path"
    short = "Choose one."
    from  = path
    to    = self.paths
    min   = 1
    max   = 1
  }
  step "fruit" {
    kind  = "choose"
    label = "Fruit"
    from  = fruit
    min   = 2
    max   = 2
  }
  finish {
    LEVEL = 1
  }
}
choice_process "growing" {
  label    = "Gain a level"
  advances = hero
  sheet    = hero_view
  step "path" {
    kind  = "advance"
    label = "Path"
    short = "Which path gains the level?"
    from  = path
    to    = self.paths
  }
  step "swap" {
    kind  = "forget"
    label = "Swap a fruit"
    short = "Forget one."
    from  = fruit
    max   = 1
  }
  step "rest" {
    kind   = "choose"
    label  = "The rest"
    from   = fruit
    all    = true
    where  = !any(abilities(self), each.definition == this.option.definition)
  }
  finish {
    LEVEL = self.LEVEL + 1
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

fn fruit(f: &draft::Finished) -> Vec<String> {
    let mut held: Vec<String> = f
        .items
        .iter()
        .filter(|i| i.holder == "fruit")
        .map(|i| i.definition.clone())
        .collect();
    held.sort();
    held
}

#[test]
fn a_step_taking_every_option_does_not_learn_what_an_earlier_step_forgot() {
    let game = game();
    let mut made = draft::new_draft(&game, 1).unwrap();
    let name = Request::Text {
        text: "Hazel".into(),
    };
    draft::choose(&game, &mut made, "name", &name).unwrap();
    pick(&game, &mut made, "path", &["grower"]);
    pick(&game, &mut made, "fruit", &["apple", "pear"]);
    assert_eq!(
        fruit(&draft::finish(&game, &made).unwrap()),
        ["apple", "pear"]
    );

    let mut level = edit::start_level(&game, &made, "hazel", "Hazel", None).unwrap();
    pick(&game, &mut level, "path", &["grower"]);
    pick(&game, &mut level, "swap", &["apple"]);
    let view = draft::view(&game, &level).unwrap();
    let problems: Vec<String> = view.problems.into_iter().map(|p| p.text).collect();
    assert!(problems.is_empty(), "{problems:?}");
    // The apple was forgotten, so the rest is the plum, not the apple again
    let done = draft::finish(&game, &edit::made_from(&level)).unwrap();
    assert_eq!(fruit(&done), ["pear", "plum"]);
}
