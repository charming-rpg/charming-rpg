//! What a scenario asks of the characters made for it, and what `charming
//! check` holds it to (see Characters fitting a scenario in
//! docs/dsl/scenarios.md): `character_rule`, with `require` or `prefer`, and
//! `starting_level`.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;
use charming_rpg_dsl::model::StepKind;

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "hero" {
  attribute "LEVEL" {
    type    = number
    default = 0
  }
  slot "kin" {
    holds = kin
  }
}
entity_type "kin" {
  attribute "CLOSE" {
    type    = bool
    default = false
  }
}
definition "human" {
  type        = kin
  name        = "Human"
  description = "Like us."
  CLOSE       = true
}
definition "elf" {
  type        = kin
  name        = "Elf"
  description = "Near enough."
  CLOSE       = true
}
definition "dragon" {
  type        = kin
  name        = "Dragon"
  description = "Not at all."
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
  sheet   = hero_view
  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.name
  }
  step "kin" {
    kind  = "choose"
    label = "Kin"
    short = "Choose one."
    from  = kin
    to    = self.kin
    min   = 1
    max   = 1
  }
}
choice_process "growing" {
  label    = "Gain a level"
  advances = hero
  sheet    = hero_view
  step "again" {
    kind  = "choose"
    label = "Again"
    from  = kin
    to    = self.kin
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
  type     = hero
  location = home
}
"#;

const RULES: &str = r#"
character_rule "near" {
  step   = "kin"
  prefer = this.option.CLOSE
  reason = "This scenario suits humans and those close to them."
}
character_rule "no_dragons" {
  step    = "kin"
  require = this.option.name != "Dragon"
  reason  = "No dragons will fit through the door."
}
"#;

fn load(text: &str) -> Result<charming_rpg_dsl::model::GameDefinition, String> {
    load_sources(&[("s/game.charmrpg", text)], true).map_err(|f| f.render())
}

fn errors(replace: &str, with: &str) -> String {
    let text = format!("{GAME}{RULES}");
    assert!(text.contains(replace), "{replace}");
    load(&text.replace(replace, with)).err().unwrap_or_default()
}

#[test]
fn a_rule_is_put_on_its_step_and_a_requirement_refuses_as_a_require_does() {
    let game = load(&format!("{GAME}{RULES}")).unwrap();
    let process = game.choice_process.as_ref().unwrap();
    let StepKind::Choose(kin) = &process.steps[1].kind else {
        panic!("a choose step");
    };
    assert_eq!(kin.rules.len(), 2);
    assert!(!kin.rules[0].required && kin.rules[0].name == "near");
    assert!(kin.rules[1].required);
    assert_eq!(
        kin.rules[0].reason,
        "This scenario suits humans and those close to them."
    );
    // The requirement is one of the step's own, which every judgement reads
    assert_eq!(kin.requires.len(), 1);
    // The preference is not
    assert!(kin.requires.iter().all(|r| r.span != kin.rules[0].span));
}

#[test]
fn a_game_with_no_rules_has_none_on_its_steps() {
    let game = load(GAME).unwrap();
    let process = game.choice_process.as_ref().unwrap();
    for s in &process.steps {
        if let StepKind::Choose(c) = &s.kind {
            assert!(c.rules.is_empty() && c.requires.is_empty());
        }
    }
    assert_eq!(game.scenario.starting_level, None);
}

#[test]
fn a_step_which_is_not_there_is_said_with_the_closest() {
    let said = errors("step   = \"kin\"\n  prefer", "step   = \"kind\"\n  prefer");
    assert!(
        said.contains("about step `kind`, which the game's character maker does not have")
            && said.contains("did you mean `kin`"),
        "{said}"
    );
}

#[test]
fn a_step_with_no_options_has_nothing_to_prefer() {
    let said = errors("step   = \"kin\"\n  prefer", "step   = \"name\"\n  prefer");
    assert!(
        said.contains("`name`, which has no options to prefer")
            && said.contains("the steps which choose among options are: kin"),
        "{said}"
    );
}

#[test]
fn a_rule_wants_one_of_require_and_prefer_and_a_reason() {
    let said = errors(
        "  prefer = this.option.CLOSE\n",
        "  prefer = this.option.CLOSE\n  require = this.option.CLOSE\n",
    );
    assert!(said.contains("character rule `near`"), "{said}");
    assert!(said.contains("has both `require` and `prefer`"), "{said}");
    let said = errors("  prefer = this.option.CLOSE\n", "");
    assert!(
        said.contains("needs `require`, to refuse what does not fit, or `prefer`"),
        "{said}"
    );
    let said = errors(
        "  reason = \"This scenario suits humans and those close to them.\"\n",
        "",
    );
    assert!(said.contains("needs `reason`"), "{said}");
}

#[test]
fn a_condition_is_checked_as_a_where_is() {
    let said = errors("prefer = this.option.CLOSE", "prefer = this.option.CLOSED");
    assert!(said.contains("CLOSED"), "{said}");
    let said = errors(
        "require = this.option.name != \"Dragon\"",
        "require = this.option.CLOSED",
    );
    assert!(said.contains("CLOSED"), "{said}");
}

#[test]
fn a_rule_is_a_scenarios_and_has_a_name_of_its_own() {
    let said = errors("character_rule \"no_dragons\"", "character_rule \"near\"");
    assert!(said.contains("`near` is there twice"), "{said}");
    // In a game system with no scenario
    let text = format!("{GAME}{RULES}").replace(
        "scenario \"sc\" {\n  name   = \"Sc\"\n  system = s\n  player = hero\n}\n",
        "",
    );
    let said = load_sources(&[("s/game.charmrpg", &text)], false)
        .err()
        .map(|f| f.render())
        .unwrap_or_default();
    assert!(said.contains("is in a game system"), "{said}");
}

#[test]
fn a_starting_level_is_a_whole_number_of_a_game_with_levels() {
    let game = load(&format!("{GAME}{RULES}").replace(
        "  player = hero\n}",
        "  player = hero\n  starting_level = 3\n}",
    ))
    .unwrap();
    assert_eq!(game.scenario.starting_level, Some(3));
    for bad in ["0", "1.5", "\"three\"", "-1"] {
        let text = GAME.replace(
            "  player = hero\n}",
            &format!("  player = hero\n  starting_level = {bad}\n}}"),
        );
        let said = load(&text).err().unwrap_or_default();
        assert!(
            said.contains("`starting_level` is a whole number, 1 or more"),
            "{bad}: {said}"
        );
    }
}

#[test]
fn a_starting_level_needs_levels_to_gain() {
    let text = GAME
        .replace("  player = hero\n}", "  player = hero\n  starting_level = 3\n}")
        .replace(
            "choice_process \"growing\" {\n  label    = \"Gain a level\"\n  advances = hero\n  sheet    = hero_view\n  step \"again\" {\n    kind  = \"choose\"\n    label = \"Again\"\n    from  = kin\n    to    = self.kin\n  }\n  finish {\n    LEVEL = self.LEVEL + 1\n  }\n}\n",
            "",
        );
    let said = load(&text).err().unwrap_or_default();
    assert!(
        said.contains("its characters start at level 3") && said.contains("has no levels to gain"),
        "{said}"
    );
    // The first level needs none
    let text = text.replace("starting_level = 3", "starting_level = 1");
    assert_eq!(load(&text).err().unwrap_or_default(), "");
}
