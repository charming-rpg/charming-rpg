//! A world from an older layout is upgraded as it opens, from the oldest
//! Charming upgrades, and one older still, or newer, is refused, not half
//! read (see Old worlds in docs/engine/worlds.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use charming_rpg_engine::Game;
use charming_rpg_engine::storage::{FixedClock, Storage};
use charming_rpg_engine::world::Edit;
use charming_rpg_storage::{SCHEMA_VERSION, SqliteStorage};
use rusqlite::Connection;
use serde_json::{Value as Json, json};

fn content(dir: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(dir)
}

/// The oldest layout a world file is upgraded from, as `upgrade.rs` says.
const OLDEST: i64 = 9;

/// A world of Bonk Field, with a tick played, so a world is kept for undo.
fn made(path: &Path) {
    let defs =
        charming_rpg_dsl::load_game(&content("systems/uugh"), &content("scenarios/bonk_field"))
            .unwrap();
    let storage = SqliteStorage::create_file(path).unwrap();
    let mut game = Game::create_seeded(defs, storage, Box::new(FixedClock(0)), 1).unwrap();
    let seat = game.played()[0];
    let rename = Edit::Rename {
        entity: seat,
        name: "Uugh the Elder".into(),
    };
    game.edit(rename, None).unwrap();
}

fn version(path: &Path) -> i64 {
    let conn = Connection::open(path).unwrap();
    conn.query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap()
}

/// The JSON of each set of definitions a world file keeps, by the key of
/// the `world` table which names it (`definitions`, `definitions.1`...),
/// of layout 13.
fn kept_definitions(path: &Path) -> BTreeMap<String, Json> {
    let conn = Connection::open(path).unwrap();
    let mut query = conn
        .prepare(
            "SELECT w.key, s.data FROM world w JOIN definition_sets s ON s.hash = w.value
             WHERE w.key = 'definitions' OR w.key LIKE 'definitions.%'",
        )
        .unwrap();
    let rows = query
        .query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))
        })
        .unwrap();
    rows.map(|row| {
        let (key, data) = row.unwrap();
        let mut json = String::new();
        flate2::read::DeflateDecoder::new(data.as_slice())
            .read_to_string(&mut json)
            .unwrap();
        (key, serde_json::from_str(&json).unwrap())
    })
    .collect()
}

/// How many sets of definitions a world file keeps.
fn sets(path: &Path) -> i64 {
    let conn = Connection::open(path).unwrap();
    conn.query_row("SELECT count(*) FROM definition_sets", [], |r| r.get(0))
        .unwrap()
}

/// A world file of layout 13 made as layout 12 kept it: a row in
/// `definitions` for each item of the definitions, and a whole copy of the
/// JSON in `world` for each set a chapter or a change kept, each effect's
/// status as 14 and earlier kept it. Its version is left for the test to
/// say. How many statuses were changed.
fn as_layout_12(path: &Path) -> usize {
    let mut kept = kept_definitions(path);
    let found = kept.values_mut().map(status_as_layout_14).sum();
    let conn = Connection::open(path).unwrap();
    conn.execute_batch(
        "CREATE TABLE definitions (
            id INTEGER PRIMARY KEY,
            kind TEXT NOT NULL,
            name TEXT,
            source_file TEXT,
            source_line INTEGER,
            definition TEXT NOT NULL
        )",
    )
    .unwrap();
    for (key, definitions) in kept {
        if key == "definitions" {
            for (kind, value) in definitions.as_object().unwrap() {
                let items = match value {
                    Json::Array(items) => items.iter().map(|i| (format!("{kind}[]"), i)).collect(),
                    single => vec![(kind.clone(), single)],
                };
                for (kind, item) in items {
                    conn.execute(
                        "INSERT INTO definitions (kind, definition) VALUES (?1, ?2)",
                        rusqlite::params![kind, item.to_string()],
                    )
                    .unwrap();
                }
            }
            conn.execute("DELETE FROM world WHERE key = 'definitions'", [])
                .unwrap();
        } else {
            conn.execute(
                "UPDATE world SET value = ?1 WHERE key = ?2",
                rusqlite::params![definitions.to_string(), key],
            )
            .unwrap();
        }
    }
    conn.execute_batch("DROP TABLE definition_sets; VACUUM")
        .unwrap();
    conn.pragma_update(None, "user_version", 12).unwrap();
    found
}

