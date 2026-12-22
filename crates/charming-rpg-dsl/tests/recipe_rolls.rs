//! A recipe's question answered by a roll, if the GM does not answer it (see
//! Recipes in docs/dsl/recipes.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

pub const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {
  attribute "SIZE" {
    type    = number
    default = 0
  }
  attribute "RULER" {
    type    = string
    default = ""
  }
  attribute "FOLK" {
    type    = string
    default = ""
  }
}
table "rulers" {
  dice = "1d6"
  key  = "ROLL"
  rows = [
    { ROLL = "1-3", RULER = "A council" },
    { ROLL = "4-6", RULER = "A lord" },
  ]
  column "ROLL" {
    type = range
  }
  column "RULER" {
    type = string
  }
}
table "folk" {
  dice = "1d6"
  key  = "ROLL"
  said = "${row.KIND}"
  rows = [
    { ROLL = "1-3", KIND = "Mice" },
    { ROLL = "4-6", KIND = "Voles" },
  ]
  column "ROLL" {
    type = range
  }
  column "KIND" {
    type = string
  }
}
recipe "settlement" {
  label = "A settlement"

  ask "name" {
    type  = string
    label = "Name"
  }
  ask "size" {
    type  = number
    label = "Size"
    dice  = "2d6kl1"
  }
  ask "ruler" {
    type   = string
    label  = "Ruler"
    table  = table.rulers
    column = "RULER"
    add    = ask.size
  }
  ask "folk" {
    type  = string
    label = "Folk"
    table = table.folk
  }

  make "entity" {
    type     = place
    name     = ask.name
    SIZE     = ask.size
    RULER    = ask.ruler
    FOLK     = ask.folk
  }
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
}
entity "hero" {
  type = place
}
"#;

fn errors(text: &str) -> String {
    load_sources(&[("game.charmrpg", text)], true)
        .err()
        .map(|f| f.render())
        .unwrap_or_default()
}

#[test]
fn questions_answered_by_dice_load() {
    assert_eq!(errors(GAME), "");
    let game = load_sources(&[("game.charmrpg", GAME)], true).unwrap();
    let recipe = &game.recipes[0];
    let size = recipe.ask("size").unwrap().rolled.as_ref().unwrap();
    assert_eq!(size.dice.as_deref(), Some("2d6kl1"));
    let ruler = recipe.ask("ruler").unwrap().rolled.as_ref().unwrap();
    assert_eq!(ruler.table.as_deref(), Some("rulers"));
    assert_eq!(ruler.column.as_deref(), Some("RULER"));
    assert!(ruler.add.is_some());
    assert!(recipe.ask("name").unwrap().rolled.is_none());
}

#[test]
fn what_is_rolled_is_held_to_what_can_answer_it() {
    let out = errors(&GAME.replace(
        "dice  = \"2d6kl1\"",
        "dice  = \"2d6kl1\"\n    table = table.folk",
    ));
    assert!(out.contains("rolls dice or a table, not both"), "{out}");
    let out = errors(&GAME.replace(
        "    type  = number\n    label = \"Size\"",
        "    type  = bool\n    label = \"Size\"",
    ));
    assert!(
        out.contains("is rolled, so is a `number` or `string`"),
        "{out}"
    );
    let out = errors(&GAME.replace("column = \"RULER\"", "column = \"RULAR\""));
    assert!(
        out.contains("table `rulers` has no column `RULAR`"),
        "{out}"
    );
    let out = errors(&GAME.replace("table = table.folk", "table = table.rulars"));
    assert!(out.contains("there is no table `rulars`"), "{out}");
    let out = errors(&GAME.replace("dice  = \"2d6kl1\"", "dice  = \"2d[mood]\""));
    assert!(out.contains("mood"), "{out}");
    // A table with no column answers with its row said, which only text holds
    let out = errors(&GAME.replace(
        "    type  = string\n    label = \"Folk\"",
        "    type  = number\n    label = \"Folk\"",
    ));
    assert!(out.contains("rolls on a table with no `column`"), "{out}");
    let out = errors(&GAME.replace("add    = ask.size", "add    = ask.sizes"));
    assert!(out.contains("sizes"), "{out}");
    let out = errors(&GAME.replace("  ask \"name\" {", "  ask \"name\" {\n    add = 1"));
    assert!(out.contains("nothing to roll"), "{out}");
}
