//! What a page read of a world, so it is built again only once something it
//! read has changed (see Pages kept in docs/engine/ticks.md).
//!
//! While a page is built, everything it reads of the world is noted in a
//! frame: each entity by its id, what is in each entity, and each other part
//! of the world as a whole, such as the turn order or the statuses'
//! instances. Nothing can read the world without being noted: the entities
//! are reached only through `World`'s own methods, and every other part
//! which changes as a fight goes on is `Kept`, which notes each read. The
//! rest of the world is compared as a whole, and a change to it builds every
//! page again.
//!
//! A tick is then compared with the world the pages were built from, and a
//! page is built again only if something it read changed. In a debug build,
//! each page kept is built again anyway and compared, so a test which reads
//! a page after a change would fail if one were missed.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::world::EntityId;

/// The parts of a world which are read and compared as a whole.
pub mod part {
    pub const TICK: u8 = 0;
    pub const RNG: u8 = 1;
    pub const BECOMES: u8 = 2;
    pub const NOW: u8 = 3;
    pub const REQUEST: u8 = 4;
    pub const QUEUE: u8 = 5;
    pub const TURNS: u8 = 6;
    pub const NEXT_ENTITY: u8 = 7;
    pub const INSTANCES: u8 = 8;
    pub const ORIGINS: u8 = 9;
    pub const ABILITIES: u8 = 10;
    pub const TIMELINE: u8 = 11;
    /// What is seen, which is worked out from all the rest.
    pub const SIGHT: u8 = 12;
    /// Every entity, as when they are all walked over.
    pub const ENTITIES: u8 = 13;
    /// Which entity has which key.
    pub const KEYS: u8 = 14;
    /// Everything else: the definitions, and each part of the world not
    /// named here.
    pub const REST: u8 = 15;

    /// The names of the parts, for a test or a measurement to say.
    pub const NAMES: [&str; 16] = [
        "tick",
        "rng",
        "becomes",
        "now",
        "request",
        "queue",
        "turns",
        "next_entity",
        "instances",
        "origins",
        "abilities",
        "timeline",
        "sight",
        "entities",
        "keys",
        "rest",
    ];
}

/// A set of entity ids, as bits for the ids a world gives, which are small
/// and counted up from 1, and in a set for any other.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ids {
    bits: Vec<u64>,
    high: BTreeSet<EntityId>,
}

/// Ids up to this are kept as bits: a world which makes a million entities
/// has its later ones in the set.
const BITS: u64 = 1 << 20;

impl Ids {
    pub fn insert(&mut self, id: EntityId) {
        if id.0 < BITS {
            let (word, bit) = (usize::try_from(id.0 / 64).unwrap_or(0), id.0 % 64);
            if self.bits.len() <= word {
                self.bits.resize(word + 1, 0);
            }
            self.bits[word] |= 1 << bit;
        } else {
            self.high.insert(id);
        }
    }

    pub fn contains(&self, id: EntityId) -> bool {
        if id.0 < BITS {
            let (word, bit) = (usize::try_from(id.0 / 64).unwrap_or(0), id.0 % 64);
            self.bits.get(word).is_some_and(|w| w & (1 << bit) != 0)
        } else {
            self.high.contains(&id)
        }
    }

    pub fn is_empty(&self) -> bool {
        self.bits.iter().all(|w| *w == 0) && self.high.is_empty()
    }

    pub fn extend(&mut self, other: &Ids) {
        if self.bits.len() < other.bits.len() {
            self.bits.resize(other.bits.len(), 0);
        }
        for (w, o) in self.bits.iter_mut().zip(&other.bits) {
            *w |= o;
        }
        self.high.extend(other.high.iter().copied());
    }

    pub fn meets(&self, other: &Ids) -> bool {
        self.bits.iter().zip(&other.bits).any(|(a, b)| a & b != 0)
            || self.high.iter().any(|id| other.high.contains(id))
    }

    /// How many there are, for a measurement to say.
    pub fn len(&self) -> usize {
        let bits: u32 = self.bits.iter().map(|w| w.count_ones()).sum();
        usize::try_from(bits).unwrap_or(usize::MAX) + self.high.len()
    }
}

