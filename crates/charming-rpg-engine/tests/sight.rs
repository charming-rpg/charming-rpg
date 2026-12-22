//! Senses, light and fog (see Senses and light, and Who sees what, in
//! ENGINE.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::{
    Grid, Lattice, Measure, Orientation, Point, Segment, Token, blocked,
};
use charming_rpg_engine::sight::{Board, Lines, by_shared_walls};
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind};
use charming_rpg_engine::world::{Edit, FogChange, Input, Value};
use charming_rpg_engine::{Game, Outcome, Viewer};

mod support;
use support::{id, p, world};

/// A dark room behind a door, and a lit hall. Ada has a torch, Dag darkvision,
/// and Hel heat vision. A wall of glass stops heat, and a curtain stops sight.
fn game(layers: &str) -> String {
    format!(
        r##"
system "s" {{
  name    = "S"
  version = "0.1.0"
  space {{
    unit  = "foot"
    units = "feet"
    sense "sight" {{
      label = "Sight"
      light = true
    }}
    sense "dark" {{
      label = "Darkvision"
    }}
    sense "heat" {{
      label = "Heat vision"
    }}
  }}
}}

entity_type "place" {{
  is_map = true
}}

entity_type "being" {{
  attribute "DARK" {{
    type    = number
    default = 0
  }}
  attribute "HOT" {{
    type    = bool
    default = false
  }}
  attribute "TORCH" {{
    type    = number
    default = 0
  }}
  attribute "SEEN" {{
    type    = number
    default = 0
  }}
  attribute "LEVEL" {{
    type    = number
    default = -1
  }}
  token {{
    light {{
      level  = 2
      radius = self.TORCH
    }}
    sees "sight" {{
    }}
    sees "dark" {{
      range = self.DARK
      when  = self.DARK > 0
    }}
    sees "heat" {{
      when = self.HOT
    }}
  }}
}}

entity_type "ghost" {{
  token {{
    blocks = true
    appears "heat" {{
      when = false
    }}
  }}
}}

entity_type "warm" {{
  token {{
    appears "heat" {{
      color = "#ff5a1f"
    }}
  }}
}}

entity_type "door" {{
  attribute "OPEN" {{
    type    = bool
    default = false
  }}
  barrier {{
    stops = self.OPEN ? [] : ["move", "senses"]
  }}
}}

action "look" {{
  label = "Look"
  actor = being
  input "at" {{
    select {{
      from       = warm
      visible_to = self
    }}
  }}
  effect "change" {{
    attribute = self.SEEN
    by        = 1
  }}
}}

action "read_light" {{
  label = "Read the light"
  actor = being
  effect "set" {{
    attribute = self.LEVEL
    value     = light_at(self.position)
  }}
}}

action "walk" {{
  label = "Walk"
  actor = being
  when  = self.position != null
  input "route" {{
    path {{
    }}
  }}
  effect "walk" {{
    entity = self
    path   = input.route
    then   = walked
  }}
}}

event "walked" {{}}

rule "stopped_here" {{
  applies_to = being
  on         = walked
  effect "set" {{
    attribute = self.LEVEL
    value     = default(trigger.stopped, "") == "blocked" ? 99 : 1
  }}
}}

{layers}
"##
    )
}

const SCENARIO: &str = r##"
scenario "t" {
  name               = "T"
  version            = "0.1.0"
  system             = s
  min_system_version = "0.1.0"
  players            = [ada, dag, hel]
  gm                 = "manual"
}

map "room" {
  type    = place
  name    = "Room"
  grid    = "square"
  columns = 12
  rows    = 6
  scale   = 5
  ambient = 0
  fog     = "sight"

  wall {
    points = [point(6, 0), point(6, 2)]
  }
  wall {
    points = [point(6, 3), point(6, 6)]
  }
  wall {
    points = [point(9, 0), point(9, 6)]
    stops  = ["move", "heat"]
  }
}

entity "gate" {
  type     = door
  name     = "Gate"
  location = room
  at       = [point(6, 2), point(6, 3)]
}

