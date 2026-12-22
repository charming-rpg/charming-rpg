//! `charming-rpg check` warns of a `select` which narrows nothing: with no `from`
//! (or `in`, `within` or `visible_to`) it chooses every entity, and reading an
//! attribute of `each` with no `from` stops it at a map or an item without
//! one (see Selectors in docs/dsl/selectors.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

const BASE: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "HP" {
    type    = number
    default = 5
  }
}
entity_type "monster" {
  extends = being
}
entity_type "elf" {
  attribute "HP" {
    type    = number
    default = 5
  }
}
entity_type "item" {}
"#;

/// The warnings for an action whose input has `select { <clauses> }`.
fn warned(clauses: &str) -> Vec<String> {
    let text = format!(
        "{BASE}action \"poke\" {{\n  label = \"Poke\"\n  actor = being\n  input \"target\" {{\n    select {{\n{clauses}\n    }}\n  }}\n}}\n"
    );
    let game = load_sources(&[("test.charmrpg", &text)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    charming_rpg_dsl::warnings(&game)
        .into_iter()
        .map(|d| d.message)
        .collect()
}

#[test]
fn a_select_with_no_from_is_warned_of() {
    let found = warned("      limit = 3");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("chooses every entity: maps and places"),
        "{found:?}"
    );
}

#[test]
fn a_select_with_from_in_within_or_visible_to_is_not() {
    for clauses in [
        "      from = being",
        "      in = self.location",
        "      within = circle(self.position, 30)",
        "      visible_to = self",
    ] {
        assert_eq!(warned(clauses), Vec::<String>::new(), "{clauses}");
    }
}

#[test]
fn reading_an_attribute_of_each_with_no_from_names_the_types_which_have_it() {
    let found = warned("      where = each.HP > 2");
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].contains("chooses every entity"), "{found:?}");
    assert_eq!(
        found[1],
        "`each.HP` is read with no `from`, so a map or an item, which has no `HP`, stops the selection; `HP` is on `being`, `elf`"
    );
    // In `exclude` and `order_by` too
    for clause in ["exclude = [each.HP]", "order_by = each.HP"] {
        let found = warned(&format!("      {clause}"));
        assert!(
            found.iter().any(|m| m.starts_with("`each.HP` is read")),
            "{clause}: {found:?}"
        );
    }
}

#[test]
fn reading_an_attribute_of_each_with_from_is_not_warned_of() {
    assert_eq!(
        warned("      from  = being\n      where = each.HP > 2"),
        Vec::<String>::new()
    );
    // `in` narrows it, but each may still be an item: only A is quiet, B says so
    let found = warned("      in    = self.location\n      where = each.HP > 2");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("`each.HP` is read"), "{found:?}");
}
