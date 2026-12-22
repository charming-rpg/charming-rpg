//! Placing things: `move` with `at`, entries, turns starting, and what rules
//! read of a map (see Maps in docs/engine/maps.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::{Grid, Orientation, Point, direction};
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::{EntityId, Input, Value};
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{accepted, act, id, p, world};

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
entity_type "thing" {}
entity_type "being" {
  slot "hand" {
    holds = thing
  }
  attribute "SEEN" {
    type    = list(string)
    default = []
  }
  attribute "SPOT" {
    type    = point
    default = null
  }
  attribute "HOPS" {
    type    = number
    default = 0
  }
}
function "apart" {
  param "a" {}
  param "b" {}
  value = distance(param.a, param.b)
}
action "go" {
  label = "Go to ${input.target.name}"
  actor = being
  input "target" {
    options = self.location.EXITS
  }
  effect "move" {
    entity = self
    to     = input.target
  }
}
action "hop" {
  label = "Hop"
  actor = being
  effect "move" {
    entity = self
    at     = point(5, 5)
  }
}
action "jump_to_cave" {
  label = "Jump"
  actor = being
  effect "move" {
    entity = self
    to     = entity.cave
    at     = point(1, 1)
  }
}
action "jump_to_shed" {
  label = "Jump"
  actor = being
  effect "move" {
    entity = self
    to     = entity.shed
    at     = point(1, 1)
  }
}
action "jump_off" {
  label = "Jump off"
  actor = being
  effect "move" {
    entity = self
    to     = entity.cave
    at     = point(99, 99)
  }
}
action "drop" {
  label = "Off the map"
  actor = being
  effect "move" {
    entity = self
    to     = off_map
  }
}
rule "note_moves" {
  applies_to = being
  on         = engine.moved
  when       = trigger.how == "placed"
  effect "change" {
    attribute = self.HOPS
    by        = 1
  }
  effect "set" {
    attribute = self.SPOT
    value     = trigger.to
  }
}
map "cave" {
  type    = place
  name    = "Cave"
  EXITS   = [field, shed]
  grid    = "square"
  columns = 10
  rows    = 10
  scale   = 5
  entry {
    from = shed
    at   = point(9, 9)
  }
  entry {
    at = point(2, 2)
  }
  wall {
    points = [point(5, 0), point(5, 10)]
  }
  wall {
    points = [point(7, 0), point(7, 10)]
    stops  = ["move"]
  }
  terrain "mud" {
    cells = [point(1, 1)]
  }
  terrain "reeds" {
    cells = [point(1, 1), point(2, 1)]
  }
  region "crypt" {
    cells   = [point(1, 1)]
    visible = false
  }
}
map "field" {
  type    = place
  name    = "Field"
  EXITS   = [cave]
  grid    = "square"
  columns = 10
  rows    = 10
  scale   = 5
}
entity "shed" {
  type  = place
  name  = "Shed"
  EXITS = [cave]
}
entity "stone" {
  type     = thing
  name     = "Stone"
  location = uugh
}
entity "uugh" {
  type     = being
  name     = "Uugh"
  location = shed
}
entity "ugg" {
  type     = being
  name     = "Ugg"
  location = cave
  at       = point(2, 2)
  facing   = 90
}
entity "boris" {
  type     = being
  name     = "Boris"
  location = field
  at       = point(3, 4)
}
scenario "t" {
  name   = "T"
  system = s
  player = uugh
}
"#;

fn go(game: &mut Game<MemoryStorage>, to: &str) -> Outcome {
    let target = id(game, to);
    let option = game
        .actions()
        .into_iter()
        .find(|o| o.action == "go" && o.inputs.values().any(|v| *v == Input::Entity(target)))
        .unwrap();
    game.submit(&option.action, &option.inputs).unwrap()
}

fn halted(outcome: Outcome) -> String {
    match outcome {
        Outcome::Halted { reason } => reason,
        other => panic!("{other:?}"),
    }
}

fn read(game: &Game<MemoryStorage>, who: EntityId, attribute: &str) -> Value {
    game.attribute(who, attribute).unwrap()
}

#[test]
fn at_places_something_on_its_map_and_sets_off_a_rule() {
    let mut game = world(GAME, 1);
    let uugh = id(&game, "uugh");
    act(&mut game, "jump_to_cave");
    assert_eq!(game.world().position(uugh), Some(p(1, 1)));
    act(&mut game, "hop");
    assert_eq!(game.world().position(uugh), Some(p(5, 5)));
    assert_eq!(read(&game, uugh, "HOPS"), Value::whole(2));
    assert_eq!(read(&game, uugh, "SPOT"), Value::Point(p(5, 5)));
    let moved = game
        .timeline()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            EntryKind::Moved { from_at, to_at, .. } => Some((*from_at, *to_at)),
            _ => None,
        });
    assert_eq!(moved, Some((Some(p(1, 1)), Some(p(5, 5)))));
}

