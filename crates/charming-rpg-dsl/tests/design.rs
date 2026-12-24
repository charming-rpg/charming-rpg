//! Forms derived from the game system: what a scenario may add, and the
//! editor's form for each (see Forms derived from the game system in
//! MVP44.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::design::{Kind, kinds};
use charming_rpg_dsl::graph::Graph;
use charming_rpg_dsl::load_sources;

const GAME: &str = r#"
# A small game to make forms from
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "LIF" {
    type    = number
    default = 3
  }
}
entity_type "item" {
  attribute "BONK" {
    type    = number
    default = 1
    label   = "Bonk"
    help    = "How hard it hits."
  }
  attribute "WEIGHT" {
    type    = number
    default = 1
    label   = "Weight"
  }
  attribute "TAGS" {
    type    = set(string)
    default = []
  }
  attribute "SIZE" {
    type    = enum
    values  = ["small", "big"]
    default = "small"
  }
  derived "HEAVY" {
    value = self.WEIGHT > 3
  }
}
entity_type "place" {}
table "items" {
  source = "items.csv"
  key    = "id"
  type   = item

  column "NOTE" {
    type  = string
    label = "Note"
    help  = "For authors, not players."
  }
}
definition "item" {
  for_each   = table.items
  type       = item
  attributes = row
  ignore     = ["NOTE"]
}

entity_type "spell" {
  ability {
    holder = being
    label  = "Spells"
  }
}
table "spells" {
  source = "spells.csv"
  key    = "id"
  type   = spell
}
definition "spell" {
  for_each   = table.spells
  type       = spell
  attributes = row
}
table "casts" {
  source = "casts.csv"
  key    = "id"

  column "id" {
    type = string
  }
  column "SPELL" {
    type = definition(spell)
  }
  column "DAMAGE" {
    type = number
  }
}
action "cast" {
  for_each = table.casts
  label    = "Cast ${source.name}"
  actor    = being
  ability  = row.SPELL
  effect "change" {
    attribute = self.LIF
    by        = -row.DAMAGE
  }
}

entity_type "trinket" {
  attribute "SHINE" {
    type    = number
    default = 0
    label   = "Shine"
  }
  attribute "XP_OF_IT" {
    type    = number
    default = 0
  }
  attribute "WEAR" {
    type    = number
    default = 0
    max     = self.SHINE
    min     = 0
  }
}
definition "pebble" {
  type  = trinket
  SHINE = 1
}

