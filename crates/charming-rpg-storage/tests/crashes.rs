//! A world file is never left half written: a restart, an undo, a new
//! world and a stretch of time are each stored as one transaction, and a
//! restart or a stretch which cannot be stored leaves the world as it was
//! (see Storage Design in docs/engine/worlds.md, and Time passing in docs/engine/time.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::storage::{FixedClock, Storage, StorageError, Undo};
use charming_rpg_engine::timeline::Entry;
use charming_rpg_engine::world::{Edit, EntityId, Value, World};
use charming_rpg_engine::{Game, Outcome};
use charming_rpg_storage::SqliteStorage;

fn content(dir: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(dir)
}

fn definitions() -> GameDefinition {
    charming_rpg_dsl::load_game(&content("systems/uugh"), &content("scenarios/morning_bonk"))
        .unwrap()
}

/// A world file whose writes fail while `failing` is set, or once
/// `fail_after` writes are done, as a disk which is full, or a crash before
/// the transaction is done, would. `writes` counts the transactions.
struct Failing {
    inner: SqliteStorage,
    failing: Rc<Cell<bool>>,
    writes: Rc<Cell<usize>>,
    fail_after: Rc<Cell<Option<usize>>>,
}

impl Failing {
    fn new(inner: SqliteStorage, failing: &Rc<Cell<bool>>) -> Self {
        Failing {
            inner,
            failing: Rc::clone(failing),
            writes: Rc::default(),
            fail_after: Rc::default(),
        }
    }

    fn check(&mut self) -> Result<(), StorageError> {
        let full = self
            .fail_after
            .get()
            .is_some_and(|n| self.writes.get() >= n);
        if self.failing.get() || full {
            Err(StorageError("the disk is full".into()))
        } else {
            self.writes.set(self.writes.get() + 1);
            Ok(())
        }
    }
}

impl Storage for Failing {
    fn create(
        &mut self,
        game: &GameDefinition,
        world: &World,
        entries: &[Entry],
    ) -> Result<(), StorageError> {
        self.check()?;
        self.inner.create(game, world, entries)
    }
    fn commit_tick(
        &mut self,
        world: &World,
        entries: &[Entry],
        undo: Undo<'_>,
    ) -> Result<(), StorageError> {
        self.check()?;
        self.inner.commit_tick(world, entries, undo)
    }
    fn append(&mut self, entries: &[Entry]) -> Result<(), StorageError> {
        self.check()?;
        self.inner.append(entries)
    }
    fn load_world(&mut self) -> Result<(GameDefinition, World), StorageError> {
        self.inner.load_world()
    }
    fn each_entry(&self, each: &mut dyn FnMut(Entry)) -> Result<(), StorageError> {
        self.inner.each_entry(each)
    }
    fn entries(&self, from: u64, to: u64) -> Result<Vec<Entry>, StorageError> {
        self.inner.entries(from, to)
    }
    fn entries_of(
        &self,
        targets: Option<&[EntityId]>,
        kind: Option<&str>,
        before: u64,
        limit: usize,
    ) -> Result<Vec<Entry>, StorageError> {
        self.inner.entries_of(targets, kind, before, limit)
    }
    fn start_chapter(
        &mut self,
        game: &GameDefinition,
        world: &World,
        entries: &[Entry],
    ) -> Result<(), StorageError> {
        self.check()?;
        self.inner.start_chapter(game, world, entries)
    }
    fn change_definitions(
        &mut self,
        game: &GameDefinition,
        world: &World,
        start: Option<&World>,
        entries: &[Entry],
    ) -> Result<(), StorageError> {
        self.check()?;
        self.inner.change_definitions(game, world, start, entries)
    }
    fn chapter_start(&mut self) -> Result<Option<World>, StorageError> {
        self.inner.chapter_start()
    }
    fn chapter_definitions(
        &mut self,
        chapter: u64,
    ) -> Result<Option<GameDefinition>, StorageError> {
        self.inner.chapter_definitions(chapter)
    }
    fn kept_ticks(&mut self) -> Result<Vec<u64>, StorageError> {
        self.inner.kept_ticks()
    }
    fn kept_before(&mut self, tick: u64) -> Result<Option<World>, StorageError> {
        self.inner.kept_before(tick)
    }
}

