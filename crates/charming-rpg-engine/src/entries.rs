//! The Timeline as a world holds it: the newest entries in memory, and the
//! rest read from where the world is stored as they are asked for, a page
//! at a time, with what the engine looks up across the whole of it kept
//! beside them (see The Timeline in memory in docs/engine/timeline.md).
//!
//! Entries are numbered from 1, each one more than the entry before it, so
//! an entry's id says where it is.

use std::borrow::Cow;
use std::collections::BTreeMap;

use crate::storage::{Storage, StorageError};
use crate::timeline::{Entry, EntryKind, Lifecycle, TurnEntry};
use crate::world::EntityId;

/// How many of its newest entries a world opened again holds in memory.
/// It holds every entry recorded while it is open as well.
pub const HELD_ENTRIES: usize = 10_000;

/// How many entries are read from where the world is stored at once.
pub const PAGE: usize = 1_000;

/// The Timeline: the entries held, and how many come before them, read
/// from storage as asked for.
#[derive(Debug, Clone, Default)]
pub struct Entries {
    /// The newest entries, oldest first. Every entry before them is stored.
    held: Vec<Entry>,
    /// How many entries come before `held`.
    before: usize,
    index: Index,
}

/// What the engine looks up across the whole Timeline, kept as each entry
/// is added, so none of it is read again for it.
#[derive(Debug, Clone, Default)]
pub struct Index {
    /// For each status's instance, the entry which started it, what it is
    /// on and its status: the first, as an instance is started once.
    instances: BTreeMap<EntityId, (u64, EntityId, String)>,
    /// For each entity removed, each entry removing it and what held it,
    /// oldest first, as an undo may bring it back to be removed again.
    removed: BTreeMap<EntityId, Vec<(u64, Option<EntityId>, String)>>,
    /// Each undo's entry, and the first and last entries it undid.
    undone: Vec<(u64, u64, u64)>,
    /// The entries of restarts, sessions started and chapters started.
    restarts: Vec<u64>,
    sessions: Vec<u64>,
    chapters: Vec<u64>,
    /// The entries of turns the rules ended, and for whom, and of what
    /// stops looking back for them: a turn ended otherwise, an Encounter
    /// finished, a restart or a chapter's start (see `rules_did`).
    rules_ended: Vec<(u64, EntityId)>,
    turns_broken: Vec<u64>,
    /// The entries of what a player did for a character, and for whom: an
    /// action, a reaction or an answer (see `session_players`).
    acted: Vec<(u64, EntityId)>,
    /// The entries of answers to the GM's own asks, oldest first (see
    /// `Game::asked_lately`).
    gm_answers: Vec<u64>,
    /// The entries changing each entity's stored values, by the value,
    /// oldest first (see `history`).
    changes: BTreeMap<EntityId, BTreeMap<String, Vec<u64>>>,
}

impl Index {
    /// Notes what `e` adds.
    pub fn note(&mut self, e: &Entry) {
        match &e.kind {
            EntryKind::StatusStarted {
                status, instance, ..
            } => {
                if let Some(on) = e.target {
                    self.instances
                        .entry(*instance)
                        .or_insert_with(|| (e.id, on, status.clone()));
                }
            }
            EntryKind::EntityRemoved { name, held_by } => {
                if let Some(id) = e.target {
                    self.removed
                        .entry(id)
                        .or_default()
                        .push((e.id, *held_by, name.clone()));
                }
            }
            EntryKind::Undone { first, last, .. } => self.undone.push((e.id, *first, *last)),
            EntryKind::Lifecycle {
                what: Lifecycle::Restarted,
            } => {
                self.restarts.push(e.id);
                self.turns_broken.push(e.id);
            }
            EntryKind::SessionStarted { .. } => self.sessions.push(e.id),
            EntryKind::ChapterStarted { .. } => {
                self.chapters.push(e.id);
                self.turns_broken.push(e.id);
            }
            EntryKind::Turn {
                what:
                    TurnEntry::Ended {
                        who: Some(who),
                        by_rules: true,
                    },
            } => self.rules_ended.push((e.id, *who)),
            EntryKind::Turn {
                what: TurnEntry::Ended { .. } | TurnEntry::Finished,
            } => self.turns_broken.push(e.id),
            EntryKind::AttributeChanged { attribute, .. } => {
                if let Some(id) = e.target {
                    let of = self.changes.entry(id).or_default();
                    match of.get_mut(attribute.as_str()) {
                        Some(ids) => ids.push(e.id),
                        None => {
                            of.insert(attribute.clone(), vec![e.id]);
                        }
                    }
                }
            }
            EntryKind::Action { .. }
            | EntryKind::Reaction { .. }
            | EntryKind::Answered { .. }
            | EntryKind::AskAnswered { .. } => {
                if let EntryKind::AskAnswered { ask, .. } = &e.kind
                    && crate::game::is_gm_ask(ask)
                {
                    self.gm_answers.push(e.id);
                }
                if let Some(who) = e.target
                    && e.actor != "GM"
                    && e.actor != "rules"
                {
                    self.acted.push((e.id, who));
                }
            }
            _ => {}
        }
    }