/// A question a page asked of a part of the world, with its answer, so a
/// change to that part touches the page only if the answer changes, e.g.
/// whether it is someone's turn, of the whole turn order.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Asked {
    /// Whether an entity takes part in the order of turns.
    InEncounter(EntityId, bool),
    /// Whether it is an entity's own turn.
    HasTurn(EntityId, bool),
}

impl Asked {
    /// Whether the answer is the same in `world`.
    pub fn holds(&self, world: &crate::world::World) -> bool {
        match self {
            Asked::InEncounter(id, was) => world.in_encounter(*id) == *was,
            Asked::HasTurn(id, was) => world.has_turn(*id) == *was,
        }
    }
}

/// What a page read, or what a change changed: the same three things, and
/// for a page, the questions it asked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reads {
    /// The parts, a bit for each in `part`.
    pub parts: u32,
    /// Each entity read, or changed.
    pub entities: Ids,
    /// Each entity whose contents were walked over, or into or out of which
    /// something went, or where something in it changed.
    pub contents: Ids,
    /// The questions a page asked, and their answers.
    pub asked: BTreeSet<Asked>,
}

impl Reads {
    pub fn has(&self, part: u8) -> bool {
        self.parts & (1 << part) != 0
    }

    pub fn add(&mut self, other: &Reads) {
        self.parts |= other.parts;
        self.entities.extend(&other.entities);
        self.contents.extend(&other.contents);
        self.asked.extend(other.asked.iter().cloned());
    }

    /// Whether a page which read `self` may be different in `world`, after
    /// `changed`.
    pub fn touched_in(&self, changed: &Reads, world: &crate::world::World) -> bool {
        self.touched_by(changed) || self.asked.iter().any(|a| !a.holds(world))
    }

    /// Whether a page which read `self` may be different after `changed`,
    /// but for its questions.
    pub fn touched_by(&self, changed: &Reads) -> bool {
        if changed.has(part::REST) || self.parts & changed.parts != 0 {
            return true;
        }
        let any_entity = !changed.entities.is_empty();
        (self.has(part::ENTITIES) && any_entity)
            || self.entities.meets(&changed.entities)
            || self.contents.meets(&changed.contents)
    }

    /// The parts by name, for a test or a measurement to say.
    pub fn part_names(&self) -> Vec<&'static str> {
        (0..16u8)
            .filter(|p| self.has(*p))
            .map(|p| part::NAMES[usize::from(p)])
            .collect()
    }
}

thread_local! {
    /// The frames of the pages being built, innermost last.
    static FRAMES: RefCell<Vec<Reads>> = const { RefCell::new(Vec::new()) };
    /// Whether a page is being built, so a read outside one costs a check.
    static ON: Cell<bool> = const { Cell::new(false) };
}

fn note(f: impl FnOnce(&mut Reads)) {
    // Nothing is noted in the browser's modules, which keep no pages (see
    // `Game::kept_page`)
    if cfg!(target_arch = "wasm32") {
        return;
    }
    if ON.get() {
        FRAMES.with_borrow_mut(|frames| {
            if let Some(top) = frames.last_mut() {
                f(top);
            }
        });
    }
}

/// Notes a part of the world read as a whole.
#[inline]
pub fn read_part(part: u8) {
    if cfg!(target_arch = "wasm32") {
        return;
    }
    if ON.get() {
        note(|r| r.parts |= 1 << part);
    }
}

/// Notes an entity read.
#[inline]
pub fn read_entity(id: EntityId) {
    if cfg!(target_arch = "wasm32") {
        return;
    }
    if ON.get() {
        note(|r| r.entities.insert(id));
    }
}

/// Notes the contents of an entity walked over.
#[inline]
pub fn read_contents(parent: EntityId) {
    if cfg!(target_arch = "wasm32") {
        return;
    }
    if ON.get() {
        note(|r| r.contents.insert(parent));
    }
}

/// Notes a question asked, with its answer.
pub fn read_asked(asked: Asked) {
    if cfg!(target_arch = "wasm32") {
        return;
    }
    if ON.get() {
        note(|r| {
            r.asked.insert(asked);
        });
    }
}

/// Notes what a kept page read, in the page being built with it, if any.
pub fn read_all(reads: &Reads) {
    note(|r| r.add(reads));
}

