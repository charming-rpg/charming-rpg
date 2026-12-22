//! What definitions' `grant` blocks give as statuses: started on their
//! bearer while the grant holds, and ended as it stops (see What a
//! definition gives in docs/dsl/abilities.md). The abilities they give are granted as a
//! slot's are, in `abilities.rs`.

use crate::actor::Actor;
use charming_rpg_dsl::model::{GameDefinition, Given};
use serde::{Deserialize, Serialize};

use super::abilities::{grant_holds, granting_holders, nearest_holder};
use super::effects::Sharing;
use super::tick::{Halt, TickRun};
use super::{Game, GameError};
use crate::eval::{ABILITIES, Eval, EvalError, STATUSES_RUN, Scope};
use crate::storage::Storage;
use crate::timeline::{EntryKind, StatusEnd};
use crate::view::Viewer;
use crate::world::{EntityId, GrantGiven, Value, World};

/// A status a grant wants on its bearer now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Wanted {
    pub item: EntityId,
    pub grant: String,
    pub bearer: EntityId,
    pub status: String,
}

/// Every status a grant gives now, by item in entity order, then by grant
/// in the order written: each to the nearest holder up the item's chain
/// whose type the status applies to, while its `when` holds.
pub(crate) fn statuses_wanted(game: &GameDefinition, world: &World) -> Vec<Wanted> {
    let eval = Eval::new(game, world);
    let mut out = Vec::new();
    for item in world.things() {
        let Some(def) = item.definition.as_deref().and_then(|d| game.definition(d)) else {
            continue;
        };
        if !def
            .gives
            .iter()
            .any(|g| matches!(g.gives, Given::Status(_)))
        {
            continue;
        }
        let holders = granting_holders(game, world, &eval, item);
        if holders.is_empty() {
            continue;
        }
        for g in &def.gives {
            let Given::Status(status) = &g.gives else {
                continue;
            };
            let Some(applies) = game.status(status).map(|s| s.applies_to.as_str()) else {
                continue;
            };
            let Some(bearer) = nearest_holder(game, world, &holders, applies) else {
                continue;
            };
            if grant_holds(&eval, g, item.id, bearer) {
                out.push(Wanted {
                    item: item.id,
                    grant: g.name.clone(),
                    bearer,
                    status: status.clone(),
                });
            }
        }
    }
    out
}

