//! Sites: places drawn on a map which lead to other maps. Going in and
//! coming out are each a tick, of moves by the rules, and a site is found
//! by sight as its cell is first seen (see Sites in docs/dsl/maps.md and ENGINE.md).

use crate::actor::Actor;
use std::collections::BTreeMap;

use charming_rpg_dsl::geometry::Point;
use charming_rpg_dsl::model::{FogMode, SITE_ENTERED, SITE_LEFT, SiteDef};

use super::effects::MovedBy;
use super::tick::{Halt, TickRun};
use super::{Game, GameError, Outcome};
use crate::eval::{EvalError, Ref};
use crate::sight::{Board, CellSet};
use crate::storage::Storage;
use crate::timeline::{Answerer, Entry, EntryKind};
use crate::view::Viewer;
use crate::world::{EntityId, Location, TickStart, Value, World};

/// The map a site leads to, if it is still in the world.
pub fn site_target(world: &World, site: &SiteDef) -> Option<EntityId> {
    match site.to_entity {
        Some(id) => world.entity(EntityId(id)).map(|e| e.id),
        None => world.by_key(&site.to).map(|e| e.id),
    }
}

/// Whether the players of fog group `group` know of a site on `map`: it is
/// found from the start or by the GM, the map has no fog, the GM has
/// revealed its cell, or the group has seen it.
pub fn site_found(world: &World, map: EntityId, site: &SiteDef, group: Option<&str>) -> bool {
    let Some(held) = world.maps.get(&map) else {
        return false;
    };
    if site.found {
        return true;
    }
    match held.def.fog {
        FogMode::Off => true,
        FogMode::Manual => {
            let board = Board::of(held.def.grid);
            let shown = CellSet::from_runs(board.size(), &held.fog.revealed);
            board.number(site.at).is_some_and(|i| shown.contains(i))
        }
        FogMode::Sight => group
            .and_then(|g| held.found.get(g))
            .is_some_and(|found| found.contains(&site.name)),
    }
}

/// Finds each site whose cell a fog group has now seen, on every map with
/// `fog = "sight"`, and keeps it found. Gives each newly found, as its map,
/// name and group, in order.
pub(crate) fn find_sites(world: &mut World) -> Vec<(EntityId, String, String)> {
    let mut out = Vec::new();
    for (id, held) in &mut world.maps {
        if held.def.fog != FogMode::Sight || held.def.sites.is_empty() {
            continue;
        }
        let board = Board::of(held.def.grid);
        for (group, senses) in &held.fog.seen {
            let mut seen = CellSet::empty(board.size());
            for runs in senses.values() {
                seen.union(&CellSet::from_runs(board.size(), runs));
            }
            for site in &held.def.sites {
                let found = site.found
                    || held
                        .found
                        .get(group)
                        .is_some_and(|f| f.contains(&site.name));
                if found || !board.number(site.at).is_some_and(|i| seen.contains(i)) {
                    continue;
                }
                out.push((*id, site.name.clone(), group.clone()));
            }
        }
        for (_, site, group) in out.iter().filter(|(m, ..)| m == id) {
            held.found
                .entry(group.clone())
                .or_default()
                .insert(site.clone());
        }
    }
    out
}

impl<S: Storage> Game<S> {
    /// Those who go with `character`: the characters in seats on its cell,
    /// in seat order, after it. For the GM, everyone standing there.
    fn going_with(&self, character: EntityId, gm: bool) -> Vec<EntityId> {
        let Some(Location::Map { map, at: Some(at) }) = self
            .world
            .entity(character)
            .and_then(|e| e.location.clone())
        else {
            return vec![character];
        };
        let here = |id: EntityId| {
            matches!(
                self.world.entity(id).and_then(|e| e.location.as_ref()),
                Some(Location::Map { map: m, at: Some(p) }) if *m == map && p.at == at.at
            )
        };
        let mut out = vec![character];
        let others: Vec<EntityId> = if gm {
            self.world
                .things()
                .filter(|e| !self.game.is_map(&e.entity_type))
                .map(|e| e.id)
                .collect()
        } else {
            self.world
                .seats()
                .into_iter()
                .filter_map(|seat| self.world.playing(seat))
                .collect()
        };
        for id in others {
            if !out.contains(&id) && here(id) {
                out.push(id);
            }
        }
        out
    }

