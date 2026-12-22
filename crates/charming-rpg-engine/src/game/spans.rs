//! Sizes and slots filled together: what a move into a container or slot
//! takes (see Sizes and Filling several slots in docs/dsl/containers.md).

use super::tick::TickRun;
use crate::eval::{Eval, EvalError};
use crate::words::possessive;
use crate::world::{EntityId, Spread, World};
use charming_rpg_dsl::model::GameDefinition;

impl TickRun<'_> {
    /// The other slots something put in `parent`'s `holder` fills.
    pub(super) fn spans_of(
        &self,
        entity: EntityId,
        parent: EntityId,
        holder: &str,
    ) -> Result<Vec<String>, EvalError> {
        Eval::new(self.game, &self.world).spans_for(parent, holder, entity)
    }

    /// Why a slot of `parent` is taken, by `by`: "already holds the Shield",
    /// or "is filled by the Greataxe, which is in `main_paw`".
    pub(super) fn taken_text(&self, parent: EntityId, slot: &str, by: EntityId) -> String {
        let name = self.name_of(by);
        if self.world.fills_besides(by, parent, slot) {
            let in_slot = self
                .world
                .entity(by)
                .and_then(|e| e.location.as_ref())
                .and_then(|l| l.holder())
                .unwrap_or_default();
            format!("is filled by {name}, which is in `{in_slot}`")
        } else {
            format!("already holds {name}")
        }
    }

    /// Why `entity` cannot go in a slot of `parent` which `there` takes.
    pub(super) fn slot_taken(&self, parent: EntityId, slot: &str, there: EntityId) -> String {
        let text = self.taken_text(parent, slot, there);
        if self.world.fills_besides(there, parent, slot) {
            format!("{} `{slot}` {text}", possessive(&self.name_of(parent)))
        } else {
            format!(
                "{} `{slot}` {text}, and holds only one thing",
                possessive(&self.name_of(parent))
            )
        }
    }

    /// Whether `entity` fits in `parent`'s container `holder`, by size
    /// against its `capacity`, unless it may be overfilled.
    pub(super) fn check_room(
        &self,
        entity: EntityId,
        parent: EntityId,
        holder: &str,
    ) -> Result<(), EvalError> {
        match self.no_room(entity, parent, holder)? {
            None => Ok(()),
            Some(why) => Err(why.into()),
        }
    }

    /// Why `entity` does not fit there, if it does not; an error if that
    /// cannot be worked out.
    pub(super) fn no_room(
        &self,
        entity: EntityId,
        parent: EntityId,
        holder: &str,
    ) -> Result<Option<String>, EvalError> {
        let game = self.game;
        let Some(container) = self
            .world
            .entity(parent)
            .and_then(|e| game.container_of(&e.entity_type, holder))
        else {
            return Ok(None);
        };
        let eval = Eval::new(game, &self.world);
        let Some(capacity) = eval.capacity_in(parent, holder)? else {
            return Ok(None);
        };
        if container.overfill {
            return Ok(None);
        }
        let mut used: u64 = 0;
        for e in self.world.held(parent, holder).filter(|e| e.id != entity) {
            used = used.saturating_add(eval.size_in(parent, holder, e.id)?);
        }
        let size = eval.size_in(parent, holder, entity)?;
        if used.saturating_add(size) <= capacity {
            return Ok(None);
        }
        Ok(Some(if container.size.is_none() {
            format!(
                "`{holder}` of {} holds at most {capacity}, and is full",
                self.name_of(parent)
            )
        } else {
            format!(
                "`{holder}` of {} holds at most {capacity}: it holds {used}, and {} takes {size} more",
                self.name_of(parent),
                self.name_of(entity)
            )
        }))
    }

    /// Writes down which other slots `entity` fills, now it is in `holder`
    /// of `parent`, or that it fills none.
    pub(super) fn record_spans(&mut self, entity: EntityId, to: Option<(EntityId, &str)>) {
        let also = to
            .map(|(parent, holder)| self.spans_of(entity, parent, holder))
            .transpose()
            .ok()
            .flatten()
            .filter(|a| !a.is_empty());
        match (to, also) {
            (Some((parent, holder)), Some(also)) => {
                let holder = holder.to_string();
                self.world.spans.insert(
                    entity,
                    Spread {
                        parent,
                        holder,
                        also,
                    },
                );
            }
            _ => {
                self.world.spans.remove(&entity);
            }
        }
    }
}

/// Writes down what everything which stands in a slot fills besides, for
/// what was put there as the world began and not moved.
pub(crate) fn settle_spans(game: &GameDefinition, world: &mut World) {
    let found: Vec<(EntityId, Spread)> = {
        let eval = Eval::new(game, world);
        world
            .entities
            .iter()
            .filter(|e| !world.spans.contains_key(&e.id))
            .filter_map(|e| {
                let crate::world::Location::Held {
                    parent,
                    holder: Some(holder),
                } = e.location.as_ref()?
                else {
                    return None;
                };
                let also = eval.spans_for(*parent, holder, e.id).ok()?;
                (!also.is_empty()).then(|| {
                    (
                        e.id,
                        Spread {
                            parent: *parent,
                            holder: holder.clone(),
                            also,
                        },
                    )
                })
            })
            .collect()
    };
    world.spans.extend(found);
}

/// How full a container is, for a client to show "7 of 6".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fullness {
    pub used: u64,
    pub capacity: u64,
}

impl<S: crate::storage::Storage> super::Game<S> {
    /// How full `parent`'s container `holder` is, if it has a `capacity`.
    pub fn fullness(&self, parent: EntityId, holder: &str) -> Option<Fullness> {
        let eval = self.eval();
        let capacity = eval.capacity_in(parent, holder).ok()??;
        let used = eval.used_in(parent, holder).ok()?;
        Some(Fullness { used, capacity })
    }

    /// How much of its container's capacity `item` takes, where the
    /// container counts by `size`.
    pub fn size_held(&self, item: EntityId) -> Option<u64> {
        let location = self.world().entity(item)?.location.as_ref()?;
        let (parent, holder) = (location.parent(), location.holder()?);
        let parent_type = &self.world().entity(parent)?.entity_type;
        self.definition()
            .container_of(parent_type, holder)?
            .size
            .as_ref()?;
        self.eval().size_in(parent, holder, item).ok()
    }
}

impl<S: crate::storage::Storage> super::Game<S> {
    /// The labels of the other slots `item` fills besides the one it is in,
    /// in the order its slot named them.
    pub fn also_filled(&self, item: EntityId) -> Vec<String> {
        let mut all = self.eval().fills_of(item);
        if !all.is_empty() {
            all.remove(0);
        }
        all
    }
}
