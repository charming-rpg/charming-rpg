//! An action's `instead` blocks, other ways to pay for it: what `charming
//! check` holds them to (see Costs in docs/dsl/abilities.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

const BASE: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "ACTIONS" {
    type    = number
    default = 1
  }
  attribute "SPARE" {
    type    = number
    default = 0
  }
  attribute "NAME" {
    type    = string
    default = ""
  }
  attribute "MARK" {
    type    = string
    default = ""
  }
}
entity_type "place" {}
scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
}
entity "home" {
  type = place
}
entity "hero" {
  type     = being
  location = home
}
"#;

fn errors(action: &str) -> String {
    let text = format!("{BASE}{action}");
    match load_sources(&[("test.charmrpg", &text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

fn action(body: &str) -> String {
    format!("action \"dash\" {{\n  label = \"Dash\"\n  actor = being\n{body}\n}}\n")
}

#[test]
fn an_action_with_another_way_to_pay_is_valid_and_reads_paid() {
    let body = action(
        "  costs {\n    ACTIONS = 1\n  }\n  instead \"hasted\" {\n    SPARE = 1\n  }\n  \
         effect \"set\" {\n    attribute = self.MARK\n    value     = paid\n  }\n",
    );
    assert_eq!(errors(&body), "");
}

#[test]
fn an_instead_needs_a_name_costs_and_something_to_spend() {
    let no_name = action("  costs {\n    ACTIONS = 1\n  }\n  instead {\n    SPARE = 1\n  }\n");
    assert!(
        errors(&no_name).contains("needs one name"),
        "{}",
        errors(&no_name)
    );
    let no_costs = action("  instead \"hasted\" {\n    SPARE = 1\n  }\n");
    assert!(errors(&no_costs).contains("has an `instead` and no `costs`"));
    let nothing = action("  costs {\n    ACTIONS = 1\n  }\n  instead \"hasted\" {\n  }\n");
    assert!(errors(&nothing).contains("spends nothing"));
    let twice = action(
        "  costs {\n    ACTIONS = 1\n  }\n  instead \"a\" {\n    SPARE = 1\n  }\n  instead \"a\" {\n    SPARE = 2\n  }\n",
    );
    assert!(errors(&twice).contains("two `instead` blocks named \"a\""));
}

#[test]
fn a_way_is_held_to_what_a_cost_is() {
    let wrong = action(
        "  costs {\n    ACTIONS = 1\n  }\n  instead \"hasted\" {\n    SPARES = 1\n    NAME = 1\n  }\n",
    );
    let found = errors(&wrong);
    assert!(
        found.contains("cost `SPARES` is not a stored attribute of being"),
        "{found}"
    );
    assert!(found.contains("did you mean `SPARE`?"), "{found}");
    assert!(
        found.contains("cost `NAME` must be a number attribute"),
        "{found}"
    );
}

#[test]
fn paid_is_read_by_what_the_action_does_and_by_actions_with_a_way_only() {
    let without = action(
        "  costs {\n    ACTIONS = 1\n  }\n  effect \"set\" {\n    attribute = self.MARK\n    value     = paid\n  }\n",
    );
    assert!(!errors(&without).is_empty());
    let label = action(
        "  costs {\n    ACTIONS = 1\n  }\n  instead \"hasted\" {\n    SPARE = 1\n  }\n  when = paid == \"\"\n",
    );
    assert!(!errors(&label).is_empty());
}
