//! The storage interface the engine uses, so it does not depend on SQLite
//! (see Storage Design in docs/engine/worlds.md), and an in-memory implementation for tests.

use std::collections::BTreeMap;

use charming_rpg_dsl::model::GameDefinition;

use crate::timeline::Entry;
use crate::world::{EntityId, World};

#[derive(Debug)]
pub struct StorageError(pub String);

impl std::fmt::Display for StorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for StorageError {}

pub trait Storage {
    /// Stores the definitions and starting state of a new world.
    fn create(
        &mut self,
        game: &GameDefinition,
        world: &World,
        entries: &[Entry],
    ) -> Result<(), StorageError>;

    /// Stores the state of the world after a tick, and the tick's Timeline
    /// entries, as one transaction, leaving the worlds kept for undo as they
    /// are.
    fn commit(&mut self, world: &World, entries: &[Entry]) -> Result<(), StorageError> {
        self.commit_tick(world, entries, Undo::Same)
    }

    /// Stores the state of the world after a tick, the tick's Timeline
    /// entries, and what the tick does to the worlds kept for undo, as one
    /// transaction, so a crash cannot leave a tick stored without them, or
    /// them without it.
    fn commit_tick(
        &mut self,
        world: &World,
        entries: &[Entry],
        undo: Undo<'_>,
    ) -> Result<(), StorageError>;

    /// Appends Timeline entries which do not belong to a committed tick, e.g.
    /// rejected actions and halted ticks.
    fn append(&mut self, entries: &[Entry]) -> Result<(), StorageError>;

    /// Loads the definitions, world and whole Timeline of an existing world.
    fn load(&mut self) -> Result<(GameDefinition, World, Vec<Entry>), StorageError> {
        let (game, world) = self.load_world()?;
        let mut entries = Vec::new();
        self.each_entry(&mut |e| entries.push(e))?;
        Ok((game, world, entries))
    }

    /// Loads the definitions and world of an existing world, without its
    /// Timeline, which a world reads as it needs it (see The Timeline in
    /// memory in docs/engine/timeline.md).
    fn load_world(&mut self) -> Result<(GameDefinition, World), StorageError>;

    /// Gives each entry of the Timeline to `each`, oldest first, one at a
    /// time, so it need not all be held at once.
    fn each_entry(&self, each: &mut dyn FnMut(Entry)) -> Result<(), StorageError>;

    /// The entries whose ids are from `from` to `to`, both included, oldest
    /// first.
    fn entries(&self, from: u64, to: u64) -> Result<Vec<Entry>, StorageError>;

    /// Up to `limit` of the entries before entry `before`, newest first:
    /// those about one of `targets`, if it is given, and of the kind named
    /// `kind` (`EntryKind::name`), if it is given. So a reader looking for
    /// a few entries among many, such as an attribute's history, need not
    /// read the rest.
    fn entries_of(
        &self,
        targets: Option<&[EntityId]>,
        kind: Option<&str>,
        before: u64,
        limit: usize,
    ) -> Result<Vec<Entry>, StorageError>;

    /// Starts a new chapter, as one transaction (see Chapters in docs/engine/worlds.md): keeps the
    /// definitions in use as those of the chapter they served, replaces them,
    /// stores the world, which is also kept as the chapter's start, adds
    /// the Timeline entries, and forgets every world kept for undo, as undo
    /// goes back no further than a chapter's start.
    fn start_chapter(
        &mut self,
        game: &GameDefinition,
        world: &World,
        entries: &[Entry],
    ) -> Result<(), StorageError>;

    /// Changes the definitions within a chapter, as its Content Layers
    /// change (see Content Layers in docs/dsl/content-layers.md), as one transaction: keeps the
    /// old ones as they were before this tick, replaces them, stores the
    /// world, and the chapter's start as these definitions make it, if it
    /// has one, adds the Timeline entries, and forgets every world kept for
    /// undo, as undo goes back no further than a change of definitions.
    fn change_definitions(
        &mut self,
        game: &GameDefinition,
        world: &World,
        start: Option<&World>,
        entries: &[Entry],
    ) -> Result<(), StorageError>;

    /// The world as the current chapter began. `None` in the first chapter,
    /// which starts from the definitions.
    fn chapter_start(&mut self) -> Result<Option<World>, StorageError>;

    /// The definitions an earlier chapter used, if there was such a chapter.
    fn chapter_definitions(&mut self, chapter: u64)
    -> Result<Option<GameDefinition>, StorageError>;

    /// The ticks whose world before is kept, oldest first.
    fn kept_ticks(&mut self) -> Result<Vec<u64>, StorageError>;

    /// The world as it was before tick `tick`, if it is kept.
    fn kept_before(&mut self, tick: u64) -> Result<Option<World>, StorageError>;
}

