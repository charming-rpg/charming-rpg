//! Tile sets, and the grounds and walls' looks a map paints with them (see
//! Tile sets in docs/dsl/maps.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::path::{Path, PathBuf};

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::Point;
use charming_rpg_dsl::model::{Coverage, GameDefinition, MapDef};
use charming_rpg_dsl::{load_sources, load_tilesets};

const SYSTEM: &str = r##"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {
  is_map = true
}
entity_type "being" {}
"##;

const TOWN: &str = r##"
tileset "town" {
  label   = "Town"
  licence = "CC0-1.0"
  credit  = "Made for a test"

  ground "grass" {
    image = ["grass.webp", "grass_2.webp"]
    turn  = true
    color = "#5a8a3a"
  }
  ground "cobbles" {
    label = "Cobbles"
    image = ["cobbles.webp"]
    span  = 3
  }

  order = ["grass", "cobbles"]

  wall "stone" {
    image = "stone_wall.webp"
    width = 0.25
  }
}
"##;

const SCENARIO: &str = r##"
map "village" {
  type      = place
  grid      = "square"
  columns   = 8
  rows      = 6
  scale     = 5
  tilesets  = ["town"]
  base      = "grass"
  wall_look = "stone"

  wall {
    points = [point(1, 1), point(4, 1)]
    look   = "stone"
  }

  terrain "street" {
    ground = "cobbles"
    cells  = [point(0, 3), point(1, 3)]
  }

  ground "cobbles" {
    cells = [rect(point(2, 3), point(3, 3))]
  }
}
entity "ug" {
  type     = being
  location = village
  at       = point(0, 0)
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = ug
}
"##;

fn load(scenario: &str, set: &str) -> Result<GameDefinition, String> {
    load_sources(
        &[
            ("systems/s/s.charmrpg", SYSTEM),
            ("scenarios/sc/t.charmrpg", scenario),
            ("tilesets/town/tileset.charmrpg", set),
        ],
        true,
    )
    .map_err(|f| f.render())
}

fn map(game: &GameDefinition) -> MapDef {
    let e = game.entities.iter().find(|e| e.key == "village").unwrap();
    e.map.clone().unwrap()
}

fn p(x: i64, y: i64) -> Point {
    Point::whole(x, y).unwrap()
}

/// What is wrong once `from` becomes `to` in the scenario.
fn errors(from: &str, to: &str) -> String {
    let text = SCENARIO.replace(from, to);
    assert_ne!(text, SCENARIO, "`{from}` is not in the scenario");
    load(&text, TOWN).unwrap_err()
}

/// What is wrong with the set once `from` becomes `to` in it.
fn set_errors(from: &str, to: &str) -> String {
    let text = TOWN.replace(from, to);
    assert_ne!(text, TOWN, "`{from}` is not in the set");
    load(SCENARIO, &text).unwrap_err()
}

#[test]
fn a_map_paints_grounds_and_walls_of_its_sets() {
    let village = map(&load(SCENARIO, TOWN).unwrap());
    assert_eq!(village.tilesets, ["town"]);
    assert_eq!(village.base.as_deref(), Some("grass"));
    assert_eq!(village.wall_look.as_deref(), Some("stone"));
    assert_eq!(village.walls[0].look.as_deref(), Some("stone"));
    assert_eq!(village.terrain[0].ground.as_deref(), Some("cobbles"));
    assert_eq!(village.grounds.len(), 1);
    assert_eq!(village.grounds[0].name, "cobbles");
    assert_eq!(
        village.grounds[0].covers,
        Coverage::Cells(vec![p(2, 3), p(3, 3)])
    );
}

#[test]
fn a_map_is_held_to_its_sets() {
    let text = errors("base      = \"grass\"", "base      = \"gras\"");
    assert!(
        text.contains("no tile set of this map has a ground `gras`"),
        "{text}"
    );
    assert!(text.contains("did you mean `grass`?"), "{text}");
    let text = errors("ground = \"cobbles\"", "ground = \"setts\"");
    assert!(
        text.contains("no tile set of this map has a ground `setts`"),
        "{text}"
    );
    let text = errors("    look   = \"stone\"", "    look   = \"timber\"");
    assert!(
        text.contains("no tile set of this map has a wall `timber`"),
        "{text}"
    );
    let text = errors("tilesets  = [\"town\"]", "tilesets  = [\"towns\"]");
    assert!(text.contains("there is no tile set `towns`"), "{text}");
    assert!(text.contains("did you mean `town`?"), "{text}");
    let text = errors("  tilesets  = [\"town\"]\n", "");
    assert!(
        text.contains("this map paints grounds or walls' looks, but names no tile sets"),
        "{text}"
    );
    let text = errors(
        "ground \"cobbles\" {",
        "ground \"cobbles\" {\n    area = circle(point(1, 1), 5)",
    );
    assert!(text.contains("gives both `cells` and `area`"), "{text}");
}

#[test]
fn a_map_with_no_grid_paints_nothing() {
    let text = load(
        r#"
map "inn" {
  type     = place
  tilesets = ["town"]
}
scenario "sc" {
  name   = "Sc"
  system = s
}
"#,
        TOWN,
    )
    .unwrap_err();
    assert!(text.contains("tilesets"), "{text}");
}