#[test]
fn a_bad_at_fails_as_other_bad_moves_do() {
    let mut game = world(GAME, 1);
    let reason = halted(act(&mut game, "jump_to_shed"));
    assert!(reason.contains("Shed has no positions"), "{reason}");
    let reason = halted(act(&mut game, "jump_off"));
    assert!(reason.contains("(99, 99) is not on Cave"), "{reason}");
    // Uugh is on a map of kind `none`.
    let reason = halted(act(&mut game, "hop"));
    assert!(reason.contains("no positions"), "{reason}");
    act(&mut game, "drop");
    let reason = halted(act(&mut game, "hop"));
    assert!(reason.contains("not on a map"), "{reason}");
}

#[test]
fn arriving_uses_the_entry_for_where_it_came_from() {
    let mut game = world(GAME, 1);
    let uugh = id(&game, "uugh");
    go(&mut game, "cave");
    assert_eq!(game.world().position(uugh), Some(p(9, 9)));
    // Leaving for a map with no entry, it stands beside the fight (Boris, at
    // (3, 4)), as Bring everyone here puts it: the nearest free cell by
    // distance, then y, then x.
    go(&mut game, "field");
    assert_eq!(game.world().position(uugh), Some(p(2, 3)));
    assert_eq!(
        game.world()
            .entity(uugh)
            .unwrap()
            .location
            .as_ref()
            .unwrap()
            .parent(),
        id(&game, "field")
    );
    // Back, with no entry for the field, the first is used.
    go(&mut game, "cave");
    assert_eq!(game.world().position(uugh), Some(p(9, 9)));
}

#[test]
fn a_taken_entry_uses_the_nearest_free_cell_by_distance_then_y_then_x() {
    let two = GAME.replace(
        "    from = shed\n    at   = point(9, 9)\n",
        "    from = shed\n    at   = point(2, 2)\n",
    );
    let mut game = world(&two, 1);
    let uugh = id(&game, "uugh");
    go(&mut game, "cave");
    // All eight neighbours are one step away, and (1, 1) is first of them.
    assert_eq!(game.world().position(uugh), Some(p(1, 1)));
}

/// What says when it crowds is asked: one which does not crowd the arrival
/// leaves the entry free, and one which does takes it, as anything takes a
/// cell whose type says nothing of crowding.
#[test]
fn a_taken_entry_is_free_if_what_stands_there_does_not_crowd() {
    let with = |crowds: &str| {
        GAME.replace(
            "entity_type \"being\" {\n",
            &format!("entity_type \"being\" {{\n  token {{\n    crowds = {crowds}\n  }}\n"),
        )
        .replace(
            "    from = shed\n    at   = point(9, 9)\n",
            "    from = shed\n    at   = point(2, 2)\n",
        )
    };
    let mut game = world(&with("mover.HOPS > 5"), 1);
    let uugh = id(&game, "uugh");
    go(&mut game, "cave");
    assert_eq!(game.world().position(uugh), Some(p(2, 2)), "on Ugg's cell");
    let mut game = world(&with("true"), 1);
    go(&mut game, "cave");
    assert_eq!(game.world().position(uugh), Some(p(1, 1)));
}

