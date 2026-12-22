//! What `charming-rpg check` holds sizes, overfilling and slots filled together
//! to (see Sizes and Filling several slots in docs/dsl/containers.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

const BASE: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "thing" {
  attribute "SLOTS" {
    type    = number
    default = 1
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
"#;

/// What loading a `holder` type, with `inside` in it, says, or nothing.
fn errors(inside: &str, extra: &str) -> String {
    let text = format!(
        "{BASE}entity_type \"holder\" {{\n{inside}\n}}\nentity \"hero\" {{\n  type = holder\n  location = home\n}}\n{extra}"
    );
    match load_sources(&[("test.charmrpg", &text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

const PACK: &str = r#"
  container "pack" {
    holds    = thing
    capacity = 6
    size     = each.SLOTS
    overfill = true
  }
  slot "main_paw" {
    holds = thing
    spans = each.SLOTS > 1 ? ["off_paw"] : []
  }
  slot "off_paw" {
    holds = thing
  }
  derived "LOAD" {
    value = used(self, "pack")
  }
  derived "OVER" {
    value = over(self, "pack") && capacity_of(self, "pack") > 0
  }
"#;

#[test]
fn sizes_overfilling_and_spans_are_taken() {
    assert_eq!(errors(PACK, ""), "");
}

#[test]
fn a_size_must_be_a_number_reading_each() {
    let said = errors(&PACK.replace("each.SLOTS\n", "\"big\"\n"), "");
    assert!(said.contains("`size` needs numbers"), "{said}");
    let said = errors(&PACK.replace("each.SLOTS\n", "each.WEIGHT\n"), "");
    assert!(said.contains("WEIGHT"), "{said}");
}

#[test]
fn overfill_needs_a_capacity_to_be_over() {
    let said = errors(
        "container \"pack\" {\n holds = thing\n overfill = true\n}",
        "",
    );
    assert!(
        said.contains("may be overfilled, but has no `capacity`"),
        "{said}"
    );
}

#[test]
fn spans_name_other_slots_of_the_same_type() {
    let said = errors(&PACK.replace("[\"off_paw\"]", "[\"off_hand\"]"), "");
    assert!(
        said.contains("`spans` names `off_hand`, but a holder has no slot"),
        "{said}"
    );
    assert!(
        said.contains("the slots are `main_paw`, `off_paw`"),
        "{said}"
    );
    let said = errors(&PACK.replace("[\"off_paw\"]", "[\"main_paw\"]"), "");
    assert!(said.contains("`main_paw` spans itself"), "{said}");
    let said = errors(
        &PACK.replace("each.SLOTS > 1 ? [\"off_paw\"] : []", "each.SLOTS"),
        "",
    );
    assert!(
        said.contains("`spans` needs a list of slot names"),
        "{said}"
    );
}

#[test]
fn only_a_slot_has_spans_and_only_a_container_a_size() {
    let said = errors(
        "container \"pack\" {\n holds = thing\n spans = [\"x\"]\n}",
        "",
    );
    assert!(said.contains("spans"), "{said}");
    let said = errors("slot \"hand\" {\n holds = thing\n size = 2\n}", "");
    assert!(said.contains("size"), "{said}");
}

#[test]
fn the_functions_name_a_container_of_the_entity() {
    let said = errors(
        &PACK.replace("used(self, \"pack\")", "used(self, \"sack\")"),
        "",
    );
    assert!(
        said.contains("`used` names `sack`, but a holder has no container of that name"),
        "{said}"
    );
    assert!(
        said.contains("the containers of a holder are `pack`"),
        "{said}"
    );
    let said = errors(&PACK.replace("used(self, \"pack\")", "used(self, 4)"), "");
    assert!(said.contains("the second argument of `used`"), "{said}");
}

#[test]
fn a_start_over_a_capacity_counted_by_size_is_left_to_play() {
    // Two things of size 1 over a plain capacity of 1 is an error as before,
    // but not where `size` or `overfill` change what counts
    let things = "entity \"a\" {\n type = thing\n location = hero\n holder = \"pack\"\n}\nentity \"b\" {\n type = thing\n location = hero\n holder = \"pack\"\n}\n";
    let small = PACK.replace("capacity = 6", "capacity = 1");
    assert_eq!(errors(&small, things), "");
    let plain = "container \"pack\" {\n holds = thing\n capacity = 1\n}";
    assert!(errors(plain, things).contains("holds at most 1"));
}
