//! Backing up a folder of worlds while they are open, and a damaged world
//! refused as it opens (see Backing up in docs/server/stack.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use charming_rpg_engine::storage::FixedClock;
use charming_rpg_engine::world::{Edit, Value};
use charming_rpg_engine::{Game, Outcome};
use charming_rpg_storage::SqliteStorage;
use charming_rpg_storage::backup::back_up;
use charming_rpg_storage::files::{FileHash, Files, FolderFiles};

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

fn set_life(game: &mut Game<SqliteStorage>, value: i64) {
    let uugh = game.by_key("uugh").unwrap();
    let edit = Edit::Set {
        entity: uugh,
        attribute: "LIF".into(),
        value: Value::whole(value),
    };
    assert!(matches!(
        game.edit(edit, None).unwrap(),
        Outcome::Accepted { .. }
    ));
}

/// Writes over a page of a world file, as a broken disc would.
fn damage(path: &Path) {
    let mut file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    file.seek(SeekFrom::Start(4096 * 2)).unwrap();
    file.write_all(&[0xA5; 4096]).unwrap();
}

#[test]
fn worlds_open_are_backed_up_whole_with_what_is_beside_them() {
    let dir = tempfile::tempdir().unwrap();
    let worlds = dir.path().join("worlds");
    std::fs::create_dir_all(&worlds).unwrap();
    let mut bonk = new_world(&worlds.join("bonk.db"));
    set_life(&mut bonk, 2);
    let other = new_world(&worlds.join("other.db"));
    drop(other);
    std::fs::write(worlds.join("bonk.tokens.json"), "{}").unwrap();
    // A world's lines and veils are never in a backup
    std::fs::write(worlds.join("bonk.safety.json"), "{}").unwrap();
    // The answers kept to requests sent again hold what askers were shown
    std::fs::write(worlds.join("kept-answers.sqlite"), "answers").unwrap();
    std::fs::write(worlds.join("kept-answers.sqlite-wal"), "more").unwrap();
    std::fs::write(worlds.join("files.key"), "00").unwrap();
    // The key which seals each Discord webhook is never in a backup, and the
    // backup says so
    std::fs::write(worlds.join("secrets.key"), "11").unwrap();
    // A GM's kept house rules, a folder each, are backed up with the worlds
    let rules = worlds.join("layers/house");
    std::fs::create_dir_all(rules.join("text")).unwrap();
    std::fs::write(rules.join("layer.charmrpg"), "layer \"house\" {}").unwrap();
    std::fs::write(rules.join("text/rules.md"), "Be kind.").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let secret = std::fs::Permissions::from_mode(0o600);
        std::fs::set_permissions(worlds.join("files.key"), secret).unwrap();
    }
    let store = FolderFiles::new(worlds.join("files")).unwrap();
    let hash = FileHash::of(b"map");
    store.put(&hash, b"map").unwrap();

    // While Bonk is still open, as on a server which is running.
    let to = dir.path().join("backup");
    let done = back_up(&worlds, &store, &to).unwrap();
    assert_eq!(done.worlds, ["bonk.db", "other.db"]);
    assert_eq!(done.beside, ["bonk.tokens.json", "files.key"]);
    assert_eq!(done.left_out, ["secrets.key"]);
    assert!(!to.join("secrets.key").exists());
    assert!(!to.join("kept-answers.sqlite").exists());
    assert_eq!(done.files, 1);
    assert_eq!(done.layers, 2);
    assert_eq!(
        std::fs::read_to_string(to.join("layers/house/text/rules.md")).unwrap(),
        "Be kind."
    );
    assert!(to.join("layers/house/layer.charmrpg").is_file());
    assert!(done.failed.is_empty(), "{:?}", done.failed);
    assert!(!to.join("bonk.db-lock").exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(to.join("files.key"))
            .unwrap()
            .permissions();
        assert_eq!(mode.mode() & 0o777, 0o600);
    }
    let copied = FolderFiles::new(to.join("files")).unwrap();
    assert_eq!(copied.get(&hash).unwrap().unwrap(), b"map");

    // The copy plays on from where Bonk was.
    let world = bonk.world().clone();
    let restored = Game::resume(
        SqliteStorage::open_file(&to.join("bonk.db")).unwrap(),
        Box::new(FixedClock(0)),
    )
    .unwrap();
    assert_eq!(restored.world(), &world);
    assert!(restored.timeline().unwrap().len() > bonk.timeline().unwrap().len());

    // Into a folder which is not empty, nothing is backed up.
    let again = back_up(&worlds, &store, &to).unwrap_err();
    assert!(again.0.contains("is not empty"), "{again}");
}

#[test]
fn a_damaged_world_is_said_and_the_rest_are_backed_up() {
    let dir = tempfile::tempdir().unwrap();
    let worlds = dir.path().join("worlds");
    std::fs::create_dir_all(&worlds).unwrap();
    drop(new_world(&worlds.join("good.db")));
    let mut broken = new_world(&worlds.join("broken.db"));
    for n in 0..30 {
        set_life(&mut broken, n);
    }
    drop(broken);
    damage(&worlds.join("broken.db"));
    let store = FolderFiles::new(worlds.join("files")).unwrap();
    let to = dir.path().join("backup");
    let done = back_up(&worlds, &store, &to).unwrap();
    assert_eq!(done.worlds, ["good.db"]);
    assert_eq!(done.failed.len(), 1, "{:?}", done.failed);
    assert_eq!(done.failed[0].0, "broken.db");
    assert!(!to.join("broken.db").exists());
}

#[test]
fn a_damaged_world_is_not_opened() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    let mut game = new_world(&path);
    for n in 0..30 {
        set_life(&mut game, n);
    }
    drop(game);
    damage(&path);
    let Err(e) = SqliteStorage::open_file(&path) else {
        panic!("a damaged world opened");
    };
    assert!(e.0.contains("is damaged"), "{e}");
    assert!(e.0.contains("Restore it from a backup"), "{e}");
}
