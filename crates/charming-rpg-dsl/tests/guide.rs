//! The scenario guide: where a design is, worked out from its files as they
//! are kept (see The scenario guide in docs/page/gm-screen.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_dsl::guide::{self, Guide};
use charming_rpg_dsl::load_sources;
use charming_rpg_dsl::model::GameDefinition;

const SYSTEM: &str = r##"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {
  is_map = true
}
entity_type "being" {
  attribute "LIF" {
    type    = number
    default = 3
  }
}
entity_type "door" {
  barrier {
    stops = ["move"]
  }
}
definition "wolf" {
  type = being
}
event "pit" {}

recipe "someone" {
  label = "Someone to meet"
  ask "who" {
    type = definition(being)
  }
  ask "at" {
    type = point
  }
  make "entity" {
    definition = ask.who
    location   = ask.at.map
    at         = ask.at
  }
}

recipe "door" {
  label = "A door"
  ask "line" {
    type = line
  }
  make "entity" {
    type     = door
    location = ask.line.map
    at       = ask.line
  }
}

recipe "trap" {
  label = "A trap"
  ask "where" {
    type = area
  }
  make "trigger" {
    in    = ask.where.map
    where = ask.where
    on    = "enter"
    effect "emit" {
      event  = pit
      target = trigger.entity
    }
  }
}
"##;

fn game() -> GameDefinition {
    load_sources(&[("system.charmrpg", SYSTEM)], false).unwrap_or_else(|f| panic!("{}", f.render()))
}

fn files(items: &[(&str, &str)]) -> BTreeMap<String, String> {
    items
        .iter()
        .map(|(p, t)| (p.to_string(), t.to_string()))
        .collect()
}

fn done(guide: &Guide) -> Vec<(&'static str, bool)> {
    guide.steps.iter().map(|s| (s.id, s.done)).collect()
}

const NEW: &str = "scenario \"sc\" {\n  name   = \"Sc\"\n  system = s\n}\n";

#[test]
fn a_new_design_is_at_its_first_step() {
    let guide = guide::of(
        &game(),
        &files(&[("scenario.charmrpg", NEW)]),
        &["scenario.charmrpg:1: scenario `sc` needs `player` or `players`".to_string()],
    );
    assert_eq!(guide.next, Some("table"));
    assert_eq!(
        guide.steps.iter().map(|s| s.id).collect::<Vec<_>>(),
        [
            "table",
            "situation",
            "places",
            "cast",
            "challenges",
            "fights",
            "ending",
            "test"
        ]
    );
    assert_eq!(guide.steps[0].number, 1);
    assert_eq!(guide.steps[7].number, 8);
    assert!(done(&guide).iter().all(|(_, d)| !d), "{guide:?}");
    assert!(
        guide.steps[0]
            .why
            .as_deref()
            .unwrap()
            .contains("No one is in a seat")
    );
    // The last says what the check found
    let why = guide.steps[7].why.as_deref().unwrap();
    assert!(
        why.contains("1 problem; the first is: scenario.charmrpg:1"),
        "{why}"
    );
}

