//! Pictures shown to players, and portraits (see Assets in a
//! world in docs/server/api-server.md). The engine knows a picture by the number of the
//! world's asset alone; its file, label and the rest are the server's.

use crate::actor::Actor;
use std::collections::BTreeSet;

use super::tick::TickRun;
use super::{Game, GameError, Outcome};
use crate::eval::EvalError;
use crate::timeline::EntryKind;
use crate::view::Viewer;
use crate::world::{Edit, EntityId, Portrait, Showing, ShownTo};

impl TickRun<'_> {
    /// Shows a picture, hides it, or sets a portrait.
    pub(super) fn apply_picture_edit(&mut self, edit: Edit, cause: u64) -> Result<(), EvalError> {
        // Who made the edit, as its own entry says: a player sets their own
        // character's portrait
        let actor = self
            .written
            .entries
            .iter()
            .find(|e| e.id == cause)
            .map_or(Actor::Gm, |e| Actor::Recorded(e.actor.clone()));
        match edit {
            Edit::Show { asset, label, to } => {
                let to = match to {
                    None => ShownTo::Everyone,
                    Some(seats) => {
                        let all = self.world.seats();
                        if let Some(not) = seats.iter().find(|s| !all.contains(s)) {
                            let name = self.name_of(*not);
                            return Err(format!(
                                "{name} is not a seat, so has no player to show it to"
                            )
                            .into());
                        }
                        if seats.is_empty() {
                            return Err("say who to show it to, or everyone".into());
                        }
                        // Shown to some already, it is shown to these too
                        let mut to: BTreeSet<EntityId> = match self.world.shown.get(&asset) {
                            Some(Showing {
                                to: ShownTo::Seats(had),
                                ..
                            }) => had.clone(),
                            _ => BTreeSet::new(),
                        };
                        to.extend(seats);
                        if self
                            .world
                            .shown
                            .get(&asset)
                            .is_some_and(|s| s.to == ShownTo::Everyone)
                        {
                            ShownTo::Everyone
                        } else {
                            ShownTo::Seats(to)
                        }
                    }
                };
                self.world.shown.insert(
                    asset,
                    Showing {
                        label: label.clone(),
                        to: to.clone(),
                        at: cause,
                    },
                );
                self.push(
                    &Actor::Gm,
                    Some(cause),
                    None,
                    EntryKind::Shown { asset, label, to },
                );
                Ok(())
            }
            Edit::Hide { asset, from } => {
                let Some(showing) = self.world.shown.get(&asset).cloned() else {
                    return Err("that picture is not shown to anyone".into());
                };
                match (&from, &showing.to) {
                    (None, _) => {
                        self.world.shown.remove(&asset);
                    }
                    (Some(seats), ShownTo::Seats(had)) => {
                        let left: BTreeSet<EntityId> =
                            had.iter().filter(|s| !seats.contains(s)).copied().collect();
                        if left.is_empty() {
                            self.world.shown.remove(&asset);
                        } else if let Some(s) = self.world.shown.get_mut(&asset) {
                            s.to = ShownTo::Seats(left);
                        }
                    }
                    (Some(seats), ShownTo::Everyone) => {
                        // Everyone but these
                        let left: BTreeSet<EntityId> = self
                            .world
                            .seats()
                            .into_iter()
                            .filter(|s| !seats.contains(s))
                            .collect();
                        if left.is_empty() {
                            self.world.shown.remove(&asset);
                        } else if let Some(s) = self.world.shown.get_mut(&asset) {
                            s.to = ShownTo::Seats(left);
                        }
                    }
                }
                let label = showing.label;
                self.push(
                    &Actor::Gm,
                    Some(cause),
                    None,
                    EntryKind::Hidden { asset, label, from },
                );
                Ok(())
            }
            Edit::Portrait {
                entity,
                asset,
                label,
            } => {
                if self.world.entity(entity).is_none() {
                    return Err(format!("there is no entity {}", entity.0).into());
                }
                match asset {
                    Some(asset) => {
                        self.world.portraits.insert(
                            entity,
                            Portrait {
                                asset,
                                label: label.clone(),
                            },
                        );
                    }
                    None => {
                        if self.world.portraits.remove(&entity).is_none() {
                            let name = self.name_of(entity);
                            return Err(format!("{name} has no portrait").into());
                        }
                    }
                }
                self.push(
                    &actor,
                    Some(cause),
                    Some(entity),
                    EntryKind::PortraitSet { asset, label },
                );
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

impl<S: crate::storage::Storage> Game<S> {
    /// The seat a viewer plays from: the one playing their character, or
    /// their character, if it is a seat.
    pub fn seat_of(&self, viewer: Viewer) -> Option<EntityId> {
        let character = viewer.character?;
        let seats = self.world.seats();
        self.world
            .seat_playing(character)
            .or_else(|| seats.contains(&character).then_some(character))
    }

    /// The pictures shown to `viewer`, the newest first: every one shown, to
    /// the GM.
    pub fn shown_to(&self, viewer: Viewer) -> Vec<(u64, &Showing)> {
        let seat = self.seat_of(viewer);
        let mut shown: Vec<(u64, &Showing)> = self
            .world
            .shown
            .iter()
            .filter(|(_, s)| viewer.gm || seat.is_some_and(|seat| s.to.includes(seat)))
            .map(|(asset, s)| (*asset, s))
            .collect();
        shown.sort_by(|a, b| b.1.at.cmp(&a.1.at).then(a.0.cmp(&b.0)));
        shown
    }

    /// An entity's portrait, as the number of the world's asset, if it has
    /// one and `viewer` may see it: what the fog hides, or what they are
    /// told of only as "Something", has none for them.
    pub fn portrait_of(&self, entity: EntityId, viewer: Viewer) -> Option<u64> {
        let portrait = self.world.portraits.get(&entity)?;
        (viewer.gm || self.can_see(entity, viewer)).then_some(portrait.asset)
    }

    /// Every portrait `viewer` may see, by entity.
    pub fn portraits_seen(&self, viewer: Viewer) -> Vec<(EntityId, u64)> {
        self.world
            .portraits
            .keys()
            .filter_map(|e| Some((*e, self.portrait_of(*e, viewer)?)))
            .collect()
    }

    /// Whether `viewer` may have a world's asset's file by what the world
    /// shows them: shown to them, or the portrait of something they see.
    /// What they added themselves, and a layer's picture, the server knows.
    pub fn may_have_asset(&self, asset: u64, viewer: Viewer) -> bool {
        viewer.gm
            || self.shown_to(viewer).iter().any(|(a, _)| *a == asset)
            || self
                .world
                .portraits
                .iter()
                .any(|(e, p)| p.asset == asset && self.can_see(*e, viewer))
    }

    /// Sets an entity's portrait, as the GM, or as the player of that
    /// entity (see Assets in a world in docs/server/api-server.md). It is an edit, on the Timeline
    /// with who set it. `label` is the asset's, as the server keeps it.
    pub fn set_portrait(
        &mut self,
        entity: EntityId,
        asset: Option<u64>,
        label: String,
        viewer: Viewer,
    ) -> Result<Outcome, GameError> {
        let gm = viewer.gm || viewer.editing;
        if !gm && (viewer.watching || viewer.character != Some(entity)) {
            return Ok(Outcome::Rejected {
                reason: "Only its player and the GM can choose its portrait.".into(),
            });
        }
        let by = (!gm).then_some(entity);
        self.edit_as(
            Edit::Portrait {
                entity,
                asset,
                label,
            },
            by,
        )
    }
}
