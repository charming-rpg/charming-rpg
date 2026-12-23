//! Tables, and the blocks `for_each` makes from them (see Tables in docs/dsl/tables.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::expr::ExprKind;
use charming_rpg_dsl::load_sources;
use charming_rpg_dsl::model::GameDefinition;

const SYSTEM: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "STR" {
    for_each = ["STR", "DEX"]
    type     = number
    default  = 1
  }
  attribute "hand" {
    type    = definition(item)
    default = null
  }
}
entity_type "item" {
  attribute "BONK" {
    type    = number
    default = 0
  }
  attribute "TAGS" {
    type    = set(string)
    default = []
  }
  attribute "BETTER" {
    type    = definition(item)
    default = null
  }
}
entity_type "place" {}
table "items" {
  source = "items.csv"
  key    = "id"

  column "id" {
    type = string
  }
  column "name" {
    type = string
  }
  column "description" {
    type     = string
    template = true
  }
  column "TAGS" {
    type = set(string)
  }
  column "BONK" {
    type    = number
    default = 0
  }
  column "BETTER" {
    type    = definition(item)
    default = null
  }
}
definition "item" {
  for_each   = table.items
  type       = item
  attributes = row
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
  hand     = stone
}
"#;

const ITEMS: &str = "\
id,name,description,TAGS,BONK,BETTER
tree_branch,Tree branch,Long stick. Bonk ${self.BONK}.,weapon,2,
stone,Stone,Round rock. Bonk ${self.BONK}.,throwable;small,,tree_branch
";

fn load(system: &str, items: &str) -> Result<GameDefinition, String> {
    load_sources(&[("s/game.charmrpg", system), ("s/items.csv", items)], true)
        .map_err(|f| f.render())
}

fn errors(system: &str, items: &str) -> String {
    load(system, items).err().unwrap_or_default()
}

#[test]
fn a_definition_is_made_for_each_row() {
    let game = load(SYSTEM, ITEMS).unwrap();
    let names: Vec<&str> = game.definitions.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["tree_branch", "stone"]);
    let stone = game.definition("stone").unwrap();
    assert!(matches!(
        &stone.display_name.as_ref().unwrap().kind,
        ExprKind::String(s) if s == "Stone"
    ));
    assert!(matches!(
        &stone.description.as_ref().unwrap().kind,
        ExprKind::Template(_)
    ));
    let value = |name: &str| &stone.values.iter().find(|(n, _)| n == name).unwrap().1;
    assert_eq!(value("BONK").number().unwrap().to_string(), "0");
    assert!(matches!(&value("TAGS").kind, ExprKind::Array(items) if items.len() == 2));
    assert_eq!(
        value("BETTER").path(),
        Some(("definition", vec!["tree_branch"]))
    );
    // The key names the definition, so it is not an attribute.
    assert!(stone.values.iter().all(|(n, _)| n != "id"));
}

#[test]
fn space_around_a_separator_is_ignored_in_a_set_cell() {
    // "throwable; small" as a hint's "a; b" says it, the same as "throwable;small"
    let game = load(
        SYSTEM,
        "id,name,description,TAGS,BONK,BETTER\nstone,Stone,x,throwable;  small ; big,1,\n",
    )
    .unwrap();
    let stone = game.definition("stone").unwrap();
    let tags = &stone.values.iter().find(|(n, _)| n == "TAGS").unwrap().1;
    let ExprKind::Array(items) = &tags.kind else {
        panic!("TAGS is not a list");
    };
    let said: Vec<&str> = items
        .iter()
        .map(|i| match &i.kind {
            ExprKind::String(s) => s.as_str(),
            _ => "?",
        })
        .collect();
    assert_eq!(said, ["throwable", "small", "big"]);
}

#[test]
fn for_each_takes_a_list_of_names_inside_a_block() {
    let game = load(SYSTEM, ITEMS).unwrap();
    let being = game.entity_type("being").unwrap();
    let names: Vec<&str> = being.attributes.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["STR", "DEX", "hand"]);
}

