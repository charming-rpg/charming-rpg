//! Maps, `space` and `token` as authors write them (see Maps in docs/engine/maps.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::fmt::format;
use charming_rpg_dsl::geometry::{Area, Grid, HexEdge, Orientation, Point, WallLine};
use charming_rpg_dsl::load_sources;
use charming_rpg_dsl::model::{
    Coverage, FogMode, GameDefinition, LayerFilter, MapDef, TriggerOn, TriggerRepeat, TriggerWhere,
};

const SYSTEM: &str = r##"
system "s" {
  name    = "S"
  version = "1"
  space {
    unit      = "foot"
    diagonals = [1, 2]
    fog_group = self.SIDE
    sense "sight" {
      label = "Sight"
      light = true
    }
    sense "dark" {
      label = "Darkvision"
    }
    sense "heat" {
      label = "Heat vision"
    }
  }
}
entity_type "place" {
  is_map = true
  attribute "EXITS" {
    type    = list(place)
    default = []
  }
}
entity_type "being" {
  attribute "SIDE" {
    type    = string
    default = "us"
  }
  attribute "SIZE" {
    type    = number
    default = 1
  }
  attribute "LIF" {
    type    = number
    default = 3
  }
  token {
    size    = self.SIZE
    height  = self.SIZE * 5
    color   = "#b5482c"
    label   = "Ug"
    scenery = false
    blocks  = mover.SIDE != self.SIDE
    crowds  = self.LIF > 0
    stops   = ["senses"]
    bar "life" {
      value   = self.LIF
      max     = 5
      visible = viewer == self
    }
    badge "raised" {
      text = "${self.LIF}"
      when = self.LIF > 3
    }
    light {
      level      = 2
      radius     = self.LIF > 0 ? 20 : 0
      stopped_by = "sight"
    }
    light {
      level  = 1
      radius = self.LIF > 0 ? 40 : 0
    }
    sees "sight" {
      range = null
    }
    sees "dark" {
      range = self.SIZE * 10
      when  = self.SIZE > 0
    }
    appears "heat" {
      when  = self.LIF > 0
      color = "#ff5a1f"
    }
  }
}
entity_type "giant" {
  extends = being
}
action "pick_up" {
  label = "Pick up"
  actor = being
}
procedure "dart_volley" {
  param "target" {}
}
"##;

const SCENARIO: &str = r##"
map "cave" {
  type    = place
  name    = "Cave"
  EXITS   = [outside]
  grid    = "square"
  columns = 20
  rows    = 14
  scale   = 5
  ambient = 0
  fog     = "sight"
  image   = "maps/cave.webp"

  layer "lit" {
    label = "Visible light"
    sense = "sight"
    image = "maps/cave_lit.webp"
  }
  layer "dark" {
    sense  = "dark"
    from   = "lit"
    filter = "grey"
  }
  layer "heat" {
    sense   = "heat"
    opacity = 0.8
    tint    = "#ff5a1f"
  }
  layer "secrets" {
    visible = false
    above   = true
    mark {
      at   = point(12, 3)
      text = "Pit trap."
      icon = "danger"
    }
    mark {
      area = circle(point(1, 1), 10)
      text = "Bad air."
    }
  }

  entry {
    from = outside
    at   = point(2, 7)
  }
  entry {
    at = point(0, 0)
  }

  wall {
    points = [point(4, 2), point(9, 2), point(9, 6)]
  }
  wall {
    points = [point(0, 0), point(20, 14)]
    stops  = ["move", "heat"]
  }

  terrain "mud" {
    label = "Mud"
    color = "#6b5a3a"
    cells = [point(3, 3), point(4, 3)]
  }
  region "crypt" {
    label   = "The crypt"
    cells   = [point(5, 5)]
    visible = false
  }

  trigger "ghost" {
    where  = region.crypt
    on     = "enter"
    remind = "${trigger.entity.name} reached the well."
  }
  trigger "idol" {
    on     = "action"
    action = action.pick_up
    target = entity.uugh
    remind = "The cave shakes."
  }
  trigger "guard" {
    where  = circle(entity.uugh, 15)
    on     = "enter"
    who    = each.SIDE != "us"
    repeat = "each"
    stop   = true
  }
  trigger "seen" {
    on     = "sees"
    target = entity.uugh
    label  = "Seen"
    remind = "Spotted."
  }
  trigger "dart_trap" {
    where   = region.crypt
    on      = "step"
    when    = entity.uugh.LIF > 0
    enabled = false
    effect "dart_volley" {
      target = trigger.entity
    }
  }
}
map "hive" {
  type        = place
  grid        = "hex"
  columns     = 10
  rows        = 8
  scale       = 5
  orientation = "pointy"
  wall {
    points = [[1, 1, 0], [1, 1, 5]]
  }
}
map "field" {
  type   = place
  grid   = "measured"
  width  = 100
  height = 50.5
  step   = 2.5
  region "ford" {
    area = square(point(10, 10), 4)
  }
}
map "outside" {
  type = place
}
entity "shed" {
  type = place
}
entity "uugh" {
  type     = being
  location = cave
  at       = point(2, 7)
  facing   = 90
}
entity "wanderer" {
  type     = giant
  location = hive
  at       = point(-1, 3)
  facing   = 60
}
entity "stone" {
  type     = being
  location = field
  at       = point(10.5, 20.25)
}
entity "waiting" {
  type     = being
  location = cave
}
scenario "t" {
  name   = "T"
  system = "s"
  player = uugh
}
"##;

fn load(scenario: &str) -> Result<GameDefinition, String> {
    load_sources(&[("s.charmrpg", SYSTEM), ("t.charmrpg", scenario)], true).map_err(|f| f.render())
}

fn map(game: &GameDefinition, key: &str) -> MapDef {
    let e = game.entities.iter().find(|e| e.key == key).unwrap();
    e.map.clone().unwrap()
}

fn number(text: &str) -> Decimal {
    Decimal::parse(text).unwrap()
}

/// What is wrong once `from` becomes `to` in the scenario.
fn errors(from: &str, to: &str) -> String {
    let text = SCENARIO.replace(from, to);
    assert_ne!(text, SCENARIO, "`{from}` is not in the scenario");
    load(&text).unwrap_err()
}

/// What is wrong once `from` becomes `to` in the game system.
fn system_errors(from: &str, to: &str) -> String {
    let text = SYSTEM.replace(from, to);
    assert_ne!(text, SYSTEM, "`{from}` is not in the game system");
    load_sources(&[("s.charmrpg", &text), ("t.charmrpg", SCENARIO)], true)
        .unwrap_err()
        .render()
}

#[test]
fn a_map_of_each_kind_loads() {
    let game = load(SCENARIO).unwrap();
    let cave = map(&game, "cave");
    assert_eq!(
        cave.grid,
        Grid::Square {
            columns: 20,
            rows: 14,
            scale: number("5"),
        }
    );
    assert_eq!(cave.ambient, number("0"));
    assert_eq!(cave.fog, FogMode::Sight);
    assert_eq!(
        map(&game, "hive").grid,
        Grid::Hex {
            columns: 10,
            rows: 8,
            scale: number("5"),
            orientation: Orientation::Pointy,
        }
    );
    let field = map(&game, "field");
    assert_eq!(
        field.grid,
        Grid::Measured {
            width: number("100"),
            height: number("50.5"),
            step: number("2.5"),
        }
    );
    // Ambient light is bright, and there is no fog, if a map does not say.
    assert_eq!(field.ambient, number("2"));
    assert_eq!(field.fog, FogMode::Off);
}

#[test]
fn a_map_is_an_entity_in_written_order_and_grid_none_stores_nothing() {
    let game = load(SCENARIO).unwrap();
    let keys: Vec<&str> = game.entities.iter().map(|e| e.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "cave", "hive", "field", "outside", "shed", "uugh", "wanderer", "stone", "waiting"
        ]
    );
    let cave = &game.entities[0];
    assert_eq!(cave.values.len(), 1, "EXITS is an attribute like any other");
    let outside = &game.entities[3];
    assert!(outside.map_block);
    assert_eq!(outside.map, None);
    assert_eq!(game.entities[4].map, None);
}

