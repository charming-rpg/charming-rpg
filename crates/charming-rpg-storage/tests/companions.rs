//! A companion hired in a world kept in a file, taken back to a library as
//! JSON and brought into another world file, each read again from its file
//! between the steps (see Companions in docs/engine/characters.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::path::Path;

use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::draft::HeldItem;
use charming_rpg_engine::storage::FixedClock;
use charming_rpg_engine::world::{EntityId, Value};
use charming_rpg_engine::{Game, Outcome};
use charming_rpg_storage::SqliteStorage;

const SYSTEM: &str = r#"
system "kennel" {
  name    = "Kennel"
  version = "1"
}
entity_type "place" {
  is_map = true
}
entity_type "thing" {}
entity_type "walker" {
  container "pack" {
    holds = thing
  }
}
entity_type "hound" {
  companion    = true
  commanded_by = self.MASTER
  attribute "MASTER" {
    type    = walker
    default = null
  }
  attribute "BITE" {
    type    = number
    default = 1
  }
  container "pack" {
    holds = thing
  }
}
definition "hound" {
  type = hound
  name = "Hound"
}
definition "bone" {
  type = thing
  name = "Bone"
}
action "whistle" {
  label = "Whistle for a hound"
  actor = walker
  effect "create" {
    definition = definition.hound
    to         = self.location
    values {
      MASTER = self
      BITE   = 6
    }
  }
}
"#;

fn scenario(name: &str, seat: &str) -> String {
    format!(
        r#"
scenario "{name}" {{
  name    = "{name}"
  version = "1"
  system  = kennel
  player  = {seat}
}}
map "yard" {{
  type    = place
  name    = "Yard"
  grid    = "square"
  columns = 6
  rows    = 6
  scale   = 5
}}
entity "{seat}" {{
  type     = walker
  name     = "{seat}"
  location = yard
  at       = point(1, 1)
}}
"#
    )
}

fn game(name: &str, seat: &str) -> GameDefinition {
    charming_rpg_dsl::load_sources(
        &[
            ("system.charmrpg", SYSTEM),
            ("scenario.charmrpg", &scenario(name, seat)),
        ],
        true,
    )
    .unwrap_or_else(|f| panic!("{}", f.render()))
}

fn reopened(game: Game<SqliteStorage>, path: &Path) -> Game<SqliteStorage> {
    drop(game);
    let storage = SqliteStorage::open_file(path).unwrap();
    Game::resume(storage, Box::new(FixedClock(0))).unwrap()
}

fn hounds(game: &Game<SqliteStorage>) -> Vec<EntityId> {
    let hound = |e: &&charming_rpg_engine::world::Entity| e.definition.as_deref() == Some("hound");
    game.world().things().filter(hound).map(|e| e.id).collect()
}

#[test]
fn a_hound_hired_in_one_file_goes_back_as_json_and_into_another_file() {
    let dir = tempfile::tempdir().unwrap();
    let (first, second) = (dir.path().join("first.db"), dir.path().join("second.db"));
    let storage = SqliteStorage::create_file(&first).unwrap();
    let mut a =
        Game::create_seeded(game("First", "rae"), storage, Box::new(FixedClock(0)), 1).unwrap();
    let option = a
        .actions()
        .into_iter()
        .find(|o| o.action == "whistle")
        .unwrap();
    assert!(matches!(
        a.submit(&option.action, &option.inputs).unwrap(),
        Outcome::Accepted { .. }
    ));
    // One bone in its pack, which goes where it goes
    let rae = a.by_key("rae").unwrap();
    let hound = hounds(&a)[0];
    let bone = charming_rpg_engine::world::Edit::Create {
        description: None,
        key: None,
        name: "bone".into(),
        entity_type: None,
        definition: Some("bone".into()),
        location: Some(hound),
        holder: Some("pack".into()),
        values: Default::default(),
    };
    assert!(matches!(
        a.edit(bone, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    let a = reopened(a, &first);

    // Back to a library, which keeps it as JSON
    let back = a.returned_character(rae);
    assert!(back.left_behind.is_empty(), "{:?}", back.left_behind);
    let stored = serde_json::to_string(&back.items).unwrap();
    let items: Vec<HeldItem> = serde_json::from_str(&stored).unwrap();
    let kept = items.iter().find(|i| i.companion).unwrap();
    assert_eq!(kept.definition, "hound");
    assert_eq!(kept.values["BITE"], Value::whole(6));
    assert_eq!(kept.of_holder, ["MASTER"]);
    assert_eq!(kept.inside[0].definition, "bone");

    // And into another world, kept in a file of its own
    let storage = SqliteStorage::create_file(&second).unwrap();
    let mut b =
        Game::create_seeded(game("Second", "sky"), storage, Box::new(FixedClock(0)), 1).unwrap();
    let sky = b.by_key("sky").unwrap();
    let outcome = b
        .seat_library_character(
            sky,
            "GM",
            "rae-1",
            &back.name,
            &back.attributes,
            &items,
            None,
            None,
            &[],
            &[],
        )
        .unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    let b = reopened(b, &second);
    let hound = hounds(&b)[0];
    assert_eq!(b.attribute(hound, "MASTER").unwrap(), Value::Entity(sky));
    assert_eq!(b.attribute(hound, "BITE").unwrap(), Value::whole(6));
    assert_eq!(b.world().held(hound, "pack").count(), 1);
    assert_eq!(b.companion_of(hound), Some(sky));
}
