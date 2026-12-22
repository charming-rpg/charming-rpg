//! Load errors for immunity (see Immunity in docs/dsl/statuses.md): a set of statuses as
//! an attribute's type, `immune_to` on an entity type, `refuses` and
//! `require` on a status.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

const BASE: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
status "poisoned" {
  applies_to = being
  label      = "Poisoned"
}
status "petrified" {
  applies_to = being
  label      = "Petrified"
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
  type     = being
  location = home
}
"#;

/// The errors of the base with `being` as given, and anything else.
fn errors(being: &str, extra: &str) -> String {
    let text = format!("{BASE}entity_type \"being\" {{\n{being}\n}}\n{extra}");
    match load_sources(&[("test.charmrpg", &text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

const IMMUNE: &str = r#"
  attribute "IMMUNE" {
    type    = set(status)
    default = [status.poisoned]
  }
"#;

#[test]
fn an_attribute_can_hold_statuses() {
    assert_eq!(errors(IMMUNE, ""), "");
}

#[test]
fn a_status_which_is_not_there_is_refused() {
    let said = errors(&IMMUNE.replace("status.poisoned", "status.poisond"), "");
    assert!(said.contains("unknown status `poisond`"), "{said}");
    assert!(said.contains("did you mean `poisoned`?"), "{said}");
    let said = errors(&IMMUNE.replace("status.poisoned", "\"poisoned\""), "");
    assert!(said.contains("e.g. `status.poisoned`"), "{said}");
}

#[test]
fn immune_to_gives_statuses() {
    let being = format!("{IMMUNE}\n  immune_to = self.IMMUNE");
    assert_eq!(errors(&being, ""), "");
    let said = errors("  immune_to = 3", "");
    assert!(said.contains("`immune_to` must give statuses"), "{said}");
}

/// A status as given, after the base's.
fn status(body: &str) -> String {
    errors(
        "",
        &format!("status \"stone\" {{\n  applies_to = being\n  label = \"Stone\"\n{body}\n}}\n"),
    )
}

#[test]
fn refuses_names_statuses_and_not_itself() {
    assert_eq!(status("  refuses = [poisoned]"), "");
    let said = status("  refuses = [poisond]");
    assert!(said.contains("poisond"), "{said}");
    let said = status("  refuses = [stone]");
    assert!(said.contains("refuses itself"), "{said}");
}

#[test]
fn a_status_require_reads_its_target_and_source_but_has_no_instance() {
    let fine = "  require {\n    condition = source != self\n    reason    = \"${self.name} cannot do it to itself.\"\n  }";
    assert_eq!(status(fine), "");
    let said = status("  require {\n    condition = instance.stacks > 0\n    reason = \"no\"\n  }");
    assert!(said.contains("instance"), "{said}");
    let said = status("  require {\n    condition = 3\n    reason = \"no\"\n  }");
    assert!(said.contains("condition"), "{said}");
}

#[test]
fn immune_to_asks_of_an_entity_and_a_status() {
    let action = |status: &str| {
        errors(
            "",
            &format!(
                "action \"look\" {{\n  label = \"Look\"\n  actor = being\n  when  = !immune_to(self, {status})\n}}\n"
            ),
        )
    };
    assert_eq!(action("status.poisoned"), "");
    let said = action("3");
    assert!(
        said.contains("second argument of `immune_to` must be a status"),
        "{said}"
    );
}