#[test]
fn each_step_is_done_by_what_the_files_say() {
    let scenario = "scenario \"sc\" {\n  name        = \"Sc\"\n  description = \"A wolf at the door.\"\n  system      = s\n  players     = [hero]\n}\n";
    let places = "map \"yard\" {\n  type    = place\n  name    = \"The Yard\"\n  grid    = \"square\"\n  columns = 10\n  rows    = 10\n  scale   = 5\n}\n\nentity \"cellar\" {\n  type = place\n}\n";
    let party = "entity \"hero\" {\n  type     = being\n  name     = \"Hero\"\n  location = yard\n}\n\nentity \"hero_sword\" {\n  type     = being\n  location = hero\n}\n";
    let guide = guide::of(
        &game(),
        &files(&[
            ("scenario.charmrpg", scenario),
            ("places.charmrpg", places),
            ("party.charmrpg", party),
        ]),
        &[],
    );
    // A seat, a situation and two places; the party's own sword is not the
    // cast, and a place is not
    assert_eq!(
        done(&guide),
        [
            ("table", true),
            ("situation", true),
            ("places", true),
            ("cast", false),
            ("challenges", false),
            ("fights", false),
            ("ending", false),
            // A place, but no encounter or ending: nothing to test yet
            ("test", false),
        ]
    );
    assert_eq!(guide.next, Some("cast"));
    let table = &guide.steps[0];
    assert_eq!(table.items.len(), 1);
    assert_eq!(table.items[0].key, "hero");
    assert_eq!(table.items[0].name.as_deref(), Some("Hero"));
    assert_eq!(
        (table.items[0].path.as_str(), table.items[0].line),
        ("party.charmrpg", 1)
    );
    let placed = &guide.steps[2];
    let keys: Vec<&str> = placed.items.iter().map(|i| i.key.as_str()).collect();
    assert_eq!(keys, ["yard", "cellar"], "a map, and a place with none");
    assert_eq!(placed.items[0].name.as_deref(), Some("The Yard"));
    assert!(guide.steps[3].why.is_some() && guide.steps[2].why.is_none());

    // Someone from the catalogue is the cast; a door a recipe made, and a
    // trigger, are the challenges, wherever they are written
    let more = "entity \"fang\" {\n  definition = wolf\n  location   = yard\n}\n";
    let door = "entity \"gate\" {\n  type     = door\n  location = yard\n}\n";
    let trap = "map \"yard\" {\n  type    = place\n  grid    = \"square\"\n  columns = 10\n  rows    = 10\n  scale   = 5\n\n  region \"pit\" {\n    cells = [point(1, 1)]\n  }\n\n  trigger \"pit_trap\" {\n    label = \"The pit\"\n    where = region.pit\n    on    = \"enter\"\n  }\n}\n";
    let with = |extra: &[(&str, &str)]| {
        let mut all = vec![
            ("scenario.charmrpg", scenario),
            ("places.charmrpg", places),
            ("party.charmrpg", party),
        ];
        all.extend_from_slice(extra);
        guide::of(&game(), &files(&all), &[])
    };
    let g = with(&[("more.charmrpg", more)]);
    assert!(g.steps[3].done, "{g:?}");
    assert_eq!(g.steps[3].items[0].key, "fang");
    assert!(!g.steps[4].done);
    let g = with(&[("door.charmrpg", door)]);
    assert!(!g.steps[3].done, "a door is not the cast");
    assert!(g.steps[4].done);
    assert_eq!(g.steps[4].items[0].key, "gate");
    // A trigger is read from the map it is in
    let g = guide::of(
        &game(),
        &files(&[
            ("scenario.charmrpg", scenario),
            ("places.charmrpg", trap),
            ("party.charmrpg", party),
        ]),
        &[],
    );
    assert!(g.steps[4].done, "{g:?}");
    let trigger = &g.steps[4].items[0];
    assert_eq!(trigger.key, "pit_trap");
    assert_eq!(trigger.name.as_deref(), Some("The pit"));
    assert_eq!(trigger.path, "places.charmrpg");

    // A trigger which only reminds the GM, as Someone to meet's does,
    // stands in no one's way: it is not a challenge
    let note = trap.replace(
        "    on    = \"enter\"\n",
        "    on    = \"enter\"\n    remind = \"Aldo waves them over.\"\n",
    );
    let g = guide::of(
        &game(),
        &files(&[
            ("scenario.charmrpg", scenario),
            ("places.charmrpg", &note),
            ("party.charmrpg", party),
            ("more.charmrpg", more),
        ]),
        &[],
    );
    assert!(g.steps[3].done && !g.steps[4].done, "{g:?}");
    assert!(g.steps[4].items.is_empty(), "{g:?}");
    // One which does something as well is
    let both = note.replace(
        "  }\n}\n",
        "\n    effect \"emit\" {\n      event = pit\n    }\n  }\n}\n",
    );
    assert!(both.contains("effect"), "{both}");
    let g = guide::of(
        &game(),
        &files(&[
            ("scenario.charmrpg", scenario),
            ("places.charmrpg", &both),
            ("party.charmrpg", party),
        ]),
        &[],
    );
    assert!(g.steps[4].done, "{g:?}");

    // Fights and endings
    let rest = "encounter \"rush\" {\n  place = entity.yard\n}\n\nending \"won\" {\n  label = \"Won\"\n}\n";
    let g = with(&[("rest.charmrpg", rest)]);
    assert!(g.steps[5].done && g.steps[6].done, "{g:?}");
    assert_eq!(g.steps[6].items[0].name.as_deref(), Some("Won"));
    // With a place and a fight or an ending, and a clean check, it can be tested
    assert!(g.steps[7].done, "{g:?}");
    // A bare design with a clean check has nothing to test
    let bare = guide::of(&game(), &files(&[("scenario.charmrpg", NEW)]), &[]);
    assert!(!bare.steps[7].done, "{bare:?}");
    assert!(
        bare.steps[7]
            .why
            .as_deref()
            .unwrap()
            .contains("not much to test")
    );
}

