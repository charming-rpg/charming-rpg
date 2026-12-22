//! Zones: an area which goes where its bearer goes, and fires triggers on
//! those it reaches (see Zones in docs/dsl/maps.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_dsl::geometry::Point;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind};
use charming_rpg_engine::world::{Edit, EntityId, Input, Value};
use charming_rpg_engine::{Game, Outcome, Viewer};

mod support;
use support::{accepted, id, p, world};

const GAME: &str = r##"
system "s" {
  name    = "S"
  version = "0.1.0"
  time {
    unit   = "round"
    event  = round_passes
    action = 0
  }
  turns {
    mode  = "encounter"
    from  = being
    event = take_turn
    roll "initiative" {
      dice = "1d20"
    }
  }
}

event "round_passes" {}
event "take_turn" {}

entity_type "place" {
  is_map = true
}

entity_type "being" {
  attribute "LIF" {
    type    = number
    default = 10
  }
  attribute "LEFT" {
    type    = number
    default = 0
  }
  attribute "FELT" {
    type    = bool
    default = false
  }
  attribute "SAW" {
    type    = bool
    default = false
  }
  attribute "STAMINA" {
    type    = number
    default = 100
  }
}

# A walk which pays double on webbed ground
action "trudge" {
  label = "Trudge"
  actor = being
  input "route" {
    path {
      limit = 100
      cost  = contains(each.terrain, "webbed") ? each.distance * 2 : each.distance
    }
  }
  effect "walk" {
    entity = self
    path   = input.route
    spends = self.STAMINA
    cost   = contains(each.terrain, "webbed") ? each.distance * 2 : each.distance
  }
}

# What reads the map: a fog no sense sees through, a web which is sticky
# ground, and a wall of force nothing moves through
entity_type "fog" {
  zone {
    area  = circle(self, 0)
    who   = false
    stops = ["senses"]
  }
}

entity_type "web" {
  zone {
    area    = circle(self, 0)
    who     = false
    terrain = ["webbed"]
  }
}

# Ground whose terrain is what its bearer says
entity_type "mire" {
  attribute "GROUND" {
    type    = string
    default = "webbed"
  }
  zone {
    area    = circle(self, 0)
    who     = false
    terrain = [self.GROUND]
  }
}

# A web nobody is shown but the GM, as a trap is
entity_type "snare" {
  zone {
    label   = "Snare"
    area    = circle(self, 0)
    who     = false
    terrain = ["webbed"]
    visible = false
  }
}

entity_type "force" {
  zone {
    area  = circle(self, 0)
    who   = false
    stops = ["move"]
  }
}

# A wall of fire: no sense sees through it, and it burns those beside it
entity_type "fire_wall" {
  barrier {
    stops = ["senses"]
  }

  zone {
    area = along(self, 5)
    who  = is_a(each, entity_type.being)

    trigger "burn" {
      on     = ["appear", "enter", "turn_end"]
      repeat = "each_turn"
      effect "change" {
        attribute = trigger.entity.LIF
        by        = -3
      }
    }
  }
}

definition "fire_wall" {
  type = fire_wall
  name = "Wall of fire"
}

action "raise_wall" {
  label = "Raise a wall of fire"
  actor = being
  effect "create" {
    definition = definition.fire_wall
    to         = self.location
    at         = [point(4, 0), point(4, 8)]
  }
}

action "feel" {
  label = "Feel the ground"
  actor = being
  effect "set" {
    attribute = self.FELT
    value     = contains(terrain_at(self.position), "webbed")
  }
}

action "look" {
  label = "Look at Bob"
  actor = being
  effect "set" {
    attribute = self.SAW
    value     = can_see(self, entity.bob)
  }
}

# A beam of light: whoever it reaches is burnt once a turn, as it appears,
# as they come into it, and as a turn of theirs ends in it.
entity_type "beam" {
  token {
    scenery = true
  }

  zone {
    label = "Beam"
    area  = circle(self, 5)
    who   = is_a(each, entity_type.being)

    trigger "burn" {
      on     = ["appear", "enter", "turn_end"]
      repeat = "each_turn"
      effect "change" {
        attribute = trigger.entity.LIF
        by        = -1
      }
    }

    trigger "cool" {
      on = "leave"
      effect "change" {
        attribute = trigger.entity.LEFT
        by        = 1
      }
    }
  }
}

