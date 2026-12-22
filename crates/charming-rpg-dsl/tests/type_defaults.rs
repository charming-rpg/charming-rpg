//! Defaults of a type's own: what `charming-rpg check` holds a type's
//! `defaults` to, and the workshop's form saying the type's own (see
//! Defaults of a type's own in docs/dsl/entity-types.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::design::kinds;
use charming_rpg_dsl::graph::Graph;
use charming_rpg_dsl::load_sources;

const BASE: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {
  attribute "SIDE" {
    type    = string
    default = "party"
  }
  attribute "SIZE" {
    type   = enum
    values = ["small", "big"]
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
  type     = being
  location = home
  SIZE     = "small"
}
"#;

/// The errors of the base with a `monster` type holding `body`, and
/// anything else.
fn errors(body: &str, extra: &str) -> String {
    let text = format!("{BASE}entity_type \"monster\" {{\n  extends = being\n{body}\n}}\n{extra}");
    match load_sources(&[("test.charmrpg", &text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

#[test]
fn a_type_gives_an_inherited_attribute_its_own_default() {
    assert_eq!(
        errors("  defaults = { SIDE = \"monsters\", SIZE = \"big\" }", ""),
        ""
    );
}

#[test]
fn an_attribute_the_type_does_not_inherit_is_refused() {
    let said = errors("  defaults = { SIDES = \"monsters\" }", "");
    assert!(
        said.contains("`defaults` of `monster` gives `SIDES`, which it does not inherit"),
        "{said}"
    );
    assert!(said.contains("did you mean `SIDE`?"), "{said}");
}

#[test]
fn an_attribute_the_type_declares_itself_is_refused() {
    let said = errors(
        "  defaults = { LAIR = \"bog\" }\n  attribute \"LAIR\" {\n    type    = string\n    default = \"cave\"\n  }",
        "",
    );
    assert!(
        said.contains("`defaults` of `monster` gives `LAIR`, which `monster` declares itself"),
        "{said}"
    );
    assert!(
        said.contains("give `LAIR` its `default` in its `attribute` block"),
        "{said}"
    );
}

#[test]
fn a_value_not_of_the_attributes_type_is_refused() {
    let said = errors("  defaults = { SIZE = \"huge\" }", "");
    assert!(said.contains("`defaults` of `monster`, `SIZE`:"), "{said}");
    let said = errors("  defaults = { SIDE = 3 }", "");
    assert!(said.contains("`defaults` of `monster`, `SIDE`:"), "{said}");
}

#[test]
fn defaults_not_written_as_names_and_values_are_refused() {
    let said = errors("  defaults = [\"monsters\"]", "");
    assert!(
        said.contains("`defaults` gives an inherited attribute's default by name"),
        "{said}"
    );
}

/// An attribute with no default must be given on every entity, but for one
/// whose type gives it a default of its own.
#[test]
fn a_types_default_is_enough_for_an_entity_to_leave_it_out() {
    let ogre = "entity \"ogre\" {\n  type     = monster\n  location = home\n}\n";
    let said = errors("", ogre);
    assert!(
        said.contains("entity `ogre` needs a value for `SIZE`"),
        "{said}"
    );
    assert_eq!(errors("  defaults = { SIZE = \"big\" }", ogre), "");
}

/// The workshop's form for a monster says the monster's default, as what
/// a field left empty takes, not a being's.
#[test]
fn the_form_of_a_kind_says_its_types_own_default() {
    let text = format!(
        "{BASE}entity_type \"monster\" {{\n  extends  = being\n  defaults = {{ SIDE = \"monsters\", SIZE = \"big\" }}\n}}\ndefinition \"goblin\" {{\n  type = monster\n}}\n"
    );
    let game = load_sources(&[("game.charmrpg", &text)], true)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let kinds = kinds(&game, &Graph::of(&game));
    let monster = kinds.iter().find(|k| k.id == "monster").unwrap();
    let default = |name: &str| {
        monster
            .fields
            .iter()
            .find(|f| f.name == name)
            .and_then(|f| f.default.clone())
    };
    assert_eq!(default("SIDE").as_deref(), Some("monsters"));
    assert_eq!(default("SIZE").as_deref(), Some("big"));
}