impl TickRun<'_> {
    /// Gives and ends what grants give as statuses, at the end of each Pass
    /// and after a GM's edit, as abilities are granted. Each start and end
    /// is caused by what last changed the bearer. While a grant holds, what
    /// it gives stays: an instance which ended otherwise is given again,
    /// unless another grant's of the same status, or its group, is on the
    /// bearer in its place, so two grants cannot replace each other for
    /// ever.
    pub(super) fn check_status_grants(&mut self) -> Result<(), Halt> {
        if !STATUSES_RUN {
            return Ok(());
        }
        let game = self.game;
        let any = game
            .definitions
            .iter()
            .any(|d| d.gives.iter().any(|g| matches!(g.gives, Given::Status(_))));
        if !any && self.world.grant_given.is_empty() {
            return Ok(());
        }
        let wanted = statuses_wanted(game, &self.world);
        let mut ending = Vec::new();
        self.world.grant_given.retain(|g| {
            let stays = wanted
                .iter()
                .any(|w| w.item == g.item && w.grant == g.grant && w.bearer == g.bearer);
            if !stays {
                ending.extend(g.instance.map(|i| (i, g.bearer)));
            }
            stays
        });
        for (instance, bearer) in ending {
            if self.world.instances.iter().any(|i| i.id == instance) {
                let cause = self.cause_of(bearer);
                self.finish_instance(instance, StatusEnd::Ungiven, &Actor::Engine, cause)?;
            }
        }
        for w in wanted {
            let at = self
                .world
                .grant_given
                .iter()
                .position(|g| g.item == w.item && g.grant == w.grant && g.bearer == w.bearer);
            if let Some(at) = at {
                // Given, and still on, or replaced by what another grant
                // gives in its place: as it is (see What a definition gives
                // in docs/dsl/abilities.md).
                let alive = |i: &Option<EntityId>| {
                    i.is_some_and(|i| self.world.instances.iter().any(|x| x.id == i))
                };
                if alive(&self.world.grant_given[at].instance)
                    || self.granted_alike(&w.status, w.bearer)
                {
                    continue;
                }
            }
            let instance = self.give(&w)?;
            match at {
                Some(at) => self.world.grant_given[at].instance = instance,
                None => self.world.grant_given.push(GrantGiven {
                    item: w.item,
                    grant: w.grant,
                    bearer: w.bearer,
                    instance,
                }),
            }
        }
        self.mark_hidden_given();
        Ok(())
    }

    /// Keeps, on each item, the hidden grants which are given now: once
    /// given, its bearer's player is told of it, and stays told though it
    /// stops (see Hidden until it is given in docs/dsl/abilities.md).
    fn mark_hidden_given(&mut self) {
        let game = self.game;
        let mut given: Vec<(EntityId, String)> = Vec::new();
        for item in self.world.things() {
            let Some(def) = item.definition.as_deref().and_then(|d| game.definition(d)) else {
                continue;
            };
            for g in def.gives.iter().filter(|g| g.hidden) {
                let now =
                    match &g.gives {
                        Given::Status(_) => self.world.grant_given.iter().any(|x| {
                            x.item == item.id
                                && x.grant == g.name
                                && x.instance
                                    .is_some_and(|i| self.world.instances.iter().any(|y| y.id == i))
                        }),
                        Given::Ability(a) => {
                            ABILITIES
                                && self.world.abilities.iter().any(|k| {
                                    k.granted && k.source == Some(item.id) && k.ability == *a
                                })
                        }
                    };
                let known = self
                    .world
                    .grants_shown
                    .get(&item.id)
                    .is_some_and(|s| s.contains(&g.name));
                if now && !known {
                    given.push((item.id, g.name.clone()));
                }
            }
        }
        for (item, grant) in given {
            self.world
                .grants_shown
                .entry(item)
                .or_default()
                .insert(grant);
        }
    }

    /// The GM tells a hidden grant to its bearer's player before it is
    /// given (see Hidden until it is given in docs/dsl/abilities.md).
    pub(super) fn reveal_grant(
        &mut self,
        item: EntityId,
        grant: &str,
        cause: u64,
    ) -> Result<(), EvalError> {
        let game = self.game;
        let def = self
            .world
            .entity(item)
            .and_then(|e| e.definition.as_deref())
            .and_then(|d| game.definition(d));
        let Some(g) = def.and_then(|d| d.gives.iter().find(|g| g.name == grant)) else {
            return Err(format!("{} gives nothing called `{grant}`", self.name_of(item)).into());
        };
        if !g.hidden {
            return Err(
                format!("`{grant}` is not hidden, so its player knows of it already").into(),
            );
        }
        self.world
            .grants_shown
            .entry(item)
            .or_default()
            .insert(grant.to_string());
        let kind = EntryKind::GrantRevealed {
            grant: grant.to_string(),
        };
        self.push(&Actor::Gm, Some(cause), Some(item), kind);
        Ok(())
    }

    /// Starts what a grant wants, with its item as the source, and gives
    /// the instance it started, if it started one rather than landing on
    /// one already there.
    fn give(&mut self, w: &Wanted) -> Result<Option<EntityId>, Halt> {
        let game = self.game;
        let sharing = Sharing {
            lasts: None,
            source: Some(w.item),
            use_id: None,
            sustain: None,
            ends: Vec::new(),
            params: None,
        };
        let cause = self.cause_of(w.bearer);
        let span = self
            .world
            .entity(w.item)
            .and_then(|e| e.definition.as_deref())
            .and_then(|d| game.definition(d))
            .and_then(|d| d.gives.iter().find(|g| g.name == w.grant))
            .and_then(|g| g.span);
        let entry =
            self.begin_status(&w.status, w.bearer, &sharing, &Actor::Engine, cause, span)?;
        Ok(entry.and_then(|entry| {
            self.written
                .entries
                .iter()
                .rev()
                .find(|e| e.id == entry)
                .and_then(|e| match &e.kind {
                    EntryKind::StatusStarted { instance, .. } => Some(*instance),
                    _ => None,
                })
        }))
    }

    /// Whether the bearer has an instance another grant gave of this status,
    /// or of one in its group: what replaced, or was kept in place of, the
    /// one a grant gave. While it lasts, that grant's is not given again, so
    /// two grants cannot replace each other for ever; once it ends, it is.
    fn granted_alike(&self, status: &str, bearer: EntityId) -> bool {
        let game = self.game;
        let group = game.status(status).and_then(|s| s.group.as_ref());
        self.world.grant_given.iter().any(|g| {
            g.bearer == bearer
                && g.instance.is_some_and(|i| {
                    self.world.instances.iter().any(|x| {
                        x.id == i
                            && (x.status == status
                                || group.is_some()
                                    && game.status(&x.status).and_then(|s| s.group.as_ref())
                                        == group)
                    })
                })
        })
    }

    /// The grant which gives instance `id`, if one does: its item, and
    /// why it cannot be ended but by what gives it, e.g. "Everbright ward
    /// is given by Ring of the Everbright Warder, so it lasts while that
    /// gives it."
    pub(in crate::game) fn given_by(&self, id: EntityId) -> Option<String> {
        let given = self
            .world
            .grant_given
            .iter()
            .find(|g| g.instance == Some(id))?;
        // What an item carrying its status gives ends as the status does
        // (see Carried as an item in docs/dsl/statuses.md)
        if self.card_of(id).is_some() {
            return None;
        }
        let eval = Eval::new(self.game, &self.world);
        let status = self
            .world
            .instances
            .iter()
            .find(|i| i.id == id)
            .and_then(|i| self.game.status(&i.status))
            .map_or_else(String::new, |s| {
                eval.text(&s.label, &crate::eval::Scope::new())
                    .unwrap_or_else(|_| s.name.clone())
            });
        let item = eval.name_or_error(given.item);
        Some(format!(
            "{status} is given by {item}, so it lasts while that gives it."
        ))
    }

    /// The item which carries instance `id` as its status's `carried_by`,
    /// if one does: ending the status takes it away.
    pub(in crate::game) fn card_of(&self, id: EntityId) -> Option<EntityId> {
        let given = self
            .world
            .grant_given
            .iter()
            .find(|g| g.instance == Some(id))?;
        let status = self.world.instance(id)?.status.clone();
        let by = self.game.status(&status)?.carried_by.as_deref()?;
        let item = self.world.entity(given.item)?;
        (item.definition.as_deref() == Some(by)).then_some(given.item)
    }

    /// What last changed an entity, or the latest entry.
    fn cause_of(&self, id: EntityId) -> u64 {
        self.last_change
            .get(&id)
            .copied()
            .or_else(|| self.written.entries.last().map(|e| e.id))
            .unwrap_or(0)
    }
}