    /// The fog group a viewer's character is in, for what it has found.
    fn group_of_viewer(&self, viewer: Viewer) -> Option<String> {
        viewer.character.map(|c| self.reading().fog_key(c))
    }

    /// The site of `map` named `name`, as `viewer` may know of it: the GM
    /// knows of every one; a player of those found and shown.
    pub fn site_for(&self, map: EntityId, name: &str, viewer: Viewer) -> Option<&SiteDef> {
        let held = self.world.maps.get(&map)?;
        let site = held.def.sites.iter().find(|s| s.name == name)?;
        if viewer.gm {
            return Some(site);
        }
        let group = self.group_of_viewer(viewer);
        (site.visible && site_found(&self.world, map, site, group.as_deref())).then_some(site)
    }

    /// Goes into `site` of `map`: `character` and those with it, or for the
    /// GM with no character, everyone standing on its cell. A player's
    /// character must stand on the site.
    pub fn go_in(
        &mut self,
        map: EntityId,
        site: &str,
        character: Option<EntityId>,
        by: Answerer,
    ) -> Result<Outcome, GameError> {
        let gm = by == Answerer::Gm;
        let viewer = if gm {
            Viewer::gm(None)
        } else {
            Viewer::player(character)
        };
        let reject = |reason: String| Ok(Outcome::Rejected { reason });
        let Some(def) = self.site_for(map, site, viewer).cloned() else {
            return reject(format!("{} has no site `{site}`.", self.name(map)));
        };
        let Some(to) = site_target(&self.world, &def) else {
            return reject(format!(
                "`{}` leads to a map which is no longer in the world.",
                def.name
            ));
        };
        let on_site = |id: EntityId| {
            matches!(
                self.world.entity(id).and_then(|e| e.location.as_ref()),
                Some(Location::Map { map: m, at: Some(p) }) if *m == map && p.at == def.at
            )
        };
        let who = match character {
            Some(c) if !on_site(c) => {
                return reject(format!(
                    "{} is not standing on {}, so cannot go in.",
                    self.name(c),
                    self.site_label(&def)
                ));
            }
            Some(c) => self.going_with(c, gm),
            None if gm => {
                let first = self.world.things().map(|e| e.id).find(|id| on_site(*id));
                match first {
                    Some(c) => self.going_with(c, true),
                    None => {
                        return reject(format!("Nobody is standing on {}.", self.site_label(&def)));
                    }
                }
            }
            None => return reject("Going in needs a character.".into()),
        };
        if let Some(reason) = self.prompt_refusal() {
            return reject(reason);
        }
        let start = TickStart::Site {
            map,
            site: def.name.clone(),
            to,
            at: None,
            who,
            out: false,
            by,
        };
        let outcome = self.run_tick(&start, Vec::new(), "", 0)?;
        self.after_tick(outcome)
    }

    /// Comes out of the map `character` is on, by the site it went in by, or
    /// the first leading there, onto that site's cell, with those with it.
    /// A player's character must stand on an `entry` of the map which is a
    /// way out onto that site's map (see `maps::ways_out`).
    pub fn come_out(&mut self, character: EntityId, by: Answerer) -> Result<Outcome, GameError> {
        let gm = by == Answerer::Gm;
        let reject = |reason: String| Ok(Outcome::Rejected { reason });
        let Some(from) = self.world.map_of(&self.game, character) else {
            return reject(format!("{} is not on a map.", self.name(character)));
        };
        let Some((map, def)) = self.way_out(character, from) else {
            return reject(format!(
                "No site leads to {}, so there is no way out of it.",
                self.name(from)
            ));
        };
        let placed = self
            .world
            .entity(character)
            .and_then(|e| e.location.as_ref())
            .and_then(Location::placement)
            .map(|p| p.at);
        let on_entry = if self.world.maps.contains_key(&from) {
            let out = crate::maps::ways_out(&self.world, from, map);
            placed.is_some_and(|at| out.contains(&at))
        } else {
            // A map with no positions is left from anywhere on it
            true
        };
        if !gm && !on_entry {
            return reject(format!(
                "{} is not standing where {} is entered, so cannot come out.",
                self.name(character),
                self.name(from)
            ));
        }
        if let Some(reason) = self.prompt_refusal() {
            return reject(reason);
        }
        let who = match placed {
            Some(_) => self.going_with(character, gm),
            None => vec![character],
        };
        let start = TickStart::Site {
            map,
            site: def.name.clone(),
            to: map,
            at: Some(def.at),
            who,
            out: true,
            by,
        };
        let outcome = self.run_tick(&start, Vec::new(), "", 0)?;
        self.after_tick(outcome)
    }