#[test]
fn the_table_is_kept_for_lookups() {
    let game = load(SYSTEM, ITEMS).unwrap();
    let items = game.table("items").unwrap();
    assert_eq!(items.rows.len(), 2);
    assert_eq!(items.key, "id");
}

#[test]
fn cells_are_checked_with_their_file_line_and_column() {
    let out = errors(
        SYSTEM,
        "id,name,description,TAGS,BONK,BETTER\nstone,Stone,x,,two,\n",
    );
    assert!(
        out.contains("s/items.csv:2:16: error: `two` is not a number (column `BONK`)"),
        "{out}"
    );
    let out = errors(
        SYSTEM,
        "id,name,description,TAGS,BONK,BETTER\nstone,Stone,x,,1,stoen\n",
    );
    assert!(out.contains("s/items.csv:2:18: error"), "{out}");
    assert!(
        out.contains("unknown definition `stoen` (did you mean `stone`?)"),
        "{out}"
    );
}

#[test]
fn the_columns_of_the_file_and_the_table_must_match() {
    let out = errors(SYSTEM, "id,name,description,TAGS,BONKS,BETTER\n");
    assert!(
        out.contains("column `BONKS` is not declared in table `items`"),
        "{out}"
    );
    assert!(out.contains("did you mean `BONK`?"), "{out}");
    assert!(
        out.contains("column `BONK` is declared, but s/items.csv has no such column"),
        "{out}"
    );
}

#[test]
fn empty_cells_need_a_default_and_keys_are_unique() {
    let out = errors(
        SYSTEM,
        "id,name,description,TAGS,BONK,BETTER\nstone,,x,,1,\nstone,Stone,x,,1,\n",
    );
    assert!(
        out.contains(
            "s/items.csv:2:7: error: this cell is empty, and column `name` has no `default`"
        ),
        "{out}"
    );
    assert!(
        out.contains("s/items.csv:3:1: error: the key `stone` is in table `items` more than once"),
        "{out}"
    );
}

#[test]
fn a_mistake_shared_by_every_row_is_reported_once() {
    let system = SYSTEM.replace("attributes = row", "attributes = row\n  descripton = \"x\"");
    let out = errors(&system, ITEMS);
    assert_eq!(out.matches("descripton").count(), 2, "{out}");
}

#[test]
fn a_column_which_is_no_attribute_is_reported_at_its_name() {
    let system = SYSTEM.replace(
        "  column \"BONK\" {",
        "  column \"WEIGHT\" {\n    type    = number\n    default = 0\n  }\n  column \"BONK\" {",
    );
    let items = ITEMS
        .replace("BONK,BETTER", "BONK,BETTER,WEIGHT")
        .replace(",2,\n", ",2,,1\n")
        .replace(",tree_branch\n", ",tree_branch,2\n");
    let out = errors(&system, &items);
    assert!(out.contains("s/items.csv:1:"), "{out}");
    assert!(out.contains("WEIGHT"), "{out}");
    assert_eq!(out.matches("error:").count(), 1, "{out}");
    // `ignore` leaves it out.
    let system = system.replace(
        "attributes = row",
        "attributes = row\n  ignore     = [\"WEIGHT\"]",
    );
    assert_eq!(errors(&system, &items), "");
}

#[test]
fn row_names_only_its_columns() {
    let system = SYSTEM.replace(
        "attributes = row",
        "attributes = row\n  name       = row.title",
    );
    let out = errors(&system, ITEMS);
    assert!(out.contains("table `items` has no column `title`"), "{out}");
}

#[test]
fn a_source_stays_in_its_folder() {
    let system = SYSTEM.replace("\"items.csv\"", "\"../items.csv\"");
    let out = errors(&system, ITEMS);
    assert!(
        out.contains("`../items.csv` is not a file in this folder"),
        "{out}"
    );
}

#[test]
fn rows_can_be_written_in_hcl() {
    let system = SYSTEM.replace(
        "  source = \"items.csv\"",
        "  rows = [\n    { id = \"stone\", name = \"Stone\", description = \"Round.\", TAGS = [\"small\"] },\n    { id = \"bone\", name = \"Bone\", description = \"Long.\", BONK = 3, BETTER = stone },\n  ]",
    );
    let game = load(&system, "").unwrap();
    let names: Vec<&str> = game.definitions.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["stone", "bone"]);
    let bad = system.replace("BONK = 3", "BONK = \"three\"");
    let out = errors(&bad, "");
    assert!(out.contains("expected a number (column `BONK`)"), "{out}");
}

