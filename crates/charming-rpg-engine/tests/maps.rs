//! Every entity is on a map, held, or on the Off Map (see Maps in docs/engine/maps.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::{Area, Point};
use charming_rpg_engine::Outcome;
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::{Location, Value, World};

mod support;
use support::{act, id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {
  is_map = true
  attribute "EXITS" {
    type    = list(place)
    default = []
  }
}
entity_type "pack" {
  container "inside" {
    holds = thing
  }
}
entity_type "thing" {}
entity_type "being" {
  slot "hand" {
    holds = thing
  }
  attribute "HOME" {
    type    = place
    default = null
  }
}
action "drop_stone" {
  label = "Drop it"
  actor = being
  when  = entity.stone.location != null
  effect "move" {
    entity = entity.stone
    to     = off_map
  }
}
action "move_the_cave" {
  label = "Move the cave"
  actor = being
  effect "move" {
    entity = entity.cave
    to     = entity.field
  }
}
action "look" {
  label = "Look"
  actor = being
  when  = entity.stone.location == null
  effect "move" {
    entity = entity.stone
    to     = entity.cave
  }
}
entity "cave" {
  type  = place
  name  = "Cave"
  EXITS = [field]
}
entity "field" {
  type = place
  name = "Field"
}
entity "uugh" {
  type     = being
  name     = "Uugh"
  location = cave
}
entity "stone" {
  type     = thing
  name     = "Stone"
  location = cave
}
scenario "t" {
  name   = "T"
  system = "s"
  player = uugh
}
"#;

#[test]
fn what_is_directly_in_a_map_is_on_it_and_a_map_is_in_nothing() {
    let g = world(GAME, 1);
    let cave = id(&g, "cave");
    let stone = g.world().entity(id(&g, "stone")).unwrap();
    assert_eq!(
        stone.location,
        Some(Location::Map {
            map: cave,
            at: None
        })
    );
    assert!(g.world().entity(cave).unwrap().location.is_none());
    assert_eq!(g.whereabouts(id(&g, "stone")), "Cave");
}

#[test]
fn off_map_takes_something_out_of_play_and_it_can_come_back() {
    let mut g = world(GAME, 1);
    let stone = id(&g, "stone");
    act(&mut g, "drop_stone");
    assert!(g.world().entity(stone).unwrap().location.is_none());
    assert_eq!(g.whereabouts(stone), "nowhere");
    assert!(
        g.timeline()
            .unwrap()
            .iter()
            .any(|e| matches!(e.kind, EntryKind::Moved { to: None, .. }))
    );
    act(&mut g, "look");
    assert!(g.world().entity(stone).unwrap().location.is_some());
}

#[test]
fn a_map_cannot_be_moved() {
    let mut g = world(GAME, 1);
    let outcome = act(&mut g, "move_the_cave");
    assert!(matches!(outcome, Outcome::Halted { .. }), "{outcome:?}");
    assert!(g.world().entity(id(&g, "cave")).unwrap().location.is_none());
}

#[test]
fn a_map_placed_on_a_map_is_an_error_from_the_checks() {
    let text = GAME.replace(
        "  name  = \"Cave\"\n",
        "  name  = \"Cave\"\n  location = field\n",
    );
    let failure = charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true).unwrap_err();
    assert!(
        failure.render().contains("a map on a map"),
        "{}",
        failure.render()
    );
}

const MAPPED: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {
  is_map = true
}
entity_type "being" {
  attribute "HOME" {
    type    = point
    default = null
  }
  derived "ROUND_ME" {
    value = circle(self, 5)
  }
}
entity_type "thing" {}
map "cave" {
  type    = place
  grid    = "square"
  columns = 20
  rows    = 14
  scale   = 5
  wall {
    points = [point(4, 2), point(9, 2)]
  }
}
map "outside" {
  type = place
}
entity "uugh" {
  type     = being
  location = cave
  at       = point(2, 7)
  facing   = 90
}
entity "rabbit" {
  type     = being
  location = cave
}
scenario "t" {
  name   = "T"
  system = "s"
  player = uugh
}
"#;

#[test]
fn a_world_holds_its_own_copy_of_each_map_with_a_grid() {
    let g = world(MAPPED, 1);
    let cave = id(&g, "cave");
    assert_eq!(g.world().maps.len(), 1, "`none` maps store nothing");
    let map = &g.world().maps[&cave];
    assert_eq!(map.def.walls.len(), 1);
    assert_eq!(map.version, 0);
    assert!(map.fog.seen.is_empty());
    assert!(map.spent.is_empty());
    assert!(!g.world().maps.contains_key(&id(&g, "outside")));
}

#[test]
fn a_position_in_a_scenario_is_kept_and_read_through_what_holds_it() {
    let g = world(MAPPED, 1);
    let uugh = g.world().entity(id(&g, "uugh")).unwrap();
    let placement = uugh.location.as_ref().unwrap().placement().unwrap();
    assert_eq!(placement.at, Point::whole(2, 7).unwrap());
    assert_eq!(placement.facing, 90);
    assert_eq!(g.whereabouts(id(&g, "uugh")), "cave");
    let rabbit = g.world().entity(id(&g, "rabbit")).unwrap();
    assert_eq!(
        rabbit.location,
        Some(Location::Map {
            map: id(&g, "cave"),
            at: None
        }),
        "on the map, and not placed"
    );
    assert_eq!(
        g.world().position(id(&g, "uugh")),
        Point::whole(2, 7),
        "where it stands"
    );
    assert_eq!(g.world().position(id(&g, "rabbit")), None);
    assert_eq!(
        g.attribute(id(&g, "uugh"), "ROUND_ME").unwrap(),
        Value::Area(Area::Circle {
            centre: Point::whole(2, 7).unwrap(),
            radius: Decimal::from_int(5).unwrap(),
        })
    );
}

#[test]
fn a_world_with_maps_survives_being_stored_as_json() {
    let g = world(MAPPED, 1);
    let text = serde_json::to_string(g.world()).unwrap();
    let read: World = serde_json::from_str(&text).unwrap();
    assert_eq!(&read, g.world());
}

#[test]
fn a_map_can_hold_fog_for_several_senses() {
    let g = world(MAPPED, 1);
    let cave = id(&g, "cave");
    let mut map = g.world().maps[&cave].clone();
    for sense in ["sight", "heat"] {
        map.fog
            .seen
            .entry("us".to_string())
            .or_default()
            .entry(sense.to_string())
            .or_default()
            .push((3, 2));
    }
    let text = serde_json::to_string(&map).unwrap();
    let read: charming_rpg_engine::maps::Map = serde_json::from_str(&text).unwrap();
    assert_eq!(read, map);
    assert_eq!(read.fog.seen["us"].len(), 2);
}
