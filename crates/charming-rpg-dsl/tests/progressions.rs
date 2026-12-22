//! Progressions: what a definition grants by its level, from a table (see
//! Abilities in docs/dsl/abilities.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "hero" {
  slot "calling" {
    holds = calling
  }
}
entity_type "calling" {
  attribute "LEVEL" {
    type    = number
    default = 1
  }
  attribute "NAME" {
    type    = string
    default = ""
  }
}
entity_type "knack" {
  ability {
    holder = hero
    label  = "Knacks"
  }
}
definition "steady" {
  type        = knack
  name        = "Steady"
  description = "At 1st."
}
definition "stone" {
  type        = calling
  name        = "Stone"
  description = "Not a knack."
}
table "warden" {
  key  = "LEVEL"
  rows = [
    { LEVEL = 1, KNACKS = [steady], WORDS = "one", NAME = "a" },
  ]

  column "LEVEL" {
    type = number
  }
  column "KNACKS" {
    type = list(definition)
  }
  column "WORDS" {
    type = string
  }
  column "NAME" {
    type = string
  }
}
table "by_name" {
  key  = "NAME"
  rows = [
    { NAME = "a", KNACKS = [steady] },
  ]

  column "NAME" {
    type = string
  }
  column "KNACKS" {
    type = list(definition)
  }
}
definition "warden" {
  type        = calling
  name        = "Warden"
  description = "A calling."

  progression {
    table  = table.warden
    level  = self.LEVEL
    grants = row.KNACKS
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

fn errors(replace: &str, with: &str) -> String {
    assert!(GAME.contains(replace), "{replace}");
    let game = GAME.replace(replace, with);
    load_sources(&[("s/game.charmrpg", game.as_str())], true)
        .err()
        .map(|f| f.render())
        .unwrap_or_default()
}

#[test]
fn a_progression_loads_with_its_table_level_and_column() {
    let game = load_sources(&[("s/game.charmrpg", GAME)], true)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let p = game
        .definition("warden")
        .unwrap()
        .progression
        .as_ref()
        .unwrap();
    assert_eq!(p.table, "warden");
    assert_eq!(p.column, "KNACKS");
}

#[test]
fn grants_name_a_column_of_the_row() {
    let e = errors("grants = row.KNACKS", "grants = [steady]");
    assert!(
        e.contains("`grants` names a column of the table, e.g. `row.FEATURES`"),
        "{e}"
    );
}

#[test]
fn the_table_must_be_one() {
    let e = errors("table  = table.warden", "table  = table.nothing");
    assert!(e.contains("there is no table `nothing`"), "{e}");
}

#[test]
fn the_table_is_keyed_by_level() {
    let e = errors("table  = table.warden", "table  = table.by_name");
    assert!(e.contains("which is not a level"), "{e}");
}

#[test]
fn the_column_grants_definitions() {
    let e = errors("grants = row.KNACKS", "grants = row.WORDS");
    assert!(e.contains("make it `list(definition)`"), "{e}");
    let e = errors("grants = row.KNACKS", "grants = row.MISSING");
    assert!(e.contains("table `warden` has no column `MISSING`"), "{e}");
}

#[test]
fn what_it_grants_are_abilities() {
    let e = errors("KNACKS = [steady], WORDS", "KNACKS = [stone], WORDS");
    assert!(
        e.contains("`stone` is a calling, which is not an Ability Kind"),
        "{e}"
    );
}

#[test]
fn the_level_is_a_number() {
    let e = errors("level  = self.LEVEL", "level  = self.NAME");
    assert!(e.contains("`level`"), "{e}");
}