const LOOKUPS: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "STR" {
    type    = number
    default = 1
  }
  attribute "SIZE" {
    type    = string
    default = "small"
  }
  derived "DAMAGE" {
    value = lookup(table.damage, self.STR).DICE
  }
  derived "PRICE" {
    value = table.sizes[self.SIZE].PRICE
  }
}
entity_type "place" {}
table "damage" {
  key = "STR"
  rows = [
    { STR = "1-3", DICE = "1d4" },
    { STR = "4-5", DICE = "1d6" },
    { STR = "6+", DICE = "1d8" },
  ]
  column "STR" {
    type = range
  }
  column "DICE" {
    type = string
  }
}
table "sizes" {
  key = "SIZE"
  rows = [
    { SIZE = "small", PRICE = 5 },
    { SIZE = "big", PRICE = 12 },
  ]
  column "SIZE" {
    type = string
  }
  column "PRICE" {
    type = number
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

fn lookup_errors(text: &str) -> String {
    load_sources(&[("game.charmrpg", text)], true)
        .err()
        .map(|f| f.render())
        .unwrap_or_default()
}

#[test]
fn a_table_is_defined_once() {
    // The same table again, in another file, is reported where it is again.
    let start = LOOKUPS.find("table \"sizes\"").unwrap();
    let end = LOOKUPS.find("scenario \"sc\"").unwrap();
    let out = load_sources(
        &[
            ("game.charmrpg", LOOKUPS),
            ("more.charmrpg", &LOOKUPS[start..end]),
        ],
        true,
    )
    .err()
    .map(|f| f.render())
    .unwrap_or_default();
    assert!(
        out.contains("more.charmrpg:1:7: error: table `sizes` is defined more than once"),
        "{out}"
    );
}

#[test]
fn lookups_are_checked() {
    assert_eq!(lookup_errors(LOOKUPS), "");
    let out = lookup_errors(&LOOKUPS.replace("self.STR).DICE", "self.STR).DIE"));
    assert!(out.contains("unknown name `DIE`"), "{out}");
    assert!(out.contains("did you mean `DICE`?"), "{out}");
    let out = lookup_errors(&LOOKUPS.replace("table.sizes[self.SIZE]", "table.sizes[\"smal\"]"));
    assert!(out.contains("table `sizes` has no row `smal`"), "{out}");
    let out = lookup_errors(&LOOKUPS.replace("table.sizes[self.SIZE]", "table.size[self.SIZE]"));
    assert!(out.contains("unknown table `size`"), "{out}");
    let out =
        lookup_errors(&LOOKUPS.replace("lookup(table.damage, self.STR)", "table.damage[self.STR]"));
    assert!(out.contains("keyed by ranges"), "{out}");
    let out = lookup_errors(&LOOKUPS.replace("table.sizes[self.SIZE]", "lookup(table.sizes, 1)"));
    assert!(out.contains("not keyed by ranges"), "{out}");
}

#[test]
fn ranges_do_not_overlap_or_leave_gaps() {
    let out = lookup_errors(&LOOKUPS.replace("\"4-5\"", "\"3-5\""));
    assert!(out.contains("this range overlaps `1-3`"), "{out}");
    let out = lookup_errors(&LOOKUPS.replace("\"4-5\"", "\"5\""));
    assert!(
        out.contains("no row covers the numbers between 3 and 5"),
        "{out}"
    );
    let allowed = LOOKUPS.replace("\"4-5\"", "\"5\"").replace(
        "  key = \"STR\"",
        "  key        = \"STR\"\n  allow_gaps = true",
    );
    assert_eq!(lookup_errors(&allowed), "");
}

#[test]
fn a_wide_range_is_checked_against_every_row_after_it() {
    // 1-10 takes in 2-3, 4-5 and 6+, and leaves nothing between them out.
    let wide = LOOKUPS.replace(
        "    { STR = \"1-3\", DICE = \"1d4\" },",
        "    { STR = \"1-10\", DICE = \"1d4\" },\n    { STR = \"2-3\", DICE = \"1d4\" },",
    );
    assert_ne!(wide, LOOKUPS, "test setup");
    let out = lookup_errors(&wide);
    assert_eq!(
        out.matches("this range overlaps `1-10`").count(),
        3,
        "{out}"
    );
    let out = lookup_errors(&wide.replace("\"4-5\"", "\"5\""));
    assert!(!out.contains("no row covers"), "{out}");
}

#[test]
fn a_lookup_cannot_read_a_template() {
    let system = SYSTEM.replace(
        "entity_type \"place\" {}",
        "entity_type \"place\" {\n  derived \"NOTE\" {\n    value = table.items[\"stone\"].description\n  }\n}",
    );
    let out = errors(&system, ITEMS);
    assert!(
        out.contains("column `description` of table `items` is a template"),
        "{out}"
    );
}

#[test]
fn for_each_is_only_where_a_name_names_the_block() {
    let system = SYSTEM.replace(
        "entity_type \"place\" {}",
        "entity_type \"place\" {}\naction \"a\" {\n  label = \"A\"\n  actor = being\n  input \"x\" {\n    for_each = [\"STR\"]\n    options  = [1]\n  }\n}",
    );
    let out = errors(&system, ITEMS);
    // An effect has a `for_each` of its own, over a list worked out in play
    assert!(
        out.contains("`input` blocks cannot have `for_each`"),
        "{out}"
    );
}

#[test]
fn definitions_from_a_table_mix_with_those_written_out() {
    let bone = "definition \"bone\" {\n  type = item\n  name = \"Bone\"\n  BONK = 3\n  BETTER = stone\n}\n";
    let game = load(&format!("{SYSTEM}{bone}"), ITEMS).unwrap();
    let names: Vec<&str> = game.definitions.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["tree_branch", "stone", "bone"]);
    // A row and a block cannot have the same name.
    let out = errors(
        &format!("{SYSTEM}{}", bone.replace("\"bone\"", "\"stone\"")),
        ITEMS,
    );
    assert!(
        out.contains("definition `stone` is defined more than once"),
        "{out}"
    );
}

#[test]
fn a_template_of_the_rows_values_is_text() {
    let system = SYSTEM.replace(
        "  attributes = row\n}",
        "  attributes = row\n  image      = \"${row.key}.webp\"\n}",
    );
    let game = load(&system, ITEMS).unwrap();
    let stone = game.definition("stone").unwrap();
    assert_eq!(stone.image.as_deref(), Some("stone.webp"));
}

#[test]
fn an_empty_cell_leaves_the_attribute_to_its_default() {
    let game = load(SYSTEM, ITEMS).unwrap();
    // BETTER's default is null, so a row with none sets nothing.
    let branch = game.definition("tree_branch").unwrap();
    assert!(branch.values.iter().all(|(n, _)| n != "BETTER"));
    let stone = game.definition("stone").unwrap();
    assert!(stone.values.iter().any(|(n, _)| n == "BETTER"));
}

/// The items table of SYSTEM, taking its columns' types from `item`.
fn typed(columns: &str) -> String {
    let start = SYSTEM.find("table \"items\"").unwrap();
    let end = SYSTEM.find("definition \"item\"").unwrap();
    format!(
        "{}table \"items\" {{\n  source = \"items.csv\"\n  key    = \"id\"\n  type   = item\n{columns}}}\n{}",
        &SYSTEM[..start],
        &SYSTEM[end..]
    )
}

#[test]
fn columns_take_their_types_from_the_attributes() {
    let system =
        typed("  column \"description\" {\n    type     = string\n    template = true\n  }\n");
    let game = load(&system, ITEMS).unwrap();
    let stone = game.definition("stone").unwrap();
    let value = |name: &str| &stone.values.iter().find(|(n, _)| n == name).unwrap().1;
    assert!(matches!(&value("TAGS").kind, ExprKind::Array(items) if items.len() == 2));
    assert_eq!(
        value("BETTER").path(),
        Some(("definition", vec!["tree_branch"]))
    );
    // An empty cell is the type's default: Stone's BONK is not set.
    assert!(stone.values.iter().all(|(n, _)| n != "BONK"));
    let columns: Vec<&str> = game
        .table("items")
        .unwrap()
        .columns
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(
        columns,
        ["description", "id", "name", "TAGS", "BONK", "BETTER"]
    );
    // And so are their cells checked.
    let out = errors(&system, &ITEMS.replace(",2,", ",two,"));
    assert!(
        out.contains("`two` is not a number (column `BONK`)"),
        "{out}"
    );
}

#[test]
fn a_column_from_the_type_must_be_an_attribute_a_table_can_hold() {
    let system = typed("");
    let out = errors(&system, &ITEMS.replace("BONK,BETTER", "BONKS,BETTER"));
    assert!(
        out.contains("column `BONKS` is not declared, and `item` has no attribute `BONKS` (did you mean `BONK`?)"),
        "{out}"
    );
    let system = typed("").replace("type   = item", "type   = itme");
    let out = errors(&system, ITEMS);
    assert!(out.contains("unknown entity type `itme`"), "{out}");
    assert!(out.contains("did you mean `item`?"), "{out}");
}

#[test]
fn rows_in_hcl_take_their_types_from_the_attributes_too() {
    let system = typed("").replace(
        "  source = \"items.csv\"",
        "  rows = [\n    { id = \"stone\", name = \"Stone\", BONK = 1 },\n    { id = \"bone\", TAGS = [\"big\"], BETTER = stone },\n  ]",
    );
    let game = load(&system, "").unwrap();
    let bone = game.definition("bone").unwrap();
    assert!(bone.values.iter().all(|(n, _)| n != "BONK"));
    let out = errors(&system.replace("BONK = 1", "BONK = \"one\""), "");
    assert!(out.contains("expected a number (column `BONK`)"), "{out}");
}

#[test]
fn a_column_cannot_be_an_attribute_which_is_a_point() {
    let system = typed("").replace(
        "entity_type \"item\" {",
        "entity_type \"item\" {\n  attribute \"SPOT\" {\n    type    = point\n    default = null\n  }",
    );
    let items = ITEMS
        .replace("BONK,BETTER", "BONK,BETTER,SPOT")
        .replace(",2,\n", ",2,,\n")
        .replace(",tree_branch\n", ",tree_branch,\n");
    let out = errors(&system, &items);
    assert!(
        out.contains("column `SPOT` would be attribute `SPOT` of `item`, which is a point"),
        "{out}"
    );
}

#[test]
fn a_set_compared_with_text_is_never_equal_and_says_so() {
    // A fifth edition game's Wild Shape listed the beasts as those whose KIND, a set, was
    // "beast", which is never true, and it loaded.
    let derived = |test: &str| {
        SYSTEM.replace(
            "entity_type \"place\" {}",
            &format!(
                "entity_type \"place\" {{\n  derived \"TAGGED\" {{\n    value = length([for i in table.items : i.id if {test}])\n  }}\n}}"
            ),
        )
    };
    let out = errors(&derived("i.TAGS == \"weapon\""), ITEMS);
    assert!(
        out.contains("this compares a list with text, which are never equal"),
        "{out}"
    );
    assert!(out.contains("contains(<list>, <value>)"), "{out}");
    assert_eq!(errors(&derived("contains(i.TAGS, \"weapon\")"), ITEMS), "");
    let out = errors(&derived("i.BONK == \"2\""), ITEMS);
    assert!(
        out.contains("this compares a number with text, which are never equal"),
        "{out}"
    );
}

/// A step's `option` takes `for_each`, as `attribute` does: one option for
/// each name, named by it (see `for_each` on options and on effects in
/// MVP36.md).
#[test]
fn a_steps_options_can_be_made_for_each_name() {
    let tryout = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../web-tests/content/systems/tryout/system.charmrpg"),
    )
    .unwrap();
    let written = "    option \"MIGHT\" {}\n    option \"GRACE\" {}\n    option \"WITS\" {}\n";
    assert!(tryout.contains(written));
    let each = tryout.replace(
        written,
        "    option \"score\" {\n      for_each = [\"MIGHT\", \"GRACE\", \"WITS\"]\n      label    = \"Score ${row.key}\"\n    }\n",
    );
    // The Trinkets step's options are a table beside it
    let trinkets = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../web-tests/content/systems/tryout/trinkets.csv"),
    )
    .unwrap();
    let game = load_sources(
        &[("tryout.charmrpg", &each), ("trinkets.csv", &trinkets)],
        false,
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    let step = game
        .choice_process
        .as_ref()
        .unwrap()
        .steps
        .iter()
        .find(|s| s.id == "scores")
        .unwrap();
    let charming_rpg_dsl::model::StepKind::Assign(assign) = &step.kind else {
        panic!("{step:?}")
    };
    let names: Vec<&str> = assign
        .options
        .iter()
        .map(|o| o.attribute.as_str())
        .collect();
    assert_eq!(names, ["MIGHT", "GRACE", "WITS"]);
}

