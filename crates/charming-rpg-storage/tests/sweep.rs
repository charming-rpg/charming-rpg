//! `charming-rpg files sweep` (see The file store in docs/server/api-server.md): every file no
//! world and no library holds is removed, and nothing else.
#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::path::PathBuf;

use charming_rpg_engine::Game;
use charming_rpg_engine::storage::FixedClock;
use charming_rpg_storage::files::{FileHash, Files, FolderFiles, sweep};
use charming_rpg_storage::{LibraryAsset, MemoryUsers, SqliteStorage, UserStore, WorldAsset};

fn world_asset(hash: FileHash) -> WorldAsset {
    WorldAsset {
        id: 0,
        name: None,
        hash,
        kind: "picture".into(),
        media: "image/png".into(),
        width: Some(1),
        height: Some(1),
        length_ms: None,
        size: 4,
        label: "Map".into(),
        description: String::new(),
        licence: String::new(),
        credit: String::new(),
        source: None,
        added_by: "gm".into(),
        seat: None,
        added: 0,
    }
}

#[test]
fn only_what_nothing_holds_is_swept() {
    let content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let worlds = dir.join("worlds");
    std::fs::create_dir_all(&worlds).unwrap();
    let files = FolderFiles::new(worlds.join("files")).unwrap();
    let [in_world, in_library, held_by_nothing] = [b"map", b"pip", b"old"].map(|b| FileHash::of(b));
    for (hash, bytes) in [
        (in_world, b"map"),
        (in_library, b"pip"),
        (held_by_nothing, b"old"),
    ] {
        files.put(&hash, bytes).unwrap();
    }
    let defs = charming_rpg_dsl::load_game(
        &content.join("systems/uugh"),
        &content.join("scenarios/morning_bonk"),
    )
    .unwrap();
    let storage = SqliteStorage::create_file(&worlds.join("w.db")).unwrap();
    let world = Game::create_seeded(defs, storage, Box::new(FixedClock(0)), 1).unwrap();
    world.storage().put_asset(&world_asset(in_world)).unwrap();
    drop(world);
    let users = MemoryUsers::new();
    users
        .add_library_asset(
            "pip",
            &LibraryAsset {
                id: "a".into(),
                hash: in_library.hex(),
                kind: "picture".into(),
                media: "image/png".into(),
                width: None,
                height: None,
                length_ms: None,
                size: 3,
                label: "Pip".into(),
                description: String::new(),
                licence: String::new(),
                credit: String::new(),
                link: None,
                fetched: None,
                problem: None,
                created: 0,
            },
        )
        .unwrap();

    // Only said, nothing goes
    let said = sweep(&files, &worlds, Some(&users), true).unwrap();
    assert_eq!(said.removed, vec![held_by_nothing]);
    assert!(files.has(&held_by_nothing).unwrap());

    let swept = sweep(&files, &worlds, Some(&users), false).unwrap();
    assert_eq!(swept.removed, vec![held_by_nothing]);
    assert_eq!(swept.held, 2);
    let mut left = vec![in_world, in_library];
    left.sort();
    assert_eq!(files.list().unwrap(), left);

    // A world file which cannot be read may hold files, so nothing goes
    std::fs::write(worlds.join("broken.db"), b"not a database").unwrap();
    let stopped = sweep(&files, &worlds, None, false).unwrap();
    assert_eq!(stopped.unread.len(), 1);
    assert_eq!(files.list().unwrap(), left, "the library's is kept too");
}