entity "ada" {
  type     = being
  name     = "Ada"
  location = room
  at       = point(1, 2)
  TORCH    = 15
}

entity "dag" {
  type     = being
  name     = "Dag"
  location = room
  at       = point(0, 2)
  DARK     = 20
}

entity "hel" {
  type     = being
  name     = "Hel"
  location = room
  at       = point(0, 3)
  HOT      = true
}

entity "imp" {
  type     = warm
  name     = "Imp"
  location = room
  at       = point(4, 2)
}

entity "wisp" {
  type     = ghost
  name     = "Wisp"
  location = room
  at       = point(4, 3)
}

entity "shade" {
  type     = ghost
  name     = "Shade"
  location = room
  at       = point(5, 5)
}

entity "beyond" {
  type     = warm
  name     = "Beyond"
  location = room
  at       = point(8, 2)
}
"##;

fn room() -> Game<MemoryStorage> {
    world(&format!("{}{SCENARIO}", game("")), 1)
}

fn player(g: &Game<MemoryStorage>, key: &str) -> Viewer {
    Viewer::player(Some(id(g, key)))
}

fn sees(g: &Game<MemoryStorage>, who: &str, what: &str) -> bool {
    g.can_see(id(g, what), player(g, who))
}

fn known_at(g: &Game<MemoryStorage>, who: &str, sense: &str, at: Point) -> bool {
    let k = g.knowledge(id(g, "room"), player(g, who)).unwrap();
    let cell = k.board.number(at).unwrap();
    k.visible.get(sense).is_some_and(|c| c.contains(cell))
}

fn remembered_at(g: &Game<MemoryStorage>, who: &str, sense: &str, at: Point) -> bool {
    let k = g.knowledge(id(g, "room"), player(g, who)).unwrap();
    let cell = k.board.number(at).unwrap();
    k.remembered.get(sense).is_some_and(|c| c.contains(cell))
}

fn open_gate(g: &mut Game<MemoryStorage>) {
    let gate = id(g, "gate");
    let edit = Edit::Set {
        entity: gate,
        attribute: "OPEN".into(),
        value: Value::Bool(true),
    };
    assert!(matches!(
        g.edit(edit, None).unwrap(),
        Outcome::Accepted { .. }
    ));
}

#[test]
fn a_sense_with_light_needs_light_and_others_do_not() {
    let g = room();
    // Ada's torch reaches 3 cells, and the room has no other light.
    assert!(known_at(&g, "ada", "sight", p(3, 2)));
    assert!(!known_at(&g, "ada", "sight", p(5, 2)));
    // Dag has no light, and darkvision reaches 4 cells.
    assert!(known_at(&g, "dag", "dark", p(4, 2)));
    assert!(!known_at(&g, "dag", "dark", p(5, 2)));
    // Ada's light is hers, and Dag's sight uses it, as light is on the map.
    assert!(known_at(&g, "dag", "sight", p(2, 2)));
}

#[test]
fn a_range_limits_a_sense_and_no_range_does_not() {
    let g = room();
    assert!(!sees(&g, "dag", "beyond"));
    assert!(known_at(&g, "hel", "heat", p(5, 5)));
    assert!(known_at(&g, "hel", "heat", p(5, 0)));
}

#[test]
fn walls_stop_what_they_say() {
    let mut g = room();
    assert!(!known_at(&g, "hel", "heat", p(8, 3)));
    open_gate(&mut g);
    // Through the door now, and on past glass by sight, not by heat.
    assert!(known_at(&g, "hel", "heat", p(8, 2)));
    assert!(!known_at(&g, "hel", "heat", p(10, 2)));
    let cave = id(&g, "room");
    let ambient = charming_rpg_engine::world::MapSettings {
        ambient: Some(Decimal::from_int(1).unwrap()),
        ..Default::default()
    };
    g.edit(
        Edit::Map {
            map: cave,
            set: ambient,
        },
        None,
    )
    .unwrap();
    assert!(known_at(&g, "ada", "sight", p(10, 2)));
}