/// A scenario's table adding rows to the game system's, with its own CSV
/// file beside it (see Rows a scenario adds to a table in MVP44.md).
fn with_added(added_hcl: &str, added_csv: &str) -> Result<GameDefinition, String> {
    load_sources(
        &[
            ("s/game.charmrpg", SYSTEM),
            ("s/items.csv", ITEMS),
            ("sc/more.charmrpg", added_hcl),
            ("sc/more.csv", added_csv),
        ],
        true,
    )
    .map_err(|f| f.render())
}

const ADDED: &str = "# The scenario's own items\ntable \"crypt_items\" {\n  adds_to = table.items\n  source  = \"more.csv\"\n}\n";

#[test]
fn a_scenario_adds_rows_which_the_systems_own_block_makes() {
    let game = with_added(
        ADDED,
        "id,name,description,TAGS,BONK,BETTER\nbone_club,Bone club,Old bone. Bonk ${self.BONK}.,weapon,3,tree_branch\nskull,Skull,Grins.,,,\n",
    )
    .unwrap();
    let names: Vec<&str> = game.definitions.iter().map(|d| d.name.as_str()).collect();
    // After the game system's own, in order
    assert_eq!(names, ["tree_branch", "stone", "bone_club", "skull"]);
    let club = game.definition("bone_club").unwrap();
    let value = |d: &charming_rpg_dsl::model::DefinitionDef, name: &str| {
        d.values.iter().find(|(n, _)| n == name).unwrap().1.clone()
    };
    assert_eq!(value(club, "BONK").number().unwrap().to_string(), "3");
    assert_eq!(
        value(club, "BETTER")
            .path()
            .map(|(r, p)| (r.to_string(), p.join("."))),
        Some(("definition".into(), "tree_branch".into()))
    );
    // An empty cell is the column's default, as in the game system's file
    let skull = game.definition("skull").unwrap();
    assert_eq!(value(skull, "BONK").number().unwrap().to_string(), "0");
    // The table itself has them, for lookups
    let items = game.table("items").unwrap();
    assert_eq!(items.rows.len(), 4);
    assert!(game.table("crypt_items").is_none());
    // Where each was written, in the scenario's file
    let at = game.rows.0.get("definition:skull").unwrap();
    assert_eq!(game.sources.file(at.span.file).unwrap().path, "sc/more.csv");
    // And the table it is a row of: the one it was added to
    assert_eq!(at.table, "items");
}

