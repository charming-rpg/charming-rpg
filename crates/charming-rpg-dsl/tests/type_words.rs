//! What an entity type says of itself where it is chosen: its `label`,
//! `short` and `help`, inherited through `extends` unless a type says its
//! own (see Entity types and attributes in docs/dsl/entity-types.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

const BASE: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
}
entity_type "hero_type" {}
entity "home" {
  type = place
}
entity "hero" {
  type     = hero_type
  location = home
}
"#;

fn load(types: &str) -> Result<charming_rpg_dsl::model::GameDefinition, String> {
    let text = format!("{BASE}{types}");
    load_sources(&[("test.charmrpg", &text)], true).map_err(|f| f.render())
}

const KINDS: &str = r#"
entity_type "place" {
  label  = "Dungeon room"
  short  = "Somewhere to explore."
  help   = "A fight is played out on its map."
  is_map = true
}
entity_type "region" {
  extends = place
  label   = "Region"
  short   = "A whole land to cross."
}
entity_type "cave" {
  extends = place
}
entity_type "plain" {}
"#;

#[test]
fn a_type_says_its_label_short_and_help() {
    let game = load(KINDS).unwrap();
    assert_eq!(game.type_label("place"), "Dungeon room");
    assert_eq!(game.type_short("place"), Some("Somewhere to explore."));
    assert_eq!(
        game.type_help("place"),
        Some("A fight is played out on its map.")
    );
}

#[test]
fn a_type_takes_what_it_does_not_say_from_the_one_it_extends() {
    let game = load(KINDS).unwrap();
    // The nearest on the chain applies, each of the three on its own
    assert_eq!(game.type_label("region"), "Region");
    assert_eq!(game.type_short("region"), Some("A whole land to cross."));
    assert_eq!(
        game.type_help("region"),
        Some("A fight is played out on its map.")
    );
    // One which says nothing has its parent's
    assert_eq!(game.type_label("cave"), "Dungeon room");
    assert_eq!(game.type_short("cave"), Some("Somewhere to explore."));
}

#[test]
fn a_type_which_says_nothing_is_called_by_its_key_spoken() {
    let game = load(KINDS).unwrap();
    assert_eq!(game.type_label("plain"), "Plain");
    assert_eq!(game.type_label_said("plain"), None);
    assert_eq!(game.type_short("plain"), None);
    assert_eq!(game.type_help("plain"), None);
}

#[test]
fn a_label_which_is_not_text_is_refused() {
    let said = load("entity_type \"place\" {\n  label = 5\n}\n").unwrap_err();
    assert!(said.contains("expected text in quotes"), "{said}");
    let said = load("entity_type \"place\" {\n  short = true\n}\n").unwrap_err();
    assert!(said.contains("expected text in quotes"), "{said}");
    let said = load("entity_type \"place\" {\n  help = 1\n}\n").unwrap_err();
    assert!(said.contains("expected text in quotes"), "{said}");
}
