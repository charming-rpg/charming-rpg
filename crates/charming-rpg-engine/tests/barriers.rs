//! Doors, what tokens stop, regions, and the GM changing a map (see Doors are
//! entities, Regions and Edits of a map in docs/engine/maps.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::{Point, WallLine};
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::{Edit, EntityId, Input, MapSettings, NewBarrier, NewWall, Value};
use charming_rpg_engine::{Game, Outcome, Viewer};

mod support;
use support::{id, p, world};

const GAME: &str = r##"
system "s" {
  name    = "S"
  version = "0.1.0"
  space {
    unit  = "foot"
    units = "feet"
  }
}

entity_type "place" {
  is_map = true
}

entity_type "being" {
  attribute "ENTERED" {
    type    = number
    default = 0
  }
  attribute "LEFT" {
    type    = number
    default = 0
  }
  attribute "WHERE" {
    type    = region
    default = null
  }
}

entity_type "door" {
  attribute "OPEN" {
    type    = bool
    default = false
    label   = "Open"
  }
  attribute "LOCK_DC" {
    type    = number
    default = 10
    label   = "Lock DC"
  }
  attribute "KEYS" {
    type    = list(door)
    default = []
    label   = "Its keys"
  }
  barrier {
    stops = self.OPEN ? [] : ["move", "senses"]
  }
}

entity_type "secret_door" {
  extends = door
  visible = false
}

entity_type "pillar" {
  token {
    stops = ["senses"]
  }
}

entity_type "boulder" {
  token {
    stops = ["move"]
  }
}

action "walk" {
  label = "Walk"
  actor = being
  when  = self.position != null
  input "route" {
    path {
      limit = 100
    }
  }
  effect "walk" {
    entity = self
    path   = input.route
  }
}

action "open" {
  label = "Open ${input.target.name}"
  actor = being
  input "target" {
    select {
      from  = door
      where = !each.OPEN
    }
  }
  effect "set" {
    attribute = input.target.OPEN
    value     = true
  }
}

rule "noted_in" {
  applies_to = being
  on         = engine.entered
  effect "change" {
    attribute = self.ENTERED
    by        = 1
  }
  effect "set" {
    attribute = self.WHERE
    value     = trigger.region
  }
}

rule "noted_out" {
  applies_to = being
  on         = engine.left
  effect "change" {
    attribute = self.LEFT
    by        = 1
  }
}

scenario "t" {
  name   = "T"
  system = s
  player = red
}

map "cave" {
  type    = place
  name    = "Cave"
  grid    = "square"
  columns = 8
  rows    = 3
  scale   = 5
  wall {
    points = [point(3, 0), point(3, 1)]
  }
  wall {
    points = [point(3, 2), point(3, 3)]
  }
  region "crypt" {
    cells = [point(1, 1), point(2, 1)]
  }
}

map "attic" {
  type = place
  name = "Attic"
}

entity "gate" {
  type     = door
  name     = "Gate"
  location = cave
  at       = [point(3, 1), point(3, 2)]
}

entity "red" {
  type     = being
  name     = "Red"
  location = cave
  at       = point(0, 1)
}

entity "stone" {
  type = being
  name = "Stone"
}
"##;

fn walk(g: &mut Game<MemoryStorage>, route: Vec<Point>) -> Outcome {
    let input = Input::Path {
        path: route,
        version: None,
    };
    let inputs = BTreeMap::from([("route".to_string(), input)]);
    g.submit("walk", &inputs).unwrap()
}

fn reachable(g: &Game<MemoryStorage>, who: EntityId, viewer: Viewer) -> Vec<Point> {
    let reach = g.reach(who, "walk", viewer).unwrap().unwrap();
    reach.cells.keys().copied().collect()
}

#[test]
fn a_closed_door_stops_a_walk_and_an_open_one_does_not() {
    let mut g = world(GAME, 1);
    let red = id(&g, "red");
    let gate = id(&g, "gate");
    let viewer = Viewer::player(Some(red));
    assert!(!reachable(&g, red, viewer).contains(&p(4, 1)));
    let model = g.map_for(g.world().map_of(g.definition(), red).unwrap(), viewer);
    let model = model.unwrap().unwrap();
    assert_eq!(model.barriers.len(), 1);
    assert_eq!(model.barriers[0].stops, ["move", "senses"]);
    assert!(model.tokens.iter().all(|t| t.id != gate));

    // A closed door is met as a wall is.
    walk(&mut g, vec![p(1, 1), p(2, 1), p(3, 1)]);
    assert_eq!(g.world().position(red), Some(p(2, 1)));

    let option = g
        .actions()
        .into_iter()
        .find(|o| o.action == "open")
        .unwrap();
    g.submit(&option.action, &option.inputs).unwrap();
    assert_eq!(g.attribute(gate, "OPEN").unwrap(), Value::Bool(true));
    assert!(reachable(&g, red, viewer).contains(&p(4, 1)));
    walk(&mut g, vec![p(3, 1), p(4, 1)]);
    assert_eq!(g.world().position(red), Some(p(4, 1)));
}