/// Each effect's status in `json` as layout 14 kept it: `status` a name, or
/// empty, and `status_from`, the expression, beside it. How many.
fn status_as_layout_14(json: &mut Json) -> usize {
    let mut found = 0;
    match json {
        Json::Object(object) => {
            for (name, value) in object.iter_mut() {
                if matches!(name.as_str(), "StartStatus" | "EndStatus")
                    && let Some(effect) = value.as_object_mut()
                    && let Some(Json::Object(mut status)) = effect.remove("status")
                {
                    if let Some(name) = status.remove("Named") {
                        effect.insert("status".into(), name);
                    } else if let Some(given) = status.remove("Given") {
                        effect.insert("status".into(), json!(""));
                        effect.insert("status_from".into(), given);
                    }
                    found += 1;
                }
                found += status_as_layout_14(value);
            }
        }
        Json::Array(items) => found += items.iter_mut().map(status_as_layout_14).sum::<usize>(),
        _ => {}
    }
    found
}

/// A world file as layout 14 kept it: each set of definitions with its
/// effects' statuses as `status` and `status_from`, under the hash it had.
/// Its version is left for the test to say. How many statuses were changed.
fn as_layout_14(path: &Path) -> usize {
    let conn = Connection::open(path).unwrap();
    let hashes: Vec<String> = {
        let mut query = conn.prepare("SELECT hash FROM definition_sets").unwrap();
        let rows = query.query_map([], |r| r.get(0)).unwrap();
        rows.map(Result::unwrap).collect()
    };
    let mut found = 0;
    for hash in hashes {
        let data: Vec<u8> = conn
            .query_row(
                "SELECT data FROM definition_sets WHERE hash = ?1",
                [&hash],
                |r| r.get(0),
            )
            .unwrap();
        let mut text = String::new();
        flate2::read::DeflateDecoder::new(data.as_slice())
            .read_to_string(&mut text)
            .unwrap();
        let mut json: Json = serde_json::from_str(&text).unwrap();
        found += status_as_layout_14(&mut json);
        let mut encoder =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        std::io::Write::write_all(&mut encoder, json.to_string().as_bytes()).unwrap();
        // Layout 14 named it by the hash of what it held, which is not this
        let old_hash = format!("layout-14-{hash}");
        conn.execute(
            "UPDATE definition_sets SET data = ?1, hash = ?2 WHERE hash = ?3",
            rusqlite::params![encoder.finish().unwrap(), old_hash, hash],
        )
        .unwrap();
        conn.execute(
            "UPDATE world SET value = ?1 WHERE value = ?2",
            [&old_hash, &hash],
        )
        .unwrap();
    }
    found
}

fn set_version(path: &Path, version: i64) {
    let conn = Connection::open(path).unwrap();
    conn.pragma_update(None, "user_version", version).unwrap();
}

#[test]
fn a_world_too_old_or_too_new_is_refused_and_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    made(&path);
    assert!(SqliteStorage::open_file(&path).is_ok());
    assert!(!SqliteStorage::is_other_layout(&path));
    for other in (1..OLDEST).chain([SCHEMA_VERSION + 1]) {
        set_version(&path, other);
        let error = SqliteStorage::open_file(&path).err().unwrap().to_string();
        assert!(error.contains("different version of Charming"), "{error}");
        assert!(SqliteStorage::is_other_layout(&path), "{other}");
        assert_eq!(version(&path), other, "left as it was");
    }
}