    /// The site a character comes out of `from` by: the one it went in by,
    /// if it still leads there, or else the first which does, by map and
    /// then as written.
    pub fn way_out(&self, character: EntityId, from: EntityId) -> Option<(EntityId, SiteDef)> {
        let leads_here = |map: EntityId, s: &SiteDef| {
            site_target(&self.world, s) == Some(from) && self.world.maps.contains_key(&map)
        };
        if let Some((map, name)) = self.world.came_in_by.get(&character) {
            let site = self.world.maps.get(map).and_then(|m| {
                m.def
                    .sites
                    .iter()
                    .find(|s| &s.name == name && leads_here(*map, s))
            });
            if let Some(site) = site {
                return Some((*map, site.clone()));
            }
        }
        self.world.maps.iter().find_map(|(map, held)| {
            let site = held.def.sites.iter().find(|s| leads_here(*map, s))?;
            Some((*map, site.clone()))
        })
    }

    /// A site's name, as shown: its label, or the name of the map it leads
    /// to.
    pub fn site_label(&self, site: &SiteDef) -> String {
        site.label.clone().unwrap_or_else(|| {
            site_target(&self.world, site).map_or_else(|| site.name.clone(), |id| self.name(id))
        })
    }

    /// Finds each site a fog group has now seen, as a tick is kept, and
    /// says so on the Timeline after `last`, for the GM.
    pub(super) fn found_after(&self, world: &mut World, last: &Entry) -> Vec<Entry> {
        let mut out = Vec::new();
        for (i, (map, site, group)) in find_sites(world).into_iter().enumerate() {
            let kind = EntryKind::SiteFound { map, site, group };
            let mut entry = self.entry(&Actor::Engine, Some(last.id), None, kind);
            entry.id = last.id + 1 + i as u64;
            entry.tick = last.tick;
            out.push(entry);
        }
        out
    }
}

impl TickRun<'_> {
    /// Goes in or comes out, as `TickStart::Site` says: each moves by the
    /// rules, then each is sent `engine.site_entered` or `engine.site_left`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn run_site(
        &mut self,
        (map, site, to): (EntityId, &str, EntityId),
        at: Option<Point>,
        who: &[EntityId],
        out: bool,
        actor: &Actor,
    ) -> Result<(), Halt> {
        let Some(first) = who.first().copied() else {
            return Ok(());
        };
        let from = self.world.map_of(self.game, first).unwrap_or(map);
        let with = who[1..].to_vec();
        let kind = if out {
            EntryKind::SiteLeft {
                map,
                site: site.to_string(),
                from,
                with,
            }
        } else {
            EntryKind::SiteEntered {
                map,
                site: site.to_string(),
                to,
                with,
            }
        };
        let entry = self.push(actor, None, Some(first), kind);
        let mut moved = Vec::new();
        for id in who {
            let was = self.world.map_of(self.game, *id);
            self.apply_move(*id, Some(Ref::Entity(to)), at, MovedBy::Rules, actor, entry)
                .map_err(|e: EvalError| Halt::Error(e))?;
            if out {
                self.world.came_in_by.remove(id);
            } else {
                self.world.came_in_by.insert(*id, (map, site.to_string()));
            }
            moved.push((*id, was.unwrap_or(map)));
        }
        let event = if out { SITE_LEFT } else { SITE_ENTERED };
        for (id, was) in moved {
            let args = BTreeMap::from([
                ("site".to_string(), Value::String(site.to_string())),
                ("from".to_string(), Value::Entity(was)),
                ("to".to_string(), Value::Entity(to)),
            ]);
            self.apply_emit(event.into(), Some(id), args, &Actor::Engine, entry)?;
        }
        self.process()?;
        self.settle_encounter(entry)
    }
}
