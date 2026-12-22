//! A world file is held by the one connection which has it open, so a
//! second, such as `charming-rpg play` on a world a server has open, is told so
//! and does not write over it (see Role of the Database in docs/engine/worlds.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::path::{Path, PathBuf};

use charming_rpg_engine::storage::{FixedClock, Storage};
use charming_rpg_engine::world::{Edit, Value};
use charming_rpg_engine::{Game, Outcome};
use charming_rpg_storage::SqliteStorage;

fn content(dir: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(dir)
}

fn new_world(path: &Path) -> Game<SqliteStorage> {
    let defs =
        charming_rpg_dsl::load_game(&content("systems/uugh"), &content("scenarios/morning_bonk"))
            .unwrap();
    let storage = SqliteStorage::create_file(path).unwrap();
    Game::create_seeded(defs, storage, Box::new(FixedClock(0)), 1).unwrap()
}

fn in_use(path: &Path) -> String {
    match SqliteStorage::open_file(path) {
        Ok(_) => panic!("a world held by another opened"),
        Err(e) => e.0,
    }
}

#[test]
fn a_world_open_is_held_until_it_is_closed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    let mut game = new_world(&path);
    let error = in_use(&path);
    assert!(error.contains("is open in another program"), "{error}");
    assert!(SqliteStorage::is_in_use(&path));
    assert!(!SqliteStorage::is_other_layout(&path));

    // The first goes on as it was.
    let uugh = game.by_key("uugh").unwrap();
    let edit = Edit::Set {
        entity: uugh,
        attribute: "LIF".into(),
        value: Value::whole(4),
    };
    assert!(matches!(
        game.edit(edit, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    let world = game.world().clone();
    drop(game);

    assert!(!SqliteStorage::is_in_use(&path));
    let mut storage = SqliteStorage::open_file(&path).unwrap();
    assert_eq!(storage.load().unwrap().1, world);
    assert!(SqliteStorage::is_in_use(&path));
}

#[test]
fn a_world_being_made_is_held_too() {
    // Between making the file and storing its world, another is told it is
    // in use, not that it was never finished.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    let storage = SqliteStorage::create_file(&path).unwrap();
    let error = in_use(&path);
    assert!(error.contains("is open in another program"), "{error}");
    drop(storage);
    let error = in_use(&path);
    assert!(error.contains("was never finished"), "{error}");
}

#[test]
fn a_world_held_can_still_be_read_with_sqlite_alone() {
    // e.g. `sqlite3 world.db .backup copy.db` while the server runs
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    let game = new_world(&path);
    let conn = rusqlite::Connection::open(&path).unwrap();
    let ticks: i64 = conn
        .query_row("SELECT count(*) FROM timeline", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        usize::try_from(ticks).unwrap(),
        game.timeline().unwrap().len()
    );
}

#[test]
fn the_lock_is_left_beside_the_world_and_the_next_takes_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    let mut game = new_world(&path);
    game.restart().unwrap();
    drop(game);
    let mut names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, vec!["world.db", "world.db-lock"]);
    assert_eq!(
        charming_rpg_storage::lock_path(&path),
        dir.path().join("world.db-lock")
    );
    drop(SqliteStorage::open_file(&path).unwrap());
}