/// Every layout from the oldest upgraded has a step to the next, so a
/// raise of the version without one fails here.
#[test]
fn a_world_of_each_older_layout_is_upgraded_as_it_opens_and_plays() {
    for older in OLDEST..SCHEMA_VERSION {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("world.db");
        made(&path);
        // Before 13, the definitions were kept as 12 kept them, and before
        // 15 each effect's status as 14 kept it
        let statuses = if older < 13 {
            as_layout_12(&path)
        } else if older < 15 {
            as_layout_14(&path)
        } else {
            1
        };
        assert!(
            statuses > 0,
            "layout {older}: Bonk Field has an effect with a status"
        );
        set_version(&path, older);
        assert!(!SqliteStorage::is_other_layout(&path), "{older}");
        let storage =
            SqliteStorage::open_file(&path).unwrap_or_else(|e| panic!("layout {older}: {e}"));
        let mut game = Game::resume(storage, Box::new(FixedClock(0))).unwrap();
        assert_eq!(version(&path), SCHEMA_VERSION, "from {older}");
        // It plays on, and undoes what it played before the upgrade
        let seat = game.played()[0];
        assert_eq!(game.name(seat), "Uugh the Elder");
        let undoable = game.undoable().unwrap();
        game.undo(undoable[0].tick).unwrap();
        assert_ne!(game.name(seat), "Uugh the Elder");
    }
}

/// What a fog group remembers of a door, from before a barrier said
/// whether it was locked, in the world and in a world kept for undo.
fn forget_locked(path: &Path) {
    let conn = Connection::open(path).unwrap();
    let remembered = json!({"party": {"1": {
        "name": "The gate",
        "line": {"Points": [{"x": "1", "y": "1"}, {"x": "1", "y": "2"}]},
        "stops": ["move", "senses"]
    }}});
    let with_door = |maps: &mut Json| {
        for map in maps.as_object_mut().unwrap().values_mut() {
            map["fog"]["barriers"] = remembered.clone();
        }
    };
    let text: String = conn
        .query_row("SELECT value FROM world WHERE key = 'maps'", [], |r| {
            r.get(0)
        })
        .unwrap();
    let mut maps: Json = serde_json::from_str(&text).unwrap();
    with_door(&mut maps);
    conn.execute(
        "UPDATE world SET value = ?1 WHERE key = 'maps'",
        [maps.to_string()],
    )
    .unwrap();
    let (tick, text): (i64, String) = conn
        .query_row("SELECT tick, world FROM kept", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    let mut world: Json = serde_json::from_str(&text).unwrap();
    with_door(&mut world["maps"]);
    conn.execute(
        "UPDATE kept SET world = ?1 WHERE tick = ?2",
        rusqlite::params![world.to_string(), tick],
    )
    .unwrap();
}

/// Layout 12 added whether a door remembered was locked: a world of 11
/// remembers it as not, in the world and in what is kept for undo.
#[test]
fn a_door_remembered_before_locks_were_drawn_is_remembered_unlocked() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    made(&path);
    forget_locked(&path);
    // As it is, the door's `locked` is missing, and it will not open
    let storage = SqliteStorage::open_file(&path).unwrap();
    let error = Game::resume(storage, Box::new(FixedClock(0)))
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("locked"), "{error}");

    as_layout_12(&path);
    set_version(&path, 11);
    let storage = SqliteStorage::open_file(&path).unwrap();
    let mut game = Game::resume(storage, Box::new(FixedClock(0))).unwrap();
    let remembered = |game: &Game<SqliteStorage>| {
        let map = game.world().maps.values().next().unwrap();
        let seen = &map.fog.barriers["party"];
        seen.values()
            .map(|b| (b.name.clone(), b.locked))
            .collect::<Vec<_>>()
    };
    assert_eq!(remembered(&game), [("The gate".to_string(), false)]);
    let undoable = game.undoable().unwrap();
    game.undo(undoable[0].tick).unwrap();
    assert_eq!(remembered(&game), [("The gate".to_string(), false)]);
}