#[test]
fn a_map_holds_its_layers_walls_terrain_regions_and_triggers() {
    let game = load(SCENARIO).unwrap();
    let cave = map(&game, "cave");

    let names: Vec<&str> = cave.layers.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["image", "lit", "dark", "heat", "secrets"]);
    assert_eq!(cave.layers[0].image.as_deref(), Some("maps/cave.webp"));
    assert_eq!(cave.layers[0].sense, None);
    assert_eq!(cave.layers[2].from.as_deref(), Some("lit"));
    assert_eq!(cave.layers[2].filter, Some(LayerFilter::Grey));
    assert_eq!(cave.layers[3].opacity, number("0.8"));
    assert_eq!(cave.layers[1].opacity, number("1"));
    assert!(cave.layers[4].above);
    let marks = &cave.layers[4].marks;
    assert_eq!(marks[0].at, Point::whole(12, 3));
    assert_eq!(marks[0].id, 1);
    assert_eq!(marks[1].id, 2);
    assert!(matches!(marks[1].area, Some(Area::Circle { .. })));

    assert_eq!(cave.entries[0].from.as_deref(), Some("outside"));
    assert_eq!(cave.entries[1].from, None);

    assert_eq!(cave.walls[0].stops, ["move", "senses"], "the default");
    assert_eq!(cave.walls[1].stops, ["move", "heat"]);
    assert_eq!(cave.walls[1].id, 2);
    let WallLine::Points(corners) = &cave.walls[0].line else {
        panic!("a square map's wall has corners");
    };
    assert_eq!(corners.len(), 3);
    assert_eq!(
        map(&game, "hive").walls[0].line,
        WallLine::Edges(vec![
            HexEdge {
                q: 1,
                r: 1,
                side: 0
            },
            HexEdge {
                q: 1,
                r: 1,
                side: 5
            },
        ])
    );

    assert!(matches!(&cave.terrain[0].covers, Coverage::Cells(c) if c.len() == 2));
    assert!(!cave.regions[0].visible);
    assert!(matches!(
        map(&game, "field").regions[0].covers,
        Coverage::Area(Area::Square { .. })
    ));

    let t = &cave.triggers;
    assert_eq!(t[0].place, Some(TriggerWhere::Region("crypt".into())));
    assert_eq!(t[0].repeat, TriggerRepeat::Once);
    assert!(t[0].enabled);
    assert_eq!(t[1].on, TriggerOn::Action);
    assert_eq!(t[1].action.as_deref(), Some("pick_up"));
    assert_eq!(t[1].target.as_deref(), Some("uugh"));
    assert!(matches!(t[2].place, Some(TriggerWhere::Area(_))));
    assert_eq!(t[2].repeat, TriggerRepeat::Each);
    assert!(t[2].stop);
    assert_eq!(t[3].label.as_deref(), Some("Seen"));
    assert!(!t[4].enabled);
    assert_eq!(t[4].effects.len(), 1);
}

#[test]
fn an_entity_says_where_it_stands() {
    let game = load(SCENARIO).unwrap();
    let e = |key: &str| game.entities.iter().find(|e| e.key == key).unwrap();
    assert_eq!(e("uugh").at, Point::whole(2, 7));
    assert_eq!(e("uugh").facing, 90);
    assert_eq!(e("wanderer").at, Point::whole(-1, 3), "q can be below 0");
    assert_eq!(
        e("stone").at,
        Some(Point::new(number("10.5"), number("20.25")))
    );
    assert_eq!(e("waiting").at, None, "not placed");
}

#[test]
fn space_gives_units_diagonals_and_senses() {
    let game = load(SCENARIO).unwrap();
    let space = game.system.space.as_ref().unwrap();
    assert_eq!(space.unit, "foot");
    assert_eq!(space.units, "foots", "by default with an s");
    assert_eq!(game.diagonals(), [1, 2]);
    assert!(!space.free_move);
    assert!(space.fog_group.is_some());
    let senses = game.senses();
    assert_eq!(senses.len(), 3);
    assert!(senses[0].light);
    assert!(!senses[1].light);
}

#[test]
fn a_system_with_no_space_has_sight_and_single_diagonals() {
    let game = load_sources(
        &[(
            "s.charmrpg",
            r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {
  is_map = true
}
entity "cave" {
  type = place
}
scenario "t" {
  name   = "T"
  system = "s"
  player = cave
}
"#,
        )],
        true,
    )
    .unwrap();
    assert_eq!(game.diagonals(), [1]);
    let senses = game.senses();
    assert_eq!(senses.len(), 1);
    assert_eq!(senses[0].name, "sight");
    assert!(senses[0].light);
}

#[test]
fn a_token_is_inherited() {
    let game = load(SCENARIO).unwrap();
    let token = game.token_of("giant").unwrap();
    assert_eq!(token.bars[0].name, "life");
    assert_eq!(token.badges[0].name, "raised");
    assert!(token.height.is_some());
    assert_eq!(token.sees.len(), 2);
    assert_eq!(token.appears[0].sense, "heat");
    assert_eq!(token.lights[0].stopped_by.as_deref(), Some("sight"));
    // A token may have a light for each ring: Bright Light, and Dim Light beyond
    assert_eq!(token.lights.len(), 2);
    assert_eq!(token.lights[1].stopped_by, None);
    assert!(game.token_of("place").is_none());
}

#[test]
fn at_is_refused_where_nothing_has_a_position() {
    let out = errors(
        "location = cave\n  at       = point(2, 7)",
        "location = shed\n  at       = point(2, 7)",
    );
    assert!(out.contains("`shed` has `grid = \"none\"`"), "{out}");
    let out = errors(
        "location = cave\n  at       = point(2, 7)",
        "location = outside\n  at       = point(2, 7)",
    );
    assert!(out.contains("`outside` has `grid = \"none\"`"), "{out}");
}

#[test]
fn at_must_be_a_fixed_point_on_the_map() {
    let out = errors("at       = point(2, 7)", "at       = point(20, 7)");
    assert!(out.contains("(20, 7) is not on `cave`"), "{out}");
    let out = errors("at       = point(2, 7)", "at       = point(2.5, 7)");
    assert!(out.contains("(2.5, 7) is not on `cave`"), "{out}");
    let out = errors("at       = point(2, 7)", "at       = 3");
    assert!(out.contains("expected a point"), "{out}");
    let out = errors(
        "at       = point(10.5, 20.25)",
        "at       = point(100.5, 0)",
    );
    assert!(out.contains("(100.5, 0) is not on `field`"), "{out}");
    let out = errors("at       = point(-1, 3)", "at       = point(-3, 3)");
    assert!(out.contains("(-3, 3) is not on `hive`"), "{out}");
}

#[test]
fn facing_is_checked() {
    let out = errors("facing   = 90", "facing   = 360");
    assert!(out.contains("from 0 to 359"), "{out}");
    let out = errors("facing   = 60", "facing   = 90");
    assert!(out.contains("a multiple of 60"), "{out}");
    let out = errors("  at       = point(2, 7)\n", "");
    assert!(
        out.contains("`uugh` has `facing`, so it needs `at`"),
        "{out}"
    );
}

#[test]
fn only_something_on_a_map_can_be_at_a_point() {
    let out = errors(
        "type = place\n}\nentity \"uugh\"",
        "type = place\n  at   = point(1, 1)\n}\nentity \"uugh\"",
    );
    assert!(out.contains("`shed` is a map, so it has no `at`"), "{out}");
    let out = errors(
        "location = field\n  at       = point(10.5, 20.25)",
        "at       = point(10.5, 20.25)",
    );
    assert!(out.contains("needs a `location`"), "{out}");
    let out = errors(
        "location = field\n  at       = point(10.5, 20.25)",
        "location = uugh\n  at       = point(10.5, 20.25)",
    );
    assert!(
        out.contains("held by `uugh`, so it cannot have `at`"),
        "{out}"
    );
}

#[test]
fn a_map_block_needs_a_map_type() {
    let out = errors(
        "map \"outside\" {\n  type = place",
        "map \"outside\" {\n  type = being",
    );
    assert!(out.contains("add `is_map = true`"), "{out}");
    let out = errors(
        "map \"outside\" {\n  type = place",
        "map \"shed\" {\n  type = place",
    );
    assert!(
        out.contains("entity `shed` is defined more than once"),
        "{out}"
    );
}

#[test]
fn a_grid_says_what_it_needs() {
    let out = errors("  grid    = \"square\"", "  grid    = \"round\"");
    assert!(out.contains("unknown kind of map, `round`"), "{out}");
    let out = errors("  columns = 20\n", "");
    assert!(out.contains("a map needs `columns`"), "{out}");
    let out = errors("  scale   = 5\n  ambient", "  scale   = 0\n  ambient");
    assert!(out.contains("`scale` must be a number above 0"), "{out}");
    let out = errors("  columns = 20\n", "  columns = 20\n  width   = 3\n");
    assert!(out.contains("a square map has no `width`"), "{out}");
    let out = errors("  width  = 100\n", "  width  = 100\n  rows   = 3\n");
    assert!(out.contains("a measured map has no `rows`"), "{out}");
    let out = errors("  orientation = \"pointy\"\n", "");
    assert!(out.contains("a hex map needs `orientation`"), "{out}");
    let out = errors("\"pointy\"", "\"sideways\"");
    assert!(out.contains("\"flat\" or \"pointy\""), "{out}");
    let out = errors("  fog     = \"sight\"", "  fog     = \"thick\"");
    assert!(out.contains("`fog` must be"), "{out}");
}

#[test]
fn a_map_with_no_grid_has_nothing_on_it_to_place() {
    let out = errors(
        "map \"outside\" {\n  type = place\n",
        "map \"outside\" {\n  type = place\n  scale = 5\n  wall {\n    points = []\n  }\n",
    );
    assert!(out.contains("`scale` needs a map with positions"), "{out}");
    assert!(out.contains("`wall` needs a map with positions"), "{out}");
}

