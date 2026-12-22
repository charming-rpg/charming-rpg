//! Random tables: a table with dice, and a roll on it, which reads the row
//! its total chose (see Random tables in docs/dsl/tables.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "RESISTS" {
    type    = string
    default = ""
  }
}
entity_type "place" {}
table "resistance" {
  dice  = "1d10"
  key   = "ROLL"
  label = "Damage type for Resistance"
  said  = "${row.TYPE} (${row.GEMSTONE})"
  rows = [
    { ROLL = "1-4", TYPE = "Acid", GEMSTONE = "Pearl" },
    { ROLL = "5-9", TYPE = "Cold", GEMSTONE = "Tourmaline" },
    { ROLL = "10", TYPE = "Fire", GEMSTONE = "Garnet" },
  ]
  column "ROLL" {
    type = range
  }
  column "TYPE" {
    type = string
  }
  column "GEMSTONE" {
    type = string
  }
}
table "sizes" {
  key = "SIZE"
  rows = [
    { SIZE = "small" },
  ]
  column "SIZE" {
    type = string
  }
}
action "resist" {
  label = "Resist"
  actor = being

  roll "type" {
    table = table.resistance
  }

  message = "${self.name} resists ${roll.type.row.TYPE}, rolling ${roll.type.total}."

  effect "set" {
    attribute = self.RESISTS
    value     = roll.type.row.TYPE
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
}
"#;

fn errors(text: &str) -> String {
    load_sources(&[("game.charmrpg", text)], true)
        .err()
        .map(|f| f.render())
        .unwrap_or_default()
}

fn warnings(text: &str) -> String {
    let game = load_sources(&[("game.charmrpg", text)], true)
        .map_err(|f| f.render())
        .unwrap();
    charming_rpg_dsl::warnings(&game)
        .iter()
        .map(|d| d.message.clone())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_random_table_and_a_roll_on_it_load() {
    assert_eq!(errors(GAME), "");
    let game = load_sources(&[("game.charmrpg", GAME)], true).unwrap();
    let t = game.table("resistance").unwrap();
    assert_eq!(t.dice.as_deref(), Some("1d10"));
    assert_eq!(t.label.as_deref(), Some("Damage type for Resistance"));
    let roll = &game.actions[0].rolls[0];
    assert_eq!(roll.table.as_deref(), Some("resistance"));
    assert_eq!(warnings(GAME), "");
}

#[test]
fn the_row_read_is_one_of_the_tables_columns() {
    let out = errors(&GAME.replace("roll.type.row.TYPE}", "roll.type.row.TYPO}"));
    assert!(out.contains("TYPO"), "{out}");
    let out = errors(&GAME.replace("${row.GEMSTONE}", "${row.GEM}"));
    assert!(out.contains("GEM"), "{out}");
}

#[test]
fn every_total_the_dice_can_make_finds_a_row() {
    let out = errors(&GAME.replace("ROLL = \"1-4\"", "ROLL = \"2-4\""));
    assert!(
        out.contains("no row of table `resistance` covers 1, which 1d10 can roll"),
        "{out}"
    );
    let out = errors(&GAME.replace("ROLL = \"5-9\"", "ROLL = \"7-9\""));
    assert!(out.contains("covers 5 to 6, which 1d10 can roll"), "{out}");
    let out = errors(&GAME.replace("\"1d10\"", "\"2d6\""));
    assert!(out.contains("covers 11 to 12, which 2d6 can roll"), "{out}");
    // Dice which explode have no most, and a total above the last row
    // takes it
    assert_eq!(errors(&GAME.replace("\"1d10\"", "\"1d10!\"")), "");
}

#[test]
fn a_row_no_total_reaches_is_a_warning() {
    let text = GAME.replace("ROLL = \"10\"", "ROLL = \"10-12\"");
    assert_eq!(errors(&text), "");
    let text = GAME.replace(
        "    { ROLL = \"10\", TYPE = \"Fire\", GEMSTONE = \"Garnet\" },",
        "    { ROLL = \"10\", TYPE = \"Fire\", GEMSTONE = \"Garnet\" },\n    { ROLL = \"11-12\", TYPE = \"Force\", GEMSTONE = \"Sapphire\" },",
    );
    let out = warnings(&text);
    assert!(
        out.contains(
            "no roll of 1d10 reaches 11 to 12, so this row of table `resistance` is never chosen"
        ),
        "{out}"
    );
}

#[test]
fn a_random_table_is_keyed_by_ranges_without_gaps() {
    let text = GAME.replace(
        "  dice  = \"1d10\"",
        "  dice  = \"1d10\"\n  allow_gaps = true",
    );
    let out = errors(&text);
    assert!(out.contains("a random table has no gaps"), "{out}");
    let out = errors(&GAME.replace("  key = \"SIZE\"", "  key = \"SIZE\"\n  dice = \"1d4\""));
    assert!(
        out.contains("has `dice`, so its key, `SIZE`, is a `range`"),
        "{out}"
    );
    let out = errors(&GAME.replace("\"1d10\"", "\"1q10\""));
    assert!(out.contains("1q10"), "{out}");
}

#[test]
fn a_roll_names_a_random_table_and_throws_only_its_dice() {
    let out = errors(&GAME.replace("table = table.resistance", "table = table.sizes"));
    assert!(
        out.contains("table `sizes` is not a random table, as it has no `dice`"),
        "{out}"
    );
    let out = errors(&GAME.replace("table = table.resistance", "table = table.resistence"));
    assert!(out.contains("there is no table `resistence`"), "{out}");
    assert!(out.contains("did you mean `resistance`?"), "{out}");
    let out = errors(&GAME.replace(
        "table = table.resistance",
        "table = table.resistance\n    dice  = \"1d6\"",
    ));
    assert!(
        out.contains("rolls on a table, so throws its dice"),
        "{out}"
    );
    let out = errors(&GAME.replace("table = table.resistance", "table = \"resistance\""));
    assert!(out.contains("`table` names a random table"), "{out}");
}

const THEN: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {
  attribute "FOUND" {
    type    = string
    default = ""
  }
}
table "treasure" {
  dice  = "1d6"
  key   = "ROLL"
  label = "Treasure"
  said  = "${row.WHAT}"
  rolls = "THEN"
  rows = [
    { ROLL = "1-4", WHAT = "Coins", THEN = "" },
    { ROLL = "5-6", WHAT = "A trinket", THEN = "trinkets" },
  ]
  column "ROLL" {
    type = range
  }
  column "WHAT" {
    type = string
  }
  column "THEN" {
    type    = string
    default = ""
  }
}
table "trinkets" {
  dice = "1d4"
  key  = "ROLL"
  said = "${row.NAME}"
  rows = [
    { ROLL = "1-2", NAME = "Bat wing" },
    { ROLL = "3-4", NAME = "Bent key" },
  ]
  column "ROLL" {
    type = range
  }
  column "NAME" {
    type = string
  }
}
action "search" {
  label = "Search"
  actor = being

  roll "found" {
    table = table.treasure
  }

  effect "set" {
    attribute = self.FOUND
    value     = roll.found.then == null ? roll.found.row.WHAT : roll.found.then.row.NAME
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
}
"#;

#[test]
fn a_row_may_roll_another_table() {
    assert_eq!(errors(THEN), "");
    let game = load_sources(&[("game.charmrpg", THEN)], true).unwrap();
    assert_eq!(
        game.table("treasure").unwrap().rolls.as_deref(),
        Some("THEN")
    );
    assert_eq!(warnings(THEN), "");
}

#[test]
fn what_a_row_rolls_is_a_random_table_which_is_there() {
    let out = errors(&THEN.replace("THEN = \"trinkets\"", "THEN = \"trinkits\""));
    assert!(out.contains("there is no table `trinkits`"), "{out}");
    assert!(out.contains("did you mean `trinkets`?"), "{out}");
    // A table with no dice cannot be rolled on
    let out = errors(&THEN.replace(
        "table \"trinkets\" {\n  dice = \"1d4\"\n  key  = \"ROLL\"",
        "table \"trinkets\" {\n  key  = \"ROLL\"",
    ));
    assert!(
        out.contains("table `trinkets` is not a random table, as it has no `dice`"),
        "{out}"
    );
    let out = errors(&THEN.replace("  rolls = \"THEN\"", "  rolls = \"THAN\""));
    assert!(out.contains("has no column `THAN` for `rolls`"), "{out}");
    assert!(out.contains("did you mean `THEN`?"), "{out}");
    let out = errors(&THEN.replace("  rolls = \"THEN\"", "  rolls = \"ROLL\""));
    assert!(out.contains("names a column of text"), "{out}");
    // Only a random table has rows which roll
    let out = errors(D66_ROLLS);
    assert!(out.contains("`rolls` is for a random table"), "{out}");
}

#[test]
fn tables_which_roll_each_other_are_refused() {
    let text = THEN
        .replace(
            "table \"trinkets\" {\n  dice = \"1d4\"",
            "table \"trinkets\" {\n  dice  = \"1d4\"\n  rolls = \"AGAIN\"",
        )
        .replace(
            "    { ROLL = \"1-2\", NAME = \"Bat wing\" },",
            "    { ROLL = \"1-2\", NAME = \"Bat wing\", AGAIN = \"treasure\" },",
        )
        .replace(
            "    { ROLL = \"3-4\", NAME = \"Bent key\" },",
            "    { ROLL = \"3-4\", NAME = \"Bent key\", AGAIN = \"\" },",
        )
        .replace(
            "  column \"NAME\" {\n    type = string\n  }",
            "  column \"NAME\" {\n    type = string\n  }\n  column \"AGAIN\" {\n    type    = string\n    default = \"\"\n  }",
        );
    let out = errors(&text);
    assert!(
        out.contains(
            "tables roll each other round in a loop: `treasure` rolls `trinkets` rolls `treasure`"
        ),
        "{out}"
    );
    // A table which rolls itself is a loop of one
    let out = errors(&THEN.replace("THEN = \"trinkets\"", "THEN = \"treasure\""));
    assert!(out.contains("loop: `treasure` rolls `treasure`"), "{out}");
}

/// A table with `rolls` and no `dice`.
const D66_ROLLS: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
table "plain" {
  key   = "ID"
  rolls = "ID"
  rows = [
    { ID = "a" },
  ]
  column "ID" {
    type = string
  }
}
"#;

const D66: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
# Two d6, the first the tens: 11 to 16, 21 to 26, and so on to 66
die "d66" {
  faces = [11, 12, 13, 14, 15, 16, 21, 22, 23, 24, 25, 26, 31, 32, 33, 34, 35, 36, 41, 42, 43, 44, 45, 46, 51, 52, 53, 54, 55, 56, 61, 62, 63, 64, 65, 66]
}
table "seeds" {
  dice  = "1d[d66]"
  key   = "ROLL"
  label = "Adventure seeds"
  rows = [
    { ROLL = "11-26", SEED = "Low" },
    { ROLL = "31-46", SEED = "Mid" },
    { ROLL = "51-66", SEED = "High" },
  ]
  column "ROLL" {
    type = range
  }
  column "SEED" {
    type = string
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
  type = place
}
"#;

#[test]
fn a_d66_is_a_declared_die_and_its_gaps_are_not_missing_rows() {
    // 17 to 20 are not totals of a d66, so need no row
    assert_eq!(errors(D66), "");
    // A total it can make with no row is still found
    let out = errors(&D66.replace(
        "{ ROLL = \"31-46\", SEED = \"Mid\" },",
        "{ ROLL = \"31-44\", SEED = \"Mid\" },",
    ));
    assert!(
        out.contains("no row of table `seeds` covers 45 to 46, which 1d[d66] can roll"),
        "{out}"
    );
    // And a row no face reaches is a warning
    let text = D66.replace(
        "{ ROLL = \"51-66\", SEED = \"High\" },",
        "{ ROLL = \"51-66\", SEED = \"High\" },\n    { ROLL = \"67-70\", SEED = \"Beyond\" },",
    );
    assert_eq!(errors(&text), "");
    assert!(
        warnings(&text).contains("no roll of 1d[d66] reaches 67 to 70"),
        "{}",
        warnings(&text)
    );
}

const ROLLED_BY: &str = r#"
command "roll_type" {
  label = "Roll its type"
  for   = being
  one   = true

  roll "type" {
    table = table.resistance
  }

  effect "set" {
    attribute = self.RESISTS
    value     = roll.type.row.TYPE
  }
}
command "roll_other" {
  label = "Roll nothing"
  for   = being
}
"#;

fn rolled_by(command: &str) -> String {
    format!(
        "{}{ROLLED_BY}",
        GAME.replace(
            "  label = \"Damage type for Resistance\"",
            &format!("  label = \"Damage type for Resistance\"\n  rolled_by = \"{command}\""),
        )
    )
}

/// A table says which command rolls it for the GM, and `charming-rpg check` holds it to a command
/// which does roll it, once, for one (see `rolled_by` in Random tables in docs/dsl/tables.md).
#[test]
fn a_table_rolled_by_a_command_which_rolls_it_is_read_and_a_misuse_is_refused() {
    let text = rolled_by("roll_type");
    assert_eq!(errors(&text), "");
    let game = load_sources(&[("game.charmrpg", &text)], true).unwrap();
    assert_eq!(
        game.table("resistance").unwrap().rolled_by.as_deref(),
        Some("roll_type")
    );
    // No such command, with the closest
    let out = errors(&rolled_by("roll_typo"));
    assert!(
        out.contains(
            "table `resistance` is rolled by command `roll_typo`, and there is no such command"
        ),
        "{out}"
    );
    assert!(out.contains("did you mean `roll_type`?"), "{out}");
    // A command which does not roll it would be a roll with no consequence again
    let out = errors(&rolled_by("roll_other"));
    assert!(out.contains("which does not roll it"), "{out}");
    // For the whole party, it would roll once for each seated character
    let out = errors(&rolled_by("roll_type").replace("  one   = true", "  party = true"));
    assert!(out.contains("which is for the whole party"), "{out}");
    // Only a table the GM rolls
    let out =
        errors(&rolled_by("roll_type").replace("  label = \"Damage type for Resistance\"\n", ""));
    assert!(
        out.contains("`rolled_by` is for a random table the GM rolls"),
        "{out}"
    );
}