#[test]
fn a_scenario_adds_rows_and_changes_none() {
    let said = with_added(
        ADDED,
        "id,name,description,TAGS,BONK,BETTER\nstone,Big stone,Heavy.,,5,\n",
    )
    .unwrap_err();
    assert!(
        said.contains("sc/more.csv:2:1: error: `stone` is already a row of table `items`"),
        "{said}"
    );
    assert!(said.contains("give it a key of its own"), "{said}");
}

#[test]
fn rows_added_are_held_to_the_tables_columns() {
    // A column the other has not
    let said = with_added(
        ADDED,
        "id,name,description,TAGS,BONK,BETTER,COLOUR\nbone,Bone,Old.,,1,,white\n",
    )
    .unwrap_err();
    assert!(said.contains("COLOUR"), "{said}");
    // A cell of the wrong type
    let said = with_added(
        ADDED,
        "id,name,description,TAGS,BONK,BETTER\nbone,Bone,Old.,,heavy,\n",
    )
    .unwrap_err();
    assert!(said.contains("sc/more.csv"), "{said}");
    assert!(said.contains("heavy"), "{said}");
}

/// `with_added`, to a table of the given system and items file.
fn with_added_to(system: &str, items: &str, added_csv: &str) -> Result<GameDefinition, String> {
    load_sources(
        &[
            ("s/game.charmrpg", system),
            ("s/items.csv", items),
            ("sc/more.charmrpg", ADDED),
            ("sc/more.csv", added_csv),
        ],
        true,
    )
    .map_err(|f| f.render())
}