#[test]
fn walls_are_checked() {
    let out = errors("point(9, 2), point(9, 6)", "point(9, 2), point(21, 6)");
    assert!(
        out.contains("the corner (21, 6) is not on this map"),
        "{out}"
    );
    let out = errors(
        "points = [point(4, 2), point(9, 2), point(9, 6)]",
        "points = [point(4, 2)]",
    );
    assert!(out.contains("at least two corners"), "{out}");
    let out = errors("stops  = [\"move\", \"heat\"]", "stops  = [\"smell\"]");
    assert!(out.contains("unknown sense `smell`"), "{out}");
    let out = errors("stops  = [\"move\", \"heat\"]", "stops  = [\"haet\"]");
    assert!(out.contains("did you mean `heat`?"), "{out}");
    let out = errors("[[1, 1, 0], [1, 1, 5]]", "[[1, 1, 6]]");
    assert!(out.contains("`side` from 0 to 5"), "{out}");
    let out = errors("[[1, 1, 0], [1, 1, 5]]", "[point(1, 1), point(2, 2)]");
    assert!(out.contains("`side` from 0 to 5"), "{out}");
    let out = errors("[[1, 1, 0], [1, 1, 5]]", "[[40, 1, 0]]");
    assert!(out.contains("the cell (40, 1) is not on this map"), "{out}");
}

#[test]
fn layers_are_checked() {
    let out = errors("layer \"dark\" {", "layer \"lit\" {");
    assert!(
        out.contains("layer `lit` is on this map more than once"),
        "{out}"
    );
    let out = errors("    from   = \"lit\"", "    from   = \"heat\"");
    assert!(
        out.contains("takes its picture from `heat`, which has none"),
        "{out}"
    );
    let out = errors("sense   = \"heat\"", "sense   = \"smell\"");
    assert!(out.contains("unknown sense `smell`"), "{out}");
    let out = errors("opacity = 0.8", "opacity = 1.5");
    assert!(out.contains("`opacity` must be from 0 to 1"), "{out}");
    let out = errors("tint    = \"#ff5a1f\"", "tint    = \"orange\"");
    assert!(out.contains("`orange` is not a colour"), "{out}");
    let out = errors("filter = \"grey\"", "filter = \"sepia\"");
    assert!(
        out.contains("`filter` must be \"grey\", not \"sepia\""),
        "{out}"
    );
    let out = errors("image   = \"maps/cave.webp\"", "image   = \"../cave.webp\"");
    assert!(out.contains("outside the scenario"), "{out}");
    let out = errors("      at   = point(12, 3)\n", "");
    assert!(out.contains("a `mark` needs `at` or `area`"), "{out}");
    let out = errors("icon = \"danger\"", "icon = \"skull\"");
    assert!(out.contains("unknown icon `skull`"), "{out}");
}

#[test]
fn terrain_and_regions_are_checked() {
    let out = errors(
        "cells = [point(3, 3), point(4, 3)]",
        "cells = [point(30, 3)]",
    );
    assert!(out.contains("the cell (30, 3) is not on this map"), "{out}");
    let out = errors(
        "    label = \"Mud\"\n    color = \"#6b5a3a\"\n    cells = [point(3, 3), point(4, 3)]\n",
        "",
    );
    assert!(
        out.contains("terrain `mud` needs `cells` or `area`"),
        "{out}"
    );
    let out = errors("area = square(point(10, 10), 4)", "cells = [point(1, 1)]");
    assert!(out.contains("a measured map has no cells"), "{out}");
    let out = errors("area = square(point(10, 10), 4)", "area = 4");
    assert!(out.contains("expected an area"), "{out}");
}

#[test]
fn triggers_are_checked() {
    let out = errors(
        "where  = region.crypt\n    on     = \"enter\"",
        "where  = region.cryp\n    on     = \"enter\"",
    );
    assert!(out.contains("unknown region `cryp`"), "{out}");
    assert!(out.contains("did you mean `region.crypt`?"), "{out}");
    let out = errors("action = action.pick_up", "action = action.pick");
    assert!(out.contains("unknown action `pick`"), "{out}");
    let out = errors(
        "target = entity.uugh\n    remind = \"The",
        "target = entity.ugh\n    remind = \"The",
    );
    assert!(out.contains("unknown entity `ugh`"), "{out}");
    let out = errors(
        "on     = \"action\"\n    action = action.pick_up\n",
        "on     = \"action\"\n",
    );
    assert!(out.contains("trigger `idol` needs `action`"), "{out}");
    let out = errors(
        "on     = \"enter\"\n    remind",
        "on     = \"landed\"\n    remind",
    );
    assert!(out.contains("unknown `on`, `landed`"), "{out}");
    let out = errors("where  = circle(entity.uugh, 15)\n", "");
    assert!(out.contains("trigger `guard` needs `where`"), "{out}");
    let out = errors("where  = circle(entity.uugh, 15)", "where  = 15");
    assert!(out.contains("`where` must be a region or an area"), "{out}");
    let out = errors("repeat = \"each\"\n    stop   = true\n", "");
    assert!(out.contains("trigger `guard` does nothing"), "{out}");
    let out = errors("who    = each.SIDE != \"us\"", "who    = 3");
    assert!(out.contains("`who` must be true or false"), "{out}");
    let out = errors("target = trigger.entity", "target = trigger.nobody");
    assert!(out.contains("unknown name `nobody`"), "{out}");
    let out = errors(
        "remind = \"Spotted.\"",
        "remind = \"Spotted.\"\n    repeat = \"always\"",
    );
    assert!(out.contains("`repeat` must be"), "{out}");
}

#[test]
fn space_and_tokens_are_checked() {
    let out = system_errors("diagonals = [1, 2]", "diagonals = [0]");
    assert!(out.contains("whole numbers above 0"), "{out}");
    let out = system_errors("diagonals = [1, 2]", "diagonals = []");
    assert!(out.contains("whole numbers above 0"), "{out}");
    let out = system_errors("diagonals = [1, 2]", "diagonals = [1000001]");
    assert!(out.contains("may cost at most 1000000"), "{out}");
    let long = vec!["1"; 65].join(", ");
    let out = system_errors("diagonals = [1, 2]", &format!("diagonals = [{long}]"));
    assert!(out.contains("at most 64 numbers"), "{out}");
    // The most it allows loads.
    let big = vec!["1000000"; 64].join(", ");
    let text = SYSTEM.replace("diagonals = [1, 2]", &format!("diagonals = [{big}]"));
    assert!(load_sources(&[("s.charmrpg", &text), ("t.charmrpg", SCENARIO)], true).is_ok());
    let out = system_errors("sense \"dark\" {", "sense \"move\" {");
    assert!(out.contains("a sense cannot be called `move`"), "{out}");
    let out = system_errors("sense \"dark\" {", "sense \"sight\" {");
    assert!(
        out.contains("sense `sight` is defined more than once"),
        "{out}"
    );
    let out = system_errors("sees \"dark\" {", "sees \"smell\" {");
    assert!(out.contains("unknown sense `smell`"), "{out}");
    let out = system_errors("sees \"dark\" {", "sees \"sight\" {");
    assert!(out.contains("`sees \"sight\"` is here twice"), "{out}");
    let out = system_errors("appears \"heat\" {", "appears \"smell\" {");
    assert!(out.contains("unknown sense `smell`"), "{out}");
    let out = system_errors("stopped_by = \"sight\"", "stopped_by = \"smell\"");
    assert!(out.contains("unknown sense `smell`"), "{out}");
    let out = system_errors("stops   = [\"senses\"]", "stops   = [\"smell\"]");
    assert!(out.contains("unknown sense `smell`"), "{out}");
    let out = system_errors("size    = self.SIZE", "size    = \"big\"");
    assert!(out.contains("`size` needs numbers"), "{out}");
    let out = system_errors("height  = self.SIZE * 5", "height  = \"high\"");
    assert!(out.contains("`height` needs numbers"), "{out}");
    let out = system_errors("height  = self.SIZE * 5", "height  = self.NOTHING");
    assert!(out.contains("unknown attribute `NOTHING`"), "{out}");
    let out = system_errors("color   = \"#b5482c\"", "color   = \"red\"");
    assert!(out.contains("`red` is not a colour"), "{out}");
    let out = system_errors("crowds  = self.LIF > 0", "crowds  = self.LIF");
    assert!(out.contains("`crowds` must be true or false"), "{out}");
    let out = system_errors("crowds  = self.LIF > 0", "crowds  = self.NOTHING > 0");
    assert!(out.contains("unknown attribute `NOTHING`"), "{out}");
    let out = system_errors("scenery = false", "scenery = mover.SIDE == \"us\"");
    assert!(out.contains("unknown name `mover`"), "{out}");
    let out = system_errors("label   = \"Ug\"\n", "label   = \"Ug\"\n    shape   = 3\n");
    assert!(out.contains("unknown argument `shape`"), "{out}");
}