#[test]
fn appears_says_what_a_sense_finds() {
    let g = room();
    let model = g
        .map_for(id(&g, "room"), player(&g, "hel"))
        .unwrap()
        .unwrap();
    let found = |name: &str| {
        let token = model.tokens.iter().find(|t| t.name == name);
        token.map(|t| t.found.clone()).unwrap_or_default()
    };
    // A warm thing shows to heat. A ghost does not, and in the torch's light
    // it is found by sight alone.
    assert!(found("Imp").contains(&"heat".to_string()));
    assert_eq!(found("Wisp"), ["sight"]);
    // Out of the light, a ghost is not found at all.
    assert!(!sees(&g, "hel", "shade"));
    // Darkvision does not care.
    assert!(sees(&g, "dag", "wisp"));
}

#[test]
fn the_rules_read_senses_and_light() {
    let mut g = world(&format!("{}{SCENARIO}", game("")), 1);
    let ada = id(&g, "ada");
    let dag = id(&g, "dag");
    assert_eq!(
        g.submit_as(
            Some(ada),
            "read_light",
            &Default::default(),
            Answerer::Player
        )
        .unwrap(),
        Outcome::Accepted { tick: 1 }
    );
    assert_eq!(
        g.attribute(ada, "LEVEL").unwrap(),
        Value::Number(Decimal::from_int(2).unwrap())
    );
    // `visible_to` follows senses, so what is past a shut door is not found.
    let looks = g.actions_for(dag);
    let looks = looks.iter().filter(|o| o.action == "look");
    assert_eq!(looks.count(), 1);
}

#[test]
fn what_cannot_be_seen_is_kept_from_every_list() {
    let g = room();
    assert!(!sees(&g, "ada", "beyond"));
    let ada = id(&g, "ada");
    assert!(!g.nearby_for(ada).contains(&id(&g, "beyond")));
    let room_id = id(&g, "room");
    let model = g.map_for(room_id, player(&g, "ada")).unwrap().unwrap();
    assert!(model.tokens.iter().all(|t| t.name != "Beyond"));
    // The far wall borders nothing Ada knows of.
    assert!(model.walls.iter().all(|w| w.id != 3), "{:?}", model.walls);
    assert_eq!(model.version, 0);
}

#[test]
fn a_door_opened_changes_what_is_seen_for_that_player_alone() {
    let mut g = room();
    assert!(!sees(&g, "hel", "beyond"));
    open_gate(&mut g);
    assert!(sees(&g, "hel", "beyond"));
    // Hel stands in line with the gap, and Ada has only a torch.
    assert!(!sees(&g, "ada", "beyond"));
}

#[test]
fn cells_are_remembered_for_each_sense_and_a_replay_gives_the_same() {
    let play = || {
        let mut g = room();
        let ada = id(&g, "ada");
        let route = BTreeMap::from([(
            "route".to_string(),
            Input::Path {
                path: vec![p(2, 2), p(3, 2), p(4, 1)],
                version: None,
            },
        )]);
        assert!(matches!(
            g.submit_as(Some(ada), "walk", &route, Answerer::Player)
                .unwrap(),
            Outcome::Accepted { .. }
        ));
        g
    };
    let g = play();
    // Ada walked on, and what the torch showed at the start is remembered.
    assert!(remembered_at(&g, "ada", "sight", p(0, 5)) || known_at(&g, "ada", "sight", p(0, 5)));
    assert!(remembered_at(&g, "ada", "sight", p(0, 3)));
    let again = play();
    let room_id = id(&g, "room");
    assert_eq!(
        g.world().maps[&room_id].fog,
        again.world().maps[&room_id].fog
    );
}

