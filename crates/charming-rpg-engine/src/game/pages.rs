//! Each seat's page kept, with what it read, and built again only once
//! something it read has changed (see Pages kept in docs/engine/ticks.md, and `reads`).

use std::any::Any;
use std::collections::BTreeMap;
use std::sync::Arc;

use charming_rpg_dsl::model::GameDefinition;

use crate::reads::{self, Reads, part};
use crate::storage::Storage;
use crate::world::World;

use super::Game;

/// The most pages kept: beyond it, the one asked for longest ago goes.
const MOST: usize = 512;

/// The pages kept, and the world they were built from.
#[derive(Default)]
pub(crate) struct Pages {
    /// The definitions, Timeline and world the pages were built from.
    from: Option<From>,
    /// Each page, by what was asked for, e.g. `sheet "character" 3 ...`.
    kept: BTreeMap<String, KeptPage>,
    /// Counts each page asked for, so the oldest can go.
    asked: u64,
    /// How many were built and how many kept, for a measurement to say.
    pub(crate) counts: Counts,
    /// The same, by kind, since a server last took them (see
    /// `Game::take_page_counts`).
    since: BTreeMap<&'static str, Counts>,
}

/// How many pages were built, and how many were given as kept.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub built: u64,
    pub kept: u64,
}

struct From {
    game: Arc<GameDefinition>,
    timeline: usize,
    stopped: usize,
    world: World,
}

struct KeptPage {
    page: Box<dyn Any + Send>,
    reads: Reads,
    asked: u64,
}

impl<S: Storage> Game<S> {
    /// A page, kept from when it was last built if nothing it read has
    /// changed since; otherwise built by `build`, and kept. `key` says what
    /// was asked for, all of it, so two pages never share one; it is made
    /// only where pages are kept. `kind` says what sort of page it is, for
    /// counting: `sheet`, `form`, `turn forms`, `actions` or `map`.
    pub(crate) fn kept_page<T>(
        &self,
        kind: &'static str,
        key: impl FnOnce() -> String,
        build: impl Fn() -> T,
    ) -> T
    where
        T: Clone + PartialEq + std::fmt::Debug + Send + 'static,
    {
        // The browser's modules only ever build a draft's or a preview's
        // pages once, so they keep none, and leave the keeping out, within
        // their budget (see Module budget in docs/page/module.md)
        if cfg!(target_arch = "wasm32") {
            return build();
        }
        self.pages_up_to_date();
        let key = key();
        let found = {
            let mut pages = self.pages.borrow_mut();
            pages.asked += 1;
            let asked = pages.asked;
            match pages.kept.get_mut(&key) {
                Some(kept) => {
                    kept.asked = asked;
                    kept.page
                        .downcast_ref::<T>()
                        .cloned()
                        .map(|p| (p, kept.reads.clone()))
                }
                None => None,
            }
        };
        if let Some((page, read)) = found {
            reads::read_all(&read);
            {
                let mut pages = self.pages.borrow_mut();
                pages.counts.kept += 1;
                pages.since.entry(kind).or_default().kept += 1;
            }
            // A page kept must be the page built afresh: a debug build, which
            // every test is, builds it again to be sure
            #[cfg(debug_assertions)]
            {
                let (fresh, _) = reads::recording(&build);
                assert!(
                    fresh == page,
                    "the page {key} was kept, though it changed: it read {:?}\nkept: {page:?}\nafresh: {fresh:?}",
                    read.part_names()
                );
            }
            return page;
        }
        let (page, read) = reads::recording(build);
        let mut pages = self.pages.borrow_mut();
        pages.counts.built += 1;
        pages.since.entry(kind).or_default().built += 1;
        if pages.kept.len() >= MOST {
            let oldest = pages
                .kept
                .iter()
                .min_by_key(|(_, k)| k.asked)
                .map(|(key, _)| key.clone());
            if let Some(oldest) = oldest {
                pages.kept.remove(&oldest);
            }
        }
        let asked = pages.asked;
        let kept = KeptPage {
            page: Box::new(page.clone()),
            reads: read,
            asked,
        };
        pages.kept.insert(key, kept);
        page
    }

    /// Lets go of each page kept which read something changed since it was
    /// built, comparing the world with the one they were built from.
    fn pages_up_to_date(&self) {
        let game = &self.game;
        let timeline = self.timeline.quietly().len();
        let stopped = self.stopped_run.len();
        let mut pages = self.pages.borrow_mut();
        let same = pages.from.as_ref().is_some_and(|f| {
            Arc::ptr_eq(&f.game, game)
                && f.timeline == timeline
                && f.stopped == stopped
                && f.world.tick.quietly() == self.world.tick.quietly()
        });
        // The Timeline only grows, but a world can change without it: a
        // drawing on a map is table talk, recorded nowhere else, and a test
        // sets a world up. So the world is compared every time, as cheaply as
        // an entity no tick copied is the same one (see Pages kept in
        // docs/engine/ticks.md)
        let same = same && pages.from.as_ref().is_some_and(|f| f.world == self.world);
        if same {
            return;
        }
        let changed = match pages.from.as_ref() {
            Some(from) if Arc::ptr_eq(&from.game, game) && from.stopped == stopped => {
                let mut changed = self.world.changes(&from.world);
                if from.timeline != timeline {
                    changed.parts |= 1 << part::TIMELINE;
                }
                // What is seen is worked out from the rest
                if changed != Reads::default() {
                    changed.parts |= 1 << part::SIGHT;
                }
                Some(changed)
            }
            _ => None,
        };
        match changed {
            Some(changed) => {
                let world = &self.world;
                pages
                    .kept
                    .retain(|_, k| !k.reads.touched_in(&changed, world));
            }
            None => pages.kept.clear(),
        }
        pages.from = Some(From {
            game: Arc::clone(game),
            timeline,
            stopped,
            world: self.world.clone(),
        });
    }

    /// Lets go of every page kept, so each is built afresh when next asked
    /// for, as a test compares them.
    pub fn forget_pages(&self) {
        let mut pages = self.pages.borrow_mut();
        pages.kept.clear();
        pages.from = None;
    }

    /// How many pages were built and how many were given as kept, since
    /// this game was made.
    pub fn page_counts(&self) -> Counts {
        self.pages.borrow().counts
    }

    /// How many pages of each kind were built and how many were given as
    /// kept, since this was last asked, so a server counts each once (see
    /// Traces, logs and metrics in docs/server/api-server.md). In order of kind.
    pub fn take_page_counts(&self) -> Vec<(&'static str, Counts)> {
        std::mem::take(&mut self.pages.borrow_mut().since)
            .into_iter()
            .collect()
    }
}