fn definitions(scenario: &str) -> charming_rpg_dsl::model::GameDefinition {
    charming_rpg_dsl::load_game(
        &content("systems/uugh"),
        &content(&format!("scenarios/{scenario}")),
    )
    .unwrap()
}

/// A world on its first chapter's definitions, then its second's, then a
/// change of them, and a change back to the second's.
fn changed(path: &Path) {
    let game = Game::create(
        definitions("morning_bonk"),
        SqliteStorage::create_file(path).unwrap(),
        Box::new(FixedClock(0)),
    )
    .unwrap();
    drop(game);
    let mut storage = SqliteStorage::open_file(path).unwrap();
    let next = |storage: &mut SqliteStorage| {
        let (_, mut world, entries) = storage.load().unwrap();
        world.chapter = 2;
        world.tick += 1;
        let mut entry = entries.last().unwrap().clone();
        entry.id += 1;
        (world, vec![entry])
    };
    let (world, entries) = next(&mut storage);
    storage
        .start_chapter(&definitions("next_morning"), &world, &entries)
        .unwrap();
    let (world, entries) = next(&mut storage);
    storage
        .change_definitions(&definitions("bunny_trouble"), &world, None, &entries)
        .unwrap();
    let (world, entries) = next(&mut storage);
    storage
        .change_definitions(&definitions("next_morning"), &world, None, &entries)
        .unwrap();
}

/// Layout 13 keeps each set of definitions once, however often it is used.
#[test]
fn a_set_of_definitions_used_twice_is_kept_once() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    changed(&path);
    let kept = kept_definitions(&path);
    // In use, a chapter's, and each change's: next_morning is in use, and
    // was before the change to bunny_trouble and back
    assert_eq!(kept.len(), 4, "{:?}", kept.keys().collect::<Vec<_>>());
    assert_eq!(sets(&path), 3);
    let scenario = |key: &str| kept[key]["scenario"]["id"].clone();
    assert_eq!(scenario("definitions"), json!("next_morning"));
    assert_eq!(scenario("definitions.1"), json!("morning_bonk"));
    let mut storage = SqliteStorage::open_file(&path).unwrap();
    assert_eq!(storage.load().unwrap().0, definitions("next_morning"));
    assert_eq!(
        storage.chapter_definitions(1).unwrap().unwrap(),
        definitions("morning_bonk")
    );
}

/// A world of layout 12, which has had a chapter and changes of its rules,
/// opens with the same definitions, kept in sets, and is smaller.
#[test]
fn a_world_of_layout_12_has_its_definitions_moved_into_sets() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    changed(&path);
    let (game, kept) = {
        let mut storage = SqliteStorage::open_file(&path).unwrap();
        (storage.load().unwrap().0, kept_definitions(&path))
    };
    as_layout_12(&path);
    set_version(&path, 12);
    let before = std::fs::metadata(&path).unwrap().len();
    let mut storage = SqliteStorage::open_file(&path).unwrap();
    assert_eq!(version(&path), SCHEMA_VERSION);
    assert_eq!(storage.load().unwrap().0, game);
    assert_eq!(
        storage.chapter_definitions(1).unwrap().unwrap(),
        definitions("morning_bonk")
    );
    drop(storage);
    assert_eq!(kept_definitions(&path), kept, "each copy is a set");
    assert_eq!(sets(&path), 3, "a set which is kept twice is one");
    let conn = Connection::open(&path).unwrap();
    let old: i64 = conn
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name = 'definitions'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(old, 0, "the old table is gone");
    let after = std::fs::metadata(&path).unwrap().len();
    assert!(after < before, "{after} is not smaller than {before}");
}