#[test]
fn a_mistake_in_sight_is_on_the_timeline_and_memory_is_left_as_it_was() {
    let text = format!("{}{SCENARIO}", game("")).replace(
        "      radius = self.TORCH\n",
        "      radius = self.SEEN > 0 ? [1][5] : self.TORCH\n",
    );
    assert!(text.contains("[1][5]"), "test setup");
    let mut g = world(&text, 1);
    let room_id = id(&g, "room");
    let fog = g.world().maps[&room_id].fog.clone();
    let edit = Edit::Set {
        entity: id(&g, "dag"),
        attribute: "SEEN".into(),
        value: Value::whole(1),
    };
    // Sight changes no result, so the edit goes through.
    assert!(matches!(
        g.edit(edit, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    let said: Vec<String> = g
        .timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Error { message } => Some(message.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("What each seat sees could not be remembered:"),
        "{said:?}"
    );
    assert!(said[0].contains("this list of 1"), "{said:?}");
    assert_eq!(g.world().maps[&room_id].fog, fog, "memory is as it was");
}

#[test]
fn a_seer_whose_senses_cannot_be_worked_out_sees_nothing_and_the_timeline_says_why() {
    let text = format!("{}{SCENARIO}", game("")).replace(
        "      range = self.DARK\n",
        "      range = self.SEEN > 0 ? [1][5] : self.DARK\n",
    );
    assert!(text.contains("[1][5]"), "test setup");
    let mut g = world(&text, 1);
    let edit = Edit::Set {
        entity: id(&g, "dag"),
        attribute: "SEEN".into(),
        value: Value::whole(1),
    };
    assert!(matches!(
        g.edit(edit, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    let said: Vec<String> = g
        .timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Error { message } => Some(message.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("Dag sees nothing"), "{said:?}");
    assert!(said[0].contains("this list of 1"), "{said:?}");
    // Dag stays blind; Ada, who has sight, is not.
    assert!(!sees(&g, "dag", "imp"));
    assert!(sees(&g, "ada", "imp"));
}

#[test]
fn a_walk_meeting_what_is_unseen_stops_there_and_pays_for_what_it_did() {
    let mut g = room();
    let hel = id(&g, "hel");
    // Heat finds this far, and not the ghost, so the route is good.
    assert!(!sees(&g, "hel", "shade"));
    let route = BTreeMap::from([(
        "route".to_string(),
        Input::Path {
            path: vec![p(1, 4), p(2, 5), p(3, 5), p(4, 5), p(5, 5), p(5, 4)],
            version: None,
        },
    )]);
    let outcome = g
        .submit_as(Some(hel), "walk", &route, Answerer::Player)
        .unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(g.world().position(hel), Some(p(4, 5)));
    assert_eq!(
        g.attribute(hel, "LEVEL").unwrap(),
        Value::Number(Decimal::from_int(99).unwrap())
    );
}

#[test]
fn a_free_move_or_a_route_onto_what_is_unseen_is_refused_alike() {
    let mut g = room();
    let ada = id(&g, "ada");
    let viewer = player(&g, "ada");
    let refused = g.free_move_refused(ada, p(11, 5), viewer).unwrap();
    assert_eq!(
        refused.as_deref(),
        Some("There is nothing there to aim at.")
    );
    let route = BTreeMap::from([(
        "route".to_string(),
        Input::Path {
            path: vec![p(2, 1), p(3, 1), p(4, 1), p(5, 1), p(6, 1), p(7, 1)],
            version: None,
        },
    )]);
    let outcome = g
        .submit_as(Some(ada), "walk", &route, Answerer::Player)
        .unwrap();
    assert!(
        matches!(&outcome, Outcome::Rejected { reason } if reason.contains("nothing there")),
        "{outcome:?}"
    );
}

/// Ada with no torch, who finds nothing, and knows only where she stands.
fn in_the_dark() -> Game<MemoryStorage> {
    let mut g = room();
    let dark = Edit::Set {
        entity: id(&g, "ada"),
        attribute: "TORCH".into(),
        value: Value::Number(Decimal::ZERO),
    };
    let forget = Edit::Fog {
        map: id(&g, "room"),
        change: FogChange::Reset { group: None },
    };
    for edit in [dark, forget] {
        assert!(matches!(
            g.edit(edit, None).unwrap(),
            Outcome::Accepted { .. }
        ));
    }
    g
}

#[test]
fn someone_in_the_dark_can_feel_their_way_a_step() {
    let g = in_the_dark();
    let ada = id(&g, "ada");
    assert!(!known_at(&g, "ada", "sight", p(2, 2)));
    let reach = g.reach(ada, "walk", player(&g, "ada")).unwrap().unwrap();
    assert!(reach.cells.contains_key(&p(2, 2)), "one step");
    assert!(!reach.cells.contains_key(&p(3, 2)), "no more than one");
}

#[test]
fn feeling_a_step_tells_no_more_than_walking_it_would() {
    let plain = in_the_dark();
    let mut hiding = in_the_dark();
    let ada = id(&hiding, "ada");
    let viewer = player(&hiding, "ada");
    let (shade, room_id) = (id(&hiding, "shade"), id(&hiding, "room"));
    // On the next cell: something which stops her, and land she cannot see.
    // A step on, a wall.
    for edit in [
        Edit::Place {
            entity: shade,
            map: None,
            at: p(2, 2),
            facing: None,
        },
        Edit::Paint {
            map: room_id,
            terrain: "mud".into(),
            label: None,
            color: None,
            cells: vec![p(2, 2), p(2, 1)],
            on: true,
        },
        Edit::Wall {
            map: room_id,
            add: Some(charming_rpg_engine::world::NewWall {
                line: charming_rpg_dsl::geometry::WallLine::Points(vec![p(3, 1), p(3, 4)]),
                stops: None,
                look: None,
            }),
            remove: None,
        },
    ] {
        assert!(matches!(
            hiding.edit(edit, None).unwrap(),
            Outcome::Accepted { .. }
        ));
    }

    // Asked beforehand, nothing differs.
    let reach = |g: &Game<MemoryStorage>| g.reach(ada, "walk", viewer).unwrap().unwrap();
    assert_eq!(reach(&plain).cells, reach(&hiding).cells);
    let map = |g: &Game<MemoryStorage>| g.map_for(room_id, viewer).unwrap().unwrap();
    assert_eq!(map(&plain), map(&hiding));
    assert_eq!(
        g_refused(&plain, ada, viewer),
        g_refused(&hiding, ada, viewer)
    );

    // Walking it, she stays put, and is told only that.
    let route = BTreeMap::from([(
        "route".to_string(),
        Input::Path {
            path: vec![p(2, 2)],
            version: None,
        },
    )]);
    let outcome = hiding
        .submit_as(Some(ada), "walk", &route, Answerer::Player)
        .unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(hiding.world().position(ada), Some(p(1, 2)));
    assert_eq!(map(&plain), map(&hiding), "still nothing is shown of it");
}

/// What the rules say of a move to the next cell.
fn g_refused(
    g: &Game<MemoryStorage>,
    ada: charming_rpg_engine::world::EntityId,
    viewer: Viewer,
) -> (Option<String>, Vec<String>) {
    (
        g.free_move_refused(ada, p(2, 2), viewer).unwrap(),
        g.free_move_warnings(ada, p(2, 2), viewer).unwrap(),
    )
}

/// A measured hall, with two long walls crossing, and Ada in one corner.
const MEASURED: &str = r##"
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
}

scenario "m" {
  name               = "M"
  version            = "0.1.0"
  system             = s
  min_system_version = "0.1.0"
  players            = [ada]
  gm                 = "manual"
}

map "field" {
  type   = place
  name   = "Field"
  grid   = "measured"
  width  = 100
  height = 100
  step   = 5
  fog    = "sight"

  wall {
    points = [point(20, 0), point(20, 100)]
  }
  wall {
    points = [point(0, 50), point(100, 50)]
  }
}

entity "ada" {
  type     = being
  name     = "Ada"
  location = field
  at       = point(10, 10)
}
"##;

#[test]
fn a_wall_on_a_measured_map_is_sent_only_as_far_as_is_known() {
    let g = world(MEASURED, 1);
    let viewer = Viewer::player(Some(id(&g, "ada")));
    let known = g.map_for(id(&g, "field"), viewer).unwrap().unwrap();
    assert_eq!(known.walls.len(), 2, "{:?}", known.walls);
    let most = |pick: fn(&Point) -> Decimal| {
        let points = known.walls.iter().flat_map(|w| &w.points);
        points.map(|a| pick(&a.0)).max().unwrap()
    };
    // She sees to the walls, so each is known to where they cross, and a step
    // past, as a cell next to a known one borders it. Neither runs on to the
    // edge of the map.
    let far = Decimal::from_int(60).unwrap();
    assert!(most(|p| p.y) < far, "{:?}", known.walls);
    assert!(most(|p| p.x) < far, "{:?}", known.walls);
    // What she is sent stops her just as the whole wall would.
    let gm = g
        .map_for(id(&g, "field"), Viewer::gm(None))
        .unwrap()
        .unwrap();
    assert_eq!(gm.walls[0].points.len(), 2, "the GM has the wall as drawn");
}

#[test]
fn manual_fog_shows_what_the_gm_reveals() {
    let text =
        format!("{}{SCENARIO}", game("")).replace("fog     = \"sight\"", "fog     = \"manual\"");
    let mut g = world(&text, 1);
    let room_id = id(&g, "room");
    assert!(!sees(&g, "ada", "imp"));
    let change = FogChange::Cells {
        cells: vec![p(4, 2)],
        revealed: true,
    };
    g.edit(
        Edit::Fog {
            map: room_id,
            change,
        },
        None,
    )
    .unwrap();
    assert!(sees(&g, "ada", "imp"));
    let change = FogChange::All { revealed: false };
    g.edit(
        Edit::Fog {
            map: room_id,
            change,
        },
        None,
    )
    .unwrap();
    assert!(!sees(&g, "ada", "imp"));
    assert!(sees(&g, "ada", "ada"));
}

#[test]
fn resetting_a_group_forgets_what_it_saw() {
    let mut g = room();
    let room_id = id(&g, "room");
    let ada = id(&g, "ada");
    let group = format!("seat {}", ada.0);
    let before = g.world().maps[&room_id].fog.seen.len();
    assert_eq!(before, 3);
    let change = FogChange::Reset { group: Some(group) };
    g.edit(
        Edit::Fog {
            map: room_id,
            change,
        },
        None,
    )
    .unwrap();
    // It sees what it sees, as sight is worked out as the edit ends.
    assert_eq!(g.world().maps[&room_id].fog.seen.len(), 3);
}

/// The same things done in a game, with and without layers.
fn timeline_of(text: &str) -> Vec<String> {
    let mut g = world(text, 3);
    let ada = id(&g, "ada");
    let route = BTreeMap::from([(
        "route".to_string(),
        Input::Path {
            path: vec![p(2, 2), p(3, 2)],
            version: None,
        },
    )]);
    g.submit_as(Some(ada), "walk", &route, Answerer::Player)
        .unwrap();
    open_gate(&mut g);
    g.submit_as(
        Some(ada),
        "read_light",
        &Default::default(),
        Answerer::Player,
    )
    .unwrap();
    g.timeline()
        .unwrap()
        .iter()
        .map(|e| format!("{e:?}"))
        .collect()
}

#[test]
fn removing_every_layer_gives_the_same_timeline() {
    let plain = format!("{}{SCENARIO}", game(""));
    let layers = r##"
  layer "lit" {
    sense = "sight"
    tint  = "#e8c15a"
  }
  layer "heat" {
    sense = "heat"
    mark {
      at   = point(1, 1)
      text = "Warm"
    }
  }
  layer "notes" {
    visible = false
  }
"##;
    let layered = plain.replace(
        "  fog     = \"sight\"\n",
        &format!("  fog     = \"sight\"\n{layers}"),
    );
    assert_ne!(plain, layered);
    assert_eq!(timeline_of(&plain), timeline_of(&layered));
}

#[test]
fn a_picture_is_named_only_to_the_gm_and_comes_in_tiles_under_fog() {
    let text = format!("{}{SCENARIO}", game("")).replace(
        "  fog     = \"sight\"\n",
        "  fog     = \"sight\"\n  image   = \"maps/room.webp\"\n",
    );
    let g = world(&text, 1);
    let room_id = id(&g, "room");
    let gm = g.map_for(room_id, Viewer::everything()).unwrap().unwrap();
    assert_eq!(gm.layers[0].image.as_deref(), Some("maps/room.webp"));
    assert!(gm.layers[0].picture.as_ref().unwrap().whole);
    let seen = g.map_for(room_id, player(&g, "ada")).unwrap().unwrap();
    assert!(seen.warnings.is_empty());
    assert!(seen.layers.iter().all(|l| l.image.is_none()));
    let picture = seen.layers[0].picture.as_ref().unwrap();
    assert!(!picture.whole);
    assert_eq!((picture.across, picture.down), (6, 3));
}

/// Every cell of a map is on some tile, and all the cells take in all tiles.
fn tiles_cover_every_cell(grid: Grid) {
    use charming_rpg_engine::sight::{CellSet, tiles_of, tiling};
    let board = Board::of(grid);
    let (across, down) = tiling(&grid);
    let count = (across * down) as usize;
    let mut each = CellSet::empty(count);
    for i in 0..board.size() {
        let mut one = CellSet::empty(board.size());
        one.insert(i);
        let tiles = tiles_of(&board, &one);
        assert!(!tiles.is_empty(), "cell {i} of {grid:?}");
        assert!(tiles.iter().count() <= 9, "{grid:?}");
        each.union(&tiles);
    }
    assert_eq!(each.iter().count(), count, "{grid:?}");
    assert_eq!(tiles_of(&board, &CellSet::all(board.size())), each);
}

#[test]
fn tiles_cover_every_kind_of_map() {
    let scale = Decimal::from_int(5).unwrap();
    for (columns, rows) in [(1, 1), (7, 5), (8, 4)] {
        tiles_cover_every_cell(Grid::Square {
            columns,
            rows,
            scale,
        });
        for orientation in [Orientation::Flat, Orientation::Pointy] {
            tiles_cover_every_cell(Grid::Hex {
                columns,
                rows,
                scale,
                orientation,
            });
        }
    }
    tiles_cover_every_cell(Grid::Measured {
        width: Decimal::from_int(47).unwrap(),
        height: Decimal::from_int(30).unwrap(),
        step: scale,
    });
}

#[test]
fn a_token_takes_the_colour_of_the_sense_which_found_it() {
    let text = format!("{}{SCENARIO}", game("")).replace(
        "  fog     = \"sight\"\n",
        "  fog     = \"sight\"\n  layer \"heat\" {\n    sense = \"heat\"\n  }\n",
    );
    let g = world(&text, 1);
    let model = g
        .map_for(id(&g, "room"), player(&g, "hel"))
        .unwrap()
        .unwrap();
    let imp = model.tokens.iter().find(|t| t.name == "Imp").unwrap();
    assert_eq!(imp.appears["heat"], "#ff5a1f");
}

#[test]
fn sight_changes_no_result_of_a_map_with_no_fog() {
    let text = format!("{}{SCENARIO}", game("")).replace("  fog     = \"sight\"\n", "");
    let g = world(&text, 1);
    assert!(sees(&g, "ada", "beyond"));
    assert!(g.knowledge(id(&g, "room"), player(&g, "ada")).is_none());
}

/// The index gives the same answer as looking at every wall, on walls of every
/// slant, and on lines touching their ends.
#[test]
fn the_index_of_walls_agrees_with_looking_at_them_all() {
    let grid = Grid::Square {
        columns: 40,
        rows: 40,
        scale: Decimal::from_int(5).unwrap(),
    };
    let board = Board::of(grid);
    let mut state: u64 = 12345;
    let mut next = |most: i64| {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        i64::try_from((state >> 33) % u64::try_from(most).unwrap()).unwrap()
    };
    let walls: Vec<Segment> = (0..300)
        .map(|_| {
            let from = Lattice {
                x: next(40) * 1000,
                y: next(40) * 1000,
            };
            let to = Lattice {
                x: from.x + (next(9) - 4) * 1000,
                y: from.y + (next(9) - 4) * 1000,
            };
            Segment { from, to }
        })
        .collect();
    let lines = Lines::new(&board, walls.clone());
    for _ in 0..20000 {
        let half = 500;
        let line = Segment {
            from: Lattice {
                x: next(40) * 1000 + half * next(2),
                y: next(40) * 1000 + half * next(2),
            },
            to: Lattice {
                x: next(40) * 1000 + half * next(2),
                y: next(40) * 1000 + half * next(2),
            },
        };
        assert_eq!(lines.blocked(line), blocked(line, &walls), "{line:?}");
    }
}

/// Working from the walls all senses share gives what looking at all of a
/// sense's walls gives, also where one of each meets, and from a large token.
#[test]
fn sharing_lines_between_senses_changes_no_answer() {
    let grid = Grid::Square {
        columns: 24,
        rows: 24,
        scale: Decimal::from_int(5).unwrap(),
    };
    let board = Board::of(grid);
    let diagonals = [1];
    let measure = Measure {
        grid,
        diagonals: &diagonals,
    };
    let mut state: u64 = 777;
    let mut next = |most: i64| {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        i64::try_from((state >> 33) % u64::try_from(most).unwrap()).unwrap()
    };
    // Corners on whole cells, so walls of the two kinds often share an end.
    let mut wall = || {
        let from = Lattice {
            x: next(24) * 1000,
            y: next(24) * 1000,
        };
        let to = Lattice {
            x: from.x + (next(5) - 2) * 1000,
            y: from.y + (next(5) - 2) * 1000,
        };
        Segment { from, to }
    };
    for round in 0..8 {
        let shared: Vec<Segment> = (0..40).map(|_| wall()).collect();
        let extra: Vec<Segment> = (0..40).map(|_| wall()).collect();
        let token = Token::grounded(p(11, 11), Decimal::from_int(1 + round % 2).unwrap());
        let (quick, plain) = by_shared_walls(&board, &measure, (shared, extra), token);
        assert_eq!(quick, plain);
    }
}

/// Someone with no seat, whose sight cannot be worked out, as a light near
/// them fails, sees nothing, and it is worked out once until something
/// happens, not at each look.
#[test]
fn a_sight_which_fails_is_not_worked_out_again_until_something_happens() {
    let text = format!("{}{SCENARIO}", game(""))
        .replace(
            "      radius = self.TORCH\n",
            "      radius = self.SEEN > 0 ? [1][5] : self.TORCH\n",
        )
        .replace(
            "players            = [ada, dag, hel]",
            "players            = [hel]",
        )
        .replace("  TORCH    = 15\n", "  TORCH    = 15\n  SEEN     = 1\n")
        .replace(
            "  at       = point(0, 3)\n  HOT      = true\n",
            "  HOT      = true\n",
        );
    assert!(
        text.contains("[1][5]") && text.contains("SEEN     = 1"),
        "test setup"
    );
    let mut g = world(&text, 1);
    // Dag has no seat, and the sight of a seat needs no light: only his fails
    let dag = player(&g, "dag");
    let worked = |g: &Game<MemoryStorage>| g.reading().sight_worked_apart();
    assert!(!g.can_see(id(&g, "imp"), dag));
    assert_eq!(worked(&g), 1);
    assert!(!g.can_see(id(&g, "beyond"), dag));
    assert!(g.knowledge(id(&g, "room"), dag).is_some());
    assert_eq!(worked(&g), 1, "kept for the world as it stands");
    // Something happens: it is worked out again, once
    let edit = Edit::Set {
        entity: id(&g, "imp"),
        attribute: "SEEN".into(),
        value: Value::whole(2),
    };
    g.edit(edit, None).unwrap();
    assert!(!g.can_see(id(&g, "imp"), dag));
    assert!(!g.can_see(id(&g, "imp"), dag));
    assert_eq!(worked(&g), 2);
}