fn set_life<S: Storage>(game: &mut Game<S>, value: i64) -> u64 {
    let uugh = game.by_key("uugh").unwrap();
    let edit = Edit::Set {
        entity: uugh,
        attribute: "LIF".into(),
        value: Value::whole(value),
    };
    match game.edit(edit, None).unwrap() {
        Outcome::Accepted { tick } => tick,
        other => panic!("the edit was not accepted: {other:?}"),
    }
}

fn new_world(path: &Path) -> Game<SqliteStorage> {
    let storage = SqliteStorage::create_file(path).unwrap();
    Game::create_seeded(definitions(), storage, Box::new(FixedClock(0)), 1).unwrap()
}

fn reopen(path: &Path) -> Game<SqliteStorage> {
    Game::resume(
        SqliteStorage::open_file(path).unwrap(),
        Box::new(FixedClock(0)),
    )
    .unwrap()
}

#[test]
fn a_restart_which_cannot_be_stored_leaves_the_world_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    let failing = Rc::new(Cell::new(false));
    let storage = Failing::new(SqliteStorage::create_file(&path).unwrap(), &failing);
    let mut game = Game::create_seeded(definitions(), storage, Box::new(FixedClock(0)), 1).unwrap();
    let edited = set_life(&mut game, 1);
    let world = game.world().clone();
    let timeline = game.timeline().unwrap().to_vec();

    failing.set(true);
    assert!(game.restart().is_err());
    assert_eq!(game.world(), &world, "the world in hand is as it was");
    assert_eq!(game.timeline().unwrap(), timeline);
    failing.set(false);
    let undoable: Vec<u64> = game.undoable().unwrap().iter().map(|u| u.tick).collect();
    assert_eq!(undoable, vec![edited], "the edit can still be undone");
    drop(game);

    let reopened = reopen(&path);
    assert_eq!(reopened.world(), &world, "the file is as it was");
    // Reopening adds only that the game was resumed.
    let reopened_timeline = reopened.timeline().unwrap();
    let (stored, resumed) = reopened_timeline.split_at(timeline.len());
    assert_eq!(stored, timeline);
    assert_eq!(resumed.len(), 1, "{resumed:?}");
}

#[test]
fn a_restart_forgets_what_undo_kept_as_it_is_stored_and_undo_goes_on_after_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    let mut game = new_world(&path);
    set_life(&mut game, 1);
    set_life(&mut game, 2);
    game.restart().unwrap();
    drop(game);

    let mut storage = SqliteStorage::open_file(&path).unwrap();
    assert_eq!(storage.kept_ticks().unwrap(), Vec::<u64>::new());
    let mut game = Game::resume(storage, Box::new(FixedClock(0))).unwrap();
    let life = game.world().clone();
    // Not 5, the Life Uugh starts with, as setting that changes nothing.
    let edited = set_life(&mut game, 4);
    let undoable: Vec<u64> = game.undoable().unwrap().iter().map(|u| u.tick).collect();
    assert_eq!(undoable, vec![edited]);
    assert!(matches!(
        game.undo(edited).unwrap(),
        Outcome::Accepted { .. }
    ));
    let uugh = game.by_key("uugh").unwrap();
    assert_eq!(game.world().entity(uugh), life.entity(uugh));
}

#[test]
fn a_tick_kept_for_undo_forgets_any_kept_for_a_later_tick() {
    // A restart which a crash stopped part way, in a version of Charming
    // which forgot what undo kept apart from storing the restart, left the
    // worlds before ticks later than the restarted world's. Each would be
    // kept in place of the new, as the last by tick.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    let game = new_world(&path);
    let stale = serde_json::to_string(game.world()).unwrap();
    drop(game);
    let conn = rusqlite::Connection::open(&path).unwrap();
    for tick in 100..125 {
        conn.execute(
            "INSERT INTO kept (tick, world) VALUES (?1, ?2)",
            rusqlite::params![tick, stale],
        )
        .unwrap();
    }
    drop(conn);

    let mut game = reopen(&path);
    let edited = set_life(&mut game, 3);
    let undoable: Vec<u64> = game.undoable().unwrap().iter().map(|u| u.tick).collect();
    assert_eq!(undoable, vec![edited]);
    drop(game);
    let mut storage = SqliteStorage::open_file(&path).unwrap();
    assert_eq!(storage.kept_ticks().unwrap(), vec![edited]);
}

