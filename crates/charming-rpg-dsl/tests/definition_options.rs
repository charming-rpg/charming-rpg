//! `options` on a parameter which is a definition of a type, and what works
//! them out: `definitions(...)`, and a definition's attributes (see Commands
//! and Expressions in docs/dsl/expressions.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;
use charming_rpg_dsl::model::GameDefinition;

const SYSTEM: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {}
entity_type "trick" {
  attribute "SCHOOL" {
    type    = string
    default = "plain"
  }
  attribute "TAGS" {
    type    = set(string)
    default = []
  }
}
entity_type "feat" {}
definition "bow" {
  type   = trick
  name   = "Bow"
  SCHOOL = "grace"
}
definition "leap" {
  type = trick
  name = "Leap"
  TAGS = ["jump"]
}
definition "dance" {
  type = feat
  name = "Dance"
}
entity "field" {
  type = place
}
entity "hero" {
  type     = being
  location = field
}
scenario "s" {
  name   = "S"
  system = s
  player = hero
}
"#;

fn load(rest: &str) -> Result<GameDefinition, String> {
    let text = format!("{SYSTEM}{rest}");
    load_sources(&[("game.charmrpg", &text)], true).map_err(|f| f.render())
}

fn errors(rest: &str) -> String {
    load(rest).err().unwrap_or_default()
}

/// A command with a parameter of `ty`, and `options`.
fn command(ty: &str, options: &str) -> String {
    format!(
        r#"
command "teach" {{
  label = "Teach"
  for   = being
  param "trick" {{
    type    = {ty}
    options = {options}
  }}
  effect "create" {{
    definition = param.trick
    to         = self
  }}
}}
"#
    )
}

#[test]
fn a_definition_parameter_takes_options_written_out_or_worked_out() {
    for options in [
        "[definition.bow, definition.leap]",
        "definitions(entity_type.trick)",
        "[for d in definitions(entity_type.trick) : d if d.SCHOOL == \"grace\"]",
        "[for d in definitions(entity_type.trick) : d if contains(d.TAGS, \"jump\")]",
        "filter(definitions(entity_type.trick), each.SCHOOL == \"grace\")",
    ] {
        let out = errors(&command("definition(trick)", options));
        assert!(!out.contains("options"), "{options}: {out}");
    }
}

#[test]
fn an_option_not_of_the_type_or_none_at_all_is_refused() {
    let out = errors(&command("definition(trick)", "[definition.dance]"));
    assert!(
        out.contains("each option of `trick` must be a definition of a trick"),
        "{out}"
    );
    let out = errors(&command(
        "definition(trick)",
        "definitions(entity_type.feat)",
    ));
    assert!(out.contains("these are definitions of a feat"), "{out}");
    let out = errors(&command("definition(trick)", "[]"));
    assert!(out.contains("`options` of `trick` is empty"), "{out}");
    let out = errors(&command(
        "definition(trick)",
        "definitions(entity_type.nothing)",
    ));
    assert!(out.contains("entity type of the game"), "{out}");
    let out = errors(&command("definition(trick)", "definitions(self)"));
    assert!(out.contains("entity type of the game"), "{out}");
    let out = errors(&command("definition(trick)", "definitions()"));
    assert!(out.contains("takes 1 argument"), "{out}");
}

#[test]
fn a_definitions_attribute_is_read_and_a_list_has_none() {
    let out = errors(&command(
        "definition(trick)",
        "[for d in definitions(entity_type.trick) : d if d.NOPE == 1]",
    ));
    assert!(out.contains("no `NOPE`"), "{out}");
    let out = errors(&command(
        "definition(trick)",
        "definitions(entity_type.trick).SCHOOL",
    ));
    assert!(out.contains("a list of definitions"), "{out}");
}

#[test]
fn what_a_command_learns_may_be_its_parameter() {
    // `learn` takes a parameter's definition, as `create` does
    let ability = r#"
entity_type "spell" {
  ability {
    holder = being
    label  = "Spells"
  }
}
definition "bolt" {
  type = spell
  name = "Bolt"
}
command "teach" {
  label = "Teach"
  for   = being
  param "spell" {
    type    = definition(spell)
    options = definitions(entity_type.spell)
  }
  effect "learn" {
    ability = param.spell
  }
}
"#;
    let out = errors(ability);
    assert!(out.is_empty(), "{out}");
}

#[test]
fn an_effect_may_be_made_for_each_definition_of_a_list() {
    // `for_each` takes any list (see Effects in docs/dsl/effects.md), so a list of
    // definitions too, with `each` one of them, as `learn` takes it
    let ability = r#"
entity_type "spell" {
  ability {
    holder = being
    label  = "Spells"
  }
}
definition "bolt" {
  type = spell
  name = "Bolt"
}
command "teach_all" {
  label = "Teach every spell"
  for   = being
  effect "learn" {
    for_each = definitions(entity_type.spell)
    ability  = each
  }
}
"#;
    let out = errors(ability);
    assert!(out.is_empty(), "{out}");
}