/// A world of layout 14, with the status of an effect as `status` and
/// `status_from`, opens with the same definitions, each status named or
/// given as a `StatusRef`, in the world and in what a chapter kept.
#[test]
fn a_world_of_layout_14_has_the_status_of_its_effects_made_a_status_ref() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    changed(&path);
    let (game, kept) = {
        let mut storage = SqliteStorage::open_file(&path).unwrap();
        (storage.load().unwrap().0, kept_definitions(&path))
    };
    let changed_statuses = as_layout_14(&path);
    assert!(
        changed_statuses > 0,
        "the content has effects which start statuses"
    );
    set_version(&path, 14);
    let mut storage = SqliteStorage::open_file(&path).unwrap();
    assert_eq!(version(&path), SCHEMA_VERSION);
    assert_eq!(storage.load().unwrap().0, game);
    assert_eq!(
        storage.chapter_definitions(1).unwrap().unwrap(),
        definitions("morning_bonk")
    );
    drop(storage);
    assert_eq!(
        kept_definitions(&path),
        kept,
        "each set as layout 15 keeps it"
    );
}

/// Each token's `lights` in `json` as layout 80 kept them: one `light`, or
/// none. How many tokens had one.
fn lights_as_layout_80(json: &mut Json) -> usize {
    let mut found = 0;
    match json {
        Json::Object(object) => {
            if let Some(Json::Array(mut lights)) = object.remove("lights") {
                assert_eq!(lights.len(), 1, "layout 80 had at most one light");
                object.insert("light".into(), lights.remove(0));
                found += 1;
            }
            found += object.values_mut().map(lights_as_layout_80).sum::<usize>();
        }
        Json::Array(items) => found += items.iter_mut().map(lights_as_layout_80).sum::<usize>(),
        _ => {}
    }
    found
}

/// A world of layout 80 kept a token's light as one `light`; it is upgraded
/// to a list of that one, so the game is as it was.
#[test]
fn a_world_of_layout_80_has_its_token_light_made_a_list_of_lights() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    let defs = charming_rpg_dsl::load_game(
        &content("systems/pipsqueak"),
        &content("scenarios/pipsqueak_bell"),
    )
    .unwrap();
    drop(
        Game::create_seeded(
            defs,
            SqliteStorage::create_file(&path).unwrap(),
            Box::new(FixedClock(0)),
            1,
        )
        .unwrap(),
    );
    let game = SqliteStorage::open_file(&path).unwrap().load().unwrap().0;
    let conn = Connection::open(&path).unwrap();
    let hashes: Vec<String> = {
        let mut query = conn.prepare("SELECT hash FROM definition_sets").unwrap();
        let rows = query.query_map([], |r| r.get(0)).unwrap();
        rows.map(Result::unwrap).collect()
    };
    let mut found = 0;
    for hash in hashes {
        let data: Vec<u8> = conn
            .query_row(
                "SELECT data FROM definition_sets WHERE hash = ?1",
                [&hash],
                |r| r.get(0),
            )
            .unwrap();
        let mut text = String::new();
        flate2::read::DeflateDecoder::new(data.as_slice())
            .read_to_string(&mut text)
            .unwrap();
        let mut json: Json = serde_json::from_str(&text).unwrap();
        found += lights_as_layout_80(&mut json);
        let mut encoder =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        std::io::Write::write_all(&mut encoder, json.to_string().as_bytes()).unwrap();
        let old_hash = format!("layout-80-{hash}");
        conn.execute(
            "UPDATE definition_sets SET data = ?1, hash = ?2 WHERE hash = ?3",
            rusqlite::params![encoder.finish().unwrap(), old_hash, hash],
        )
        .unwrap();
        conn.execute(
            "UPDATE world SET value = ?1 WHERE value = ?2",
            [&old_hash, &hash],
        )
        .unwrap();
    }
    drop(conn);
    assert!(found > 0, "the content has a token which gives light");
    set_version(&path, 80);
    let mut storage = SqliteStorage::open_file(&path).unwrap();
    assert_eq!(version(&path), SCHEMA_VERSION);
    assert_eq!(storage.load().unwrap().0, game);
}