    /// Forgets what the entries after `last` added, as they are taken back.
    fn forget_after(&mut self, last: u64) {
        self.instances.retain(|_, (id, ..)| *id <= last);
        self.removed.retain(|_, each| {
            each.retain(|(id, ..)| *id <= last);
            !each.is_empty()
        });
        self.undone.retain(|(id, ..)| *id <= last);
        for ids in [
            &mut self.restarts,
            &mut self.sessions,
            &mut self.chapters,
            &mut self.turns_broken,
            &mut self.gm_answers,
        ] {
            ids.retain(|id| *id <= last);
        }
        self.rules_ended.retain(|(id, _)| *id <= last);
        self.acted.retain(|(id, _)| *id <= last);
        for of in self.changes.values_mut() {
            for ids in of.values_mut() {
                ids.retain(|id| *id <= last);
            }
        }
    }
}

impl Entries {
    /// A Timeline held whole, as a world just made holds it.
    pub fn new(held: Vec<Entry>) -> Self {
        let mut index = Index::default();
        for e in &held {
            index.note(e);
        }
        Entries {
            held,
            before: 0,
            index,
        }
    }

    /// A world's Timeline as it opens: `before` entries left where they are
    /// stored, then `held`, with the index of them all.
    pub fn opened(before: usize, held: Vec<Entry>, index: Index) -> Self {
        Entries {
            held,
            before,
            index,
        }
    }

    /// How many entries there are, held or not.
    pub fn len(&self) -> usize {
        self.before + self.held.len()
    }

    /// The newest entry.
    pub fn last(&self) -> Option<&Entry> {
        self.held.last()
    }

    /// The id the next entry takes.
    pub fn next_id(&self) -> u64 {
        self.last().map_or(1, |e| e.id + 1)
    }

    /// The entries held: the newest, and every one recorded since the
    /// world was opened.
    pub fn held(&self) -> &[Entry] {
        &self.held
    }

    /// Whether every entry is held.
    pub fn whole(&self) -> bool {
        self.before == 0
    }

    /// The entries from the `at`th on, counting from 0, which were added
    /// since the Timeline was `at` long, so are held.
    pub fn since(&self, at: usize) -> &[Entry] {
        self.held
            .get(at.saturating_sub(self.before)..)
            .unwrap_or_default()
    }

    pub fn push(&mut self, e: Entry) {
        self.index.note(&e);
        self.held.push(e);
    }

    pub fn extend(&mut self, entries: impl IntoIterator<Item = Entry>) {
        for e in entries {
            self.push(e);
        }
    }

    /// Takes back the entries after the first `len`, which were added since
    /// it was `len` long, so are held, and never stored.
    pub fn truncate(&mut self, len: usize) {
        let keep = len.saturating_sub(self.before);
        if keep >= self.held.len() {
            return;
        }
        let last = match keep.checked_sub(1) {
            Some(at) => self.held[at].id,
            None => self.held[0].id - 1,
        };
        self.held.truncate(keep);
        self.index.forget_after(last);
    }

    /// The first entry held, or the next if none is.
    fn first_held(&self) -> u64 {
        self.held.first().map_or_else(|| self.next_id(), |e| e.id)
    }

