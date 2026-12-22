//! A reading of a world as it is now: its definitions, the world, its
//! Timeline, and what is seen of it, borrowed from a `Game`, with nothing of
//! how the world is stored or what time it is. Sight, maps and Explain are
//! worked out on one, as are what they read: names, values and what each
//! viewer knows. `Game` gives one with `reading()`, and keeps a method of
//! its own for each of these which other code calls.

use std::cell::RefCell;

use charming_rpg_dsl::model::GameDefinition;

use crate::entries::Entries;
use crate::sight::SightCache;
use crate::storage::Storage;
use crate::timeline::Secrets;
use crate::world::{EntityId, World};

/// What names an entity which is gone, and whose name the Timeline did not
/// keep.
pub const GONE_NAME: &str = "something no longer here";

/// A world as it is now, to read.
#[derive(Clone, Copy)]
pub struct Reading<'a> {
    pub(crate) game: &'a GameDefinition,
    pub(crate) world: &'a World,
    /// Read through `Kept`, so a page which reads it is built again as it
    /// grows (see `reads`).
    pub(crate) timeline: &'a crate::reads::Kept<Entries, { crate::reads::part::TIMELINE }>,
    /// Where the world is stored, to read the entries it does not hold.
    pub(crate) stored: &'a dyn Storage,
    /// Lines of sight, worked out as they are asked for (see `sight`).
    pub(crate) sight: &'a RefCell<SightCache>,
    /// What only the GM may know was recorded, caught up as it is read.
    pub(crate) secrets: &'a RefCell<Secrets>,
}

impl<'a> Reading<'a> {
    /// An entity's name as the Timeline recorded it as it was removed, if
    /// it is gone, so what names it reads the same for ever.
    pub(crate) fn gone_name(&self, id: EntityId) -> Option<String> {
        if self.world.entity(id).is_some() {
            return None;
        }
        self.timeline.removed_name(id).map(str::to_string)
    }

    /// An entity's name, or its name as it was when removed, or, if it is
    /// gone and the Timeline kept nothing of it, `GONE_NAME`. `ERROR` is
    /// left for a name which failed to work out (see Names in ENGINE.md).
    pub(crate) fn name_or_gone(&self, id: EntityId) -> String {
        if let Some(name) = self.gone_name(id) {
            return name;
        }
        if self.world.entity(id).is_none() {
            return GONE_NAME.to_string();
        }
        crate::eval::Eval::new(self.game, self.world).name_or_error(id)
    }

    /// Lines of sight, which are worked out from the whole world, so a page
    /// which reads them is built again whenever anything changes (see
    /// `reads`).
    pub(crate) fn sight_cache(&self) -> &'a RefCell<SightCache> {
        crate::reads::read_part(crate::reads::part::SIGHT);
        self.sight
    }
}