/// A world of layout 38 has no name, and is named for its scenario as it is
/// upgraded; one named since stays as its GM named it, and it is renamed.
#[test]
fn a_world_of_layout_38_is_named_for_its_scenario() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    made(&path);
    Connection::open(&path)
        .unwrap()
        .execute_batch("DROP TABLE title")
        .unwrap();
    set_version(&path, 38);
    let glance = SqliteStorage::glance(&path, None).unwrap();
    assert_eq!(
        glance.name, None,
        "an older layout has no name to glance at"
    );
    let storage = SqliteStorage::open_file(&path).unwrap();
    assert_eq!(version(&path), SCHEMA_VERSION);
    assert_eq!(storage.name().unwrap().as_deref(), Some("Bonk Field"));
    storage.set_name("Friday at the Field").unwrap();
    drop(storage);
    let again = SqliteStorage::open_file(&path).unwrap();
    assert_eq!(
        again.name().unwrap().as_deref(),
        Some("Friday at the Field")
    );
    drop(again);
    let glance = SqliteStorage::glance(&path, None).unwrap();
    assert_eq!(glance.name.as_deref(), Some("Friday at the Field"));
}

/// A world of layout 42 kept no seats of its own, as they were the
/// scenario's: it is given the scenario's, in its order, in the world and
/// each world kept for undo, so an undo after the upgrade keeps them.
#[test]
fn a_world_of_layout_42_is_given_its_scenarios_seats() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    let defs =
        charming_rpg_dsl::load_game(&content("systems/uugh"), &content("scenarios/two_bonk"))
            .unwrap();
    let storage = SqliteStorage::create_file(&path).unwrap();
    let mut game = Game::create_seeded(defs, storage, Box::new(FixedClock(0)), 1).unwrap();
    let seats = game.seats();
    assert_eq!(seats.len(), 2, "Bunny Trouble has two seats");
    let rename = Edit::Rename {
        entity: seats[1],
        name: "Ugga the Bold".into(),
    };
    game.edit(rename, None).unwrap();
    drop(game);
    let conn = Connection::open(&path).unwrap();
    conn.execute("DELETE FROM world WHERE key = 'seats'", [])
        .unwrap();
    let kept: Vec<(i64, String)> = {
        let mut query = conn.prepare("SELECT tick, world FROM kept").unwrap();
        let rows = query.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        rows.map(Result::unwrap).collect()
    };
    assert!(!kept.is_empty(), "a world is kept for undo");
    for (tick, text) in kept {
        let mut world: Json = serde_json::from_str(&text).unwrap();
        world.as_object_mut().unwrap().remove("seats");
        conn.execute(
            "UPDATE kept SET world = ?1 WHERE tick = ?2",
            rusqlite::params![world.to_string(), tick],
        )
        .unwrap();
    }
    drop(conn);
    set_version(&path, 42);
    let storage = SqliteStorage::open_file(&path).unwrap();
    let mut game = Game::resume(storage, Box::new(FixedClock(0))).unwrap();
    assert_eq!(version(&path), SCHEMA_VERSION);
    assert_eq!(game.seats(), seats, "the scenario's seats, in its order");
    assert_eq!(game.name(seats[1]), "Ugga the Bold");
    let undoable = game.undoable().unwrap();
    game.undo(undoable[0].tick).unwrap();
    assert_eq!(
        game.seats(),
        seats,
        "and as the world kept for undo has them"
    );
    assert_ne!(game.name(seats[1]), "Ugga the Bold");
}