fn typed_items() -> String {
    typed("  column \"description\" {\n    type     = string\n    template = true\n  }\n")
}

/// The cell of a row of the table, by its key and the column's name.
fn cell(game: &GameDefinition, table: &str, key: &str, column: &str) -> String {
    let t = game.table(table).unwrap();
    let k = t.column(&t.key).unwrap();
    let c = t.column(column).unwrap();
    let row = t
        .rows
        .iter()
        .find(|r| format!("{:?}", r.cells[k].kind).contains(key))
        .unwrap();
    format!("{:?}", row.cells[c].kind)
}

#[test]
fn rows_added_are_found_by_column_name_in_any_order() {
    let system = typed_items();
    // Types which differ: the wrong places would be errors
    let game = with_added_to(
        &system,
        ITEMS,
        "BETTER,BONK,TAGS,name,id,description\n,3,weapon,Bone club,bone_club,Old bone.\n",
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(game.table("items").unwrap().rows.len(), 3);
    assert!(cell(&game, "items", "bone_club", "name").contains("Bone club"));
    assert!(cell(&game, "items", "bone_club", "BONK").contains('3'));
    // Types which agree: two texts swapped would load, in the wrong places
    let game = with_added_to(
        &system,
        ITEMS,
        "id,description,name,TAGS,BONK,BETTER\nbone_club,Old bone.,Bone club,weapon,3,\n",
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert!(cell(&game, "items", "bone_club", "name").contains("Bone club"));
    assert!(cell(&game, "items", "bone_club", "description").contains("Old bone."));
    // The key found by name is held to the rows already there
    let said = with_added_to(
        &system,
        ITEMS,
        "name,id,description,TAGS,BONK,BETTER\nBig stone,stone,Heavy.,,5,\n",
    )
    .unwrap_err();
    assert!(
        said.contains("`stone` is already a row of table `items`"),
        "{said}"
    );
}

#[test]
fn rows_added_with_a_column_left_out_say_so_at_their_header() {
    for system in [typed_items(), SYSTEM.to_string()] {
        let said = with_added_to(
            &system,
            ITEMS,
            "id,name,description,TAGS\nbone,Bone,Old.,\n",
        )
        .unwrap_err();
        assert!(
            said.contains("sc/more.csv:1:1: error: rows added to table `items` have all its columns: `BONK`, `BETTER` are missing"),
            "{said}"
        );
        assert!(!said.contains("s/game.charmrpg:1:1"), "{said}");
    }
    let said = with_added_to(
        &typed_items(),
        ITEMS,
        "id,name,description,TAGS,BONK\nbone,Bone,Old.,,1\n",
    )
    .unwrap_err();
    assert!(said.contains("sc/more.csv:1:1: error: rows added to table `items` have all its columns: `BETTER` is missing"), "{said}");
}

#[test]
fn rows_added_with_a_column_the_table_lacks_say_so_at_their_header() {
    // The type has the attribute, but the table does not read it
    let items = "id,name,description,TAGS,BONK\ntree_branch,Tree branch,Long stick.,weapon,2\n";
    let said = with_added_to(
        &typed_items(),
        items,
        "id,name,description,TAGS,BONK,BETTER\nbone,Bone,Old.,,1,\n",
    )
    .unwrap_err();
    assert!(
        said.contains("sc/more.csv:1:")
            && said.contains("column `BETTER` is not a column of table `items`"),
        "{said}"
    );
}

#[test]
fn a_table_which_adds_rows_says_only_where_they_are() {
    let said = with_added(
        "table \"crypt_items\" {\n  adds_to = table.itemz\n  source  = \"more.csv\"\n}\n",
        "id,name,description,TAGS,BONK,BETTER\n",
    )
    .unwrap_err();
    assert!(said.contains("unknown table `itemz`"), "{said}");
    assert!(said.contains("did you mean `items`?"), "{said}");
    let said = with_added(
        "table \"crypt_items\" {\n  adds_to = table.items\n  key     = \"id\"\n  source  = \"more.csv\"\n}\n",
        "id,name,description,TAGS,BONK,BETTER\n",
    )
    .unwrap_err();
    assert!(
        said.contains("sc/more.charmrpg:3:3: error: table `crypt_items`, which adds rows to table `items`, takes no `key`"),
        "{said}"
    );
    // A column the other has not says where it belongs
    let said = with_added(
        ADDED,
        "id,name,description,TAGS,BONK,BETTER,COLOUR\nbone,Bone,Old.,,1,,white\n",
    )
    .unwrap_err();
    assert!(
        said.contains("add the column to `items`, or leave it out here"),
        "{said}"
    );
}

/// The actions made with `for_each = filter(table.items, cond)`, each named
/// by its row's key.
fn made(cond: &str) -> Vec<String> {
    let system = format!(
        "{SYSTEM}action \"use\" {{\n  for_each = filter(table.items, {cond})\n  label = \"Use ${{row.name}}\"\n  actor = being\n}}\n"
    );
    let game = load(&system, ITEMS).unwrap_or_else(|e| panic!("{cond}: {e}"));
    game.actions.iter().map(|a| a.name.clone()).collect()
}

#[test]
fn for_each_keeps_the_rows_its_condition_holds_for() {
    let (branch, stone) = ("tree_branch".to_string(), "stone".to_string());
    for cond in [
        "each.BONK == 2",
        "each.BONK > 0",
        "each.BONK >= 2 && each.name == \"Tree branch\"",
        "!(each.key == \"stone\")",
        "contains(each.TAGS, \"weapon\")",
        "contains([\"tree_branch\", \"rope\"], each.id)",
        "each.BETTER == null",
        "each.TAGS == [\"weapon\"]",
    ] {
        assert_eq!(made(cond), [branch.as_str()], "{cond}");
    }
    for cond in [
        "each.BONK < 1",
        "each.name != \"Tree branch\"",
        "each.BETTER == definition.tree_branch",
    ] {
        assert_eq!(made(cond), [stone.as_str()], "{cond}");
    }
    assert_eq!(
        made("each.BONK <= 0 || each.BONK == 2"),
        [branch, stone],
        "in the table's order"
    );
}

#[test]
fn for_each_is_kept_by_what_is_in_the_row_alone() {
    for (cond, said) in [
        (
            "each.BONK == self.STR",
            "worked out as the game loads, so it reads only the row's own cells",
        ),
        ("each.BNOK == 2", "table `items` has no column `BNOK`"),
        ("each.BNOK == 2", "did you mean `BONK`?"),
        ("each.BONK", "must be true or false for every row"),
        ("each.name > 1", "only numbers are in order"),
        (
            "each.name == \"Rope\"",
            "no row of table `items` fits this, so it makes nothing",
        ),
    ] {
        let system = SYSTEM.replace(
            "  for_each   = table.items",
            &format!("  for_each   = filter(table.items, {cond})"),
        );
        let out = errors(&system, ITEMS);
        assert!(out.contains(said), "{cond}: {out}");
    }
    // An empty table has no row to fit, and says nothing
    let system = SYSTEM
        .replace(
            "  for_each   = table.items",
            "  for_each   = filter(table.items, each.BONK == 2)",
        )
        .replace("  hand     = stone\n", "");
    assert_eq!(
        errors(&system, "id,name,description,TAGS,BONK,BETTER\n"),
        ""
    );
}