#[test]
fn a_gm_edit_moves_with_no_rules_and_no_entry() {
    let mut game = world(GAME, 1);
    let (uugh, cave) = (id(&game, "uugh"), id(&game, "cave"));
    let edit = charming_rpg_engine::world::Edit::Move {
        entity: uugh,
        to: cave,
        holder: None,
    };
    assert!(matches!(
        game.edit(edit, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    assert_eq!(game.world().position(uugh), None);
    assert_eq!(read(&game, uugh, "HOPS"), Value::whole(0));
}

const READS: &str = r#"
action "read" {
  label = "Read"
  actor = being
  let {
    far    = distance(self, entity.ugg)
    other  = distance(self, entity.boris)
    near   = adjacent(self, entity.ugg)
    way    = direction(self, entity.ugg)
    points = distance(self.position, point(2, 2))
    called = apart(self.position, point(2, 2))
    held   = distance(entity.stone, entity.ugg)
    land   = terrain_at(self.position)
    area   = regions_at(point(1, 1))
    clear  = line_clear(self, point(4, 1))
    walled = line_clear(point(6, 1), point(8, 1))
    seen   = can_see(self, point(6, 1))
    window = can_see(point(6, 1), point(8, 1))
    pos    = self.position
    map    = self.map.name
    faces  = entity.ugg.facing
    mine   = entity.stone.position
    its    = entity.cave.map.name
    reach  = in_range(self, entity.ugg, 5)
    short  = in_range(self, entity.ugg, 4)
    gone   = in_range(self, entity.boris, 1000)
  }
  effect "set" {
    attribute = self.SEEN
    value = [
      "${let.far}", "${default(let.other, "none")}", "${let.near}", "${let.way}", "${let.points}", "${let.called}", "${let.held}",
      join(let.land, "+"), join(let.area, "+"), "${let.clear}", "${let.walled}", "${let.seen}", "${let.window}",
      "${let.pos}", let.map, "${let.faces}", "${let.mine}", let.its,
      "${let.reach}", "${let.short}", "${let.gone}",
    ]
  }
}
"#;

#[test]
fn rules_read_where_things_are() {
    // Uugh, holding the Stone, at (1, 1), and Ugg at (2, 2).
    let mut game = world(&format!("{GAME}{READS}"), 1);
    let uugh = id(&game, "uugh");
    act(&mut game, "jump_to_cave");
    let outcome = act(&mut game, "read");
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    let Value::List(seen) = read(&game, uugh, "SEEN") else {
        panic!()
    };
    let seen: Vec<String> = seen
        .iter()
        .map(|v| match v {
            Value::String(s) => s.clone(),
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(
        seen,
        [
            "5",
            "none",
            "true",
            "135",
            "5",
            "5",
            "5",
            "mud+reeds",
            "crypt",
            "true",
            "false",
            "false",
            "true",
            "(1, 1)",
            "Cave",
            "90",
            "(1, 1)",
            "Cave",
            // `in_range`: Ugg is 5 away, and Boris on no map with Uugh is
            // in no range, where his distance is nothing
            "true",
            "false",
            "false",
        ]
    );
}

#[test]
fn a_position_is_null_with_no_map() {
    let mut game = world(&format!("{GAME}{READS}"), 1);
    let uugh = id(&game, "uugh");
    // In the Shed, which has no positions.
    assert_eq!(read(&game, uugh, "position"), Value::Null);
    assert_eq!(read(&game, uugh, "facing"), Value::Null);
    assert_eq!(read(&game, uugh, "map"), Value::Entity(id(&game, "shed")));
    act(&mut game, "drop");
    assert_eq!(read(&game, uugh, "map"), Value::Null);
}

#[test]
fn directions_are_exact_on_every_kind_of_map() {
    let square = Grid::Square {
        columns: 100,
        rows: 100,
        scale: Decimal::from_int(5).unwrap(),
    };
    let way = |grid: &Grid, x: i64, y: i64| direction(grid, p(50, 50), p(50 + x, 50 + y));
    assert_eq!(way(&square, 0, 0), None);
    assert_eq!(way(&square, 0, -3), Some(0));
    assert_eq!(way(&square, 3, 0), Some(90));
    assert_eq!(way(&square, 0, 3), Some(180));
    assert_eq!(way(&square, -3, 0), Some(270));
    assert_eq!(way(&square, 2, -2), Some(45));
    assert_eq!(way(&square, 2, 2), Some(135));
    assert_eq!(way(&square, -2, 2), Some(225));
    assert_eq!(way(&square, -2, -2), Some(315));
    // atan(1 / 2) is 26.565 degrees, and atan(1 / 3) is 18.435.
    assert_eq!(way(&square, 1, -2), Some(27));
    assert_eq!(way(&square, 1, -3), Some(18));
    assert_eq!(way(&square, 2, -1), Some(63));
    // Nearly north, on the near side of the first edge at half a degree.
    assert_eq!(way(&square, -1, -49), Some(359));
    assert_eq!(way(&square, -1, -50), Some(359));
    let pointy = Grid::Hex {
        columns: 100,
        rows: 100,
        scale: Decimal::from_int(5).unwrap(),
        orientation: Orientation::Pointy,
    };
    let flat = Grid::Hex {
        columns: 100,
        rows: 100,
        scale: Decimal::from_int(5).unwrap(),
        orientation: Orientation::Flat,
    };
    // The six neighbours of a hex, each a whole 60 degrees apart.
    assert_eq!(way(&pointy, 1, 0), Some(90));
    assert_eq!(way(&pointy, 0, 1), Some(150));
    assert_eq!(way(&pointy, -1, 1), Some(210));
    assert_eq!(way(&pointy, -1, 0), Some(270));
    assert_eq!(way(&pointy, 0, -1), Some(330));
    assert_eq!(way(&pointy, 1, -1), Some(30));
    assert_eq!(way(&flat, 1, 0), Some(120));
    assert_eq!(way(&flat, 0, 1), Some(180));
    assert_eq!(way(&flat, -1, 1), Some(240));
    assert_eq!(way(&flat, -1, 0), Some(300));
    assert_eq!(way(&flat, 0, -1), Some(0));
    assert_eq!(way(&flat, 1, -1), Some(60));
    let measured = Grid::Measured {
        width: Decimal::from_int(100).unwrap(),
        height: Decimal::from_int(100).unwrap(),
        step: Decimal::from_int(1).unwrap(),
    };
    let tenth = Decimal::from_thousandths(100);
    let a = Point::new(tenth, tenth);
    let b = Point::new(Decimal::from_thousandths(200), Decimal::from_thousandths(0));
    assert_eq!(direction(&measured, a, b), Some(45));
}

const TURNS: &str = r#"
system "s" {
  name    = "S"
  version = "1"
  turns {
    mode    = "always"
    from    = being
    actions = 1
    roll "initiative" {
      dice = "1d20"
    }
  }
}
entity_type "place" {
  is_map = true
}
entity_type "being" {
  attribute "STARTS" {
    type    = number
    default = 0
  }
  attribute "ENDS" {
    type    = number
    default = 0
  }
  attribute "SLOT" {
    type    = number
    default = 0
  }
}
action "wait" {
  label = "Wait"
  actor = being
}
rule "started" {
  applies_to = being
  on         = engine.turn_started
  effect "change" {
    attribute = self.STARTS
    by        = 1
  }
  effect "set" {
    attribute = self.SLOT
    value     = trigger.slot
  }
}
rule "ended" {
  applies_to = being
  on         = engine.turn_ended
  effect "change" {
    attribute = self.ENDS
    by        = 1
  }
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
  gm     = "manual"
}
"#;

#[test]
fn turns_starting_and_ending_reach_the_character() {
    let mut game = world(TURNS, 3);
    let uugh = id(&game, "uugh");
    assert!(matches!(act(&mut game, "wait"), Outcome::Accepted { .. }));
    // With only Uugh, and no time, the next round follows at once.
    assert_eq!(read(&game, uugh, "STARTS"), Value::whole(2));
    assert_eq!(read(&game, uugh, "SLOT"), Value::whole(1));
    assert_eq!(read(&game, uugh, "ENDS"), Value::whole(1));
}

const BEFORE: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {
  is_map = true
}
entity_type "being" {}
entity "cave" {
  type = place
  name = "Cave"
}
entity "yard" {
  type = place
  name = "Yard"
}
entity "uugh" {
  type     = being
  name     = "Uugh"
  location = yard
}
entity "ugg" {
  type     = being
  name     = "Ugg"
  location = yard
}
scenario "first" {
  name    = "First"
  version = "1"
  system  = s
  players = [uugh, ugg]
}
"#;

fn chapter(seats: &str) -> charming_rpg_dsl::model::GameDefinition {
    chapter_with(seats, true)
}

fn chapter_with(seats: &str, entry: bool) -> charming_rpg_dsl::model::GameDefinition {
    let entry_block = if entry {
        "  entry {\n    from = yard\n    at   = point(4, 4)\n  }\n"
    } else {
        ""
    };
    let text = BEFORE
        .replace("scenario \"first\"", "scenario \"second\"")
        .replace(
            "entity \"cave\" {\n  type = place\n  name = \"Cave\"\n}",
            &format!(
                r#"map "cave" {{
  type    = place
  name    = "Cave"
  grid    = "square"
  columns = 8
  rows    = 8
  scale   = 5
{entry_block}}}"#
            ),
        )
        .replace(
            "  location = yard\n}\nentity \"ugg\"",
            &format!("{seats}\n}}\nentity \"ugg\""),
        )
        .replace(
            "  name     = \"Ugg\"\n  location = yard",
            "  name     = \"Ugg\"\n  location = cave",
        );
    charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true)
        .unwrap_or_else(|f| panic!("{}", f.render()))
}

#[test]
fn a_chapter_places_its_seats_by_at_or_an_entry_and_gives_a_carried_map_its_grid() {
    let mut game = world(BEFORE, 1);
    let (uugh, ugg, cave) = (id(&game, "uugh"), id(&game, "ugg"), id(&game, "cave"));
    assert!(game.world().maps.is_empty());
    let next = chapter("  location = cave\n  at       = point(1, 2)\n  facing   = 90");
    assert_eq!(game.check_scenario(next.clone()).grids, ["Cave"]);
    let report = game.start_scenario(next).unwrap();
    assert_eq!(report.grids, ["Cave"]);
    assert!(game.world().maps.contains_key(&cave));
    assert_eq!(game.world().position(uugh), Some(p(1, 2)));
    assert_eq!(game.world().facing(uugh), Some(90));
    assert_eq!(game.world().position(ugg), Some(p(4, 4)));
    let last = game
        .timeline()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            EntryKind::Moved { to_at, .. } => *to_at,
            _ => None,
        });
    assert_eq!(last, Some(p(4, 4)));
}