/// A world of layout 47 keeps an ending's and an encounter's words as text,
/// and opens with each as the expression which is that text (see Words read
/// as they are shown in docs/dsl/text-templates.md).
#[test]
fn a_world_of_layout_47_has_its_endings_words_made_expressions() {
    let text = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "hero" {}
entity "hall" {
  type = place
}
entity "ann" {
  type     = hero
  location = hall
}
scenario "sc" {
  name    = "Sc"
  system  = s
  players = [ann]
  gm      = "manual"
}
ending "won" {
  label      = "Won"
  read_aloud = "The village thanks ${entity.ann.name}."
  rewards    = "10 XP"
}
"#;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    let defs = charming_rpg_dsl::load_sources(&[("game.charmrpg", text)], true).unwrap();
    drop(
        Game::create(
            defs,
            SqliteStorage::create_file(&path).unwrap(),
            Box::new(FixedClock(0)),
        )
        .unwrap(),
    );
    let game = SqliteStorage::open_file(&path).unwrap().load().unwrap().0;

    // As layout 47 kept them: the words as plain text
    let conn = Connection::open(&path).unwrap();
    let hashes: Vec<String> = {
        let mut query = conn.prepare("SELECT hash FROM definition_sets").unwrap();
        let rows = query.query_map([], |r| r.get(0)).unwrap();
        rows.map(Result::unwrap).collect()
    };
    for hash in hashes {
        let data: Vec<u8> = conn
            .query_row(
                "SELECT data FROM definition_sets WHERE hash = ?1",
                [&hash],
                |r| r.get(0),
            )
            .unwrap();
        let mut unpacked = String::new();
        flate2::read::DeflateDecoder::new(data.as_slice())
            .read_to_string(&mut unpacked)
            .unwrap();
        let mut json: Json = serde_json::from_str(&unpacked).unwrap();
        for ending in json["endings"].as_array_mut().unwrap() {
            for key in ["read_aloud", "rewards"] {
                if ending[key].is_object() {
                    ending[key] = json!("10 XP");
                }
            }
        }
        let mut encoder =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        std::io::Write::write_all(&mut encoder, json.to_string().as_bytes()).unwrap();
        conn.execute(
            "UPDATE definition_sets SET data = ?1 WHERE hash = ?2",
            rusqlite::params![encoder.finish().unwrap(), hash],
        )
        .unwrap();
    }
    drop(conn);
    set_version(&path, 47);
    let mut storage = SqliteStorage::open_file(&path).unwrap();
    assert_eq!(version(&path), SCHEMA_VERSION);
    let opened = storage.load().unwrap().0;
    let ending = &opened.endings[0];
    assert_eq!(ending.read_aloud.as_ref().unwrap().literal(), Some("10 XP"));
    assert_eq!(ending.rewards.as_ref().unwrap().literal(), Some("10 XP"));
    assert_eq!(opened.endings.len(), game.endings.len());
}

/// A world of layout 55 kept no `apart` on its Timeline's entries: the
/// column is added, empty, and those entries are read with none, so the
/// Log reads them by where their subjects are now; what is recorded after
/// the upgrade has it.
#[test]
fn a_world_of_layout_55_has_entries_which_say_no_map() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    made(&path);
    Connection::open(&path)
        .unwrap()
        .execute_batch(
            "ALTER TABLE timeline DROP COLUMN apart; ALTER TABLE timeline DROP COLUMN present",
        )
        .unwrap();
    set_version(&path, 55);
    let storage = SqliteStorage::open_file(&path).unwrap();
    assert_eq!(version(&path), SCHEMA_VERSION);
    let mut game = Game::resume(storage, Box::new(FixedClock(0))).unwrap();
    // Resuming is recorded too, as the last of the entries
    let before = game.timeline_after(0).unwrap().into_owned();
    let (resumed, old) = before.split_last().unwrap();
    assert!(!old.is_empty());
    assert!(old.iter().all(|e| e.apart.is_none()), "{old:?}");
    assert!(resumed.apart.is_some());
    let seat = game.played()[0];
    let rename = Edit::Rename {
        entity: seat,
        name: "Uugh the Younger".into(),
    };
    game.edit(rename, None).unwrap();
    let after = game.timeline_after(0).unwrap().into_owned();
    assert!(after.len() > before.len());
    assert!(after[..old.len()].iter().all(|e| e.apart.is_none()));
    assert!(after[old.len()..].iter().all(|e| e.apart.is_some()));
}