#[test]
fn at_and_facing_cannot_be_attributes() {
    let out = system_errors("attribute \"SIZE\" {", "attribute \"at\" {");
    assert!(out.contains("`at` is a built-in attribute"), "{out}");
}

fn repeated(block: &str, n: usize) -> String {
    block.repeat(n)
}

#[test]
fn a_map_keeps_to_its_limits() {
    let out = errors("  columns = 20\n", "  columns = 501\n");
    assert!(out.contains("at most 500 cells on a side"), "{out}");
    let out = errors("  width  = 100\n", "  width  = 1250.5\n");
    assert!(out.contains("at most 500 cells on a side"), "{out}");
    assert!(load(&SCENARIO.replace("  columns = 20\n", "  columns = 500\n")).is_ok());

    // Its cells are not listed past the limit, which a `rect` could make
    // more of than memory holds
    let huge = SCENARIO
        .replace("  columns = 20\n", "  columns = 4000000000\n")
        .replace("  rows    = 14\n", "  rows    = 4000000000\n")
        .replace(
            "cells = [point(3, 3), point(4, 3)]",
            "cells = [rect(point(0, 0), point(3999999999, 3999999999))]",
        );
    let out = load(&huge).unwrap_err();
    assert!(out.contains("at most 500 cells on a side"), "{out}");

    let wall = "wall {\n points = [point(0, 0), point(1, 0)]\n}\n";
    let out = errors(
        "  entry {\n    at = point(0, 0)",
        &format!("{}  entry {{\n    at = point(0, 0)", repeated(wall, 1999)),
    );
    assert!(out.contains("at most 2000 walls"), "{out}");

    let layers: String = (0..12).map(|i| format!("layer \"l{i}\" {{}}\n")).collect();
    let out = errors(
        "  entry {\n    at = point(0, 0)",
        &format!("{layers}  entry {{\n    at = point(0, 0)"),
    );
    assert!(out.contains("at most 16 layers"), "{out}");

    let mark = "mark {\n at = point(1, 1)\n text = \"x\"\n}\n";
    let out = errors(
        "    visible = false\n    above",
        &format!("{}    visible = false\n    above", repeated(mark, 499)),
    );
    assert!(out.contains("at most 500 marks"), "{out}");

    let sites = |n: usize| -> String {
        (0..n)
            .map(|i| {
                format!(
                    "site \"s{i}\" {{\n at = point({}, {})\n to = entity.outside\n}}\n",
                    i % 20,
                    i / 20
                )
            })
            .collect()
    };
    let out = errors(
        "  entry {\n    at = point(0, 0)",
        &format!("{}  entry {{\n    at = point(0, 0)", sites(201)),
    );
    assert!(out.contains("at most 200 sites"), "{out}");
    // The most it allows loads
    load(&SCENARIO.replace(
        "  entry {\n    at = point(0, 0)",
        &format!("{}  entry {{\n    at = point(0, 0)", sites(200)),
    ))
    .unwrap();

    let entities: String = (0..2000)
        .map(|i| format!("entity \"e{i}\" {{\n type = being\n location = cave\n}}\n"))
        .collect();
    let out = errors("scenario \"t\"", &format!("{entities}scenario \"t\""));
    assert!(out.contains("at most 2000 entities"), "{out}");

    let senses: String = (0..6).map(|i| format!("sense \"s{i}\" {{\n}}\n")).collect();
    let out = system_errors("sense \"heat\" {", &format!("{senses}sense \"heat\" {{"));
    assert!(out.contains("at most 8 senses"), "{out}");
}

#[test]
fn charming_fmt_lays_out_a_map() {
    let text = "map \"cave\" {\ntype=place\n  grid = \"hex\"\n  columns = 3\nlayer \"a\" {\nmark {\nat=point( 1,2 )\ntext = \"x\"\n}\n}\nwall {\npoints = [[1,2,3], [4,5,0]]\n  stops = [\"move\" ,\"senses\"]\n}\ntrigger \"t\" {\nwhere=region.x\non = \"enter\"\neffect \"p\" {\ntarget=trigger.entity\n}\n}\n}\n";
    let expected = "map \"cave\" {\n  type    = place\n  grid    = \"hex\"\n  columns = 3\n  layer \"a\" {\n    mark {\n      at   = point(1, 2)\n      text = \"x\"\n    }\n  }\n  wall {\n    points = [[1, 2, 3], [4, 5, 0]]\n    stops  = [\"move\", \"senses\"]\n  }\n  trigger \"t\" {\n    where = region.x\n    on    = \"enter\"\n    effect \"p\" {\n      target = trigger.entity\n    }\n  }\n}\n";
    assert_eq!(format(text), expected);
    assert_eq!(format(expected), expected);
    // The scenario and system here are already laid out, but for spacing
    // around comments, of which they have none.
    assert_eq!(format(&format(SCENARIO)), format(SCENARIO));
    assert!(load(&format(SCENARIO)).is_ok());
    assert!(
        load_sources(
            &[("s.charmrpg", &format(SYSTEM)), ("t.charmrpg", SCENARIO)],
            true
        )
        .is_ok(),
        "the new blocks still load"
    );
}