#[test]
fn a_barrier_stops_lines_as_a_wall_does() {
    let text = GAME.replace(
        "action \"walk\" {",
        r#"action "look" {
  label = "Look"
  actor = being
  when  = line_clear(self, point(5, 1))
}

action "walk" {"#,
    );
    let mut g = world(&text, 1);
    let gate = id(&g, "gate");
    let listed = |g: &Game<MemoryStorage>| g.actions().iter().any(|o| o.action == "look");
    assert!(!listed(&g));
    let open = Edit::Set {
        entity: gate,
        attribute: "OPEN".into(),
        value: Value::Bool(true),
    };
    g.edit(open, None).unwrap();
    assert!(listed(&g));
}

#[test]
fn a_secret_door_is_not_known_and_stops_a_walk_there() {
    let text = GAME.replace(
        "type     = door\n  name     = \"Gate\"",
        "type     = secret_door\n  name     = \"Gate\"",
    );
    let mut g = world(&text, 1);
    let red = id(&g, "red");
    let map = g.world().map_of(g.definition(), red).unwrap();
    let player = Viewer::player(Some(red));
    assert!(reachable(&g, red, player).contains(&p(4, 1)));
    assert!(!reachable(&g, red, Viewer::gm(Some(red))).contains(&p(4, 1)));
    let model = g.map_for(map, player).unwrap().unwrap();
    assert!(model.barriers.is_empty());
    walk(&mut g, vec![p(1, 1), p(2, 1), p(3, 1), p(4, 1)]);
    assert_eq!(g.world().position(red), Some(p(2, 1)));
}

#[test]
fn tokens_stop_what_they_say_through_their_cells() {
    let text = format!(
        "{GAME}
entity \"column\" {{
  type     = pillar
  name     = \"Column\"
  location = cave
  at       = point(1, 1)
}}
entity \"rock\" {{
  type     = boulder
  name     = \"Rock\"
  location = cave
  at       = point(1, 2)
}}
"
    );
    let g = world(&text, 1);
    let red = id(&g, "red");
    let viewer = Viewer::player(Some(red));
    let cells = reachable(&g, red, viewer);
    assert!(cells.contains(&p(1, 1)), "a pillar lets things walk in");
    assert!(!cells.contains(&p(1, 2)), "a boulder does not");
    let known = g.known(g.world().map_of(g.definition(), red).unwrap(), viewer);
    let known = known.unwrap().unwrap();
    assert_eq!(known.token_stops.len(), 2);
    assert!(known.walls_stopping("sight").len() > known.walls_stopping("move").len() - 2);
    let line = charming_rpg_dsl::geometry::Segment {
        from: known.grid.centre(p(0, 1)).unwrap(),
        to: known.grid.centre(p(2, 1)).unwrap(),
    };
    let seeing = known.walls_stopping("sight");
    assert!(charming_rpg_dsl::geometry::blocked(line, &seeing));
    let up_to = charming_rpg_dsl::geometry::Segment {
        from: known.grid.centre(p(0, 1)).unwrap(),
        to: known.grid.centre(p(1, 1)).unwrap(),
    };
    assert!(
        !charming_rpg_dsl::geometry::blocked(up_to, &seeing),
        "it can itself be seen"
    );
}

#[test]
fn crossing_a_regions_edge_sends_entered_and_left() {
    let mut g = world(GAME, 1);
    let red = id(&g, "red");
    walk(&mut g, vec![p(1, 1), p(2, 1), p(2, 0)]);
    assert_eq!(g.attribute(red, "ENTERED").unwrap(), Value::whole(1));
    assert_eq!(g.attribute(red, "LEFT").unwrap(), Value::whole(1));
    assert_eq!(
        g.attribute(red, "WHERE").unwrap(),
        Value::block(charming_rpg_dsl::model::BlockKind::Region, "crypt")
    );
}

#[test]
fn a_gms_edit_of_a_position_sends_no_region_event() {
    let mut g = world(GAME, 1);
    let red = id(&g, "red");
    let place = Edit::Place {
        entity: red,
        map: None,
        at: p(1, 1),
        facing: None,
    };
    g.edit(place, None).unwrap();
    assert_eq!(g.attribute(red, "ENTERED").unwrap(), Value::whole(0));
}