#[test]
fn a_design_changed_in_the_text_is_where_its_files_say() {
    // The same files, one line changed: the step is done, or not
    let with = |description: &str| {
        let scenario = format!(
            "scenario \"sc\" {{\n  name    = \"Sc\"\n  system  = s\n  players = [hero]\n{description}}}\n"
        );
        guide::of(&game(), &files(&[("scenario.charmrpg", &scenario)]), &[])
    };
    assert!(!with("").steps[1].done);
    assert!(!with("  description = \"\"\n").steps[1].done);
    assert!(with("  description = \"Wolves.\"\n").steps[1].done);
    // A file which cannot be read is left out, and the rest is read
    let guide = guide::of(
        &game(),
        &files(&[
            (
                "scenario.charmrpg",
                "scenario \"sc\" {\n  system = s\n  player = hero\n}\n",
            ),
            ("broken.charmrpg", "entity \"x\" {"),
            ("notes.txt", "entity \"y\" {}"),
        ]),
        &[],
    );
    assert!(guide.steps[0].done);
}

#[test]
fn the_recipes_each_have_a_step_to_be_offered_at() {
    let game = game();
    let step = |name: &str| guide::step_of(game.recipes.iter().find(|r| r.name == name).unwrap());
    assert_eq!(step("someone"), "cast");
    assert_eq!(step("door"), "challenges");
    assert_eq!(step("trap"), "challenges");
}

#[test]
fn the_cast_says_its_kind_and_what_they_are_there_for() {
    let places = "map \"yard\" {\n  type    = place\n  grid    = \"square\"\n  columns = 10\n  rows    = 10\n  scale   = 5\n\n  trigger \"meet_fang\" {\n    label  = \"Fang\"\n    where  = circle(point(1, 1), 10)\n    on     = \"enter\"\n    remind = \"Fang knows the way out.\"\n  }\n}\n";
    let cast = "entity \"fang\" {\n  name       = \"Fang\"\n  definition = wolf\n  location   = yard\n}\nentity \"grey\" {\n  definition = wolf\n  location   = yard\n}\n";
    let g = guide::of(
        &game(),
        &files(&[("places.charmrpg", places), ("cast.charmrpg", cast)]),
        &[],
    );
    let items = &g.steps[3].items;
    assert_eq!(items[0].kind.as_deref(), Some("wolf"));
    assert_eq!(items[0].note.as_deref(), Some("Fang knows the way out."));
    assert_eq!(items[1].kind.as_deref(), Some("wolf"));
    assert_eq!(items[1].note, None, "no trigger names the grey one");
}