#[test]
fn a_map_can_live_in_its_own_file() {
    let dir = std::env::temp_dir().join(format!("charming-maps-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("maps")).unwrap();
    std::fs::write(dir.join("t.charmrpg"), "scenario \"t\" {}\n").unwrap();
    std::fs::write(dir.join("maps/cave.charmrpg"), "map \"cave\" {}\n").unwrap();
    std::fs::write(dir.join("maps/notes.txt"), "not a game file\n").unwrap();
    let mut found = charming_rpg_dsl::hcl_files(&dir).unwrap();
    found.sort();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(
        found,
        [dir.join("maps/cave.charmrpg"), dir.join("t.charmrpg")]
    );
}

#[test]
fn walking_is_checked() {
    let game = |effects: &str| {
        format!(
            r#"
system "s" {{
  name    = "S"
  version = "1"
}}
entity_type "place" {{
  is_map = true
}}
entity_type "being" {{
  attribute "MOVE" {{
    type    = number
    default = 0
  }}
  attribute "NAME" {{
    type    = string
    default = ""
  }}
}}
event "arrived" {{
  param "extra" {{}}
}}
event "there" {{}}
action "walk" {{
  label = "Walk"
  actor = being
  {effects}
}}
rule "there" {{
  on = there
  when = trigger.steps > 0 && trigger.stopped == "blocked"
}}
rule "step" {{
  on = engine.moved
  when = trigger.step > 0 && trigger.how == "walk" && trigger.to != trigger.from
}}
reaction "strike" {{
  actor = being
  on    = engine.moved
  label = "Strike?"
  when  = self != trigger.target
}}
entity "field" {{
  type = place
  name = "Field"
}}
entity "uugh" {{
  type     = being
  name     = "Uugh"
  location = field
}}
scenario "t" {{
  name   = "T"
  system = s
  player = uugh
}}
"#
        )
    };
    let errors = |effects: &str| {
        load_sources(&[("game.charmrpg", &game(effects))], true)
            .err()
            .map_or_else(String::new, |f| f.render())
    };
    let good = r#"
  effect "walk" {
    entity = self
    path   = [point(1, 1)]
    forced = false
    spends = self.MOVE
    cost   = each.distance + length(each.terrain)
    then   = there
    with   = [for e in contents(self.location) : e if e != self]
  }
  effect "face" {
    entity  = self
    degrees = 90
  }
  effect "stop_walk" {
    entity = self
  }
"#;
    assert_eq!(errors(good), "");
    let walk = |rest: &str| format!("effect \"walk\" {{\n entity = self\n path = []\n {rest}\n}}");
    assert!(errors(&walk("spends = self.NAME")).contains("needs a number attribute"));
    assert!(errors(&walk("forced = 1")).contains("`forced` must be true or false"));
    assert!(errors(&walk("cost = each.nothing")).contains("unknown name `nothing`"));
    assert!(errors(&walk("then = arrived")).contains("`extra` needs a default"));
    assert!(errors(&walk("then = nowhere")).contains("nowhere"));
    assert!(errors(&walk("with = 3")).contains("`with` must be a list of entities"));
    assert!(
        errors("effect \"walk\" {\n entity = self\n path = 3\n}")
            .contains("`path` must be a list of points")
    );
    assert!(
        errors("effect \"walk\" {\n entity = 3\n path = []\n}").contains("`walk` needs an entity")
    );
    assert!(
        errors("effect \"face\" {\n entity = self\n degrees = \"north\"\n}")
            .contains("`degrees` needs numbers")
    );
}

#[test]
fn a_walk_in_a_command_or_an_ask_sends_its_event() {
    // The event a walk's `then` names carries its steps, wherever the walk
    // is written.
    let walk = |kind: &str, name: &str, event: &str| {
        format!(
            r#"
{kind} "{name}" {{
  label = "{name}"
  for   = being
  effect "walk" {{
    entity = self
    path   = [point(1, 1)]
    then   = {event}
  }}
}}
event "{event}" {{}}
rule "{event}" {{
  on   = {event}
  when = trigger.steps > 0
}}
"#
        )
    };
    let game = format!(
        r#"
system "s" {{
  name    = "S"
  version = "1"
}}
entity_type "place" {{
  is_map = true
}}
entity_type "being" {{}}
entity "field" {{
  type = place
  name = "Field"
}}
entity "uugh" {{
  type     = being
  name     = "Uugh"
  location = field
}}
scenario "t" {{
  name   = "T"
  system = s
  player = uugh
}}
{}{}"#,
        walk("command", "shove", "shoved"),
        walk("ask", "stumble", "stumbled").replace(
            "  for   = being\n",
            "  for   = being\n  question = \"Stumble\"\n"
        ),
    );
    let errors = load_sources(&[("game.charmrpg", &game)], true)
        .err()
        .map_or_else(String::new, |f| f.render());
    assert_eq!(errors, "");
}

#[test]
fn moving_and_reading_a_map_are_checked() {
    let game = |action: &str| {
        format!(
            r#"
system "s" {{
  name    = "S"
  version = "1"
}}
entity_type "place" {{
  is_map = true
}}
entity_type "being" {{}}
action "a" {{
  label = "A"
  actor = being
  {action}
}}
entity "field" {{
  type = place
  name = "Field"
}}
entity "uugh" {{
  type     = being
  name     = "Uugh"
  location = field
}}
scenario "t" {{
  name   = "T"
  system = s
  player = uugh
}}
"#
        )
    };
    let errors = |action: &str| {
        load_sources(&[("game.charmrpg", &game(action))], true)
            .err()
            .map_or_else(String::new, |f| f.render())
    };
    let lets = |value: &str| format!("let {{\n x = {value}\n}}");
    assert_eq!(
        errors(
            r#"
  let {
    a = distance(self, point(1, 2)) + direction(self, self)
    b = adjacent(self, self) && line_clear(self, self) && can_see(self, self, "sight")
    c = length(terrain_at(self.position)) + length(regions_at(self))
    d = self.position.x + self.facing
    e = self.map
  }
  effect "move" {
    entity = self
    at     = point(1, 1)
  }
  effect "move" {
    entity = self
    to     = entity.field
    at     = self.position
  }
"#
        ),
        ""
    );
    assert!(errors("effect \"move\" {\n entity = self\n}").contains("needs `to`"));
    assert!(
        errors("effect \"move\" {\n entity = self\n at = 3\n}").contains("`at` must be a point")
    );
    assert!(errors(&lets("distance(self)")).contains("`distance` takes 2 arguments"));
    assert!(errors(&lets("terrain_at()")).contains("`terrain_at` takes 1 argument"));
    assert!(errors(&lets("can_see(self)")).contains("`can_see` takes 2 or 3 arguments"));
    assert!(errors(&lets("adjacent(1, self)")).contains("`adjacent` needs a point or an entity"));
    assert!(errors(&lets("can_see(self, self, \"smell\")")).contains("unknown sense `smell`"));
    assert!(errors("").is_empty(), "the game on its own has no mistakes");
}

#[test]
fn a_turn_event_needs_turns() {
    let text = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {
  is_map = true
}
entity_type "being" {}
rule "r" {
  on = engine.turn_started
}
entity "field" {
  type = place
  name = "Field"
}
entity "uugh" {
  type     = being
  name     = "Uugh"
  location = field
}
scenario "t" {
  name   = "T"
  system = s
  player = uugh
}
"#;
    let failure = load_sources(&[("game.charmrpg", text)], true)
        .err()
        .unwrap();
    assert!(failure.render().contains("has no turns"));
}

#[test]
fn inputs_from_a_client_are_checked() {
    let game = |input: &str, rest: &str| {
        format!(
            r#"
system "s" {{
  name    = "S"
  version = "1"
}}
entity_type "place" {{
  is_map = true
}}
entity_type "being" {{
  attribute "MOVE" {{
    type    = number
    default = 0
  }}
}}
action "a" {{
  label = "A"
  actor = being
  input "choice" {{
    {input}
  }}
  {rest}
}}
entity "field" {{
  type = place
  name = "Field"
}}
entity "uugh" {{
  type     = being
  name     = "Uugh"
  location = field
}}
scenario "t" {{
  name   = "T"
  system = s
  player = uugh
}}
"#
        )
    };
    let errors = |input: &str, rest: &str| {
        load_sources(&[("game.charmrpg", &game(input, rest))], true)
            .err()
            .map_or_else(String::new, |f| f.render())
    };
    let good = r#"
    path {
      limit   = self.MOVE
      cost    = each.distance
      through = false
    }
"#;
    let walking = "effect \"walk\" {\n entity = self\n path = input.choice\n}";
    assert_eq!(errors(good, walking), "");
    let defs = load_sources(&[("game.charmrpg", &game(good, walking))], true).unwrap();
    let action = &defs.actions[0];
    let Some(charming_rpg_dsl::model::Wants::Path(path)) =
        action.map_input().and_then(|i| i.wants.as_ref())
    else {
        panic!("no path");
    };
    let charming_rpg_dsl::model::EffectKind::Walk(walk) = &action.effects[0].kind else {
        panic!("no walk");
    };
    assert_eq!(walk.cost, path.cost, "a walk costs what its input says");
    assert_eq!(path.counts, None, "a distance unless it says");
    // A journey's cost is time, said so for a client to say it as time
    let timed = "path {\n cost = each.distance\n counts = \"time\"\n}";
    assert_eq!(errors(timed, walking), "");
    let defs = load_sources(&[("game.charmrpg", &game(timed, walking))], true).unwrap();
    let Some(charming_rpg_dsl::model::Wants::Path(path)) =
        defs.actions[0].map_input().and_then(|i| i.wants.as_ref())
    else {
        panic!("no path");
    };
    assert_eq!(path.counts.as_deref(), Some("time"));
    let said = errors("path {\n counts = \"hours\"\n}", "");
    assert!(said.contains("counts") && said.contains("time"), "{said}");

    let point = "point {\n from = self\n range = 10\n where = each == null\n}";
    assert_eq!(
        errors(
            point,
            "effect \"move\" {\n entity = self\n at = input.choice\n}"
        ),
        ""
    );
    let area = "area {\n shape = circle(each, 5)\n needs = \"sight\"\n}";
    assert_eq!(errors(area, ""), "");
    assert!(errors("path {\n limit = \"far\"\n}", "").contains("`limit` needs numbers"));
    assert!(errors("path {\n through = 1\n}", "").contains("`through` must be true or false"));
    assert!(errors("path {\n cost = each.far\n}", "").contains("unknown name `far`"));
    assert!(errors("path {\n nonsense = 1\n}", "").contains("nonsense"));
    assert!(errors("point {\n range = \"far\"\n}", "").contains("`range` needs numbers"));
    assert!(errors("point {\n where = 1\n}", "").contains("`where` must be true or false"));
    // An area asks a question of who it catches, `caught`, and nothing else
    // of each
    let asking = "area {\n shape = circle(each, 5)\n ask = length(caught) > 0 ? \"${join([for e in caught : e.name], \" and \")} would be caught.\" : \"\"\n}";
    assert_eq!(errors(asking, ""), "");
    assert!(
        errors("area {\n shape = circle(each, 5)\n ask = nonsense\n}", "")
            .contains("unknown name `nonsense`")
    );
    assert!(errors("area {\n from = self\n}", "").contains("needs `shape`"));
    assert!(errors("area {\n shape = 1\n}", "").contains("`shape` must be an area"));
    assert!(
        errors(
            "area {\n shape = circle(each, 1)\n needs = \"smell\"\n}",
            ""
        )
        .contains("`needs` must be")
    );
}

/// An area reads the inputs chosen before it, in its `shape`, `range`, `from`
/// and `ask`, and a point in its `from`, `range` and `where`, and none chosen
/// after it or itself (see Inputs from a client in docs/dsl/actions.md).
#[test]
fn an_area_or_a_point_reads_only_the_inputs_before_it() {
    let game = |before: &str, area: &str, after: &str| {
        format!(
            r#"
system "s" {{
  name    = "S"
  version = "1"
}}
entity_type "place" {{
  is_map = true
}}
entity_type "being" {{
  attribute "MOVE" {{
    type    = number
    default = 0
  }}
}}
action "a" {{
  label = "A"
  actor = being
  {before}
  input "where" {{
    {area}
  }}
  {after}
}}
entity "field" {{
  type = place
  name = "Field"
}}
entity "uugh" {{
  type     = being
  name     = "Uugh"
  location = field
}}
scenario "t" {{
  name   = "T"
  system = s
  player = uugh
}}
"#
        )
    };
    let errors = |before: &str, area: &str, after: &str| {
        load_sources(&[("game.charmrpg", &game(before, area, after))], true)
            .err()
            .map_or_else(String::new, |f| f.render())
    };
    let level = "input \"level\" {\n options = [4, 5]\n }";
    let grows = "area {\n shape = circle(each, 10 + (input.level - 4) * 5)\n range = 60 + input.level\n from = self\n ask = \"A ${input.level}th-level area. Go on?\"\n}";
    assert_eq!(errors(level, grows, ""), "");
    // Read before it is chosen, or by itself, is refused, and says so
    let said = errors("", grows, level);
    assert!(
        said.contains("input `where` reads `input.level`, which is chosen after it"),
        "{said}"
    );
    let itself = "area {\n shape = circle(each, input.where)\n}";
    let said = errors(level, itself, "");
    assert!(said.contains("input `where` reads itself"), "{said}");
    let said = errors(
        level,
        "area {\n shape = circle(each, input.nonsense)\n}",
        "",
    );
    assert!(said.contains("nonsense"), "{said}");
    // A point reads them too, in its `from`, `range` and `where`
    let point = "point {\n from = input.level > 4 ? self : null\n range = 5 * input.level\n where = each == null || input.level > 4\n}";
    assert_eq!(errors(level, point, ""), "");
    let said = errors("", point, level);
    assert!(
        said.contains("input `where` reads `input.level`, which is chosen after it"),
        "{said}"
    );
}

#[test]
fn a_map_panel_needs_a_map_and_only_a_map_panel_has_one() {
    let with = |panel: &str| {
        let text = format!(
            r#"
system "s" {{
  name    = "S"
  version = "1"
}}
entity_type "place" {{
  is_map = true
}}
entity_type "being" {{}}
{panel}
view "play" {{
  subject = viewer
  panels  = [c]
}}
view "character_sheet" {{
  subject = viewer
  panels  = [c]
}}
scenario "t" {{
  name   = "T"
  system = s
  player = uugh
}}
entity "uugh" {{
  type = being
  name = "Uugh"
}}
"#
        );
        load_sources(&[("game.charmrpg", &text)], true).map_err(|f| f.render())
    };
    assert!(with("panel \"c\" {\n  kind = \"map\"\n  map  = subject.map\n}").is_ok());
    let error = with("panel \"c\" {\n  kind = \"map\"\n}").err().unwrap();
    assert!(error.contains("a map panel needs `map`"), "{error}");
    let error = with("panel \"c\" {\n  kind = \"log\"\n  map  = subject.map\n}")
        .err()
        .unwrap();
    assert!(error.contains("only used by map panels"), "{error}");
}

#[test]
fn check_warns_of_triggers_which_may_not_do_what_was_meant() {
    let warned = |text: &str| {
        let game = load_sources(&[("s.charmrpg", SYSTEM), ("t.charmrpg", text)], true)
            .unwrap_or_else(|f| panic!("{}", f.render()));
        let warnings = charming_rpg_dsl::warnings(&game);
        let out: Vec<String> = warnings.iter().map(|w| w.message.clone()).collect();
        out.join("\n")
    };
    let auto = warned(SCENARIO);
    assert!(
        auto.contains("reminds the GM, and this scenario has `gm = \"auto\"`"),
        "{auto}"
    );
    let manual = warned(&SCENARIO.replace("player = uugh", "player = uugh\n  gm     = \"manual\""));
    assert!(!manual.contains("gm = \"auto\""), "{manual}");
    let dark = warned(&SCENARIO.replace("fog     = \"sight\"", "fog     = \"manual\""));
    assert!(dark.contains("needs `fog = \"sight\"`"), "{dark}");
}

#[test]
fn a_trigger_needs_a_map_with_positions() {
    let text = "
scenario \"t\" {
  name               = \"T\"
  version            = \"0.1.0\"
  system             = s
  min_system_version = \"0.1.0\"
  players            = []
  gm                 = \"auto\"
}

map \"nowhere\" {
  type = place
  name = \"Nowhere\"
  trigger \"t\" {
    on     = \"action\"
    action = action.pick_up
    remind = \"x\"
  }
}
";
    let out = load_sources(&[("s.charmrpg", SYSTEM), ("t.charmrpg", text)], true)
        .err()
        .map(|f| f.render())
        .unwrap_or_default();
    assert!(
        out.contains("a trigger needs a map with positions"),
        "{out}"
    );
}