/// One grant of an item, as a viewer may know it: what it gives, said by
/// the grant's `label`, or the status's or ability's, and whether it gives
/// it now (see What a definition gives in docs/dsl/abilities.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GrantView {
    pub name: String,
    /// `status` or `ability`, and which, by name.
    pub kind: String,
    pub gives: String,
    /// The status's or the ability's own label.
    pub gives_label: String,
    /// The grant's `label`, or what it gives.
    pub label: String,
    /// Whether it gives it now.
    pub holds: bool,
    /// For the GM: kept from the bearer's player until it is given or
    /// revealed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// For the GM, of a hidden one: whether its player has been told.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shown: bool,
}

impl<S: Storage> Game<S> {
    /// Gives what definitions' grants give as statuses, in a tick of its
    /// own caused by `cause`, as a world or a chapter starts, as nothing
    /// else would until the first Pass. A world none of whose grants give
    /// anything runs none, so its Timeline is as it was.
    pub(super) fn give_granted(&mut self, cause: u64) -> Result<(), GameError> {
        if !STATUSES_RUN || statuses_wanted(&self.game, &self.world).is_empty() {
            return Ok(());
        }
        let start = crate::world::TickStart::Grants { cause };
        self.run_tick(&start, Vec::new(), "", 0)?;
        Ok(())
    }

    /// What an item gives, grant by grant, in the order written, as
    /// `viewer` may know it: the GM every one, a player those not hidden,
    /// and hidden ones once given or revealed. Nothing for one they cannot
    /// see (see What a definition gives in docs/dsl/abilities.md).
    pub fn grants_of(&self, item: EntityId, viewer: Viewer) -> Vec<GrantView> {
        if !self.can_see(item, viewer) {
            return Vec::new();
        }
        let game = &self.game;
        let world = &self.world;
        let Some(entity) = world.entity(item) else {
            return Vec::new();
        };
        let Some(def) = entity
            .definition
            .as_deref()
            .and_then(|d| game.definition(d))
        else {
            return Vec::new();
        };
        let eval = Eval::new(game, world);
        let wanted = statuses_wanted(game, world);
        let shown = world.grants_shown.get(&item);
        let mut out = Vec::new();
        for g in &def.gives {
            let told = shown.is_some_and(|s| s.contains(&g.name));
            if g.hidden && !told && !viewer.gm {
                continue;
            }
            let (kind, label) = match &g.gives {
                Given::Status(s) => (
                    "status",
                    game.status(s)
                        .and_then(|d| eval.text(&d.label, &Scope::new()).ok()),
                ),
                Given::Ability(a) => (
                    "ability",
                    game.definition(a)
                        .and_then(|d| d.display_name.as_ref())
                        .and_then(|n| eval.text(n, &Scope::new()).ok()),
                ),
            };
            let gives_label = label.unwrap_or_else(|| g.gives.name().to_string());
            let holds = match &g.gives {
                Given::Status(_) => wanted.iter().any(|w| w.item == item && w.grant == g.name),
                Given::Ability(a) => {
                    ABILITIES
                        && world
                            .abilities
                            .iter()
                            .any(|k| k.granted && k.source == Some(item) && k.ability == *a)
                }
            };
            let bearer = world
                .grant_given
                .iter()
                .find(|x| x.item == item && x.grant == g.name)
                .map(|x| x.bearer);
            let mut scope = Scope::of_self(Some(item));
            if let Some(b) = bearer {
                scope = scope.with("bearer", Value::Entity(b));
            }
            let own = g.label.as_ref().and_then(|l| eval.text(l, &scope).ok());
            out.push(GrantView {
                name: g.name.clone(),
                kind: kind.to_string(),
                gives: g.gives.name().to_string(),
                label: own.unwrap_or_else(|| gives_label.clone()),
                gives_label,
                holds,
                hidden: g.hidden && viewer.gm,
                shown: g.hidden && viewer.gm && told,
            });
        }
        out
    }
}
