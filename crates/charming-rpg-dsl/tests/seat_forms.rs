//! Two small forms of the language, which the workshop's open seat and Teach
//! an ability use: a character maker's `level`, the attribute which is a
//! character's level, and an entity's `abilities_learnt`, the abilities it
//! knows and has not made ready (see Choice processes in
//! docs/dsl/choice-processes.md and Abilities in docs/dsl/abilities.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "hero" {
  attribute "LEVEL" {
    type    = number
    default = 1
    min     = 0
  }
  attribute "TITLE" {
    type    = string
    default = ""
  }
}
entity_type "spell" {
  ability {
    holder = hero
    label  = "Spells"
    ready {
      label = "Prepared"
      limit = 2
    }
  }
}
entity_type "knack" {
  ability {
    holder = hero
    label  = "Knacks"
  }
}
definition "zap" {
  type = spell
  name = "Zap"
}
definition "pop" {
  type = spell
  name = "Pop"
}
definition "steady" {
  type = knack
  name = "Steady"
}
sheet "hero_sheet" {
  subject_type = hero
  page "main" {
    label = "Main"
    group "who" {
      label = "Who"
      row "level" {
        label = "Level"
        value = subject.LEVEL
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
  level   = self.LEVEL
  sheet   = hero_view
  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.name
  }
}
choice_process "growing" {
  label    = "Gain a level"
  advances = hero
  sheet    = hero_view
  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.TITLE
  }
  finish {
    LEVEL = self.LEVEL + 1
  }
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
}
entity "home" {
  type = place
}
entity "hero" {
  type             = hero
  location         = home
  abilities        = [zap]
  abilities_learnt = [pop]
}
"#;

fn load(text: &str) -> Result<charming_rpg_dsl::model::GameDefinition, String> {
    load_sources(&[("s/game.charmrpg", text)], true).map_err(|f| f.render())
}

fn errors(replace: &str, with: &str) -> String {
    assert!(GAME.contains(replace), "{replace}");
    load(&GAME.replace(replace, with)).err().unwrap_or_default()
}

#[test]
fn a_character_maker_says_which_attribute_is_the_level() {
    let game = load(GAME).unwrap();
    let process = game.choice_process.as_ref().unwrap();
    assert_eq!(process.level.as_deref(), Some("LEVEL"));
    // The advancement has none to say
    assert_eq!(game.advancement.as_ref().unwrap().level, None);
}

#[test]
fn a_game_which_says_no_level_has_none() {
    let game = load(&GAME.replace("  level   = self.LEVEL\n", "")).unwrap();
    assert_eq!(game.choice_process.as_ref().unwrap().level, None);
}

#[test]
fn a_level_is_a_number_attribute_of_the_character() {
    let said = errors("level   = self.LEVEL", "level   = self.TITLE");
    assert!(said.contains("`TITLE` is"), "{said}");
    let said = errors("level   = self.LEVEL", "level   = self.LEVL");
    assert!(
        said.contains("`hero` has no attribute `LEVL`") && said.contains("LEVEL"),
        "{said}"
    );
    let said = errors("level   = self.LEVEL", "level   = LEVEL");
    assert!(said.contains("`level` must be of the character"), "{said}");
}

#[test]
fn a_level_gained_has_no_level_to_ask_for() {
    let said = errors(
        "advances = hero\n",
        "advances = hero\n  level    = self.LEVEL\n",
    );
    assert!(
        said.contains("`level`, which only a `choice_process` which creates has"),
        "{said}"
    );
}

#[test]
fn an_entity_knows_abilities_it_has_not_made_ready() {
    let game = load(GAME).unwrap();
    let hero = game.entities.iter().find(|e| e.key == "hero").unwrap();
    assert_eq!(hero.abilities, ["zap"]);
    assert_eq!(hero.abilities_learnt, ["pop"]);
}

#[test]
fn an_ability_learnt_is_a_definition_of_an_ability_kind_the_entity_can_have() {
    let said = errors("abilities_learnt = [pop]", "abilities_learnt = [nothing]");
    assert!(said.contains("nothing"), "{said}");
    let said = errors("abilities_learnt = [pop]", "abilities_learnt = [home]");
    assert!(said.contains("home"), "{said}");
}

#[test]
fn an_ability_is_taught_ready_or_learnt_not_both() {
    let said = errors("abilities_learnt = [pop]", "abilities_learnt = [zap]");
    assert!(
        said.contains("`zap` is in `abilities` and in `abilities_learnt` of `hero`"),
        "{said}"
    );
}

#[test]
fn a_kind_with_nothing_to_ready_has_every_ability_ready() {
    let said = errors("abilities_learnt = [pop]", "abilities_learnt = [steady]");
    assert!(
        said.contains("`steady` is a knack, which has no `ready` block"),
        "{said}"
    );
}