    /// Entry `id`, held or read.
    pub fn get<'a>(
        &'a self,
        id: u64,
        stored: &dyn Storage,
    ) -> Result<Option<Cow<'a, Entry>>, StorageError> {
        if id >= self.first_held() {
            let at = self.held.binary_search_by_key(&id, |e| e.id).ok();
            return Ok(at.map(|at| Cow::Borrowed(&self.held[at])));
        }
        if self.whole() || id == 0 {
            return Ok(None);
        }
        Ok(stored.entries(id, id)?.into_iter().next().map(Cow::Owned))
    }

    /// The entries from `from` to `to`, both included, oldest first,
    /// borrowed where they are held.
    pub fn between<'a>(
        &'a self,
        from: u64,
        to: u64,
        stored: &dyn Storage,
    ) -> Result<Cow<'a, [Entry]>, StorageError> {
        let first = self.first_held();
        let start = self.held.partition_point(|e| e.id < from);
        let end = self.held.partition_point(|e| e.id <= to);
        let held = self.held.get(start..end).unwrap_or_default();
        if from >= first || self.whole() || to < from {
            return Ok(Cow::Borrowed(held));
        }
        let mut read = stored.entries(from, to.min(first - 1))?;
        read.extend_from_slice(held);
        Ok(Cow::Owned(read))
    }

    /// The entries after entry `after`, oldest first. `0` gives them all.
    pub fn after<'a>(
        &'a self,
        after: u64,
        stored: &dyn Storage,
    ) -> Result<Cow<'a, [Entry]>, StorageError> {
        self.between(after.saturating_add(1), u64::MAX, stored)
    }

    /// The entries before entry `before`, newest first, read a page at a
    /// time once those held run out.
    pub fn back_from<'a>(&'a self, before: u64, stored: &'a dyn Storage) -> Back<'a> {
        let end = self.held.partition_point(|e| e.id < before);
        let first = self.first_held();
        Back {
            held: self.held[..end].iter().rev(),
            stored,
            next: if self.whole() { 1 } else { before.min(first) },
            page: Vec::new(),
        }
    }

    /// Every entry, newest first, read a page at a time once those held
    /// run out.
    pub fn back<'a>(&'a self, stored: &'a dyn Storage) -> Back<'a> {
        self.back_from(u64::MAX, stored)
    }

    /// The entries after entry `after`, oldest first, read a page at a
    /// time until those held are reached.
    pub fn on_from<'a>(&'a self, after: u64, stored: &'a dyn Storage) -> On<'a> {
        let first = self.first_held();
        let start = self.held.partition_point(|e| e.id <= after);
        On {
            stored,
            next: if self.whole() {
                first
            } else {
                after.saturating_add(1)
            },
            first,
            page: std::collections::VecDeque::new(),
            held: self.held[start..].iter(),
        }
    }

    /// The entity an instance is on, and its status, if `id` is one.
    pub fn instance_of(&self, id: EntityId) -> Option<(EntityId, &str)> {
        self.index
            .instances
            .get(&id)
            .map(|(_, on, status)| (*on, status.as_str()))
    }

    /// The status instances on `on`.
    pub fn instances_on(&self, on: EntityId) -> Vec<EntityId> {
        self.index
            .instances
            .iter()
            .filter(|(_, (_, x, _))| *x == on)
            .map(|(id, _)| *id)
            .collect()
    }

    /// What held an entity as it was last removed, if it was removed and
    /// something held it.
    pub fn removed_from(&self, id: EntityId) -> Option<EntityId> {
        self.index
            .removed
            .get(&id)
            .and_then(|each| each.last())
            .and_then(|(_, held_by, _)| *held_by)
    }

    /// An entity's name as it was when it was last removed, if it was.
    pub fn removed_name(&self, id: EntityId) -> Option<&str> {
        self.index
            .removed
            .get(&id)
            .and_then(|each| each.last())
            .map(|(.., name)| name.as_str())
    }

    /// The entries undone, as ranges of their ids, first to last.
    pub fn undone(&self) -> Vec<(u64, u64)> {
        self.index
            .undone
            .iter()
            .map(|(_, first, last)| (*first, *last))
            .collect()
    }

    /// The entries of answers to the GM's own asks, oldest first.
    pub fn gm_answers(&self) -> &[u64] {
        &self.index.gm_answers
    }

    /// The last restart's entry.
    pub fn last_restart(&self) -> Option<u64> {
        self.index.restarts.last().copied()
    }

    /// The last session started's entry.
    pub fn last_session(&self) -> Option<u64> {
        self.index.sessions.last().copied()
    }

    /// The entries changing `attr` of `id`, oldest first.
    pub fn changes_of(&self, id: EntityId, attr: &str) -> &[u64] {
        self.index
            .changes
            .get(&id)
            .and_then(|of| of.get(attr))
            .map_or(&[], Vec::as_slice)
    }

    /// The entries changing any stored value of `id`, oldest first.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn changes_to(&self, id: EntityId) -> Vec<u64> {
        let mut ids: Vec<u64> = self
            .index
            .changes
            .get(&id)
            .into_iter()
            .flat_map(|of| of.values().flatten().copied())
            .collect();
        ids.sort_unstable();
        ids
    }

    /// The Game Time as entry `id` was made: what time last passed before
    /// it, or 0.
    pub fn time_at(&self, id: u64, stored: &dyn Storage) -> Result<u64, StorageError> {
        let end = self.held.partition_point(|e| e.id < id);
        let now = |e: &Entry| match &e.kind {
            EntryKind::TimePassed { now, .. } => Some(*now),
            _ => None,
        };
        if let Some(now) = self.held[..end].iter().rev().find_map(now) {
            return Ok(now);
        }
        if self.whole() {
            return Ok(0);
        }
        let before = id.min(self.first_held());
        let read = stored.entries_of(None, Some("time passed"), before, 1)?;
        Ok(read.first().and_then(now).unwrap_or(0))
    }

    /// Whether a player did something for `who` after entry `after`.
    pub fn acted_after(&self, who: EntityId, after: u64) -> bool {
        self.index
            .acted
            .iter()
            .rev()
            .take_while(|(id, _)| *id > after)
            .any(|(_, x)| *x == who)
    }

    /// The last chapter started's entry.
    pub fn last_chapter(&self) -> Option<u64> {
        self.index.chapters.last().copied()
    }

    /// What looking back for the turns the rules took reads, newest
    /// first: each undo, each turn the rules ended, and each entry which
    /// stops it, as no other entry changes what it finds (see `rules_did`).
    pub fn turn_marks(&self) -> Vec<(u64, TurnMark)> {
        let mut marks: Vec<(u64, TurnMark)> = self
            .index
            .undone
            .iter()
            .map(|(id, first, last)| (*id, TurnMark::Undone(*first, *last)))
            .chain(
                self.index
                    .rules_ended
                    .iter()
                    .map(|(id, who)| (*id, TurnMark::RulesEnded(*who))),
            )
            .chain(
                self.index
                    .turns_broken
                    .iter()
                    .map(|id| (*id, TurnMark::Stop)),
            )
            .collect();
        marks.sort_by_key(|(id, _)| std::cmp::Reverse(*id));
        marks
    }
}