/// What a tick does to the worlds kept for undo (see Undo in docs/engine/gm.md),
/// stored in the same transaction as the tick.
#[derive(Debug, Clone, Copy)]
pub enum Undo<'a> {
    /// Leaves them as they are.
    Same,
    /// Keeps the world as it was before tick `tick`, and forgets any kept
    /// for a later tick, which cannot be undone to now, and all but the
    /// last `UNDO_LIMIT`.
    Keep(u64, &'a World),
    /// As `Keep` for each of these, oldest first: the last ticks of a
    /// stretch of time, stored together as it ends (see Time passing in
    /// docs/engine/time.md).
    KeepEach(&'a [(u64, World)]),
    /// Forgets what is kept for this tick and every tick after it: those an
    /// undo to it took back, or every one, from 0, for a restart.
    ForgetFrom(u64),
}

/// How many ticks back the GM can undo (see Undo in docs/engine/gm.md).
pub const UNDO_LIMIT: usize = 20;

/// Keeps everything in memory, for tests.
#[derive(Debug, Default, Clone)]
pub struct MemoryStorage {
    pub game: Option<GameDefinition>,
    pub world: Option<World>,
    pub entries: Vec<Entry>,
    pub chapter_start: Option<World>,
    pub earlier: BTreeMap<u64, GameDefinition>,
    /// The world before each of the last few ticks, by tick.
    pub kept: BTreeMap<u64, World>,
}

impl MemoryStorage {
    fn keep(&mut self, tick: u64, before: &World) {
        self.kept.retain(|t, _| *t < tick);
        self.kept.insert(tick, before.clone());
        while self.kept.len() > UNDO_LIMIT {
            self.kept.pop_first();
        }
    }
}

impl Storage for MemoryStorage {
    fn create(
        &mut self,
        game: &GameDefinition,
        world: &World,
        entries: &[Entry],
    ) -> Result<(), StorageError> {
        self.game = Some(game.clone());
        self.world = Some(world.clone());
        self.entries = entries.to_vec();
        Ok(())
    }

    fn commit_tick(
        &mut self,
        world: &World,
        entries: &[Entry],
        undo: Undo<'_>,
    ) -> Result<(), StorageError> {
        self.world = Some(world.clone());
        self.entries.extend_from_slice(entries);
        match undo {
            Undo::Same => {}
            Undo::Keep(tick, before) => self.keep(tick, before),
            Undo::KeepEach(kept) => {
                for (tick, before) in kept {
                    self.keep(*tick, before);
                }
            }
            Undo::ForgetFrom(tick) => self.kept.retain(|t, _| *t < tick),
        }
        Ok(())
    }

    fn append(&mut self, entries: &[Entry]) -> Result<(), StorageError> {
        self.entries.extend_from_slice(entries);
        Ok(())
    }

    fn load_world(&mut self) -> Result<(GameDefinition, World), StorageError> {
        match (&self.game, &self.world) {
            (Some(g), Some(w)) => Ok((g.clone(), w.clone())),
            _ => Err(StorageError("no world has been stored".into())),
        }
    }

    fn each_entry(&self, each: &mut dyn FnMut(Entry)) -> Result<(), StorageError> {
        self.entries.iter().cloned().for_each(each);
        Ok(())
    }

    fn entries(&self, from: u64, to: u64) -> Result<Vec<Entry>, StorageError> {
        let start = self.entries.partition_point(|e| e.id < from);
        let end = self.entries.partition_point(|e| e.id <= to);
        Ok(self.entries.get(start..end).unwrap_or_default().to_vec())
    }

    fn entries_of(
        &self,
        targets: Option<&[EntityId]>,
        kind: Option<&str>,
        before: u64,
        limit: usize,
    ) -> Result<Vec<Entry>, StorageError> {
        let end = self.entries.partition_point(|e| e.id < before);
        Ok(self.entries[..end]
            .iter()
            .rev()
            .filter(|e| targets.is_none_or(|t| e.target.is_some_and(|x| t.contains(&x))))
            .filter(|e| kind.is_none_or(|k| e.kind.name() == k))
            .take(limit)
            .cloned()
            .collect())
    }

    fn start_chapter(
        &mut self,
        game: &GameDefinition,
        world: &World,
        entries: &[Entry],
    ) -> Result<(), StorageError> {
        let (Some(old), Some(chapter)) = (self.game.take(), self.world.as_ref().map(|w| w.chapter))
        else {
            return Err(StorageError("no world has been stored".into()));
        };
        self.earlier.insert(chapter, old);
        self.game = Some(game.clone());
        self.world = Some(world.clone());
        self.chapter_start = Some(world.clone());
        self.entries.extend_from_slice(entries);
        self.kept.clear();
        Ok(())
    }

    fn change_definitions(
        &mut self,
        game: &GameDefinition,
        world: &World,
        start: Option<&World>,
        entries: &[Entry],
    ) -> Result<(), StorageError> {
        if self.game.is_none() {
            return Err(StorageError("no world has been stored".into()));
        }
        self.game = Some(game.clone());
        self.world = Some(world.clone());
        if let Some(start) = start {
            self.chapter_start = Some(start.clone());
        }
        self.entries.extend_from_slice(entries);
        self.kept.clear();
        Ok(())
    }

    fn chapter_start(&mut self) -> Result<Option<World>, StorageError> {
        Ok(self.chapter_start.clone())
    }

    fn chapter_definitions(
        &mut self,
        chapter: u64,
    ) -> Result<Option<GameDefinition>, StorageError> {
        Ok(self.earlier.get(&chapter).cloned())
    }

    fn kept_ticks(&mut self) -> Result<Vec<u64>, StorageError> {
        Ok(self.kept.keys().copied().collect())
    }

    fn kept_before(&mut self, tick: u64) -> Result<Option<World>, StorageError> {
        Ok(self.kept.get(&tick).cloned())
    }
}

/// The time recorded on Timeline entries, so tests can fix it.
pub trait Clock {
    /// Milliseconds since the Unix epoch.
    fn now(&self) -> u64;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
    }
}

pub struct FixedClock(pub u64);

impl Clock for FixedClock {
    fn now(&self) -> u64 {
        self.0
    }
}