#[test]
fn a_set_is_held_to_its_form() {
    let text = set_errors(
        "  order = [\"grass\", \"cobbles\"]",
        "  order = [\"grass\"]",
    );
    assert!(
        text.contains("the ground `cobbles` is not in `order`"),
        "{text}"
    );
    let text = set_errors(
        "[\"grass\", \"cobbles\"]",
        "[\"grass\", \"cobble\", \"cobbles\"]",
    );
    assert!(
        text.contains("tile set `town` has no ground `cobble`"),
        "{text}"
    );
    assert!(text.contains("did you mean `cobbles`?"), "{text}");
    let text = set_errors(
        "[\"grass\", \"cobbles\"]",
        "[\"grass\", \"grass\", \"cobbles\"]",
    );
    assert!(text.contains("names the ground `grass` twice"), "{text}");
    let text = set_errors("  licence = \"CC0-1.0\"\n", "");
    assert!(
        text.contains("tile set `town` gives no licence, nor does its ground `grass`"),
        "{text}"
    );
    let text = set_errors("width = 0.25", "width = 1.5");
    assert!(
        text.contains("`width` must be above 0 and at most 1"),
        "{text}"
    );
    let text = set_errors("span  = 3", "span  = 65");
    assert!(text.contains("`span` must be from 1 to 64 cells"), "{text}");
    let text = set_errors("\"cobbles.webp\"", "\"../cobbles.webp\"");
    assert!(
        text.contains("`../cobbles.webp` cannot be a tile set's picture"),
        "{text}"
    );
    let text = set_errors("color = \"#5a8a3a\"", "color = \"green\"");
    assert!(text.contains("`green` is not a colour"), "{text}");
    let text = set_errors("tileset \"town\"", "tileset \"city\"");
    assert!(
        text.contains("tile set `city` is in a folder of another name"),
        "{text}"
    );
}

#[test]
fn a_map_written_back_loads_the_same() {
    let village = map(&load(SCENARIO, TOWN).unwrap());
    let written = format!(
        "{}entity \"ug\" {{\n  type     = being\n  location = village\n  at       = point(0, 0)\n}}\nscenario \"sc\" {{\n  name   = \"Sc\"\n  system = s\n  player = ug\n}}\n",
        charming_rpg_dsl::map_hcl::map_block("village", "place", None, &village)
    );
    assert!(written.contains("tilesets"), "{written}");
    assert!(written.contains("ground \"cobbles\""), "{written}");
    let again = map(&load(&written, TOWN).unwrap());
    let bare = |mut m: MapDef| {
        m.span = None;
        for w in &mut m.walls {
            w.span = None;
        }
        for t in &mut m.terrain {
            t.span = None;
        }
        for g in &mut m.grounds {
            g.span = None;
        }
        m
    };
    assert_eq!(bare(again), bare(village));
}

/// A folder of sets on disk, as the server reads them, with the pictures
/// named by `names` and no others.
fn sets_on_disk(name: &str, set: &str, folder: &str, pictures: &[&str]) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("charming-tilesets-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = root.join(folder);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("tileset.charmrpg"), set).unwrap();
    for picture in pictures {
        std::fs::write(dir.join(picture), b"RIFF").unwrap();
    }
    root
}

#[test]
fn the_server_reads_every_set_and_its_pictures_must_be_there() {
    let all = [
        "grass.webp",
        "grass_2.webp",
        "cobbles.webp",
        "stone_wall.webp",
    ];
    let root = sets_on_disk("good", TOWN, "town", &all);
    let sets = load_tilesets(&root).unwrap();
    assert_eq!(sets.len(), 1);
    let town = &sets[0];
    assert_eq!(town.name, "town");
    let order: Vec<&str> = town.grounds.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(order, ["grass", "cobbles"]);
    assert_eq!(town.grounds[0].span_cells, 4, "4 cells unless it says");
    assert!(town.grounds[0].turn);
    assert_eq!(town.walls[0].span_cells, 2, "2 cells unless it says");
    assert_eq!(town.walls[0].width, Decimal::parse("0.25").unwrap());
    std::fs::remove_dir_all(&root).unwrap();

    let root = sets_on_disk("missing", TOWN, "town", &all[..3]);
    let text = load_tilesets(&root).unwrap_err().render();
    assert!(
        text.contains("there is no picture `stone_wall.webp`"),
        "{text}"
    );
    std::fs::remove_dir_all(&root).unwrap();

    let root = sets_on_disk(
        "other",
        &format!("{TOWN}\nentity \"x\" {{}}\n"),
        "town",
        &all,
    );
    let text = load_tilesets(&root).unwrap_err().render();
    assert!(
        text.contains("a `tileset.charmrpg` holds only a `tileset`, not `entity`"),
        "{text}"
    );
    std::fs::remove_dir_all(&root).unwrap();

    assert!(
        load_tilesets(Path::new("/no/such/folder"))
            .unwrap()
            .is_empty()
    );
}

/// Charming's own sets load, each ground's pictures there, in their order.
#[test]
fn the_sets_charming_ships_load() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/tilesets");
    let sets = load_tilesets(&root).map_err(|f| f.render()).unwrap();
    let names: Vec<&str> = sets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "arctic",
            "buildings",
            "desert",
            "dungeon",
            "forest",
            "jungle",
            "overland",
            "plains",
            "shoreline",
            "swamp",
            "undergrowth",
            "volcanic"
        ]
    );
    let buildings = sets.iter().find(|s| s.name == "buildings").unwrap();
    assert_eq!(buildings.grounds[0].name, "cobbles", "lowest first");
    let walls: Vec<&str> = buildings.walls.iter().map(|w| w.name.as_str()).collect();
    assert_eq!(walls, ["stone", "timber"]);
}
