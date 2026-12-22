//! A world file keeps its chapters (see Chapters in docs/engine/worlds.md): starting one replaces the
//! definitions as one transaction.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::path::{Path, PathBuf};

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::expr::{BinaryOp, Expr, ExprKind};
use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::Game;
use charming_rpg_engine::storage::{FixedClock, Storage};
use charming_rpg_engine::timeline::Entry;
use charming_rpg_engine::world::World;
use charming_rpg_storage::SqliteStorage;

fn content(dir: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(dir)
}

fn definitions(scenario: &str) -> GameDefinition {
    charming_rpg_dsl::load_game(
        &content("systems/uugh"),
        &content(&format!("scenarios/{scenario}")),
    )
    .unwrap()
}

/// A world file's path, in a folder removed when the folder given with it
/// is dropped, as the test ends, passed or not.
fn temp_file() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    (dir, path)
}

fn new_world(path: &Path) -> SqliteStorage {
    let game = Game::create(
        definitions("morning_bonk"),
        SqliteStorage::create_file(path).unwrap(),
        Box::new(FixedClock(0)),
    )
    .unwrap();
    drop(game);
    SqliteStorage::open_file(path).unwrap()
}

/// The world as chapter 2, with a Timeline entry added after the last.
fn second_chapter(storage: &mut SqliteStorage) -> (World, Vec<Entry>) {
    let (_, mut world, entries) = storage.load().unwrap();
    world.chapter = 2;
    world.tick += 1;
    let mut entry = entries.last().unwrap().clone();
    entry.id += 1;
    (world, vec![entry])
}

#[test]
fn a_new_world_is_in_its_first_chapter() {
    let (_dir, path) = temp_file();
    let mut storage = new_world(&path);
    assert_eq!(storage.load().unwrap().1.chapter, 1);
    assert_eq!(storage.chapter_start().unwrap(), None);
    assert!(storage.chapter_definitions(1).unwrap().is_none());
}

#[test]
fn starting_a_chapter_replaces_the_definitions_and_keeps_the_old() {
    let (_dir, path) = temp_file();
    let mut storage = new_world(&path);
    let (world, entries) = second_chapter(&mut storage);
    let next = definitions("next_morning");
    storage.start_chapter(&next, &world, &entries).unwrap();
    drop(storage);

    let mut storage = SqliteStorage::open_file(&path).unwrap();
    let (game, loaded, timeline) = storage.load().unwrap();
    assert_eq!(game.scenario.id, "next_morning");
    assert_eq!(game, next);
    assert_eq!(loaded, world, "the world is stored");
    assert_eq!(timeline.last(), entries.last());
    assert_eq!(storage.chapter_start().unwrap(), Some(world));
    assert_eq!(
        storage.chapter_definitions(1).unwrap().unwrap().scenario.id,
        "morning_bonk"
    );
    assert!(storage.chapter_definitions(2).unwrap().is_none());
}

#[test]
fn a_chapters_definitions_are_read_however_deep_their_expressions_nest() {
    // A sum of 60 is past serde_json's limit of 128 levels, and within the
    // loader's (see `MAX_NESTING`).
    let one = || Expr::new(ExprKind::Number(Decimal::from_int(1).unwrap()), None);
    let mut sum = one();
    for _ in 1..60 {
        sum = Expr::new(
            ExprKind::Binary(BinaryOp::Add, Box::new(sum), Box::new(one())),
            None,
        );
    }
    let mut first = definitions("morning_bonk");
    let derived = first
        .entity_types
        .iter_mut()
        .find_map(|t| t.derived.first_mut())
        .unwrap();
    derived.value = sum;
    let (_dir, path) = temp_file();
    let game = Game::create(
        first.clone(),
        SqliteStorage::create_file(&path).unwrap(),
        Box::new(FixedClock(0)),
    )
    .unwrap();
    drop(game);
    let mut storage = SqliteStorage::open_file(&path).unwrap();
    let (world, entries) = second_chapter(&mut storage);
    storage
        .start_chapter(&definitions("next_morning"), &world, &entries)
        .unwrap();
    assert_eq!(storage.chapter_definitions(1).unwrap().unwrap(), first);
}

#[test]
fn the_chapter_start_stays_as_play_goes_on() {
    let (_dir, path) = temp_file();
    let mut storage = new_world(&path);
    let (world, entries) = second_chapter(&mut storage);
    storage
        .start_chapter(&definitions("next_morning"), &world, &entries)
        .unwrap();
    let mut later = world.clone();
    later.tick += 5;
    storage.commit(&later, &[]).unwrap();
    assert_eq!(storage.load().unwrap().1, later);
    assert_eq!(storage.chapter_start().unwrap(), Some(world));
}

#[test]
fn a_chapter_start_waiting_for_the_gm_is_saved() {
    let (_dir, path) = temp_file();
    let mut storage = new_world(&path);
    let (mut world, entries) = second_chapter(&mut storage);
    world.chapter_event = true;
    storage
        .start_chapter(&definitions("next_morning"), &world, &entries)
        .unwrap();
    assert!(storage.load().unwrap().1.chapter_event);
    world.chapter_event = false;
    storage.commit(&world, &[]).unwrap();
    assert!(!storage.load().unwrap().1.chapter_event);
}

#[test]
fn a_third_chapter_keeps_the_definitions_of_the_second() {
    let (_dir, path) = temp_file();
    let mut storage = new_world(&path);
    let (world, entries) = second_chapter(&mut storage);
    storage
        .start_chapter(&definitions("next_morning"), &world, &entries)
        .unwrap();
    let (mut third, entries) = second_chapter(&mut storage);
    third.chapter = 3;
    storage
        .start_chapter(&definitions("bunny_trouble"), &third, &entries)
        .unwrap();
    let scenario = |s: &mut SqliteStorage, n| s.chapter_definitions(n).unwrap().unwrap().scenario;
    assert_eq!(scenario(&mut storage, 1).id, "morning_bonk");
    assert_eq!(scenario(&mut storage, 2).id, "next_morning");
    assert_eq!(storage.load().unwrap().0.scenario.id, "bunny_trouble");
}

#[test]
fn a_failed_start_changes_nothing() {
    let (_dir, path) = temp_file();
    let mut storage = new_world(&path);
    let before = storage.load().unwrap();
    let (world, mut entries) = second_chapter(&mut storage);
    // A Timeline id already used, which the database refuses after the
    // definitions and world have been written.
    entries[0].id = before.2[0].id;
    assert!(
        storage
            .start_chapter(&definitions("next_morning"), &world, &entries)
            .is_err()
    );
    let after = storage.load().unwrap();
    assert_eq!(after.0, before.0, "the definitions are unchanged");
    assert_eq!(after.1, before.1, "the world is unchanged");
    assert_eq!(after.2, before.2, "the Timeline is unchanged");
    assert_eq!(storage.chapter_start().unwrap(), None);
    assert!(storage.chapter_definitions(1).unwrap().is_none());
}
