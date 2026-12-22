//! Checking a scenario as the chapter after another (see Chapters in docs/engine/worlds.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::chapters::{ChapterCheck, check_chapter};
use charming_rpg_dsl::load_sources;
use charming_rpg_dsl::model::GameDefinition;

const SYSTEM: &str = r#"
system "s" {
  name    = "S"
  version = "1.0.0"
}
entity_type "place" {}
entity_type "thing" {}
entity_type "being" {}
definition "rock" {
  type = thing
  name = "Rock"
}
definition "pebble" {
  type = thing
  name = "Pebble"
}
"#;

fn game(id: &str, entities: &str) -> GameDefinition {
    let scenario = format!(
        "scenario \"{id}\" {{\n  name    = \"{id}\"\n  version = \"1.0.0\"\n  system  = s\n  player  = hero\n}}\nentity \"room\" {{\n  type = place\n}}\nentity \"hero\" {{\n  type     = being\n  location = room\n}}\n{entities}"
    );
    load_sources(&[("s.charmrpg", SYSTEM), ("c.charmrpg", &scenario)], true)
        .unwrap_or_else(|f| panic!("{}", f.render()))
}

fn check(before: &str, next: &str) -> ChapterCheck {
    check_chapter(&game("first", before), &game("second", next))
}

fn place(key: &str, name: &str) -> String {
    format!("entity \"{key}\" {{\n  type = place\n  name = \"{name}\"\n}}\n")
}

#[test]
fn the_same_thing_under_the_same_key_is_fine() {
    let cave = place("cave", "Cave");
    assert_eq!(check(&cave, &cave), ChapterCheck::default());
}

#[test]
fn a_new_key_is_fine() {
    let found = check(&place("cave", "Cave"), &place("ice_cave", "Ice Cave"));
    assert_eq!(found, ChapterCheck::default());
}

#[test]
fn a_different_name_may_be_a_different_thing() {
    let found = check(&place("cave", "Cave"), &place("cave", "Ice Cave"));
    assert!(found.errors.is_empty());
    assert_eq!(found.warnings.len(), 1);
    assert_eq!(
        found.warnings[0].message,
        "`cave` is a place named Cave in first, and a place named Ice Cave here"
    );
    assert_eq!(
        found.warnings[0].help.as_deref(),
        Some("if this is a different place, give it a new key")
    );
}

#[test]
fn a_different_definition_may_be_a_different_thing() {
    let made = |d: &str| format!("entity \"stone\" {{\n  definition = {d}\n}}\n");
    let found = check(&made("rock"), &made("pebble"));
    assert!(found.errors.is_empty());
    assert_eq!(found.warnings.len(), 1);
    assert!(found.warnings[0].message.contains("rock in first"));
    assert!(found.warnings[0].message.contains("pebble here"));
}

#[test]
fn a_different_type_cannot_start() {
    let thing = "entity \"cave\" {\n  type = thing\n  name = \"Cave\"\n}\n";
    let found = check(&place("cave", "Cave"), thing);
    assert_eq!(found.warnings, []);
    assert_eq!(
        found.errors[0].message,
        "`cave` is a place in first, and a thing here"
    );
}

#[test]
fn every_difference_is_reported() {
    let before = place("cave", "Cave") + &place("hill", "Hill");
    let next = place("cave", "Ice Cave") + &place("hill", "Big Hill");
    assert_eq!(check(&before, &next).warnings.len(), 2);
}

/// A scenario which says it follows another is checked against the
/// endings that one has, as an ending renamed there would never be read.
#[test]
fn the_endings_a_chapter_follows_are_the_earlier_ones() {
    let before = game(
        "first",
        "ending \"won\" {\n  label = \"Won\"\n}\nrule \"win\" {\n  on = engine.world_started\n\n  effect \"end_scenario\" {\n    ending = ending.won\n  }\n}\n",
    );
    let next = |follows: &str| {
        let scenario = format!(
            "scenario \"second\" {{\n  name    = \"second\"\n  system  = s\n  player  = hero\n  follows = {follows}\n}}\nentity \"room\" {{\n  type = place\n}}\nentity \"hero\" {{\n  type     = being\n  location = room\n}}\n"
        );
        load_sources(&[("s.charmrpg", SYSTEM), ("c.charmrpg", &scenario)], true)
            .unwrap_or_else(|f| panic!("{}", f.render()))
    };
    let fine = check_chapter(
        &before,
        &next(r#"{ scenario = "first", endings = ["won"] }"#),
    );
    assert_eq!(fine, ChapterCheck::default());
    let renamed = check_chapter(
        &before,
        &next(r#"{ scenario = "first", endings = ["won", "fled"] }"#),
    );
    let said: Vec<&str> = renamed
        .warnings
        .iter()
        .map(|d| d.message.as_str())
        .collect();
    assert_eq!(
        said,
        ["first has no ending \"fled\", which this scenario follows"]
    );
    assert_eq!(
        renamed.warnings[0].help.as_deref(),
        Some("first's endings are \"won\"")
    );
    let other = check_chapter(
        &before,
        &next(r#"{ scenario = "elsewhere", endings = ["fled"] }"#),
    );
    let said: Vec<&str> = other.warnings.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        said,
        ["this scenario follows elsewhere, and is checked after first"]
    );
}