# Guardians around whoever calls them: others nearby are slowed while they
# stay, and smitten once a turn
status "slowed" {
  applies_to = being
  label      = "Slowed"
}

status "guarded" {
  applies_to = being
  label      = "Guarded"

  zone {
    area   = circle(self, 5)
    who    = is_a(each, entity_type.being) && each != self
    status = slowed

    trigger "smite" {
      on     = ["appear", "enter", "turn_end"]
      repeat = "each_turn"
      effect "change" {
        attribute = trigger.entity.LIF
        by        = -2
      }
    }
  }
}

action "guard" {
  label = "Guard"
  actor = being
  effect "status" {
    status = guarded
    target = self
  }
}

action "unguard" {
  label = "Stop guarding"
  actor = being
  effect "end_status" {
    status = guarded
    target = self
  }
}

action "shake_off" {
  label = "Shake it off"
  actor = being
  effect "end_status" {
    status = slowed
    target = self
  }
}

definition "beam" {
  type = beam
  name = "Beam"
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

action "conjure" {
  label = "Conjure"
  actor = being
  input "there" {
    point {
      range = 60
    }
  }
  effect "create" {
    definition = definition.beam
    to         = self.location
    at         = input.there
  }
}

action "move_beam" {
  label = "Move the beam"
  actor = being
  effect "move" {
    entity = entity.lamp
    at     = point(1, 2)
  }
}

scenario "t" {
  name    = "T"
  system  = s
  players = [ada, bob]
}

map "hall" {
  type    = place
  name    = "Hall"
  grid    = "square"
  columns = 12
  rows    = 8
  scale   = 5
}

entity "ada" {
  type     = being
  name     = "Ada"
  location = hall
  at       = point(1, 1)
}

entity "bob" {
  type     = being
  name     = "Bob"
  location = hall
  at       = point(1, 5)
}

entity "lamp" {
  type     = beam
  name     = "Lamp"
  location = hall
  at       = point(9, 1)
}
"##;

fn game() -> Game<MemoryStorage> {
    world(GAME, 7)
}

fn as_one(
    g: &mut Game<MemoryStorage>,
    who: &str,
    action: &str,
    inputs: BTreeMap<String, Input>,
) -> Outcome {
    let actor = id(g, who);
    g.submit_as(Some(actor), action, &inputs, Answerer::Player)
        .unwrap()
}

fn walk(g: &mut Game<MemoryStorage>, who: &str, path: &[Point]) -> Outcome {
    let route = Input::Path {
        path: path.to_vec(),
        version: None,
    };
    as_one(
        g,
        who,
        "walk",
        BTreeMap::from([("route".to_string(), route)]),
    )
}

fn along(xs: impl Iterator<Item = i64>, y: i64) -> Vec<Point> {
    xs.map(|x| p(x, y)).collect()
}

fn lif(g: &Game<MemoryStorage>, who: &str) -> Value {
    g.attribute(id(g, who), "LIF").unwrap()
}

fn left(g: &Game<MemoryStorage>, who: &str) -> Value {
    g.attribute(id(g, who), "LEFT").unwrap()
}

fn fired(g: &Game<MemoryStorage>) -> Vec<(String, EntityId)> {
    g.timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::ZoneFired { name, .. } => Some((name.clone(), e.target?)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_zone_made_in_play_reaches_who_is_there_as_it_appears() {
    let mut g = game();
    let there = Input::Point {
        point: p(1, 2),
        version: None,
    };
    accepted(as_one(
        &mut g,
        "ada",
        "conjure",
        BTreeMap::from([("there".to_string(), there)]),
    ));
    // Ada is a cell off, inside; Bob is three off, not.
    assert_eq!(lif(&g, "ada"), Value::whole(9));
    assert_eq!(lif(&g, "bob"), Value::whole(10));
    assert_eq!(fired(&g), [("beam.burn".to_string(), id(&g, "ada"))]);
}

#[test]
fn entering_and_leaving_fire_as_someone_walks_through() {
    let mut g = game();
    accepted(walk(&mut g, "ada", &along(2..=8, 1)));
    assert_eq!(lif(&g, "ada"), Value::whole(9), "entered at (8, 1)");
    assert_eq!(left(&g, "ada"), Value::whole(0));
    accepted(walk(&mut g, "ada", &along((5..=7).rev(), 1)));
    assert_eq!(left(&g, "ada"), Value::whole(1), "left at (7, 1)");
    // With no turn running, once a turn is every time.
    accepted(walk(&mut g, "ada", &along(6..=8, 1)));
    assert_eq!(lif(&g, "ada"), Value::whole(8));
}

#[test]
fn a_zone_trigger_with_only_a_note_never_halts() {
    // As a map's trigger: one whose `when` cannot be worked out leaves a
    // note saying so, and changes no result (see Maps in docs/engine/maps.md and Zones in docs/dsl/maps.md).
    let text = GAME.replace(
        "    trigger \"cool\" {",
        "    trigger \"glint\" {\n      on     = \"enter\"\n      when   = trigger.entity.LIF / 0 > 1\n      remind = \"It glints.\"\n    }\n\n    trigger \"cool\" {",
    );
    let mut g = world(&text, 7);
    accepted(walk(&mut g, "ada", &along(2..=8, 1)));
    assert_eq!(lif(&g, "ada"), Value::whole(9), "burnt as she came in");
    let notes: Vec<&str> = g
        .world()
        .reminders
        .iter()
        .map(|r| r.note.as_str())
        .collect();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(
        notes[0].starts_with("beam.glint could not be worked out:"),
        "{notes:?}"
    );
}

#[test]
fn a_zone_moved_onto_someone_reaches_them() {
    let mut g = game();
    accepted(as_one(&mut g, "bob", "move_beam", BTreeMap::new()));
    assert_eq!(lif(&g, "ada"), Value::whole(9), "Ada stood still");
    assert_eq!(left(&g, "ada"), Value::whole(0));
}

#[test]
fn once_a_turn_counts_every_moment_and_a_turn_ending_there_fires() {
    let mut g = game();
    let (ada, bob) = (id(&g, "ada"), id(&g, "bob"));
    accepted(g.set_encounter(true, Some(vec![ada, bob])).unwrap());
    assert_eq!(g.turn_of(), [ada], "seed 7 puts Ada first");
    // Ada walks into the beam, which is her turn: burnt as she comes in,
    // and not again as it ends there.
    accepted(walk(&mut g, "ada", &along(2..=8, 1)));
    assert_eq!(g.turn_of(), [bob]);
    assert_eq!(lif(&g, "ada"), Value::whole(9));
    // Bob's turn ends, and Ada's next one ends in the beam: a new turn.
    accepted(g.end_turn(Some(bob), Answerer::Player).unwrap());
    assert_eq!(g.turn_of(), [ada]);
    accepted(g.end_turn(Some(ada), Answerer::Player).unwrap());
    assert_eq!(lif(&g, "ada"), Value::whole(8));
    assert_eq!(lif(&g, "bob"), Value::whole(10));
}

#[test]
fn a_map_trigger_can_be_on_a_turn_ending_there() {
    let text = GAME.replace(
        "  scale   = 5\n}",
        "  scale   = 5\n\n  trigger \"bell\" {\n    where  = circle(point(1, 1), 0)\n    on     = \"turn_end\"\n    who    = true\n    repeat = \"each_turn\"\n    remind = \"The bell rings for ${trigger.entity.name}.\"\n  }\n}",
    );
    let mut g = world(&text, 7);
    let (ada, bob) = (id(&g, "ada"), id(&g, "bob"));
    accepted(g.set_encounter(true, Some(vec![ada, bob])).unwrap());
    accepted(g.end_turn(Some(ada), Answerer::Player).unwrap());
    let notes: Vec<String> = g.world().reminders.iter().map(|r| r.note.clone()).collect();
    assert_eq!(notes, ["The bell rings for Ada."]);
}

#[test]
fn nobody_leaves_a_zone_which_goes() {
    let mut g = game();
    accepted(walk(&mut g, "ada", &along(2..=8, 1)));
    let lamp = id(&g, "lamp");
    accepted(g.edit(Edit::Remove { entity: lamp }, None).unwrap());
    assert_eq!(left(&g, "ada"), Value::whole(0));
    // And with it gone, nothing burns.
    accepted(walk(&mut g, "ada", &along(9..=10, 1)));
    assert_eq!(lif(&g, "ada"), Value::whole(9));
}

#[test]
fn a_zone_can_stop_a_walk() {
    let text = GAME.replace(
        "    trigger \"cool\" {",
        "    trigger \"stick\" {\n      on      = \"enter\"\n      stop    = true\n      message = \"${trigger.entity.name} is stuck in the light.\"\n    }\n\n    trigger \"cool\" {",
    );
    let mut g = world(&text, 7);
    accepted(walk(&mut g, "ada", &along(2..=10, 1)));
    let ada = id(&g, "ada");
    assert_eq!(g.world().position(ada), Some(p(8, 1)));
}

fn slowed(g: &Game<MemoryStorage>, who: &str) -> bool {
    let id = id(g, who);
    g.world()
        .instances
        .iter()
        .any(|i| i.target == id && i.status == "slowed")
}

#[test]
fn a_status_bears_a_zone_and_gives_its_status_while_they_stay() {
    let mut g = game();
    accepted(as_one(&mut g, "ada", "guard", BTreeMap::new()));
    assert!(!slowed(&g, "bob"), "Bob is three cells off");
    // Bob walks up beside Ada: smitten and slowed.
    accepted(walk(&mut g, "bob", &[p(1, 4), p(1, 3), p(1, 2)]));
    assert_eq!(lif(&g, "bob"), Value::whole(8));
    assert!(slowed(&g, "bob"));
    assert!(!slowed(&g, "ada"), "not its bearer");
    assert!(fired(&g).iter().any(|(name, _)| name == "guarded.smite"));
    // He steps back out, and it ends.
    accepted(walk(&mut g, "bob", &[p(1, 3), p(1, 4)]));
    assert!(!slowed(&g, "bob"));
    // Ada walks to him: the zone goes with her, and reaches him again.
    accepted(walk(&mut g, "ada", &[p(1, 2), p(1, 3)]));
    assert_eq!(lif(&g, "bob"), Value::whole(6));
    assert!(slowed(&g, "bob"));
    // Shaken off, it is not given again while he stays.
    accepted(as_one(&mut g, "bob", "shake_off", BTreeMap::new()));
    assert!(!slowed(&g, "bob"));
    // Its zone ends with the status, and so does what it gave.
    accepted(walk(&mut g, "bob", &[p(1, 5)]));
    accepted(walk(&mut g, "bob", &[p(1, 4)]));
    assert!(
        slowed(&g, "bob"),
        "given again, after leaving and coming back"
    );
    accepted(as_one(&mut g, "ada", "unguard", BTreeMap::new()));
    assert!(!slowed(&g, "bob"));
    let left = g.timeline().unwrap().iter().any(|e| {
        matches!(&e.kind, EntryKind::StatusEnded { status, how, .. }
            if status == "slowed" && *how == charming_rpg_engine::timeline::StatusEnd::Left)
    });
    assert!(left);
    assert!(
        g.event_log()
            .iter()
            .any(|l| l.contains(" ends on ") && l.ends_with(": it left its zone.")),
        "{:?}",
        g.event_log()
    );
    // Called again beside him, the guardians appear on him at once.
    let life = lif(&g, "bob");
    accepted(as_one(&mut g, "ada", "guard", BTreeMap::new()));
    let Value::Number(was) = life else { panic!() };
    assert_eq!(
        lif(&g, "bob"),
        Value::Number(
            was.checked_sub(charming_rpg_dsl::decimal::Decimal::from_int(2).unwrap())
                .unwrap()
        )
    );
    assert!(slowed(&g, "bob"));
}

fn with(extra: &str) -> Game<MemoryStorage> {
    world(&format!("{GAME}{extra}"), 7)
}

fn read(g: &Game<MemoryStorage>, who: &str, attr: &str) -> Value {
    g.attribute(id(g, who), attr).unwrap()
}

#[test]
fn a_zone_adds_its_terrain_to_the_cells_it_covers() {
    let mut g = with(
        "entity \"strands\" {\n  type     = web\n  location = hall\n  at       = point(1, 1)\n}\n",
    );
    accepted(as_one(&mut g, "ada", "feel", BTreeMap::new()));
    assert_eq!(read(&g, "ada", "FELT"), Value::Bool(true));
    accepted(as_one(&mut g, "bob", "feel", BTreeMap::new()));
    assert_eq!(read(&g, "bob", "FELT"), Value::Bool(false));
    // A walk's steps read it: one step onto the web costs twice.
    let route = Input::Path {
        path: vec![p(1, 4), p(1, 3)],
        version: None,
    };
    let mut g = with(
        "entity \"strands\" {\n  type     = web\n  location = hall\n  at       = point(1, 3)\n}\n",
    );
    accepted(as_one(
        &mut g,
        "bob",
        "trudge",
        BTreeMap::from([("route".to_string(), route)]),
    ));
    assert_eq!(read(&g, "bob", "STAMINA"), Value::whole(85));
}

#[test]
fn a_zones_terrain_is_read_from_its_bearer() {
    let mut g = with(
        "entity \"bog\" {\n  type     = mire\n  location = hall\n  at       = point(1, 1)\n}\n",
    );
    accepted(as_one(&mut g, "ada", "feel", BTreeMap::new()));
    assert_eq!(read(&g, "ada", "FELT"), Value::Bool(true));
    let bog = id(&g, "bog");
    g.edit(
        Edit::Set {
            entity: bog,
            attribute: "GROUND".into(),
            value: Value::String("firm".into()),
        },
        None,
    )
    .unwrap();
    accepted(as_one(&mut g, "ada", "feel", BTreeMap::new()));
    assert_eq!(read(&g, "ada", "FELT"), Value::Bool(false));
}

#[test]
fn a_zone_which_stops_the_senses_hides_what_is_beyond_it() {
    let mut g = game();
    accepted(as_one(&mut g, "ada", "look", BTreeMap::new()));
    assert_eq!(read(&g, "ada", "SAW"), Value::Bool(true));
    let mut g = with(
        "entity \"mist\" {\n  type     = fog\n  location = hall\n  at       = point(1, 3)\n}\n",
    );
    accepted(as_one(&mut g, "ada", "look", BTreeMap::new()));
    assert_eq!(read(&g, "ada", "SAW"), Value::Bool(false));
}

#[test]
fn a_zone_which_stops_movement_cannot_be_walked_into() {
    let mut g = with(
        "entity \"barrier\" {\n  type     = force\n  location = hall\n  at       = point(1, 3)\n}\n",
    );
    accepted(walk(&mut g, "ada", &[p(1, 2), p(1, 3), p(1, 4)]));
    let ada = id(&g, "ada");
    assert_eq!(g.world().position(ada), Some(p(1, 2)));
}

#[test]
fn a_wall_made_in_play_runs_along_its_line_and_burns_beside_it() {
    let mut g = game();
    accepted(as_one(&mut g, "ada", "look", BTreeMap::new()));
    assert_eq!(read(&g, "ada", "SAW"), Value::Bool(true));
    accepted(as_one(&mut g, "ada", "raise_wall", BTreeMap::new()));
    let wall = g
        .world()
        .things()
        .find(|e| e.definition.as_deref() == Some("fire_wall"))
        .map(|e| e.id)
        .unwrap();
    let hall = id(&g, "hall");
    let line = g.world().maps[&hall].barriers.get(&wall).cloned();
    assert_eq!(
        line,
        Some(charming_rpg_dsl::geometry::WallLine::Points(vec![
            p(4, 0),
            p(4, 8)
        ]))
    );
    assert!(g.timeline().unwrap().iter().any(
        |e| matches!(&e.kind, EntryKind::MapChanged { what, .. } if what == "Wall of fire runs along (4, 0), (4, 8)")
    ));
    // Nobody is beside it yet. Bob walks through it, and is burnt once as
    // he comes near, and no more while he stays.
    assert_eq!(lif(&g, "bob"), Value::whole(10));
    accepted(walk(&mut g, "bob", &along(2..=5, 5)));
    assert_eq!(lif(&g, "bob"), Value::whole(7));
    // Ada cannot see him through it.
    accepted(as_one(&mut g, "ada", "look", BTreeMap::new()));
    assert_eq!(read(&g, "ada", "SAW"), Value::Bool(false));
    // Removed, its line goes too.
    accepted(g.edit(Edit::Remove { entity: wall }, None).unwrap());
    assert!(!g.world().maps[&hall].barriers.contains_key(&wall));
}

#[test]
fn only_a_barrier_runs_along_a_line() {
    let text = GAME.replace(
        "    definition = definition.fire_wall\n",
        "    definition = definition.beam\n",
    );
    let mut g = world(&text, 7);
    let outcome = as_one(&mut g, "ada", "raise_wall", BTreeMap::new());
    let Outcome::Halted { reason } = outcome else {
        panic!("{outcome:?}");
    };
    assert!(reason.contains("only a barrier runs along"), "{reason}");
}

#[test]
fn a_viewer_is_shown_the_zones_they_may_see_on_the_map() {
    let g = with(
        "entity \"strands\" {\n  type     = web\n  name     = \"Strands\"\n  location = hall\n  at       = point(1, 3)\n}\nentity \"trap\" {\n  type     = snare\n  location = hall\n  at       = point(5, 5)\n}\n",
    );
    let (hall, bob) = (id(&g, "hall"), id(&g, "bob"));
    let shown = |viewer| {
        let map = g.map_for(hall, viewer).unwrap().unwrap();
        map.zones
            .iter()
            .map(|z| {
                (
                    z.label.clone(),
                    z.cells.iter().map(|c| c.0).collect::<Vec<_>>(),
                )
            })
            .collect::<Vec<_>>()
    };
    // The beam, the strands, and for the GM the snare, each with its cells.
    let player = shown(Viewer::player(Some(bob)));
    let labels: Vec<&str> = player.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(labels, ["Beam", "Strands"]);
    assert_eq!(player[1].1, [p(1, 3)]);
    let gm = shown(Viewer::gm(None));
    let labels: Vec<&str> = gm.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(labels, ["Beam", "Strands", "Snare"]);
}

#[test]
fn a_players_route_pays_for_a_zones_terrain_they_are_shown() {
    let g = with(
        "entity \"strands\" {\n  type     = web\n  location = hall\n  at       = point(1, 3)\n}\n",
    );
    let bob = id(&g, "bob");
    let reach = g
        .reach_for(bob, "trudge", Viewer::player(Some(bob)))
        .unwrap()
        .unwrap();
    let cost = |at: Point| reach.cells.iter().find(|c| c.at.0 == at).map(|c| c.cost);
    // One step onto the web costs ten, as the walk will pay.
    assert_eq!(
        cost(p(1, 3)),
        Some(charming_rpg_dsl::decimal::Decimal::from_int(15).unwrap())
    );
    assert_eq!(
        cost(p(2, 4)),
        Some(charming_rpg_dsl::decimal::Decimal::from_int(5).unwrap())
    );
}

#[test]
fn a_map_holds_at_most_so_many_zones() {
    let mut g = game();
    let conjure = |g: &mut Game<MemoryStorage>, i: i64| {
        let there = Input::Point {
            point: p(i % 12, (i / 12) % 8),
            version: None,
        };
        as_one(
            g,
            "ada",
            "conjure",
            BTreeMap::from([("there".to_string(), there)]),
        )
    };
    // The lamp is one; 99 more make the most a map may have.
    let most = i64::try_from(charming_rpg_dsl::model::MAX_ZONES).unwrap();
    for i in 1..most {
        accepted(conjure(&mut g, i));
    }
    let Outcome::Halted { reason } = conjure(&mut g, most) else {
        panic!("one more zone was allowed");
    };
    assert!(reason.contains("at most 100 zones"), "{reason}");
}

#[test]
fn zones_are_checked_when_loaded() {
    let load = |text: &str| match charming_rpg_dsl::load_sources(&[("game.charmrpg", text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    };
    let wrong = GAME
        .replace("    area  = circle(self, 5)\n", "    area  = 5\n")
        .replace(
            "      on     = [\"appear\", \"enter\", \"turn_end\"]\n",
            "      on     = [\"appear\", \"sees\"]\n      where  = region.well\n",
        );
    let out = load(&wrong);
    assert!(out.contains("unknown `on`, `sees`"), "{out}");
    assert!(out.contains("takes `where` from its zone"), "{out}");
    let wrong = GAME.replace("    area  = circle(self, 5)\n", "    area  = 5\n");
    let out = load(&wrong);
    assert!(
        out.contains("a zone's `area` must be an area or a region, or a list of them"),
        "{out}"
    );
    let wrong = GAME.replace("    who   = is_a(each, entity_type.being)\n", "");
    let out = load(&wrong);
    assert!(out.contains("a `zone` needs `who`"), "{out}");
    let wrong = GAME.replace("    stops = [\"move\"]\n", "    stops = [\"smell\"]\n");
    let out = load(&wrong);
    assert!(out.contains("unknown sense `smell`"), "{out}");
    // A scenario which starts with more zones on a map than it may hold.
    let mut crowded = GAME.to_string();
    for i in 0..100 {
        crowded.push_str(&format!(
            "entity \"web_{i}\" {{\n  type     = web\n  location = hall\n  at       = point({}, {})\n}}\n",
            i % 12,
            (i / 12) % 8
        ));
    }
    let out = load(&crowded);
    assert!(
        out.contains("at most 100 zones in play, and this starts with 101"),
        "{out}"
    );
}

#[test]
fn a_zone_on_a_region_covers_its_cells_wherever_its_bearer_stands() {
    // A pit of two cells on the hall's region, its bearer standing in one,
    // and a second on a region the hall has none of, which covers nothing.
    let text = GAME
        .replace(
            "  rows    = 8\n  scale   = 5\n}\n",
            "  rows    = 8\n  scale   = 5\n\n  region \"pit\" {\n    cells   = [point(5, 1), point(6, 1)]\n    visible = false\n  }\n}\n",
        )
        .replace(
            "# A beam of light",
            "entity_type \"pitfall\" {\n  attribute \"WHERE\" {\n    type    = region\n    default = null\n  }\n  zone {\n    label = \"Pit\"\n    area  = self.WHERE\n    who   = is_a(each, entity_type.being)\n    trigger \"fall\" {\n      on = \"enter\"\n      effect \"change\" {\n        attribute = trigger.entity.LIF\n        by        = -5\n      }\n    }\n  }\n}\n\n# A beam of light",
        );
    let text = format!(
        "{text}entity \"pit\" {{\n  type     = pitfall\n  location = hall\n  at       = point(5, 1)\n  WHERE    = region.pit\n}}\nentity \"nowhere\" {{\n  type     = pitfall\n  location = hall\n  at       = point(2, 6)\n}}\n"
    );
    let mut g = world(&text, 7);
    let hall = id(&g, "hall");
    let map = g.map_for(hall, Viewer::gm(None)).unwrap().unwrap();
    let pit = map.zones.iter().find(|z| z.label == "Pit").unwrap();
    let cells: Vec<Point> = pit.cells.iter().map(|c| c.0).collect();
    assert_eq!(cells, [p(5, 1), p(6, 1)]);
    assert_eq!(map.zones.iter().filter(|z| z.label == "Pit").count(), 1);
    // Ada walks along the row: into the pit at (5, 1), entering it once,
    // and on to (6, 1), still in it.
    accepted(walk(&mut g, "ada", &along(2..=6, 1)));
    assert_eq!(lif(&g, "ada"), Value::whole(5));
    assert_eq!(fired(&g), [("pitfall.fall".to_string(), id(&g, "ada"))]);
}

#[test]
fn a_zone_trigger_which_does_something_on_entering_is_listed_for_the_gms_drops() {
    // A pit which hurts, one whose `when` is false (a trap disarmed), and
    // one which only has a note: the GM's drop asks about the first alone.
    let text = GAME
        .replace(
            "  rows    = 8\n  scale   = 5\n}\n",
            "  rows    = 8\n  scale   = 5\n\n  region \"pit\" {\n    cells   = [point(5, 1), point(6, 1)]\n    visible = false\n  }\n}\n",
        )
        .replace(
            "# A beam of light",
            "entity_type \"pitfall\" {\n  attribute \"WHERE\" {\n    type    = region\n    default = null\n  }\n  attribute \"SAFE\" {\n    type    = bool\n    default = false\n  }\n  zone {\n    label = \"Pit\"\n    area  = self.WHERE\n    who   = is_a(each, entity_type.being)\n    trigger \"fall\" {\n      on   = \"enter\"\n      when = !self.SAFE\n      effect \"change\" {\n        attribute = trigger.entity.LIF\n        by        = -5\n      }\n    }\n    trigger \"hear\" {\n      on     = \"enter\"\n      remind = \"A scrape\"\n    }\n  }\n}\n\n# A beam of light",
        );
    let text = format!(
        "{text}entity \"pit\" {{\n  type     = pitfall\n  name     = \"The pit\"\n  location = hall\n  at       = point(5, 1)\n  WHERE    = region.pit\n}}\nentity \"filled\" {{\n  type     = pitfall\n  name     = \"The filled pit\"\n  location = hall\n  at       = point(2, 6)\n  WHERE    = region.pit\n  SAFE     = true\n}}\n"
    );
    let g = world(&text, 7);
    let listed = g.zone_triggers_on(id(&g, "hall")).unwrap();
    let listed: Vec<_> = listed
        .into_iter()
        .filter(|t| t.name.starts_with("pitfall"))
        .collect();
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0].name, "pitfall.fall");
    assert_eq!(listed[0].label, "The pit");
    let cells: Vec<Point> = listed[0].cells.iter().map(|c| c.0).collect();
    assert_eq!(cells, [p(5, 1), p(6, 1)]);
}