#[test]
fn check_warns_of_reading_where_a_walker_is_after_its_walk() {
    // Effects after a `walk` run before its steps (see Walking in docs/dsl/maps.md).
    let warned = |after: &str| {
        let text = format!(
            "{SCENARIO}\nevent \"arrived\" {{}}\naction \"go\" {{\n  label = \"Go\"\n  actor = being\n  input \"route\" {{\n    path {{}}\n  }}\n  effect \"walk\" {{\n    entity = self\n    path   = input.route\n    spends = self.LIF\n    then   = arrived\n  }}\n{after}}}\n"
        );
        let game = load_sources(&[("s.charmrpg", SYSTEM), ("t.charmrpg", &text)], true)
            .unwrap_or_else(|f| panic!("{}", f.render()));
        let out: Vec<String> = charming_rpg_dsl::warnings(&game)
            .iter()
            .map(|w| w.message.clone())
            .collect();
        out.join("\n")
    };
    let position = warned(
        "  effect \"set\" {\n    attribute = self.SIDE\n    value     = self.position == null ? \"lost\" : \"found\"\n  }\n",
    );
    assert!(
        position.contains("this reads `position` of what walks, and comes after a `walk`"),
        "{position}"
    );
    let spent =
        warned("  effect \"set\" {\n    attribute = self.SIZE\n    value     = self.LIF\n  }\n");
    assert!(spent.contains("this reads what the walk spends"), "{spent}");
    let other = warned("  effect \"set\" {\n    attribute = self.SIZE\n    value     = 2\n  }\n");
    assert!(!other.contains("comes after a `walk`"), "{other}");
}

/// A region is a reference, `region.<name>`, held to the regions the maps
/// declare, and never equal to text (see Regions as references in
/// MVP36.md).
#[test]
fn a_region_is_a_reference_to_one_a_map_declares() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let system = root.join("systems/Kinetic Campus");
    let scenario = root.join("scenarios/campus_dash");
    assert!(charming_rpg_dsl::load_game(&system, &scenario).is_ok());
    let rules = std::fs::read_to_string(system.join("rules.charmrpg")).unwrap();
    let check = |rules: &str| {
        let dir = tempfile_dir("regions");
        for f in std::fs::read_dir(&system).unwrap() {
            let f = f.unwrap().path();
            if f.is_file() {
                std::fs::copy(&f, dir.join(f.file_name().unwrap())).unwrap();
            }
        }
        std::fs::write(dir.join("rules.charmrpg"), rules).unwrap();
        let out = match charming_rpg_dsl::load_game(&dir, &scenario) {
            Ok(_) => String::new(),
            Err(f) => f.render(),
        };
        let _ = std::fs::remove_dir_all(&dir);
        out
    };
    let misspelt = check(&rules.replace("region.finish", "region.finsh"));
    assert!(misspelt.contains("unknown region `finsh`"), "{misspelt}");
    assert!(
        misspelt.contains("did you mean `region.finish`?"),
        "{misspelt}"
    );
    let text = check(&rules.replace("region.finish", "\"finish\""));
    assert!(
        text.contains("this compares a region with text, which are never equal"),
        "{text}"
    );
}