/// A chapter carrying the party to a map with no entry places them as Bring
/// everyone here does: with nothing on the map, the middle of it, and the
/// second beside the first, as a taken cell is passed over.
#[test]
fn a_chapter_places_its_seats_on_a_map_with_no_entry_near_the_fight() {
    let mut game = world(BEFORE, 1);
    let (uugh, ugg) = (id(&game, "uugh"), id(&game, "ugg"));
    let next = chapter_with("  location = cave", false);
    let report = game.start_scenario(next).unwrap();
    assert_eq!(report.grids, ["Cave"]);
    assert_eq!(game.world().position(uugh), Some(p(4, 4)));
    let ugg_at = game.world().position(ugg).unwrap();
    assert_ne!(ugg_at, p(4, 4));
    // The nearest free cell by distance, then y, then x.
    assert_eq!(ugg_at, p(3, 3));
}

/// A door between two maps, written as a trigger on each side which moves
/// whoever enters to the other. Someone arriving by the rules, where the
/// entry is taken, is not put down on a door's cells, which would send them
/// straight back; the entry's own cell, and the nearest cell when every free
/// cell is a door's, are not touched (see Placing on a map in docs/engine/maps.md).
const DOORS: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {
  is_map = true
}
entity_type "being" {}
action "walk_in" {
  label = "Walk in"
  actor = being
  effect "move" {
    entity = self
    to     = entity.cellar
  }
}
map "hall" {
  type    = place
  name    = "Hall"
  grid    = "square"
  columns = 3
  rows    = 3
  scale   = 5
  entry {
    from = cellar
    at   = point(1, 1)
  }
  region "stairs" {
    cells = [point(0, 0), point(1, 0), point(2, 0)]
  }
  trigger "down" {
    where  = region.stairs
    on     = "enter"
    repeat = "each"
    effect "move" {
      entity = trigger.entity
      to     = entity.cellar
    }
  }
}
map "cellar" {
  type    = place
  name    = "Cellar"
  grid    = "square"
  columns = 3
  rows    = 3
  scale   = 5
  entry {
    from = hall
    at   = point(1, 1)
  }
  region "steps" {
    cells = [point(0, 0)]
  }
  trigger "up" {
    where  = region.steps
    on     = "enter"
    repeat = "each"
    effect "move" {
      entity = trigger.entity
      to     = entity.hall
    }
  }
}
entity "hero" {
  type     = being
  name     = "Hero"
  location = hall
  at       = point(2, 2)
}
entity "rat" {
  type     = being
  name     = "Rat"
  location = cellar
  at       = point(1, 1)
}
scenario "t" {
  name   = "T"
  system = s
  player = hero
}
"#;