/// Notes what `f` reads, and gives it with what `f` gave. What it read is
/// noted in any frame around it too.
pub fn recording<T>(f: impl FnOnce() -> T) -> (T, Reads) {
    /// Takes the frame off however `f` ends, so a panic leaves none behind.
    struct Frame;
    impl Drop for Frame {
        fn drop(&mut self) {
            FRAMES.with_borrow_mut(|frames| {
                frames.pop();
                ON.set(!frames.is_empty());
            });
        }
    }
    FRAMES.with_borrow_mut(|frames| frames.push(Reads::default()));
    ON.set(true);
    let frame = Frame;
    let out = f();
    let reads = FRAMES.with_borrow_mut(|frames| frames.last_mut().map(std::mem::take));
    drop(frame);
    let reads = reads.unwrap_or_default();
    read_all(&reads);
    (out, reads)
}

/// A part of the world which notes each read of it while a page is built
/// (see `part`). It reads and writes as what it holds.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Kept<T, const P: u8>(T);

impl<T, const P: u8> Kept<T, P> {
    pub const fn new(value: T) -> Self {
        Kept(value)
    }

    /// What it holds, not noted: only for what is not part of what a page
    /// shows, such as the stamp a cache is kept by, which a test of every
    /// page kept would find wrong.
    pub fn quietly(&self) -> &T {
        &self.0
    }

    pub fn into_inner(self) -> T {
        read_part(P);
        self.0
    }
}

impl<T, const P: u8> From<T> for Kept<T, P> {
    fn from(value: T) -> Self {
        Kept(value)
    }
}

impl<T, const P: u8> std::ops::Deref for Kept<T, P> {
    type Target = T;

    #[inline]
    fn deref(&self) -> &T {
        read_part(P);
        &self.0
    }
}

impl<T, const P: u8> std::ops::DerefMut for Kept<T, P> {
    #[inline]
    fn deref_mut(&mut self) -> &mut T {
        read_part(P);
        &mut self.0
    }
}

impl<T: PartialEq, const P: u8> PartialEq<T> for Kept<T, P> {
    fn eq(&self, other: &T) -> bool {
        **self == *other
    }
}

impl<T: PartialOrd, const P: u8> PartialOrd<T> for Kept<T, P> {
    fn partial_cmp(&self, other: &T) -> Option<std::cmp::Ordering> {
        (**self).partial_cmp(other)
    }
}

impl<const P: u8> PartialEq<Kept<u64, P>> for u64 {
    fn eq(&self, other: &Kept<u64, P>) -> bool {
        *self == **other
    }
}

impl<const P: u8> PartialOrd<Kept<u64, P>> for u64 {
    fn partial_cmp(&self, other: &Kept<u64, P>) -> Option<std::cmp::Ordering> {
        self.partial_cmp(&**other)
    }
}

impl<T: std::ops::Add<Output = T> + Copy, const P: u8> std::ops::Add<T> for Kept<T, P> {
    type Output = T;

    fn add(self, other: T) -> T {
        *self + other
    }
}

impl<T: std::ops::Sub<Output = T> + Copy, const P: u8> std::ops::Sub<T> for Kept<T, P> {
    type Output = T;

    fn sub(self, other: T) -> T {
        *self - other
    }
}

impl<T: std::ops::Sub<Output = T> + Copy, const P: u8> std::ops::Sub<Kept<T, P>> for Kept<T, P> {
    type Output = T;

    fn sub(self, other: Kept<T, P>) -> T {
        *self - *other
    }
}

impl<const P: u8> From<Kept<u64, P>> for u64 {
    fn from(kept: Kept<u64, P>) -> u64 {
        *kept
    }
}

impl<T: std::ops::AddAssign, const P: u8> std::ops::AddAssign<T> for Kept<T, P> {
    fn add_assign(&mut self, other: T) {
        **self += other;
    }
}

impl<T: std::fmt::Display, const P: u8> std::fmt::Display for Kept<T, P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        (**self).fmt(f)
    }
}

// What a world keeps a list of, read through as the list is: one impl for
// each, as one for any `T` which `&T` reads through sends an older compiler's
// trait solver round in circles (Rust 1.96, the image's)
impl<'a, X, const P: u8> IntoIterator for &'a Kept<Vec<X>, P> {
    type Item = &'a X;
    type IntoIter = std::slice::Iter<'a, X>;