#[test]
fn walls_are_added_and_removed_as_edits() {
    let mut g = world(GAME, 1);
    let red = id(&g, "red");
    let map = g.world().map_of(g.definition(), red).unwrap();
    let viewer = Viewer::player(Some(red));
    let version = g.world().maps[&map].version;
    let new = NewWall {
        line: WallLine::Points(vec![p(1, 0), p(1, 3)]),
        stops: None,
        look: None,
    };
    let add = Edit::Wall {
        map,
        add: Some(new),
        remove: None,
    };
    assert!(matches!(
        g.edit(add, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    assert!(!reachable(&g, red, viewer).contains(&p(1, 1)));
    assert_eq!(g.world().maps[&map].version, version + 1);
    let wall = g.world().maps[&map].def.walls.last().unwrap().id;
    let remove = Edit::Wall {
        map,
        add: None,
        remove: Some(wall),
    };
    g.edit(remove, None).unwrap();
    assert!(reachable(&g, red, viewer).contains(&p(1, 1)));
    let kinds: Vec<&str> = g
        .timeline()
        .unwrap()
        .iter()
        .map(|e| e.kind.name())
        .collect();
    assert!(kinds.contains(&"wall added"));
    assert!(kinds.contains(&"wall removed"));
    let bad = Edit::Wall {
        map,
        add: Some(NewWall {
            line: WallLine::Points(vec![p(1, 0), p(99, 3)]),
            stops: None,
            look: None,
        }),
        remove: None,
    };
    assert!(!matches!(
        g.edit(bad, None).unwrap(),
        Outcome::Accepted { .. }
    ));
}

#[test]
fn terrain_and_regions_are_painted_and_read() {
    let mut g = world(GAME, 1);
    let red = id(&g, "red");
    let map = g.world().map_of(g.definition(), red).unwrap();
    let paint = Edit::Paint {
        map,
        terrain: "mud".into(),
        label: Some("Mud".into()),
        color: Some("#6b5a3a".into()),
        cells: vec![p(1, 1), p(2, 1)],
        on: true,
    };
    g.edit(paint, None).unwrap();
    let viewer = Viewer::player(Some(red));
    let model = g.map_for(map, viewer).unwrap().unwrap();
    assert_eq!(model.terrain.len(), 1);
    assert_eq!(model.terrain[0].cells.len(), 2);
    let off = Edit::Paint {
        map,
        terrain: "mud".into(),
        label: None,
        color: None,
        cells: vec![p(1, 1)],
        on: false,
    };
    g.edit(off, None).unwrap();
    let model = g.map_for(map, viewer).unwrap().unwrap();
    assert_eq!(model.terrain[0].cells.len(), 1);

    let region = Edit::Region {
        map,
        name: "lair".into(),
        label: None,
        visible: Some(false),
        cells: Some(vec![p(5, 1)]),
        remove: false,
    };
    g.edit(region, None).unwrap();
    let model = g.map_for(map, viewer).unwrap().unwrap();
    assert_eq!(model.regions.len(), 1, "the GM's own is not told");
    let gm = g.map_for(map, Viewer::gm(None)).unwrap().unwrap();
    assert_eq!(gm.regions.len(), 2);
    let gone = Edit::Region {
        map,
        name: "lair".into(),
        label: None,
        visible: None,
        cells: None,
        remove: true,
    };
    g.edit(gone, None).unwrap();
    assert_eq!(
        g.map_for(map, Viewer::gm(None))
            .unwrap()
            .unwrap()
            .regions
            .len(),
        1
    );
}

/// A ground is presentation: painted and taken off by the GM, one to a
/// cell, sent with the map, and in a fog only on the cells a player knows,
/// as terrain is (see Tile sets in docs/dsl/maps.md).
#[test]
fn grounds_are_painted_one_to_a_cell_and_fogged_as_terrain() {
    let mut g = world(GAME, 1);
    let red = id(&g, "red");
    let map = g.world().map_of(g.definition(), red).unwrap();
    let ground = |name: &str, cells: Vec<Point>, on: bool| Edit::Ground {
        map,
        ground: name.into(),
        cells,
        on,
    };
    let set = MapSettings {
        tilesets: Some(vec!["plains".into(), "buildings".into()]),
        base: Some("grass".into()),
        wall_look: Some("stone".into()),
        ..MapSettings::default()
    };
    g.edit(Edit::Map { map, set }, None).unwrap();
    g.edit(ground("earth", vec![p(1, 1), p(2, 1)], true), None)
        .unwrap();
    g.edit(ground("cobbles", vec![p(2, 1), p(3, 1)], true), None)
        .unwrap();
    let viewer = Viewer::player(Some(red));
    let model = g.map_for(map, viewer).unwrap().unwrap();
    assert_eq!(model.tilesets, ["plains", "buildings"]);
    assert_eq!(model.base.as_deref(), Some("grass"));
    assert_eq!(model.wall_look.as_deref(), Some("stone"));
    let cells = |model: &charming_rpg_engine::MapModel, name: &str| -> Vec<Point> {
        model
            .grounds
            .iter()
            .find(|g| g.name == name)
            .map(|g| g.cells.iter().map(|a| a.0).collect())
            .unwrap_or_default()
    };
    assert_eq!(cells(&model, "earth"), [p(1, 1)], "a cell has one ground");
    assert_eq!(cells(&model, "cobbles"), [p(2, 1), p(3, 1)]);

    g.edit(ground("earth", vec![p(1, 1)], false), None).unwrap();
    let model = g.map_for(map, viewer).unwrap().unwrap();
    assert!(
        model.grounds.iter().all(|g| g.name != "earth"),
        "a ground on no cells is gone"
    );
    for refused in [
        ground("earth", vec![p(1, 1)], false),
        ground("", vec![p(1, 1)], true),
        ground("earth", vec![p(99, 1)], true),
    ] {
        let outcome = g.edit(refused, None).unwrap();
        assert!(!matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    }

    let fog = MapSettings {
        fog: Some("manual".into()),
        ..MapSettings::default()
    };
    g.edit(Edit::Map { map, set: fog }, None).unwrap();
    let reveal = charming_rpg_engine::world::FogChange::Cells {
        cells: vec![p(3, 1)],
        revealed: true,
    };
    g.edit(
        Edit::Fog {
            map,
            change: reveal,
        },
        None,
    )
    .unwrap();
    let model = g.map_for(map, viewer).unwrap().unwrap();
    assert_eq!(cells(&model, "cobbles"), [p(3, 1)], "only what they know");
    let gm = g.map_for(map, Viewer::gm(None)).unwrap().unwrap();
    assert_eq!(cells(&gm, "cobbles"), [p(2, 1), p(3, 1)]);
    let hcl = g.map_hcl(map).unwrap();
    assert!(hcl.contains("= [\"plains\", \"buildings\"]"), "{hcl}");
    assert!(hcl.contains("ground \"cobbles\""), "{hcl}");
}

#[test]
fn a_map_with_no_positions_gets_a_grid_and_a_kind_can_change() {
    let mut g = world(GAME, 1);
    let red = id(&g, "red");
    let attic = id(&g, "attic");
    let cave = g.world().map_of(g.definition(), red).unwrap();
    let set = MapSettings {
        grid: Some("hex".into()),
        columns: Some(6),
        rows: Some(5),
        scale: Some(Decimal::from_int(10).unwrap()),
        orientation: Some("pointy".into()),
        ..MapSettings::default()
    };
    g.edit(Edit::Map { map: attic, set }, None).unwrap();
    assert!(g.world().maps.contains_key(&attic));

    // Changing a kind clears positions and what was drawn, into the tray.
    let set = MapSettings {
        grid: Some("measured".into()),
        ..MapSettings::default()
    };
    g.edit(Edit::Map { map: cave, set }, None).unwrap();
    assert_eq!(g.world().position(red), None);
    assert_eq!(g.world().map_of(g.definition(), red), Some(cave));
    assert!(g.world().maps[&cave].def.walls.is_empty());

    let set = MapSettings {
        grid: Some("none".into()),
        ..MapSettings::default()
    };
    g.edit(Edit::Map { map: cave, set }, None).unwrap();
    assert!(!g.world().maps.contains_key(&cave));

    // Settings of the same kind keep what is there, but for what no longer
    // fits.
    let mut g = world(GAME, 1);
    let red = id(&g, "red");
    let cave = g.world().map_of(g.definition(), red).unwrap();
    let set = MapSettings {
        columns: Some(1),
        rows: Some(2),
        fog: Some("manual".into()),
        ..MapSettings::default()
    };
    g.edit(Edit::Map { map: cave, set }, None).unwrap();
    assert_eq!(g.world().position(red), Some(p(0, 1)));
    let set = MapSettings {
        rows: Some(1),
        ..MapSettings::default()
    };
    g.edit(Edit::Map { map: cave, set }, None).unwrap();
    assert_eq!(g.world().position(red), None);
    assert!(
        g.timeline()
            .unwrap()
            .iter()
            .any(|e| matches!(e.kind, EntryKind::MapChanged { .. }))
    );
    let bad = MapSettings {
        columns: Some(9000),
        ..MapSettings::default()
    };
    let refused = g
        .edit(
            Edit::Map {
                map: cave,
                set: bad,
            },
            None,
        )
        .unwrap();
    assert!(!matches!(refused, Outcome::Accepted { .. }));
}

#[test]
fn a_door_with_no_line_is_not_placed_at_a_point_and_a_moved_one_keeps_its_shape() {
    let text = GAME.replace(
        "entity \"stone\" {",
        "entity \"spare\" {\n  type     = door\n  name     = \"Spare\"\n  location = cave\n}\n\nentity \"stone\" {",
    );
    let mut g = world(&text, 1);
    let red = id(&g, "red");
    let spare = id(&g, "spare");
    let gate = id(&g, "gate");
    let map = g.world().map_of(g.definition(), red).unwrap();
    let place = |entity, at| Edit::Place {
        entity,
        map: None,
        at,
        facing: None,
    };
    // A point says no side of a cell, so it is refused, in words which say
    // to use `barrier`; and nothing is placed
    let refused = g.edit(place(spare, p(1, 1)), None).unwrap();
    match refused {
        Outcome::Halted { reason, .. } => {
            assert!(reason.contains("`barrier` edit"), "{reason}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(g.world().position(spare), None);
    // The barrier edit stands it along the side of a cell
    let stood = Edit::Barrier {
        entity: Some(spare),
        new: None,
        map: Some(map),
        line: WallLine::Points(vec![p(1, 1), p(1, 2)]),
        clear_walls: false,
    };
    assert!(matches!(
        g.edit(stood, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    let barriers = g.map_for(map, Viewer::gm(None)).unwrap().unwrap().barriers;
    let line = barriers.iter().find(|b| b.id == spare).unwrap();
    assert_eq!(
        line.points.iter().map(|a| a.0).collect::<Vec<_>>(),
        [p(1, 1), p(1, 2)]
    );
    // One which has a line keeps its shape as it is moved
    g.edit(place(gate, p(5, 1)), None).unwrap();
    let barriers = g.map_for(map, Viewer::gm(None)).unwrap().unwrap().barriers;
    let line = barriers.iter().find(|b| b.id == gate).unwrap();
    assert_eq!(
        line.points.iter().map(|a| a.0).collect::<Vec<_>>(),
        [p(5, 1), p(5, 2)]
    );
}

#[test]
fn a_push_stops_at_a_closed_door_as_at_a_wall() {
    let text = GAME.replace(
        "action \"walk\" {",
        r#"action "shove" {
  label = "Shove ${input.target.name}"
  actor = being
  input "target" {
    select {
      from    = being
      within  = circle(self.position, 5)
      exclude = [self]
    }
  }
  effect "walk" {
    entity = input.target
    path   = [point(input.target.position.x + 1, input.target.position.y)]
    forced = true
  }
}

action "walk" {"#,
    );
    let text = text.replace(
        "entity \"stone\" {\n  type = being\n  name = \"Stone\"\n}",
        "entity \"stone\" {\n  type     = being\n  name     = \"Stone\"\n  location = cave\n  at       = point(2, 1)\n}",
    );
    let mut g = world(&text, 1);
    let red = id(&g, "red");
    let stone = id(&g, "stone");
    let gate = id(&g, "gate");
    let place = Edit::Place {
        entity: red,
        map: None,
        at: p(1, 1),
        facing: None,
    };
    g.edit(place, None).unwrap();
    let shove = |g: &mut Game<MemoryStorage>| {
        let option = g
            .actions()
            .into_iter()
            .find(|o| o.action == "shove")
            .unwrap();
        g.submit(&option.action, &option.inputs).unwrap()
    };
    shove(&mut g);
    assert_eq!(g.world().position(stone), Some(p(2, 1)), "the door held");
    let open = Edit::Set {
        entity: gate,
        attribute: "OPEN".into(),
        value: Value::Bool(true),
    };
    g.edit(open, None).unwrap();
    shove(&mut g);
    assert_eq!(g.world().position(stone), Some(p(3, 1)));
}

/// A wall the GM draws in play is in the map written back as a `map`
/// block, which loads as the language reads it (see Exporting a map in
/// docs/engine/maps.md).
#[test]
fn a_wall_drawn_in_play_is_in_the_map_written_back() {
    let mut g = world(GAME, 1);
    let red = id(&g, "red");
    let map = g.world().map_of(g.definition(), red).unwrap();
    let new = NewWall {
        line: WallLine::Points(vec![p(1, 0), p(1, 3)]),
        stops: None,
        look: None,
    };
    let add = Edit::Wall {
        map,
        add: Some(new),
        remove: None,
    };
    assert!(matches!(
        g.edit(add, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    let hcl = g.map_hcl(map).unwrap();
    assert!(hcl.starts_with("map \""), "{hcl}");
    assert!(hcl.contains("points = [point(1, 0), point(1, 3)]"), "{hcl}");
    assert_eq!(charming_rpg_dsl::fmt::format(&hcl), hcl);
    assert!(g.map_hcl(red).is_none());
}

/// A door moved in play is written back where it runs now, as its
/// entity's `at`, with the map (see Exporting a map in docs/engine/maps.md).
#[test]
fn a_door_moved_in_play_is_written_back_where_it_runs() {
    let mut g = world(GAME, 1);
    let gate = id(&g, "gate");
    let map = g.world().map_of(g.definition(), gate).unwrap();
    assert_eq!(
        g.map_doors(map),
        [("gate".to_string(), "[point(3, 1), point(3, 2)]".to_string())]
    );
    let moved = Edit::Place {
        entity: gate,
        map: None,
        at: p(5, 1),
        facing: None,
    };
    assert!(matches!(
        g.edit(moved, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    let (key, at) = g.map_doors(map).remove(0);
    assert_eq!(
        (key.as_str(), at.as_str()),
        ("gate", "[point(5, 1), point(5, 2)]")
    );
    let design = "entity \"gate\" {\n  type     = door\n  location = yard\n  at       = [point(3, 1), point(3, 2)]\n}\n";
    let written = charming_rpg_dsl::structure::set_entity_at(design, &key, &at)
        .unwrap()
        .unwrap();
    assert!(
        written.contains("at       = [point(5, 1), point(5, 2)]"),
        "{written}"
    );
}

/// The walls of a map, each as the points or edges it runs along.
fn walls_of(g: &Game<MemoryStorage>, map: EntityId) -> Vec<WallLine> {
    g.world().maps[&map]
        .def
        .walls
        .iter()
        .map(|w| w.line.clone())
        .collect()
}

fn new_door(key: Option<&str>, name: &str, entity_type: &str) -> Option<NewBarrier> {
    Some(NewBarrier {
        key: key.map(str::to_string),
        name: Some(name.into()),
        entity_type: Some(entity_type.into()),
        definition: None,
        values: Default::default(),
    })
}

/// The map's Doors tool makes a door of the game's along a line and takes
/// the wall it is put in out from under it, as a wall under a door blocks
/// it open (see Doors are entities in docs/engine/maps.md).
#[test]
fn a_door_made_along_a_line_takes_the_wall_out_from_under_it() {
    let mut g = world(GAME, 1);
    let red = id(&g, "red");
    let map = g.world().map_of(g.definition(), red).unwrap();
    let long = Edit::Wall {
        map,
        add: Some(NewWall {
            line: WallLine::Points(vec![p(5, 0), p(5, 3)]),
            stops: None,
            look: Some("stone".into()),
        }),
        remove: None,
    };
    g.edit(long, None).unwrap();
    let made = Edit::Barrier {
        entity: None,
        new: new_door(None, "Back door", "door"),
        map: Some(map),
        line: WallLine::Points(vec![p(5, 1), p(5, 2)]),
        clear_walls: true,
    };
    assert!(matches!(
        g.edit(made, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    // Named by a key, standing where its line starts, running along it
    let door = id(&g, "back_door");
    assert_eq!(g.world().position(door), Some(p(5, 1)));
    assert_eq!(
        g.world().maps[&map].barriers[&door],
        WallLine::Points(vec![p(5, 1), p(5, 2)])
    );
    // The long wall is cut either side of it, each part as it was drawn
    let walls = walls_of(&g, map);
    assert!(
        !walls.contains(&WallLine::Points(vec![p(5, 0), p(5, 3)])),
        "{walls:?}"
    );
    assert!(
        walls.contains(&WallLine::Points(vec![p(5, 0), p(5, 1)])),
        "{walls:?}"
    );
    assert!(
        walls.contains(&WallLine::Points(vec![p(5, 2), p(5, 3)])),
        "{walls:?}"
    );
    let cut = g.world().maps[&map].def.walls.last().unwrap();
    assert_eq!(cut.look.as_deref(), Some("stone"));
    // Open, it stops nothing: no wall is left under it
    for door in [door, id(&g, "gate")] {
        let open = Edit::Set {
            entity: door,
            attribute: "OPEN".into(),
            value: Value::Bool(true),
        };
        g.edit(open, None).unwrap();
    }
    assert!(reachable(&g, red, Viewer::player(Some(red))).contains(&p(6, 1)));
    let kinds: Vec<&str> = g
        .timeline()
        .unwrap()
        .iter()
        .map(|e| e.kind.name())
        .collect();
    assert!(kinds.contains(&"entity created"), "{kinds:?}");
    assert!(kinds.contains(&"wall removed"), "{kinds:?}");
    // It is written as a scenario would have it, the scenario having none,
    // open, as the GM set it
    let blocks = g.map_door_blocks(map);
    assert_eq!(blocks.len(), 1, "{blocks:?}");
    let (key, block) = &blocks[0];
    assert_eq!(key, "back_door");
    assert_eq!(
        block,
        "entity \"back_door\" {\n  type     = door\n  name     = \"Back door\"\n  location = cave\n  at       = [point(5, 1), point(5, 2)]\n  OPEN     = true\n}\n"
    );
    // A second is numbered
    let again = Edit::Barrier {
        entity: None,
        new: new_door(None, "Back door", "door"),
        map: Some(map),
        line: WallLine::Points(vec![p(6, 0), p(7, 0)]),
        clear_walls: true,
    };
    g.edit(again, None).unwrap();
    assert!(g.world().by_key("back_door_2").is_some());
}

/// A door made with the Doors tool is made with what the GM chose, and is
/// written back with what is not its type's; a door the scenario has, with
/// what the GM set on it in the world (see Exporting a map in docs/engine/maps.md).
#[test]
fn a_door_is_made_with_its_values_and_written_back_with_them() {
    let mut g = world(GAME, 1);
    let red = id(&g, "red");
    let map = g.world().map_of(g.definition(), red).unwrap();
    let mut new = new_door(None, "Strongroom", "door");
    if let Some(n) = new.as_mut() {
        n.values.insert(
            "LOCK_DC".into(),
            Value::Number(Decimal::from_int(12).unwrap()),
        );
    }
    let made = Edit::Barrier {
        entity: None,
        new,
        map: Some(map),
        line: WallLine::Points(vec![p(5, 1), p(5, 2)]),
        clear_walls: false,
    };
    assert!(matches!(
        g.edit(made, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    let room = id(&g, "strongroom");
    assert_eq!(
        g.attribute(room, "LOCK_DC").unwrap(),
        Value::Number(Decimal::from_int(12).unwrap())
    );
    let blocks = g.map_door_blocks(map);
    assert!(blocks[0].1.contains("LOCK_DC  = 12"), "{}", blocks[0].1);
    assert!(!blocks[0].1.contains("OPEN"), "{}", blocks[0].1);
    // A value the type does not have is refused, and nothing is made
    let mut wrong = new_door(None, "Cellar", "door");
    if let Some(n) = wrong.as_mut() {
        n.values.insert("NOTHING".into(), Value::Bool(true));
    }
    let refused = Edit::Barrier {
        entity: None,
        new: wrong,
        map: Some(map),
        line: WallLine::Points(vec![p(6, 1), p(6, 2)]),
        clear_walls: false,
    };
    assert!(!matches!(
        g.edit(refused, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    assert!(g.world().by_key("cellar").is_none());
    // The scenario's gate, opened in play, is not written
    let gate = id(&g, "gate");
    let opened = g
        .actions()
        .into_iter()
        .find(|o| o.action == "open" && o.label == "Open Gate")
        .expect("Red can open the gate");
    g.submit(&opened.action, &opened.inputs).unwrap();
    assert_eq!(g.attribute(gate, "OPEN").unwrap(), Value::Bool(true));
    assert!(g.map_door_values(map).is_empty());
    // Shut again, then set open by the GM, it is written so
    let shut = Edit::Set {
        entity: gate,
        attribute: "OPEN".into(),
        value: Value::Bool(false),
    };
    g.edit(shut, None).unwrap();
    assert!(g.map_door_values(map).is_empty());
    let open = Edit::Set {
        entity: gate,
        attribute: "OPEN".into(),
        value: Value::Bool(true),
    };
    g.edit(open, None).unwrap();
    assert_eq!(
        g.map_door_values(map),
        [(
            "gate".to_string(),
            vec![("OPEN".to_string(), "true".to_string())]
        )]
    );
    let design = "entity \"gate\" {\n  type     = door\n  location = yard\n  at       = [point(3, 1), point(3, 2)]\n}\n";
    let written =
        charming_rpg_dsl::structure::set_entity_value(design, "gate", "OPEN", Some("true"))
            .unwrap()
            .unwrap();
    assert!(written.contains("OPEN     = true"), "{written}");
}

/// A door made with a value which holds things, its keys, is made with
/// them and written back with them, each by its key.
#[test]
fn a_door_made_with_its_keys_is_written_back_with_them() {
    let mut g = world(GAME, 1);
    let red = id(&g, "red");
    let map = g.world().map_of(g.definition(), red).unwrap();
    // The type of what it holds, and the value of it, are asked
    let keys = g
        .definition()
        .settable_attributes("door")
        .into_iter()
        .map(|a| a.name.as_str())
        .collect::<Vec<_>>();
    assert!(keys.contains(&"KEYS"), "{keys:?}");
    let pillar = id(&g, "gate");
    let mut new = new_door(None, "Vault", "door");
    if let Some(n) = new.as_mut() {
        n.values
            .insert("KEYS".into(), Value::List(vec![Value::Entity(pillar)]));
    }
    let made = Edit::Barrier {
        entity: None,
        new,
        map: Some(map),
        line: WallLine::Points(vec![p(5, 1), p(5, 2)]),
        clear_walls: false,
    };
    assert!(matches!(
        g.edit(made, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    let blocks = g.map_door_blocks(map);
    assert!(
        blocks[0].1.contains("KEYS     = [entity.gate]"),
        "{}",
        blocks[0].1
    );
}

/// A door's ends dragged turn and lengthen it: the line set again, and the
/// door standing where it now starts.
#[test]
fn a_door_runs_along_a_new_line_turned_and_lengthened() {
    let mut g = world(GAME, 1);
    let gate = id(&g, "gate");
    let map = g.world().map_of(g.definition(), gate).unwrap();
    let turned = Edit::Barrier {
        entity: Some(gate),
        new: None,
        map: None,
        line: WallLine::Points(vec![p(4, 1), p(6, 1)]),
        clear_walls: false,
    };
    assert!(matches!(
        g.edit(turned, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    assert_eq!(g.world().position(gate), Some(p(4, 1)));
    let barriers = g.map_for(map, Viewer::gm(None)).unwrap().unwrap().barriers;
    let line = barriers.iter().find(|b| b.id == gate).unwrap();
    assert_eq!(
        line.points.iter().map(|a| a.0).collect::<Vec<_>>(),
        [p(4, 1), p(6, 1)]
    );
    // Without `clear_walls`, the walls are left as they are
    assert_eq!(walls_of(&g, map).len(), 2);
    assert_eq!(
        g.map_doors(map),
        [("gate".to_string(), "[point(4, 1), point(6, 1)]".to_string())]
    );
    // The scenario has the gate, so nothing new is written for it
    assert!(g.map_door_blocks(map).is_empty());
}

/// Only what has a barrier runs along a line, on a map, and the line must be
/// on the map.
#[test]
fn what_has_no_barrier_or_a_line_off_the_map_is_refused() {
    let mut g = world(GAME, 1);
    let red = id(&g, "red");
    let gate = id(&g, "gate");
    let map = g.world().map_of(g.definition(), red).unwrap();
    let refused = |g: &mut Game<MemoryStorage>, edit: Edit| {
        let before = g.world().entities.len();
        let out = g.edit(edit, None).unwrap();
        assert!(!matches!(out, Outcome::Accepted { .. }), "{out:?}");
        assert_eq!(g.world().entities.len(), before);
    };
    let along = |entity, line| Edit::Barrier {
        entity,
        new: None,
        map: None,
        line,
        clear_walls: true,
    };
    refused(
        &mut g,
        along(Some(red), WallLine::Points(vec![p(1, 1), p(2, 1)])),
    );
    refused(
        &mut g,
        along(Some(gate), WallLine::Points(vec![p(1, 1), p(99, 1)])),
    );
    refused(
        &mut g,
        along(None, WallLine::Points(vec![p(1, 1), p(2, 1)])),
    );
    let being = Edit::Barrier {
        entity: None,
        new: new_door(None, "Not a door", "being"),
        map: Some(map),
        line: WallLine::Points(vec![p(1, 1), p(2, 1)]),
        clear_walls: true,
    };
    refused(&mut g, being);
}

/// On a hex map a door takes the edge it is on out of a wall, whichever
/// cell's side the wall names it by.
#[test]
fn a_door_on_a_hex_map_takes_its_edge_out_of_a_wall() {
    let mut g = world(GAME, 1);
    let attic = id(&g, "attic");
    let set = MapSettings {
        grid: Some("hex".into()),
        columns: Some(6),
        rows: Some(5),
        scale: Some(Decimal::from_int(5).unwrap()),
        orientation: Some("flat".into()),
        ..MapSettings::default()
    };
    g.edit(Edit::Map { map: attic, set }, None).unwrap();
    let edge = |q, r, side| charming_rpg_dsl::geometry::HexEdge { q, r, side };
    let wall = Edit::Wall {
        map: attic,
        add: Some(NewWall {
            line: WallLine::Edges(vec![edge(1, 1, 0), edge(1, 1, 1)]),
            stops: None,
            look: None,
        }),
        remove: None,
    };
    g.edit(wall, None).unwrap();
    // Side 0 of (1, 1) is side 3 of (2, 1), its neighbour at `q + 1`
    let made = Edit::Barrier {
        entity: None,
        new: new_door(Some("hatch"), "Hatch", "door"),
        map: Some(attic),
        line: WallLine::Edges(vec![edge(2, 1, 3)]),
        clear_walls: true,
    };
    assert!(matches!(
        g.edit(made, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    let hatch = id(&g, "hatch");
    assert_eq!(g.world().position(hatch), Some(p(2, 1)));
    assert_eq!(walls_of(&g, attic), [WallLine::Edges(vec![edge(1, 1, 1)])]);
}

#[test]
fn a_door_says_whether_it_is_locked_by_its_own_expression() {
    let text = GAME
        .replace(
            "  attribute \"LOCK_DC\" {",
            "  attribute \"LOCKED\" {\n    type    = bool\n    default = true\n  }\n  attribute \"LOCK_DC\" {",
        )
        .replace(
            "    stops = self.OPEN ? [] : [\"move\", \"senses\"]\n  }",
            "    stops  = self.OPEN ? [] : [\"move\", \"senses\"]\n    locked = self.LOCKED && !self.OPEN\n  }",
        );
    let g = world(&text, 1);
    let red = id(&g, "red");
    let map = g.world().map_of(g.definition(), red).unwrap();
    let model = g.map_for(map, Viewer::gm(None)).unwrap().unwrap();
    assert!(model.barriers[0].locked);
    // A door whose type does not say is never locked.
    let g = world(GAME, 1);
    let model = g.map_for(map, Viewer::gm(None)).unwrap().unwrap();
    assert!(!model.barriers[0].locked);
}

/// A door taken up with the Doors tool, a layer taken off and a trigger
/// taken out are taken out of the design with the map, and a hidden area only
/// that trigger used goes with it (see Exporting a map in docs/engine/maps.md).
#[test]
fn what_the_gm_took_out_of_a_map_is_taken_out_of_its_design() {
    use charming_rpg_engine::world::{LayerChange, TriggerChange};
    let text = GAME
        .replace(
            "  region \"crypt\" {\n    cells = [point(1, 1), point(2, 1)]\n  }",
            "  layer \"mist\" {\n    label = \"Mist\"\n  }\n  region \"crypt\" {\n    cells   = [point(1, 1), point(2, 1)]\n    visible = false\n  }\n  region \"hall\" {\n    cells   = [point(5, 1)]\n    visible = false\n  }\n  trigger \"into_crypt\" {\n    where  = region.crypt\n    on     = \"enter\"\n    remind = \"Crypt\"\n  }\n  trigger \"into_hall\" {\n    where  = region.hall\n    on     = \"enter\"\n    remind = \"Hall\"\n  }",
        );
    let mut g = world(&text, 1);
    let gate = id(&g, "gate");
    let map = g.world().map_of(g.definition(), gate).unwrap();
    assert!(g.map_as_written(map));
    assert!(g.map_doors_removed(map).is_empty());
    assert!(g.map_layers_removed(map).is_empty());

    // The door is taken up, and put along its line again
    let unplace = Edit::Unplace { entity: gate };
    assert!(matches!(
        g.edit(unplace, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    assert_eq!(g.map_doors_removed(map), ["gate"]);
    assert!(!g.map_as_written(map));
    let again = Edit::Place {
        entity: gate,
        map: Some(map),
        at: p(3, 1),
        facing: None,
    };
    assert!(matches!(
        g.edit(again, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    assert!(g.map_doors_removed(map).is_empty());
    assert!(g.map_as_written(map));
    let unplace = Edit::Unplace { entity: gate };
    g.edit(unplace, None).unwrap();

    // The layer is taken off
    let gone = Edit::Layer {
        map,
        name: "mist".into(),
        change: LayerChange::Remove,
    };
    assert!(matches!(
        g.edit(gone, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    assert_eq!(g.map_layers_removed(map), ["mist"]);

    // One trigger is taken out, its area is no trigger's now, the other's is
    let listed = g.triggers_on(map).unwrap();
    let crypt = listed.iter().find(|t| t.name == "into_crypt").unwrap().id;
    let remove = Edit::Trigger {
        map,
        change: TriggerChange::Remove { id: crypt },
    };
    g.edit(remove, None).unwrap();
    let (hcl, _) = g.map_hcl_taken(map).unwrap();
    assert!(!hcl.contains("region \"crypt\""), "{hcl}");
    assert!(hcl.contains("region \"hall\""), "{hcl}");

    let taken = charming_rpg_dsl::structure::take_map_removing(
        &text,
        "cave",
        &hcl,
        &g.map_triggers_removed(map),
        &g.map_layers_removed(map),
    )
    .unwrap()
    .unwrap();
    assert!(!taken.contains("layer \"mist\""), "{taken}");
    assert!(!taken.contains("trigger \"into_crypt\""), "{taken}");
    assert!(!taken.contains("region \"crypt\""), "{taken}");
    assert!(taken.contains("trigger \"into_hall\""), "{taken}");
    assert!(taken.contains("region \"hall\""), "{taken}");
    let door = charming_rpg_dsl::structure::remove_entity(&taken, "gate")
        .unwrap()
        .unwrap();
    assert!(!door.contains("entity \"gate\""), "{door}");
}