fn tempfile_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("charming-maps-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// What a map's geometry is, without where it was written.
fn bare(mut def: MapDef) -> MapDef {
    def.span = None;
    def.layers.clear();
    def.triggers.clear();
    for e in &mut def.entries {
        e.span = None;
    }
    for w in &mut def.walls {
        w.span = None;
    }
    for t in &mut def.terrain {
        t.span = None;
    }
    for r in &mut def.regions {
        r.span = None;
    }
    for s in &mut def.sites {
        s.span = None;
    }
    def
}

/// A map written back as the language writes it loads as the same map:
/// its grid, light, fog, entries, walls, terrain, regions and sites, on a square
/// map and a hex one (see Exporting a map in docs/engine/maps.md).
#[test]
fn a_map_written_back_loads_the_same() {
    let scenario = r##"
map "yard" {
  type    = place
  grid    = "square"
  columns = 12
  rows    = 10
  scale   = 5
  ambient = 1
  fog     = "sight"
  entry {
    from = cave
    at   = point(2, 3)
  }
  wall {
    points = [point(0, 0), point(4, 0), point(4, 2)]
    stops  = ["move"]
  }
  terrain "mud" {
    label = "Mud \"deep\""
    color = "#4f5d3a"
    cells = [point(1, 1), point(2, 1)]
  }
  region "pit" {
    label   = "The pit"
    area    = circle(point(6, 6), 10)
    visible = false
  }
  region "lane" {
    area = line(point(0, 9), point(11, 9), 5)
  }
  region "porch" {
    area = square(point(4, 4), 15, point(2, 4))
  }
  site "den" {
    at      = point(3, 3)
    to      = entity.cave
    icon    = "cave"
    label   = "The den"
    note    = "Where the wolves sleep"
    found   = true
    visible = false
  }
  site "hut" {
    at = point(5, 5)
    to = entity.cave
  }
}
map "cave" {
  type        = place
  grid        = "hex"
  columns     = 6
  rows        = 6
  scale       = 5
  orientation = "pointy"
  wall {
    points = [[1, 1, 0], [1, 1, 1]]
  }
}
entity "ug" {
  type     = being
  location = yard
  at       = point(1, 1)
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = ug
}
"##;
    let game = load(scenario).unwrap();
    let [yard, cave] = ["yard", "cave"].map(|k| map(&game, k));
    let written = format!(
        "{}{}entity \"ug\" {{\n  type     = being\n  location = yard\n  at       = point(1, 1)\n}}\nscenario \"sc\" {{\n  name   = \"Sc\"\n  system = s\n  player = ug\n}}\n",
        charming_rpg_dsl::map_hcl::map_block("yard", "place", None, &yard),
        charming_rpg_dsl::map_hcl::map_block("cave", "place", None, &cave),
    );
    assert_eq!(
        format(&written),
        written,
        "it is written as charming-rpg fmt writes"
    );
    let again = load(&written).unwrap_or_else(|e| panic!("{e}\n{written}"));
    assert_eq!(bare(map(&again, "yard")), bare(yard), "{written}");
    assert_eq!(bare(map(&again, "cave")), bare(cave), "{written}");
}

/// A scenario with a door on a map, the wall of which is `wall`.
fn door_on_wall(wall: &str, door: &str) -> Vec<String> {
    let text = format!(
        r##"
system "s" {{
  name    = "S"
  version = "1"
}}
entity_type "place" {{
  is_map = true
}}
entity_type "hero" {{}}
entity_type "door" {{
  barrier {{
    stops = ["move", "senses"]
  }}
}}
scenario "sc" {{
  name   = "Sc"
  system = s
  player = ann
}}
map "hall" {{
  type    = place
  name    = "Hall"
  grid    = "square"
  columns = 12
  rows    = 15
  scale   = 5

  wall {{
    points = {wall}
  }}
}}
entity "ann" {{
  type = hero
}}
entity "front_door" {{
  type     = door
  location = hall
  at       = {door}
}}
"##
    );
    let game = load_sources(&[("game.charmrpg", &text)], true).unwrap();
    charming_rpg_dsl::warnings(&game)
        .into_iter()
        .map(|d| d.message)
        .collect()
}

/// A wall under a door blocks it even when it is open, so it is warned of
/// (see Maps in docs/dsl/maps.md); a gap in the wall is not.
#[test]
fn a_barrier_along_a_wall_of_its_map_is_warned_of() {
    let on = door_on_wall(
        "[point(0, 12), point(12, 12)]",
        "[point(9, 12), point(10, 12)]",
    );
    assert!(
        on.iter().any(|w| w.contains(
            "`entity.front_door`'s barrier lies on a wall of `map.hall` from (9, 12) to (10, 12)"
        )),
        "{on:?}"
    );
    // The wall stops short of the door, or crosses it: neither lies along it
    for wall in [
        "[point(0, 12), point(9, 12)]",
        "[point(9, 10), point(9, 14)]",
        "[point(0, 11), point(12, 11)]",
    ] {
        let off = door_on_wall(wall, "[point(9, 12), point(10, 12)]");
        assert!(
            !off.iter().any(|w| w.contains("barrier")),
            "{wall}: {off:?}"
        );
    }
    // Only part of the door, and a wall which is drawn backwards
    let part = door_on_wall(
        "[point(12, 12), point(9, 12), point(9, 5)]",
        "[point(8, 12), point(10, 12)]",
    );
    assert!(
        part.iter().any(|w| w.contains("from (9, 12) to (10, 12)")),
        "{part:?}"
    );
}

/// A scenario with a square map, 12 by 10, with `cells` on terrain and a
/// region.
fn with_cells(cells: &str) -> String {
    format!(
        r##"
map "yard" {{
  type    = place
  grid    = "square"
  columns = 12
  rows    = 10
  scale   = 5
  terrain "mud" {{
    cells = {cells}
  }}
  region "pit" {{
    cells = {cells}
  }}
}}
entity "ug" {{
  type = being
}}
scenario "sc" {{
  name   = "Sc"
  system = s
  player = ug
}}
"##
    )
}

/// `cells` takes `rect(from, to)` as well as points: every cell between the
/// corners, once, in order, for terrain and regions alike (a ground's is read the same, see tilesets.rs).
#[test]
fn cells_take_a_rect_for_each_rectangle() {
    let game = load(&with_cells(
        "[rect(point(0, 0), point(1, 2)), point(1, 1), point(5, 5), rect(point(7, 4), point(6, 4))]",
    ))
    .unwrap();
    let yard = map(&game, "yard");
    let expect: Vec<Point> = [
        (0, 0),
        (1, 0),
        (0, 1),
        (1, 1),
        (0, 2),
        (1, 2),
        (5, 5),
        (6, 4),
        (7, 4),
    ]
    .iter()
    .map(|(x, y)| Point::whole(*x, *y).unwrap())
    .collect();
    assert_eq!(yard.terrain[0].covers, Coverage::Cells(expect.clone()));
    assert_eq!(yard.regions[0].covers, Coverage::Cells(expect));
}

#[test]
fn a_rect_is_held_to_the_map_and_to_whole_cells() {
    let out = load(&with_cells("[rect(point(0, 0), point(12, 2))]")).unwrap_err();
    assert!(
        out.contains("the corner (12, 2) of this `rect` is not on this map"),
        "{out}"
    );
    let out = load(&with_cells("[rect(point(0, 0), point(1.5, 2))]")).unwrap_err();
    assert!(
        out.contains("not on this map") || out.contains("whole cells"),
        "{out}"
    );
    let out = load(&with_cells("[rect(point(0, 0))]")).unwrap_err();
    assert!(out.contains("`rect` of two corners"), "{out}");
    let out = load(&with_cells("[rect(point(0, 0), 3)]")).unwrap_err();
    assert!(out.contains("`rect` of two corners"), "{out}");
    // Every mistake is reported, not the first
    let out = load(&with_cells(
        "[rect(point(0, 0), point(12, 2)), point(40, 40), 3]",
    ))
    .unwrap_err();
    assert!(
        out.contains("(12, 2)") && out.contains("expected a point or a `rect`"),
        "{out}"
    );
}

/// A map written back says its cells in rectangles where it can, and loads
/// the same (see Exporting a map in docs/engine/maps.md).
#[test]
fn cells_are_written_back_as_rects() {
    let game = load(&with_cells(
        "[rect(point(0, 0), point(1, 4)), point(3, 3), point(4, 3), point(9, 9), rect(point(6, 0), point(7, 0))]",
    ))
    .unwrap();
    let yard = map(&game, "yard");
    let block = charming_rpg_dsl::map_hcl::map_block("yard", "place", None, &yard);
    let written = format!(
        "{block}entity \"ug\" {{\n  type = being\n}}\nscenario \"sc\" {{\n  name   = \"Sc\"\n  system = s\n  player = ug\n}}\n"
    );
    assert!(
        written.contains(
            "cells = [rect(point(0, 0), point(1, 4)), rect(point(6, 0), point(7, 0)), rect(point(3, 3), point(4, 3)), point(9, 9)]"
        ),
        "{written}"
    );
    assert_eq!(format(&written), written);
    let again = load(&written).unwrap_or_else(|e| panic!("{e}\n{written}"));
    let again = map(&again, "yard");
    let mut a = yard.terrain[0].covers.clone();
    let mut b = again.terrain[0].covers.clone();
    for c in [&mut a, &mut b] {
        if let Coverage::Cells(v) = c {
            v.sort();
        }
    }
    assert_eq!(a, b);
}

/// A scenario with a hall and the triggers `triggers`, its warnings.
fn trigger_warnings(triggers: &str) -> Vec<String> {
    let text = format!(
        r##"
system "s" {{
  name    = "S"
  version = "1"
}}
entity_type "place" {{
  is_map = true
}}
entity_type "hero" {{}}
event "sprung" {{}}
scenario "sc" {{
  name   = "Sc"
  system = s
  player = ann
}}
map "hall" {{
  type    = place
  name    = "Hall"
  grid    = "square"
  columns = 12
  rows    = 15
  scale   = 5

  region "pit" {{
    cells = [point(2, 2)]
  }}

  region "same_pit" {{
    cells = [point(2, 2)]
  }}
{triggers}
}}
entity "ann" {{
  type = hero
}}
"##
    );
    let game = load_sources(&[("game.charmrpg", &text)], true).unwrap();
    charming_rpg_dsl::warnings(&game)
        .into_iter()
        .map(|d| d.message)
        .collect()
}

/// Two triggers which do the same on the same cells fire twice, as a trap
/// taken out and made again in a design's maps may leave: warned of, but
/// not two which differ in what they do, when they fire or where.
#[test]
fn two_triggers_doing_the_same_on_the_same_cells_are_warned_of() {
    let one = |name: &str, region: &str, on: &str, note: &str| {
        format!(
            "  trigger \"{name}\" {{\n    where  = region.{region}\n    on     = \"{on}\"\n    remind = \"{note}\"\n  }}\n"
        )
    };
    let same = format!(
        "{}{}",
        one("pit_trap", "pit", "enter", "A pit"),
        one("note_1", "same_pit", "enter", "A pit")
    );
    let warned = trigger_warnings(&same);
    assert!(
        warned.iter().any(|w| w.contains(
            "trigger `note_1` on `map.hall` does the same as `pit_trap`, on the same cells"
        )),
        "{warned:?}"
    );
    // One which does something is the same whatever its note says, as a
    // trap made again with no note beside the one which had one
    let doing = |name: &str, note: &str| {
        format!(
            "  trigger \"{name}\" {{\n    where  = region.pit\n    on     = \"enter\"\n    remind = \"{note}\"\n\n    effect \"emit\" {{\n      event = sprung\n    }}\n  }}\n"
        )
    };
    let warned = trigger_warnings(&(doing("pit_trap", "Mind the pit") + &doing("note_3", "")));
    assert!(
        warned
            .iter()
            .any(|w| w.contains("trigger `note_3` on `map.hall` does the same as `pit_trap`")),
        "{warned:?}"
    );
    for differ in [
        one("a", "pit", "enter", "A pit") + &one("b", "pit", "leave", "A pit"),
        one("a", "pit", "enter", "A pit") + &one("b", "pit", "enter", "A hole"),
    ] {
        let warned = trigger_warnings(&differ);
        assert!(
            !warned.iter().any(|w| w.contains("does the same")),
            "{warned:?}"
        );
    }
}

/// A region with sites on it, and the maps they lead to (see Sites in
/// DSL.md).
fn sites_game(sites: &str, town: &str) -> String {
    format!(
        r#"
map "fens" {{
  type    = place
  name    = "The Fens"
  grid    = "hex"
  orientation = "flat"
  columns = 10
  rows    = 10
  scale   = 3
  {sites}
}}
map "town" {{
  type    = place
  name    = "Millford"
  grid    = "square"
  columns = 5
  rows    = 5
  scale   = 5
  {town}
}}
map "inn" {{
  type = place
  name = "The Inn"
}}
entity "ug" {{
  type     = being
  location = fens
  at       = point(1, 1)
}}
entity "rock" {{
  type     = being
  location = fens
  at       = point(2, 1)
}}
scenario "sc" {{
  name   = "Sc"
  system = s
  player = ug
}}
"#
    )
}

#[test]
fn a_site_is_read() {
    let text = sites_game(
        r#"site "millford" {
    at    = point(4, 3)
    to    = entity.town
    icon  = "town"
    found = true
  }
  site "inn" {
    at      = point(5, 5)
    to      = entity.inn
    label   = "The Inn"
    visible = false
  }"#,
        "entry {\n from = entity.fens\n at = point(1, 1)\n }",
    );
    let game = load(&text).unwrap_or_else(|e| panic!("{e}"));
    let fens = map(&game, "fens");
    let [town, inn] = [&fens.sites[0], &fens.sites[1]];
    assert_eq!(
        (
            town.name.as_str(),
            town.at,
            town.to.as_str(),
            town.icon.as_str()
        ),
        (
            "millford",
            Point::new(Decimal::from_int(4).unwrap(), Decimal::from_int(3).unwrap()),
            "town",
            "town"
        )
    );
    assert!(town.found && town.visible && town.label.is_none());
    // A pin, not found, and hidden.
    assert_eq!(inn.icon, "pin");
    assert_eq!(inn.label.as_deref(), Some("The Inn"));
    assert!(!inn.found && !inn.visible);
    // A grid-less map may be gone to, and has no `entry` to warn of.
    let warnings = charming_rpg_dsl::warnings(&game);
    assert!(
        !warnings.iter().any(|w| w.message.contains("site")),
        "{warnings:?}"
    );
}