    fn into_iter(self) -> Self::IntoIter {
        read_part(P);
        self.0.iter()
    }
}

impl<'a, X, const P: u8> IntoIterator for &'a mut Kept<Vec<X>, P> {
    type Item = &'a mut X;
    type IntoIter = std::slice::IterMut<'a, X>;

    fn into_iter(self) -> Self::IntoIter {
        read_part(P);
        self.0.iter_mut()
    }
}

impl<'a, K, V, const P: u8> IntoIterator for &'a Kept<std::collections::BTreeMap<K, V>, P> {
    type Item = (&'a K, &'a V);
    type IntoIter = std::collections::btree_map::Iter<'a, K, V>;

    fn into_iter(self) -> Self::IntoIter {
        read_part(P);
        self.0.iter()
    }
}

impl<'a, K, V, const P: u8> IntoIterator for &'a mut Kept<std::collections::BTreeMap<K, V>, P> {
    type Item = (&'a K, &'a mut V);
    type IntoIter = std::collections::btree_map::IterMut<'a, K, V>;

    fn into_iter(self) -> Self::IntoIter {
        read_part(P);
        self.0.iter_mut()
    }
}

impl<'a, X, const P: u8> IntoIterator for &'a Kept<Option<X>, P> {
    type Item = &'a X;
    type IntoIter = std::option::Iter<'a, X>;

    fn into_iter(self) -> Self::IntoIter {
        read_part(P);
        self.0.iter()
    }
}

impl<A, T: FromIterator<A>, const P: u8> FromIterator<A> for Kept<T, P> {
    fn from_iter<I: IntoIterator<Item = A>>(iter: I) -> Self {
        Kept(iter.into_iter().collect())
    }
}

/// For `skip_serializing_if`: a kept option which is none.
pub fn is_none<T, const P: u8>(kept: &Kept<Option<T>, P>) -> bool {
    kept.0.is_none()
}

/// For `skip_serializing_if`: a kept list or map which is empty.
pub fn is_empty<T, const P: u8>(kept: &Kept<T, P>) -> bool
where
    for<'a> &'a T: IntoIterator,
{
    (&kept.0).into_iter().next().is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_are_noted_in_every_frame_around_them() {
        let kept: Kept<u64, { part::TICK }> = Kept::new(3);
        let ((n, inner), outer) = recording(|| {
            read_entity(EntityId(5));
            recording(|| {
                read_entity(EntityId(1 << 30));
                *kept
            })
        });
        assert_eq!(n, 3);
        assert!(inner.has(part::TICK) && inner.entities.contains(EntityId(1 << 30)));
        assert!(!inner.entities.contains(EntityId(5)));
        assert!(outer.has(part::TICK));
        assert!(outer.entities.contains(EntityId(5)) && outer.entities.contains(EntityId(1 << 30)));
        // Nothing is noted outside a page
        let (_, after) = recording(|| ());
        assert_eq!(after, Reads::default());
        assert!(!ON.get());
    }

    #[test]
    fn a_page_is_touched_only_by_what_it_read() {
        let mut read = Reads::default();
        read.entities.insert(EntityId(2));
        read.contents.insert(EntityId(7));
        read.parts |= 1 << part::TURNS;
        let touched = |read: &Reads, f: &dyn Fn(&mut Reads)| {
            let mut c = Reads::default();
            f(&mut c);
            read.touched_by(&c)
        };
        let changed = |f: &dyn Fn(&mut Reads)| touched(&read, f);
        assert!(!changed(&|_| {}));
        assert!(changed(&|c| c.entities.insert(EntityId(2))));
        assert!(!changed(&|c| c.entities.insert(EntityId(3))));
        assert!(changed(&|c| c.contents.insert(EntityId(7))));
        assert!(changed(&|c| c.parts |= 1 << part::TURNS));
        assert!(!changed(&|c| c.parts |= 1 << part::RNG));
        assert!(changed(&|c| c.parts |= 1 << part::REST));
        read.parts |= 1 << part::ENTITIES;
        assert!(touched(&read, &|c| c.entities.insert(EntityId(3))));
    }
}
