//! Several inputs on an action: their order, several from one input, values
//! as options, and what `charming-rpg check` refuses (see Several inputs in docs/dsl/actions.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;
use charming_rpg_dsl::model::GameDefinition;

const SYSTEM: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {
  attribute "HP" {
    type    = number
    default = 10
  }
  attribute "MANA" {
    type    = number
    default = 3
  }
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

fn load(action: &str) -> Result<GameDefinition, String> {
    let text = format!("{SYSTEM}{action}");
    load_sources(&[("game.charmrpg", &text)], true).map_err(|f| f.render())
}

fn errors(action: &str) -> String {
    load(action).err().unwrap_or_default()
}

#[test]
fn inputs_are_read_in_the_order_written() {
    let game = load(
        r#"
action "missile" {
  label = "Missile"
  actor = being
  input "level" {
    options      = [1, 2, 3]
    option_label = "Level ${each}"
  }
  input "darts" {
    options = contents(self.location)
    count   = 1 + input.level
    repeat  = true
  }
  effect "change" {
    attribute = input.darts[0].HP
    by        = -1
  }
}
"#,
    )
    .unwrap();
    let action = game.action("missile").unwrap();
    let names: Vec<&str> = action.inputs.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["level", "darts"]);
    assert_eq!(
        action.listing_input().map(|i| i.name.as_str()),
        Some("level")
    );
    let wanted: Vec<&str> = action.wanted_inputs().map(|i| i.name.as_str()).collect();
    assert_eq!(wanted, ["darts"]);
    assert!(action.inputs[1].several() && action.inputs[1].repeat);
}

#[test]
fn an_input_reading_one_after_it_is_refused() {
    let found = errors(
        r#"
action "aim" {
  label = "Aim"
  actor = being
  input "how" {
    options = input.target.HP > 5 ? ["hard"] : ["soft"]
  }
  input "target" {
    options = contents(self.location)
    max     = input.target.HP
  }
}
"#,
    );
    assert!(
        found.contains("input `how` reads `input.target`, which is chosen after it"),
        "{found}"
    );
    assert!(found.contains("input `target` reads itself"), "{found}");
}

#[test]
fn an_options_note_is_checked_as_its_label_is() {
    let found = errors(
        r#"
action "poke" {
  label = "Poke"
  actor = being
  input "target" {
    select {
      from = being
    }
    option_note = each.MOOD == "" ? input.then : "Ally"
  }
  input "then" {
    options = [1]
  }
  input "there" {
    point {
      range = 30
    }
    option_note = "Far"
  }
}
"#,
    );
    for wanted in [
        "input `target` reads `input.then`, which is chosen after it",
        "unknown attribute `MOOD` on entity type `being`",
        "input `there` is chosen on the map, so it has no `count`, `min`, `max`, `repeat`, `option_label`, `option_note` or `option_ask`",
    ] {
        assert!(found.contains(wanted), "{wanted}\n{found}");
    }
}

#[test]
fn a_list_input_is_a_list_of_its_options_type() {
    let found = errors(
        r#"
action "bless" {
  label = "Bless"
  actor = being
  input "who" {
    select {
      from = being
    }
    max = 2
  }
  require {
    condition = input.who.HP > 0
    reason    = "Too weak"
  }
}
"#,
    );
    assert!(
        found.contains("this is a list of being entities, not a single entity, so it has no `HP`"),
        "{found}"
    );
}

#[test]
fn misused_arguments_are_refused() {
    let found = errors(
        r#"
action "a" {
  label = "A"
  actor = being
  input "source" {
    options = [1]
  }
  input "b" {
    options = [1]
    repeat  = true
  }
  input "c" {
    options = [1]
    count   = 2
    max     = 3
  }
  input "c" {
    options = [1]
  }
  input "d" {
    options = [1]
    count   = "two"
  }
  input "e" {}
}
"#,
    );
    for wanted in [
        "`source` is the ability an action is used with, so no input can have that name",
        "input `b` has `repeat`, so it needs `count` or `max`",
        "input `c` has `count`, so it has no `min` or `max`",
        "has two inputs named `c`",
        "how many an input chooses",
        "needs one of `options`, a `select` block, or a `path`, `point` or `area` block",
    ] {
        assert!(found.contains(wanted), "{wanted}\n{found}");
    }
}

#[test]
fn set_and_change_reach_one_attribute_not_a_lists() {
    // It loaded, and halted the tick the first time it was played.
    let out = errors(
        r#"
action "missile" {
  label = "Missile"
  actor = being
  input "darts" {
    options = contents(self.location)
    count   = 2
  }
  effect "change" {
    attribute = input.darts.HP
    by        = -1
  }
}
"#,
    );
    assert!(
        out.contains("this is a list, so it has no one `HP` for `change`"),
        "{out}"
    );
    assert!(out.contains("`emit` an event with `targets`"), "{out}");
    let out = errors(
        r#"
action "missile" {
  label = "Missile"
  actor = being
  input "darts" {
    options = contents(self.location)
    count   = 2
  }
  effect "set" {
    attribute = input.darts[0].HP
    value     = 0
  }
}
"#,
    );
    assert_eq!(out, "");
}

#[test]
fn an_input_of_written_values_is_checked_as_those_values() {
    // `[1, 2, 3]` gave `input.level` no type, so arithmetic on what was
    // chosen was checked only in play.
    let action = |options: &str, by: &str| {
        errors(&format!(
            r#"
action "zap" {{
  label = "Zap"
  actor = being
  input "level" {{
    options = {options}
  }}
  effect "change" {{
    attribute = self.HP
    by        = {by}
  }}
}}
"#
        ))
    };
    assert_eq!(action("[1, 2, -3]", "-input.level"), "");
    let out = action("[\"fire\", \"cold\"]", "input.level");
    assert!(out.contains("but this is text"), "{out}");
    let out = action("[1, 2, 3]", "input.level.HP");
    assert!(out.contains("this is a number, not an entity"), "{out}");
}

/// A definition has a name, what is made from it is called, which a
/// message may read, as a choice of item does; and nothing else, as it is no
/// entity.
#[test]
fn a_definitions_name_can_be_read_and_nothing_else() {
    let owl = r#"
definition "owl" {
  type = being
  name = "Owl"
}
command "call" {
  label = "Call"
  for   = being
  param "kind" {
    type = definition(being)
  }
  message = "A ${param.kind.name} hoots: ${param.kind.HP}."
}
"#;
    let out = errors(owl);
    assert!(!out.contains("no `name`"), "{out}");
    assert!(
        out.contains("this is a definition, not an entity, so it has no `HP`"),
        "{out}"
    );
}