#[test]
fn a_world_file_never_finished_says_so() {
    // Charming stopped after making the file and before storing its world.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    drop(SqliteStorage::create_file(&path).unwrap());

    let Err(e) = SqliteStorage::open_file(&path) else {
        panic!("a file with no world opened");
    };
    assert!(e.0.contains("was never finished"), "{e}");
    assert!(!SqliteStorage::is_other_layout(&path));
}

#[test]
fn a_new_world_file_is_laid_out_with_its_world() {
    // Nothing is in the file until its world is, so no crash leaves it
    // with tables, or a layout, and no world.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    let failing = Rc::new(Cell::new(true));
    let storage = Failing::new(SqliteStorage::create_file(&path).unwrap(), &failing);
    assert!(Game::create_seeded(definitions(), storage, Box::new(FixedClock(0)), 1).is_err());
    let conn = rusqlite::Connection::open(&path).unwrap();
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    let tables: i64 = conn
        .query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get(0))
        .unwrap();
    assert_eq!((version, tables), (0, 0));
    drop(conn);

    let game = new_world(&dir.path().join("whole.db"));
    let world = game.world().clone();
    drop(game);
    assert_eq!(reopen(&dir.path().join("whole.db")).world(), &world);
}

#[test]
fn a_stretch_of_time_is_stored_as_one_transaction_as_it_ends() {
    // Each tick stored on its own held a Long Rest's world for a minute,
    // most of it waiting on the disc
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    let storage = Failing::new(SqliteStorage::create_file(&path).unwrap(), &Rc::default());
    let writes = Rc::clone(&storage.writes);
    let mut game = Game::create_seeded(definitions(), storage, Box::new(FixedClock(0)), 1).unwrap();
    let (tick, now, before) = (game.world().tick, game.world().time.now, writes.get());

    let outcome = game.advance_time(50).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(game.world().tick, tick + 50);
    assert_eq!(
        writes.get() - before,
        2,
        "the GM's answer, then the stretch's 50 ticks together"
    );
    // Undo reaches as far back as it would, a tick at a time
    let last = game.world().tick;
    let undoable: Vec<u64> = game.undoable().unwrap().iter().map(|u| u.tick).collect();
    let reach: Vec<u64> = (last - 19..=*last).rev().collect();
    assert_eq!(undoable, reach);
    let world = game.world().clone();
    let timeline = game.timeline().unwrap().to_vec();
    drop(game);

    let mut reopened = reopen(&path);
    assert_eq!(reopened.world(), &world, "the file has the stretch");
    assert_eq!(&reopened.timeline().unwrap()[..timeline.len()], timeline);
    let undone = reopened.undo(last - 19).unwrap();
    assert!(matches!(undone, Outcome::Accepted { .. }), "{undone:?}");
    assert_eq!(
        reopened.world().time.now,
        now + 30,
        "the last 20 rounds undone"
    );
}

#[test]
fn a_stretch_of_time_which_cannot_be_stored_leaves_the_world_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world.db");
    let storage = Failing::new(SqliteStorage::create_file(&path).unwrap(), &Rc::default());
    let (writes, fail_after) = (Rc::clone(&storage.writes), Rc::clone(&storage.fail_after));
    let mut game = Game::create_seeded(definitions(), storage, Box::new(FixedClock(0)), 1).unwrap();
    let edited = set_life(&mut game, 1);
    let world = game.world().clone();
    let timeline = game.timeline().unwrap().to_vec();

    // The GM's answer is stored, and the stretch is not
    fail_after.set(Some(writes.get() + 1));
    assert!(game.advance_time(50).is_err());
    assert_eq!(game.world(), &world, "the world in hand is as it was");
    assert_eq!(
        game.timeline().unwrap().len(),
        timeline.len() + 1,
        "and answered"
    );
    assert_eq!(&game.timeline().unwrap()[..timeline.len()], timeline);
    fail_after.set(None);
    let undoable: Vec<u64> = game.undoable().unwrap().iter().map(|u| u.tick).collect();
    assert_eq!(undoable, vec![edited], "the edit can still be undone");
    let answered = game.timeline().unwrap().to_vec();
    drop(game);

    let reopened = reopen(&path);
    assert_eq!(reopened.world(), &world, "the file is as it was");
    assert_eq!(&reopened.timeline().unwrap()[..answered.len()], answered);
}