/// An entry which looking back for the turns the rules took reads (see
/// `Entries::turn_marks`).
#[derive(Debug, Clone, Copy)]
pub enum TurnMark {
    /// An undo, of the entries from the first to the last.
    Undone(u64, u64),
    /// The rules ended the turn of this one.
    RulesEnded(EntityId),
    /// A turn ended otherwise, an Encounter finished, a restart or a
    /// chapter's start.
    Stop,
}

/// An entry given by `Back` or `On`: borrowed where it is held, and boxed
/// where it was read, so walking past many is cheap.
#[derive(Debug)]
pub enum EntryRef<'a> {
    Held(&'a Entry),
    Read(Box<Entry>),
}

impl std::ops::Deref for EntryRef<'_> {
    type Target = Entry;

    fn deref(&self) -> &Entry {
        match self {
            EntryRef::Held(e) => e,
            EntryRef::Read(e) => e,
        }
    }
}

impl EntryRef<'_> {
    pub fn into_owned(self) -> Entry {
        match self {
            EntryRef::Held(e) => e.clone(),
            EntryRef::Read(e) => *e,
        }
    }
}

/// Entries newest first (see `Entries::back_from`). A read which fails is
/// given once, and ends it.
pub struct Back<'a> {
    held: std::iter::Rev<std::slice::Iter<'a, Entry>>,
    stored: &'a dyn Storage,
    /// Entries before this are still to be read.
    next: u64,
    /// What was read and not yet given, oldest first.
    page: Vec<Entry>,
}

impl<'a> Iterator for Back<'a> {
    type Item = Result<EntryRef<'a>, StorageError>;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(e) = self.held.next() {
            return Some(Ok(EntryRef::Held(e)));
        }
        loop {
            if let Some(e) = self.page.pop() {
                return Some(Ok(EntryRef::Read(Box::new(e))));
            }
            if self.next <= 1 {
                return None;
            }
            let from = self.next.saturating_sub(PAGE as u64).max(1);
            match self.stored.entries(from, self.next - 1) {
                Ok(page) => {
                    self.page = page;
                    self.next = from;
                }
                Err(e) => {
                    self.next = 0;
                    return Some(Err(e));
                }
            }
        }
    }
}

/// Entries oldest first (see `Entries::on_from`). A read which fails is
/// given once, and ends it.
pub struct On<'a> {
    stored: &'a dyn Storage,
    /// The next entry to read, until `first`, the first held.
    next: u64,
    first: u64,
    page: std::collections::VecDeque<Entry>,
    held: std::slice::Iter<'a, Entry>,
}

impl<'a> Iterator for On<'a> {
    type Item = Result<EntryRef<'a>, StorageError>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(e) = self.page.pop_front() {
                return Some(Ok(EntryRef::Read(Box::new(e))));
            }
            if self.next >= self.first {
                return self.held.next().map(|e| Ok(EntryRef::Held(e)));
            }
            let to = self
                .next
                .saturating_add(PAGE as u64 - 1)
                .min(self.first - 1);
            match self.stored.entries(self.next, to) {
                Ok(page) => {
                    self.page = page.into();
                    self.next = to + 1;
                }
                Err(e) => {
                    self.next = self.first;
                    return Some(Err(e));
                }
            }
        }
    }
}