#[test]
fn check_refuses_a_site_it_cannot_follow() {
    let errors = |sites: &str| {
        load(&sites_game(sites, ""))
            .err()
            .unwrap_or_else(|| panic!("loaded: {sites}"))
    };
    assert!(
        errors("site \"a\" {\n at = point(1, 1)\n to = entity.rock\n }")
            .contains("site `a` leads to `rock`, which is not a map")
    );
    assert!(
        errors("site \"a\" {\n at = point(1, 1)\n to = entity.fens\n }")
            .contains("site `a` leads to its own map, `fens`")
    );
    assert!(
        errors("site \"a\" {\n at = point(1, 1)\n to = entity.town\n icon = \"castle\"\n }")
            .contains("castle")
    );
    let off = errors("site \"a\" {\n at = point(30, 1)\n to = entity.town\n }");
    assert!(off.contains("(30, 1)"), "{off}");
    assert!(
        errors("site \"a\" {\n at = point(1, 1)\n to = entity.town\n }\n site \"b\" {\n at = point(1, 1)\n to = entity.inn\n }")
            .contains("site `b` is on the same cell as site `a`")
    );
    assert!(errors("site \"a\" {\n to = entity.town\n }").contains("needs `at`"));
    assert!(errors("site \"a\" {\n at = point(1, 1)\n }").contains("needs `to`"));
    assert!(
        errors("site \"a\" {\n at = point(1, 1)\n to = entity.town\n }\n site \"a\" {\n at = point(2, 2)\n to = entity.inn\n }")
            .contains("site")
    );
}

#[test]
fn check_warns_of_a_site_leading_to_a_map_with_no_entry() {
    let game = load(&sites_game(
        "site \"a\" {\n at = point(1, 1)\n to = entity.town\n }",
        "",
    ))
    .unwrap();
    let warnings: Vec<String> = charming_rpg_dsl::warnings(&game)
        .iter()
        .map(|w| w.message.clone())
        .collect();
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("site `a` leads to `town`, which has no `entry`")),
        "{warnings:?}"
    );
}

const LARGER: &str = r#"diagonals = [1, 2]
    larger "foot" {
      of    = 12
      units = "feet"
    }
    larger "mile" {
      of = 5280
    }"#;

fn inches() -> charming_rpg_dsl::model::SpaceWords {
    let text = SYSTEM
        .replace(
            "unit      = \"foot\"",
            "unit      = \"inch\"\n    units = \"inches\"",
        )
        .replace("diagonals = [1, 2]", LARGER);
    let game = load_sources(&[("s.charmrpg", &text), ("t.charmrpg", SCENARIO)], true).unwrap();
    game.system.space.unwrap().words()
}

#[test]
fn larger_units_of_space_load_smallest_first_with_plurals() {
    let words = inches();
    let names: Vec<_> = words
        .larger
        .iter()
        .map(|l| (l.name.as_str(), l.units.as_str(), l.of))
        .collect();
    assert_eq!(names, [("foot", "feet", 12), ("mile", "miles", 5280)]);
}

#[test]
fn a_distance_is_said_in_the_two_largest_units_which_are_not_nought() {
    let words = inches();
    let said = |t: &str| words.said(number(t));
    assert_eq!(said("1"), "1 inch");
    assert_eq!(said("0"), "0 inches");
    assert_eq!(said("12"), "1 foot");
    assert_eq!(said("18"), "1 foot and 6 inches");
    assert_eq!(said("63360"), "1 mile");
    assert_eq!(said("190080"), "3 miles");
    assert_eq!(said("63361"), "1 mile and 1 inch");
    assert_eq!(said("63372"), "1 mile and 1 foot");
    assert_eq!(
        said("63373"),
        "1 mile and 1 foot",
        "the two largest, no more"
    );
    assert_eq!(
        said("7.5"),
        "7.5 inches",
        "a fraction is said in the unit alone"
    );
    assert_eq!(said("1.000"), "1 inch");
}

#[test]
fn a_game_with_no_larger_units_says_its_unit_alone() {
    let game = load(SCENARIO).unwrap();
    let words = game.system.space.unwrap().words();
    assert_eq!(words.said(number("15840")), "15840 foots");
    assert_eq!(words.said(number("1")), "1 foot");
}

#[test]
fn a_larger_unit_of_space_needs_a_new_name_and_an_of_of_two_or_more() {
    let with = |block: &str| {
        system_errors(
            "diagonals = [1, 2]",
            &format!("diagonals = [1, 2]\n    {block}"),
        )
    };
    let out = with("larger \"mile\" {\n      of = 1\n    }");
    assert!(out.contains("`of` must be 2 or more"), "{out}");
    let out = with("larger \"mile\" {\n    }");
    assert!(out.contains("larger unit `mile` needs `of`"), "{out}");
    let out = with("larger \"foot\" {\n      of = 12\n    }");
    assert!(
        out.contains("larger unit `foot` is already a unit"),
        "{out}"
    );
    let out = with(
        "larger \"mile\" {\n      of = 5280\n    }\n    larger \"mile\" {\n      of = 2\n    }",
    );
    assert!(
        out.contains("larger unit `mile` is already a unit"),
        "{out}"
    );
}