#[test]
fn a_taken_entry_does_not_put_someone_on_a_doors_cell() {
    let mut game = world(DOORS, 1);
    let (hero, cellar) = (id(&game, "hero"), id(&game, "cellar"));
    accepted(act(&mut game, "walk_in"));
    // The rat has the entry, and (0, 0), the first cell beside it, is the
    // door back: so the next, (1, 0).
    assert_eq!(game.world().map_of(game.definition(), hero), Some(cellar));
    assert_eq!(game.world().position(hero), Some(p(1, 0)));
}

#[test]
fn a_door_which_takes_every_free_cell_is_still_used() {
    let all = DOORS.replace(
        "cells = [point(0, 0)]\n  }\n  trigger \"up\"",
        "cells = [point(0, 0), point(1, 0), point(2, 0), point(0, 1), point(2, 1), point(0, 2), point(1, 2), point(2, 2)]\n  }\n  trigger \"up\"",
    );
    assert_ne!(all, DOORS);
    let mut game = world(&all, 1);
    let hero = id(&game, "hero");
    accepted(act(&mut game, "walk_in"));
    // Nowhere else to stand: it is sent back, as the author wrote.
    assert_eq!(
        game.world().map_of(game.definition(), hero),
        Some(id(&game, "hall"))
    );
}