sheet "item" {
  subject_type = item
  page "main" {
    label = "Main"
    group "load" {
      label = "Load"
      row "heavy" {
        value = subject.HEAVY
      }
    }
    group "hitting" {
      label = "Hitting"
      row "bonk" {
        value = subject.BONK
      }
      row "weight" {
        value = subject.WEIGHT
      }
    }
  }
  card {
    row "bonk" {
      value = subject.BONK
    }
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

fn game_kinds() -> Vec<Kind> {
    let game = load_sources(
        &[
            ("game.charmrpg", GAME),
            ("items.csv", "id,name,description,BONK,WEIGHT,TAGS,SIZE,NOTE\nclub,Club,A club.,2,4,weapon,big,Plain\n"),
            ("spells.csv", "id,name,description\nzap,Zap,A spark.\n"),
            ("casts.csv", "id,SPELL,DAMAGE\ncast_zap,zap,1\n"),
        ],
        true,
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    kinds(&game, &Graph::of(&game))
}

fn kind<'k>(kinds: &'k [Kind], id: &str) -> &'k Kind {
    kinds.iter().find(|k| k.id == id).unwrap()
}

#[test]
fn each_table_a_definition_is_made_from_and_each_type_written_by_hand_is_a_kind() {
    let kinds = game_kinds();
    let ids: Vec<&str> = kinds.iter().map(|k| k.id.as_str()).collect();
    // `casts` makes actions, not definitions, so it is a part, not a kind
    assert_eq!(ids, ["items", "spells", "trinket"]);
    let items = kind(&kinds, "items");
    assert_eq!(items.label, "Item");
    assert_eq!(items.table.as_deref(), Some("items"));
    assert_eq!(items.key.as_deref(), Some("id"));
    assert_eq!(items.count, 1);
    let trinket = kind(&kinds, "trinket");
    assert_eq!(trinket.table, None);
    assert_eq!(trinket.count, 1);
    assert_eq!(trinket.fields[0].name, "SHINE");
    assert_eq!(trinket.fields[0].label, "Shine");
}

#[test]
fn a_field_has_its_attributes_or_its_columns_label_type_and_default() {
    let kinds = game_kinds();
    let items = kind(&kinds, "items");
    let field = |name: &str| items.fields.iter().find(|f| f.name == name).unwrap();
    assert_eq!(field("BONK").label, "Bonk");
    assert_eq!(field("BONK").help.as_deref(), Some("How hard it hits."));
    assert_eq!(field("BONK").ty, "number");
    assert_eq!(field("BONK").default.as_deref(), Some("1"));
    assert_eq!(field("SIZE").values, ["small", "big"]);
    assert_eq!(field("TAGS").ty, "set(string)");
    // A column which is no attribute has its own block's label and help
    assert_eq!(field("NOTE").label, "Note");
    assert_eq!(
        field("NOTE").help.as_deref(),
        Some("For authors, not players.")
    );
    assert!(field("id").key);
    assert_eq!(field("id").label, "Key");
}

/// A field nothing labels is labelled from its name: its words, short ones
/// of a name in capitals kept so, as letters said one by one.
#[test]
fn a_field_nothing_labels_is_labelled_from_its_words() {
    let kinds = game_kinds();
    let items = kind(&kinds, "items");
    let field = |name: &str| items.fields.iter().find(|f| f.name == name).unwrap();
    assert_eq!(field("TAGS").label, "Tags");
    assert_eq!(field("name").label, "Name");
    let trinket = kind(&kinds, "trinket");
    let field = |name: &str| trinket.fields.iter().find(|f| f.name == name).unwrap();
    assert_eq!(field("XP_OF_IT").label, "XP of it");
}

/// A field says the attribute's `max` and `min` as written, for a form to
/// say where a value is beyond them.
#[test]
fn a_field_says_its_attributes_max_and_min() {
    let kinds = game_kinds();
    let trinket = kind(&kinds, "trinket");
    let field = |name: &str| trinket.fields.iter().find(|f| f.name == name).unwrap();
    assert_eq!(field("WEAR").max.as_deref(), Some("self.SHINE"));
    assert_eq!(field("WEAR").min.as_deref(), Some("0"));
    assert_eq!(field("SHINE").max, None);
}

#[test]
fn sections_come_from_the_sheet_through_what_derived_values_read() {
    let kinds = game_kinds();
    let items = kind(&kinds, "items");
    let sections: Vec<(&str, Vec<&str>)> = items
        .sections
        .iter()
        .map(|s| {
            (
                s.label.as_str(),
                s.fields.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        sections,
        [
            ("Basics", vec!["id", "name", "description"]),
            // Heavy reads Weight, so Weight is under Load, not Hitting
            ("Load", vec!["WEIGHT"]),
            ("Hitting", vec!["BONK"]),
            // In the order of the file's columns
            ("More", vec!["TAGS", "SIZE", "NOTE"]),
        ]
    );
    assert_eq!(items.sheet.as_deref(), Some("item"));
}

#[test]
fn filters_are_choices_sets_and_true_or_false() {
    let kinds = game_kinds();
    assert_eq!(kind(&kinds, "items").filters, ["TAGS", "SIZE"]);
}

#[test]
fn a_part_is_a_table_whose_blocks_the_kinds_definitions_offer() {
    let kinds = game_kinds();
    let spells = kind(&kinds, "spells");
    assert_eq!(spells.parts.len(), 1);
    assert_eq!(spells.parts[0].table, "casts");
    assert_eq!(spells.parts[0].column, "SPELL");
    assert_eq!(spells.parts[0].count, 1);
    assert!(kind(&kinds, "items").parts.is_empty());
}

#[test]
fn a_section_a_field_says_comes_before_the_sheets() {
    let text = GAME
        // An attribute's section, over the sheet's Load
        .replace(
            "    label   = \"Weight\"\n",
            "    label   = \"Weight\"\n    section = \"Carrying\"\n",
        )
        // And one which joins the sheet's Hitting
        .replace(
            "  attribute \"TAGS\" {\n    type    = set(string)\n",
            "  attribute \"TAGS\" {\n    type    = set(string)\n    section = \"Hitting\"\n",
        )
        // A column's section, over its attribute's
        .replace(
            "    help  = \"For authors, not players.\"\n",
            "    help  = \"For authors, not players.\"\n    section = \"Carrying\"\n",
        );
    let game = load_sources(
        &[
            ("game.charmrpg", &text),
            ("items.csv", "id,name,description,BONK,WEIGHT,TAGS,SIZE,NOTE\nclub,Club,A club.,2,4,weapon,big,Plain\n"),
            ("spells.csv", "id,name,description\nzap,Zap,A spark.\n"),
            ("casts.csv", "id,SPELL,DAMAGE\ncast_zap,zap,1\n"),
        ],
        true,
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    let kinds = kinds(&game, &Graph::of(&game));
    let sections: Vec<(&str, Vec<&str>)> = kind(&kinds, "items")
        .sections
        .iter()
        .map(|s| {
            (
                s.label.as_str(),
                s.fields.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        sections,
        [
            ("Basics", vec!["id", "name", "description"]),
            ("Carrying", vec!["WEIGHT", "NOTE"]),
            // Said by Tags, and shown by the sheet: one section
            ("Hitting", vec!["TAGS", "BONK"]),
            ("More", vec!["SIZE"]),
        ]
    );
}

/// A section whose fields all say `folded` is folded and last, whatever
/// its fields' columns come before; one with a field which does not is not.
#[test]
fn a_section_of_folded_fields_is_folded_and_last() {
    let text = GAME
        // NOTE is the first column after the key's, and says it is rare
        .replace(
            "    help  = \"For authors, not players.\"\n",
            "    help  = \"For authors, not players.\"\n    section = \"Rare\"\n    folded = true\n",
        )
        .replace(
            "  attribute \"TAGS\" {\n    type    = set(string)\n",
            "  attribute \"TAGS\" {\n    type    = set(string)\n    section = \"Rare\"\n    folded  = true\n",
        )
        .replace(
            "  attribute \"SIZE\" {\n    type    = enum\n",
            "  attribute \"SIZE\" {\n    type    = enum\n    section = \"Plain\"\n    folded  = true\n",
        )
        .replace(
            "    label   = \"Weight\"\n",
            "    label   = \"Weight\"\n    section = \"Plain\"\n",
        );
    let game = load_sources(
        &[
            ("game.charmrpg", &text),
            ("items.csv", "id,name,description,BONK,WEIGHT,TAGS,SIZE,NOTE\nclub,Club,A club.,2,4,weapon,big,Plain\n"),
            ("spells.csv", "id,name,description\nzap,Zap,A spark.\n"),
            ("casts.csv", "id,SPELL,DAMAGE\ncast_zap,zap,1\n"),
        ],
        true,
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    let kinds = kinds(&game, &Graph::of(&game));
    let sections: Vec<(&str, bool)> = kind(&kinds, "items")
        .sections
        .iter()
        .map(|s| (s.label.as_str(), s.folded))
        .collect();
    // Plain has WEIGHT, which is not rare, so is not folded
    assert_eq!(
        sections,
        [
            ("Basics", false),
            ("Plain", false),
            ("Hitting", false),
            ("Rare", true)
        ]
    );
}

/// The test game's items, with `n` rows: BONK is filled by every row,
/// WEIGHT by one in three, TAGS by two, SIZE by none, as it says its
/// default, and NOTE, which has none, by every row.
fn items_of(n: usize) -> Kind {
    let mut csv = String::from("id,name,description,BONK,WEIGHT,TAGS,SIZE,NOTE\n");
    for i in 0..n {
        let weight = if i % 3 == 0 { "4" } else { "" };
        let tags = if i < 2 { "weapon" } else { "" };
        csv.push_str(&format!(
            "i{i},Item {i},Text.,2,{weight},{tags},small,Plain\n"
        ));
    }
    let game = load_sources(
        &[
            ("game.charmrpg", GAME),
            ("items.csv", &csv),
            ("spells.csv", "id,name,description\nzap,Zap,A spark.\n"),
            ("casts.csv", "id,SPELL,DAMAGE\ncast_zap,zap,1\n"),
        ],
        true,
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    kind(&kinds(&game, &Graph::of(&game)), "items").clone()
}

/// A field which fewer than one row in ten of a big table fills is seldom,
/// and folded together, last, in a section of its own; with fewer than
/// twenty rows a count says nothing, so none is.
#[test]
fn a_field_the_games_rows_seldom_fill_is_folded_last() {
    let items = items_of(24);
    let seldom: Vec<&str> = items
        .fields
        .iter()
        .filter(|f| f.seldom)
        .map(|f| f.name.as_str())
        .collect();
    assert_eq!(seldom, ["TAGS", "SIZE"]);
    let (last, rest) = items.sections.split_last().unwrap();
    assert_eq!((last.label.as_str(), last.folded), ("Seldom filled", true));
    assert_eq!(last.fields, ["TAGS", "SIZE"]);
    // They are in no other section; the key, name and WEIGHT stay
    let elsewhere: Vec<&str> = rest
        .iter()
        .flat_map(|s| s.fields.iter().map(String::as_str))
        .collect();
    for gone in ["TAGS", "SIZE"] {
        assert!(!elsewhere.contains(&gone), "{gone}");
    }
    for stays in ["id", "name", "WEIGHT", "BONK", "NOTE"] {
        assert!(elsewhere.contains(&stays), "{stays}");
    }
    let few = items_of(19);
    assert!(few.fields.iter().all(|f| !f.seldom));
    assert!(few.sections.iter().all(|s| s.label != "Seldom filled"));
}

/// A column whose default is `key` is the row's own key when its cell is
/// empty, so a new row needs none typed, and no form asks it.
#[test]
fn a_column_whose_default_is_the_rows_key_is_filled_and_not_asked() {
    let text = GAME
        .replace(
            "  column \"NOTE\" {",
            "  column \"SELF\" {\n    type    = definition(item)\n    default = key\n  }\n  column \"NOTE\" {",
        )
        .replace("ignore     = [\"NOTE\"]", "ignore     = [\"NOTE\", \"SELF\"]");
    let load = |text: &str, items: &str| {
        load_sources(
            &[
                ("game.charmrpg", text),
                ("items.csv", items),
                ("spells.csv", "id,name,description\nzap,Zap,A spark.\n"),
                ("casts.csv", "id,SPELL,DAMAGE\ncast_zap,zap,1\n"),
            ],
            true,
        )
    };
    // A club names itself, with Self empty; a pike says it, to the same
    let game = load(
        &text,
        "id,name,description,BONK,WEIGHT,TAGS,SIZE,SELF,NOTE\nclub,Club,A club.,2,4,weapon,big,,Plain\npike,Pike,A pike.,2,4,weapon,big,pike,Plain\n",
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    let items = game.tables.iter().find(|t| t.name == "items").unwrap();
    let at = items.columns.iter().position(|c| c.name == "SELF").unwrap();
    assert!(items.columns[at].own_key);
    let cells: Vec<String> = items
        .rows
        .iter()
        .map(|r| format!("{:?}", r.cells[at].kind))
        .collect();
    assert!(cells[0].contains("club"), "{cells:?}");
    assert!(cells[1].contains("pike"), "{cells:?}");
    // The form has it as a field, but in no section
    let kinds = kinds(&game, &Graph::of(&game));
    let items = kind(&kinds, "items");
    assert!(items.fields.iter().any(|f| f.name == "SELF" && f.own_key));
    assert!(
        items
            .sections
            .iter()
            .all(|s| !s.fields.contains(&"SELF".to_string()))
    );
    // It is for a definition or text, not a number
    let bad = text.replace(
        "type    = definition(item)\n    default = key",
        "type    = number\n    default = key",
    );
    let found = load(&bad, "id,name,description,BONK,WEIGHT,TAGS,SIZE,SELF,NOTE\nclub,Club,A club.,2,4,weapon,big,0,Plain\n")
        .err()
        .map(|f| f.render())
        .unwrap_or_default();
    assert!(
        found.contains("`default = key` is for a column of"),
        "{found}"
    );
}

#[test]
fn fields_are_in_the_order_of_the_files_columns() {
    let kinds = game_kinds();
    let names: Vec<&str> = kind(&kinds, "items")
        .fields
        .iter()
        .map(|f| f.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "id",
            "name",
            "description",
            "BONK",
            "WEIGHT",
            "TAGS",
            "SIZE",
            "NOTE"
        ]
    );
}

#[test]
fn each_of_a_kind_says_where_it_is_and_whether_the_scenario_wrote_it() {
    let game = load_sources(
        &[
            ("game.charmrpg", GAME),
            ("items.csv", "id,name,description,BONK,WEIGHT,TAGS,SIZE,NOTE\nclub,Club,A club.,2,4,weapon,big,Plain\n"),
            ("spells.csv", "id,name,description\nzap,Zap,A spark.\n"),
            ("casts.csv", "id,SPELL,DAMAGE\ncast_zap,zap,1\n"),
            (
                "mine/added.charmrpg",
                "table \"my_items\" {\n  adds_to = table.items\n  source  = \"items.csv\"\n}\n\ndefinition \"shiny\" {\n  type  = trinket\n  SHINE = 3\n}\n",
            ),
            ("mine/items.csv", "id,name,description,BONK,WEIGHT,TAGS,SIZE,NOTE\nbone,Bone,A bone.,1,1,,small,Plain\n"),
        ],
        true,
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    let graph = Graph::of(&game);
    let kinds = kinds(&game, &graph);
    let mine = |path: &str| path.starts_with("mine/");
    let items = charming_rpg_dsl::design::entries(&game, &graph, kind(&kinds, "items"), &mine);
    let keys: Vec<(&str, bool)> = items.iter().map(|e| (e.key.as_str(), e.own)).collect();
    assert_eq!(keys, [("bone", true), ("club", false)]);
    assert_eq!(items[0].file, "mine/items.csv");
    assert_eq!(items[0].line, 2);
    assert_eq!(items[1].name.as_deref(), Some("Club"));
    assert_eq!(
        items[1].filters.get("SIZE").map(String::as_str),
        Some("big")
    );
    let trinkets = charming_rpg_dsl::design::entries(&game, &graph, kind(&kinds, "trinket"), &mine);
    let keys: Vec<(&str, bool, usize)> = trinkets
        .iter()
        .map(|e| (e.key.as_str(), e.own, e.line))
        .collect();
    assert_eq!(keys, [("pebble", false, 115), ("shiny", true, 6)]);
}

/// A row's value is given as its cell is written, not as the source its
/// value was read from: Uugh's Stone is `throwable`.
#[test]
fn a_filters_value_is_the_rows_own() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let game = charming_rpg_dsl::load_game(
        &root.join("systems/uugh"),
        &root.join("scenarios/morning_bonk"),
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    let graph = Graph::of(&game);
    let kinds = kinds(&game, &graph);
    let items = charming_rpg_dsl::design::entries(&game, &graph, kind(&kinds, "items"), &|_| false);
    let stone = items.iter().find(|e| e.key == "stone").unwrap();
    assert_eq!(
        stone.filters.get("TAGS").map(String::as_str),
        Some("throwable")
    );
}

/// A column of text worked out, as Uugh's `description` is, is in its
/// place in the file too.
#[test]
fn a_template_column_is_in_the_files_order() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let game = charming_rpg_dsl::load_game(
        &root.join("systems/uugh"),
        &root.join("scenarios/morning_bonk"),
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    let kinds = kinds(&game, &Graph::of(&game));
    let names: Vec<&str> = kind(&kinds, "items")
        .fields
        .iter()
        .map(|f| f.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["id", "name", "description", "TAGS", "BONK", "THROW_MOD"]
    );
}

/// The files of a game system's folder, by their paths within it.
fn system_files(dir: &std::path::Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for entry in std::fs::read_dir(d).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                todo.push(path);
            } else if path.extension().is_some_and(|e| {
                ["charmrpg", "csv", "txt", "css", "svg"]
                    .iter()
                    .any(|x| e == *x)
            }) {
                let within = path
                    .strip_prefix(dir)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                out.push((within, std::fs::read_to_string(&path).unwrap()));
            }
        }
    }
    out
}

/// Every kind with no card of its own in every game system of the content
/// has a sheet made from its sections which the game loads, with a card.
#[test]
fn a_sheet_made_from_sections_loads_for_every_kind_without_one() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/systems");
    let mut made = 0;
    for entry in std::fs::read_dir(&root).unwrap() {
        let dir = entry.unwrap().path();
        let mut files = system_files(&dir);
        // And the shared themes, which a game system may name
        for theme in std::fs::read_dir(root.join("../themes")).unwrap() {
            let theme = theme.unwrap().path();
            let name = theme.file_name().unwrap().to_string_lossy().into_owned();
            files.extend(
                system_files(&theme)
                    .into_iter()
                    .map(|(p, t)| (format!("themes/{name}/{p}"), t)),
            );
        }
        let all: Vec<(&str, &str)> = files
            .iter()
            .map(|(p, t)| (p.as_str(), t.as_str()))
            .collect();
        let game = load_sources(&all, false).unwrap_or_else(|f| panic!("{}", f.render()));
        for k in kinds(&game, &Graph::of(&game)) {
            if k.sheet.is_some() {
                continue;
            }
            let name = format!("draft_{}", k.entity_type);
            let sheet = charming_rpg_dsl::design::draft_sheet(&game, &k, &name);
            assert_eq!(
                charming_rpg_dsl::fmt::format(&sheet),
                sheet,
                "laid out as fmt lays it out"
            );
            let mut with = all.clone();
            with.push(("draft_sheet.charmrpg", &sheet));
            let loaded = load_sources(&with, false)
                .unwrap_or_else(|f| panic!("{} {}:\n{sheet}\n{}", dir.display(), k.id, f.render()));
            let def = loaded.sheet(&name).unwrap();
            if k.fields
                .iter()
                .any(|f| k.sections.iter().any(|s| s.fields.contains(&f.name)))
                && sheet.contains("value = subject.")
            {
                assert!(
                    def.form(charming_rpg_dsl::model::FormKind::Card).is_some(),
                    "{sheet}"
                );
            }
            made += 1;
        }
    }
    assert!(made >= 8, "{made}");
}

#[test]
fn a_sheet_made_from_sections_has_a_group_of_each_and_a_card_of_the_first() {
    let kinds = game_kinds();
    let game = load_sources(
        &[
            ("game.charmrpg", GAME),
            ("items.csv", "id,name,description,BONK,WEIGHT,TAGS,SIZE,NOTE\nclub,Club,A club.,2,4,weapon,big,Plain\n"),
            ("spells.csv", "id,name,description\nzap,Zap,A spark.\n"),
            ("casts.csv", "id,SPELL,DAMAGE\ncast_zap,zap,1\n"),
        ],
        true,
    )
    .unwrap();
    let sheet = charming_rpg_dsl::design::draft_sheet(&game, kind(&kinds, "items"), "draft_item");
    assert!(sheet.contains("group \"load\" {\n      label = \"Load\"\n      row {\n        value = subject.WEIGHT\n"), "{sheet}");
    assert!(
        sheet.contains("chips {\n        items = subject.TAGS\n"),
        "{sheet}"
    );
    // The card is the first section after Basics: Load
    assert!(
        sheet.contains("  card {\n    row {\n      value = subject.WEIGHT\n    }\n  }\n}\n"),
        "{sheet}"
    );
    // NOTE is a column, not an attribute, so it is not shown
    assert!(!sheet.contains("NOTE"));
}

/// A field says how the game uses it, for its Why?: what reads it, and what
/// changes it in play.
#[test]
fn a_field_says_what_reads_it() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let game = charming_rpg_dsl::load_game(
        &root.join("systems/uugh"),
        &root.join("scenarios/morning_bonk"),
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    let kinds = kinds(&game, &Graph::of(&game));
    let items = kind(&kinds, "items");
    let field = |name: &str| items.fields.iter().find(|f| f.name == name).unwrap();
    assert_eq!(field("THROW_MOD").read_by, ["action:throw"]);
    // Each says where it is written
    assert!(
        field("THROW_MOD").uses_at["action:throw"].contains(".charmrpg:"),
        "{:?}",
        field("THROW_MOD").uses_at
    );
    assert!(field("TAGS").read_by.contains(&"action:hit".to_string()));
    // The key is no attribute: nothing reads it by name
    assert!(field("id").read_by.is_empty());
    // It says its own node in the graph, for its Why? to open the graph at
    let node = field("THROW_MOD").node.clone().unwrap();
    assert!(
        node.starts_with("attribute:") && node.ends_with(".THROW_MOD"),
        "{node}"
    );
    assert!(
        Graph::of(&game).nodes.iter().any(|n| n.id == node),
        "{node}"
    );
    assert_eq!(field("id").node, None);
}

/// The test game, changed by `edits`, with its kinds.
fn kinds_with(edits: &[(&str, &str)]) -> Vec<Kind> {
    let mut text = GAME.to_string();
    for (from, to) in edits {
        assert!(text.contains(from), "{from}");
        text = text.replace(from, to);
    }
    let game = load_sources(
        &[
            ("game.charmrpg", &text),
            ("items.csv", "id,name,description,BONK,WEIGHT,TAGS,SIZE,NOTE\nclub,Club,A club.,2,4,weapon,big,Plain\n"),
            ("spells.csv", "id,name,description\nzap,Zap,A spark.\n"),
            ("casts.csv", "id,SPELL,DAMAGE\ncast_zap,zap,1\n"),
        ],
        true,
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    kinds(&game, &Graph::of(&game))
}

#[test]
fn form_and_sheet_agreeing_find_nothing() {
    assert!(kind(&game_kinds(), "items").findings.is_empty());
}

#[test]
fn a_section_no_group_shows_is_found() {
    let kinds = kinds_with(&[(
        "  attribute \"SIZE\" {\n    type    = enum\n",
        "  attribute \"SIZE\" {\n    type    = enum\n    section = \"Shape\"\n",
    )]);
    assert_eq!(
        kind(&kinds, "items").findings,
        [
            "section `Shape` of the form is shown by no group of sheet `item`: it shows none of `SIZE`"
        ]
    );
}

#[test]
fn a_group_of_three_sections_is_found() {
    let kinds = kinds_with(&[
        (
            "  attribute \"TAGS\" {\n    type    = set(string)\n",
            "  attribute \"TAGS\" {\n    type    = set(string)\n    section = \"Labels\"\n",
        ),
        (
            "      row \"weight\" {\n        value = subject.WEIGHT\n      }\n",
            "      row \"weight\" {\n        value = subject.WEIGHT\n      }\n      row \"tags\" {\n        value = subject.TAGS\n      }\n",
        ),
    ]);
    assert_eq!(
        kind(&kinds, "items").findings,
        [
            "group `hitting` of sheet `item` shows fields of 3 sections of the form, Hitting, Load and Labels: a group reads best as one section"
        ]
    );
}

/// A field naming definitions says the types of those it may name: its
/// type's, or those the game's own rows name, for a form to offer them.
#[test]
fn a_field_naming_definitions_says_of_which_types() {
    let text = GAME
        .replace(
            "  column \"NOTE\" {",
            "  column \"GOES\" {\n    type = list(definition)\n  }\n  column \"BEST\" {\n    type = definition(spell)\n  }\n  column \"NOTE\" {",
        )
        .replace("ignore     = [\"NOTE\"]", "ignore     = [\"NOTE\", \"GOES\", \"BEST\"]");
    let game = load_sources(
        &[
            ("game.charmrpg", &text),
            (
                "items.csv",
                "id,name,description,BONK,WEIGHT,TAGS,SIZE,NOTE,GOES,BEST\nclub,Club,A club.,2,4,weapon,big,Plain,zap;pebble,zap\n",
            ),
            ("spells.csv", "id,name,description\nzap,Zap,A spark.\n"),
            ("casts.csv", "id,SPELL,DAMAGE\ncast_zap,zap,1\n"),
        ],
        true,
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    let kinds = kinds(&game, &Graph::of(&game));
    let items = kind(&kinds, "items");
    let field = |name: &str| items.fields.iter().find(|f| f.name == name).unwrap();
    assert_eq!(field("BEST").refers_to, ["spell"]);
    assert_eq!(field("GOES").refers_to, ["spell", "trinket"]);
    assert!(field("BONK").refers_to.is_empty());
}

#[test]
fn a_kind_is_not_named_twice() {
    // The type `boulder_rock` has one definition, `Boulder`: its kind is that,
    // not "Boulder rock"; a type of several keeps its own name
    let kinds = kinds_with(&[(
        "definition \"pebble\" {",
        "entity_type \"boulder_rock\" {}\ndefinition \"boulder_rock\" {\n  type = boulder_rock\n  name = \"Boulder\"\n}\ndefinition \"pebble\" {",
    )]);
    assert_eq!(kind(&kinds, "boulder_rock").label, "Boulder");
    assert_eq!(kind(&kinds, "trinket").label, "Trinket");
}

/// A column called Key beside the key itself is told apart by its name, so
/// a form has one obvious Key; one the game labels keeps its label.
#[test]
fn a_column_labelled_as_the_key_is_told_apart_by_its_name() {
    let game = load_sources(
        &[
            (
                "game.charmrpg",
                r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "kin" {
  attribute "KEY" {
    type = string
  }
  attribute "CODE" {
    type  = string
    label = "Name in creation"
  }
}
table "kin" {
  source = "kin.csv"
  key    = "id"
  type   = kin
}
definition "kin" {
  for_each   = table.kin
  type       = kin
  attributes = row
}
entity_type "place" {}
entity_type "being" {}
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
"#,
            ),
            ("kin.csv", "id,name,KEY,CODE\nelf,Elf,elf,e\n"),
        ],
        true,
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    let kinds = kinds(&game, &Graph::of(&game));
    let kin = kind(&kinds, "kin");
    let label = |name: &str| {
        kin.fields
            .iter()
            .find(|f| f.name == name)
            .unwrap()
            .label
            .clone()
    };
    assert_eq!(label("id"), "Key");
    assert_eq!(label("KEY"), "Key (column KEY)");
    assert_eq!(label("CODE"), "Name in creation");
}

/// A column which says `not_copied` is said so to the form, which leaves it
/// empty in a copy, and a column which does not, is not.
#[test]
fn a_column_a_copy_leaves_empty_says_so() {
    let text = GAME.replace(
        "  column \"NOTE\" {",
        "  column \"NOTE\" {\n    not_copied = true",
    );
    let game = load_sources(
        &[
            ("game.charmrpg", &text),
            (
                "items.csv",
                "id,name,description,BONK,WEIGHT,TAGS,SIZE,NOTE\nclub,Club,A club.,2,4,weapon,big,Plain\n",
            ),
            ("spells.csv", "id,name,description\nzap,Zap,A spark.\n"),
            ("casts.csv", "id,SPELL,DAMAGE\ncast_zap,zap,1\n"),
        ],
        true,
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    let kinds = kinds(&game, &Graph::of(&game));
    let items = kind(&kinds, "items");
    assert!(
        items
            .fields
            .iter()
            .any(|f| f.name == "NOTE" && f.not_copied)
    );
    assert!(
        items
            .fields
            .iter()
            .all(|f| f.name == "NOTE" || !f.not_copied)
    );
}
