//! Building a new world from its definitions.

use crate::actor::Actor;
use std::collections::BTreeMap;

use charming_rpg_dsl::model::{EntityDef, GameDefinition, LearntDef, RuleTrigger, WORLD_STARTED};

use super::{Game, GameError};
use crate::eval::{Eval, EvalError, Scope};
use crate::maps::Map;
use crate::rng;
use crate::storage::{Storage, Undo};
use crate::timeline::{Entry, EntryKind, Lifecycle};
use crate::world::{Edit, Entity, EntityId, Location, Placement, SeatChange, Value, World};

/// Creates the starting world from the scenario's entities.
pub(super) fn build_world(game: &GameDefinition, seed: u64) -> Result<World, GameError> {
    let mut world = World::empty(seed);
    add_entities(game, &mut world, game.entities.iter(), 1)?;
    let made: Vec<EntityId> = world.entities.iter().map(|e| e.id).collect();
    number_made(game, &mut world, &made);
    // The world keeps its own seats, from the scenario's as it begins (see
    // Seats in docs/engine/seats.md)
    world.seats = world.scenario_seats(game);
    // Conditions which are already true when the world is created do not fire
    // (see Watchers at world creation in docs/dsl/language-rules.md).
    let states = becomes_states(game, &world).map_err(|e| GameError::Setup(e.message))?;
    world.becomes = states.into_iter().map(|c| (c.key, c.value)).collect();
    // Its rules on `engine.world_started` wait to run, as a chapter's on
    // `engine.chapter_started` do (see An event as a world begins in
    // MVP36.md)
    let on = RuleTrigger::On(WORLD_STARTED.into());
    world.chapter_event = game.rules.iter().any(|r| r.trigger == on);
    Ok(world)
}

/// Numbers each of these just made which stands on a map, in order, when
/// something of its name was made before it: the second "Goblin warrior" is
/// "Goblin warrior 2", whatever has happened to the first. The first keeps
/// its name, and no number is given twice (see Names told apart in docs/engine/worlds.md).
pub(crate) fn number_made(game: &GameDefinition, world: &mut World, made: &[EntityId]) {
    for &id in made {
        let Some(e) = world.entity(id) else {
            continue;
        };
        if e.number.is_some() || game.token_of(&e.entity_type).is_none() {
            continue;
        }
        let Ok(name) = Eval::new(game, world).name(id) else {
            continue;
        };
        let highest = world.numbered.entry(name).or_insert(0);
        *highest += 1;
        let n = *highest;
        if n > 1
            && let Some(e) = world.entity_mut(id)
        {
            e.number = Some(n);
        }
    }
}

/// Adds entities of the scenario to a world, numbering them from `first`.
/// Their locations and values can name anything already there, which is how a
/// new chapter's entities find what was carried over (see Chapters in docs/engine/worlds.md).
pub(crate) fn add_entities<'g>(
    game: &GameDefinition,
    world: &mut World,
    entities: impl Iterator<Item = &'g EntityDef>,
    first: u64,
) -> Result<(), GameError> {
    let entities: Vec<&EntityDef> = entities.collect();
    let id_of = |i: usize| EntityId(first + i as u64);
    let ids: BTreeMap<&str, EntityId> = entities
        .iter()
        .enumerate()
        .map(|(i, e)| (e.key.as_str(), id_of(i)))
        .collect();
    for (i, e) in entities.iter().enumerate() {
        let definition = e.definition.as_deref().and_then(|d| game.definition(d));
        let location = e.location.as_deref().and_then(|l| {
            ids.get(l)
                .copied()
                .or_else(|| world.by_key(l).map(|found| found.id))
        });
        world.entities.insert(Entity {
            id: id_of(i),
            key: Some(e.key.clone()),
            entity_type: e.entity_type.clone(),
            definition: e.definition.clone(),
            location: location.map(|parent| match e.at {
                Some(at) => Location::Map {
                    map: parent,
                    at: Some(Placement {
                        at,
                        facing: e.facing,
                    }),
                },
                None => Location::Held {
                    parent,
                    holder: e.holder.clone(),
                },
            }),
            stored: BTreeMap::new(),
            name: e
                .display_name
                .clone()
                .or_else(|| definition.and_then(|d| d.display_name.clone())),
            description: e
                .description
                .clone()
                .or_else(|| definition.and_then(|d| d.description.clone())),
            number: None,
            sessions: 0,
        });
        // A world holds its own copy, as the GM can edit it, and it must
        // outlast its scenario.
        if let Some(map) = &e.map {
            world.maps.insert(id_of(i), Map::new(map));
        }
    }
    // Where barriers run is kept on their maps, which now all exist.
    for (i, e) in entities.iter().enumerate() {
        let on = e.location.as_deref().and_then(|l| ids.get(l).copied());
        let on = on.or_else(|| {
            e.location
                .as_deref()
                .and_then(|l| Some(world.by_key(l)?.id))
        });
        if let (Some(line), Some(map)) = (&e.line, on.and_then(|m| world.maps.get_mut(&m))) {
            map.barriers.insert(id_of(i), line.clone());
        }
    }
    // Only now can every location be told to be a map or not.
    world.settle_locations(game);
    // Attribute values may refer to other entities, so they are evaluated once
    // every entity exists.
    let mut values = Vec::new();
    for (i, e) in entities.iter().enumerate() {
        let definition = e.definition.as_deref().and_then(|d| game.definition(d));
        let eval = Eval::new(game, world);
        let scope = Scope::of_self(Some(id_of(i)));
        let mut attrs = BTreeMap::new();
        for a in game.attributes_of(&e.entity_type) {
            let expr = e
                .values
                .iter()
                .find(|(n, _)| n == &a.name)
                .map(|(_, v)| v)
                .or_else(|| {
                    definition
                        .and_then(|d| d.values.iter().find(|(n, _)| n == &a.name).map(|(_, v)| v))
                })
                .or(game.default_of(&e.entity_type, &a.name));
            let value = match expr {
                Some(x) => eval.eval(x, &scope).map_err(|err| {
                    GameError::Setup(format!(
                        "starting value of {}.{}: {}",
                        e.key, a.name, err.message
                    ))
                })?,
                None => Value::Null,
            };
            attrs.insert(a.name.clone(), value);
        }
        values.push(attrs);
    }
    for (i, attrs) in values.into_iter().enumerate() {
        if let Some(entity) = world.entity_mut(id_of(i)) {
            entity.stored = attrs;
        }
    }
    // What they fill besides the slot they start in, now their values are known.
    super::spans::settle_spans(game, world);
    // What they start with, once every entity exists (see Abilities in docs/dsl/abilities.md).
    let abilities: Vec<(EntityId, Vec<String>)> = entities
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let definition = e.definition.as_deref().and_then(|d| game.definition(d));
            let from_def = definition.map(|d| d.abilities.clone()).unwrap_or_default();
            let own = e
                .abilities
                .iter()
                .filter(|a| !from_def.contains(a))
                .cloned();
            (id_of(i), from_def.iter().cloned().chain(own).collect())
        })
        .collect();
    // What a character made by choices learnt, from what it holds (see
    // Characters made by choices in docs/dsl/scenarios.md), before what each starts with and
    // what is granted
    let learnt: Vec<(EntityId, &[LearntDef])> = entities
        .iter()
        .enumerate()
        .filter(|(_, e)| !e.learnt.is_empty())
        .map(|(i, e)| (id_of(i), e.learnt.as_slice()))
        .collect();
    super::abilities::learn_made(game, world, &learnt)?;
    super::abilities::start_abilities(game, world, &abilities)?;
    // What they know and have not made ready, as `learn` leaves one in play
    let known: Vec<(EntityId, &[String])> = entities
        .iter()
        .enumerate()
        .filter(|(_, e)| !e.abilities_learnt.is_empty())
        .map(|(i, e)| (id_of(i), e.abilities_learnt.as_slice()))
        .collect();
    super::abilities::start_known(game, world, &known)?;
    // The choices each was made by, kept beside it, so it can be edited and
    // levelled in play, as a seated library character can
    #[cfg(not(target_arch = "wasm32"))]
    for (i, e) in entities.iter().enumerate() {
        let Some(draft) = e
            .choices
            .as_ref()
            .and_then(|c| crate::draft::made_draft(game, c))
        else {
            continue;
        };
        {
            let id = id_of(i);
            let kept = crate::edit::SeatChoices {
                made_from: draft,
                edits: Vec::new(),
            };
            world.choices.insert(id, kept);
        }
    }
    Ok(())
}

/// Something with a `becomes` condition: a rule or a watcher.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Becomer {
    Rule(usize),
    Watcher(usize),
}

/// The current value of one `becomes` condition, for one entity.
pub(super) struct Condition {
    /// Identifies the rule or watcher and entity in `World::becomes`.
    pub(super) key: String,
    pub(super) value: bool,
    pub(super) becomer: Becomer,
    pub(super) entity: Option<EntityId>,
}

/// The current value of every `becomes` condition.
pub(super) fn becomes_states(
    game: &GameDefinition,
    world: &World,
) -> Result<Vec<Condition>, EvalError> {
    let eval = Eval::new(game, world);
    let mut out = Vec::new();
    let mut add =
        |becomer: Becomer, name: &str, applies_to: Option<&str>, cond| -> Result<(), EvalError> {
            let selves: Vec<Option<EntityId>> = match applies_to {
                Some(t) => world
                    .entities
                    .iter()
                    .filter(|e| game.is_a(&e.entity_type, t))
                    .map(|e| Some(e.id))
                    .collect(),
                None => vec![None],
            };
            for id in selves {
                let value = eval.condition(cond, &Scope::of_self(id))?;
                let key = format!("{name} {}", id.map_or(0, |i| i.0));
                out.push(Condition {
                    key,
                    value,
                    becomer,
                    entity: id,
                });
            }
            Ok(())
        };
    for (i, r) in game.rules.iter().enumerate() {
        if let RuleTrigger::Becomes(cond) = &r.trigger {
            add(
                Becomer::Rule(i),
                &format!("rule {}", r.name),
                r.applies_to.as_deref(),
                cond,
            )?;
        }
    }
    for (i, w) in game.watchers.iter().enumerate() {
        add(
            Becomer::Watcher(i),
            &format!("watcher {}", w.name),
            w.applies_to.as_deref(),
            &w.becomes,
        )?;
    }
    Ok(out)
}

impl<S: Storage> Game<S> {
    /// Starts the scenario again. The Timeline is kept.
    pub fn restart(&mut self) -> Result<(), GameError> {
        let abandoned = self.abandoned();
        // The seats the GM added in play, which the world made again has not
        // (see A seat added in play in docs/engine/seats.md)
        let added: Vec<(String, String)> = self
            .world
            .all_seats()
            .into_iter()
            .filter_map(|s| Some((self.world.entity(s)?.key.clone()?, self.name(s))))
            .collect();
        // A chosen seed replays the same rolls for the same choices;
        // otherwise there is new luck, from a new seed mixed from the old
        // seed and the clock, so it always changes.
        let fixed = self.world.seed_fixed;
        let seed = if fixed {
            self.world.seed
        } else {
            let mut state = self.world.seed ^ self.clock.now();
            rng::next(&mut state)
        };
        // After the first chapter, what was carried over must not be lost.
        let mut world = match self.storage.chapter_start()? {
            Some(mut start) => {
                if !fixed {
                    start.seed = seed;
                    *start.rng = seed;
                }
                start
            }
            None => build_world(&self.game, seed)?,
        };
        world.seed_fixed = fixed;
        // Who is at the table is not part of the story (see The GM's hands free in docs/engine/gm.md).
        world.gm = self.world.gm;
        world.rules_play = self.world.rules_play.clone();
        // A stopped tick is abandoned, and recorded as it is, in the new
        // world's tick.
        let mut restarted = self.entry(
            &Actor::Gm,
            None,
            None,
            EntryKind::Lifecycle {
                what: Lifecycle::Restarted,
            },
        );
        restarted.id += u64::from(abandoned.is_some());
        let mut seeded = self.entry(
            &Actor::Engine,
            Some(restarted.id),
            None,
            EntryKind::Seed { seed },
        );
        seeded.id = restarted.id + 1;
        for entry in [&mut restarted, &mut seeded] {
            entry.tick = *world.tick;
        }
        let remembered = self.remember_after(&mut world, &seeded);
        let entries: Vec<Entry> = abandoned
            .into_iter()
            .chain([restarted, seeded])
            .chain(remembered)
            .collect();
        // Undo goes back no further than a restart. The world in hand
        // changes only once the file has it, so a commit which fails leaves
        // both as they were.
        self.storage
            .commit_tick(&world, &entries, Undo::ForgetFrom(0))?;
        self.stopped_run.clear();
        self.world = world;
        self.timeline.extend(entries);
        self.seat_again(&added)?;
        // If this halts, the Timeline says why, and the GM can run it again.
        self.run_chapter_event_automatically()?;
        Ok(())
    }

    /// Gives back, as the GM would have, the seats a restart left out: each
    /// by the key and name it had, an entity the world has made a seat, else
    /// a new one made like the first. Each is an edit on the Timeline, and
    /// its player, held by the key, holds it again. A seat set aside is in
    /// play again, as every seat is in a world made again.
    fn seat_again(&mut self, seats: &[(String, String)]) -> Result<(), GameError> {
        for (key, name) in seats {
            let there = self.world.by_key(key).map(|e| e.id);
            if there.is_some_and(|e| self.world.all_seats().contains(&e)) {
                continue;
            }
            let edit = match there {
                Some(entity) => Edit::Seat {
                    entity,
                    change: SeatChange::Add,
                },
                None => Edit::NewSeat {
                    name: name.clone(),
                    key: Some(key.clone()),
                },
            };
            self.edit(edit, None)?;
        }
        Ok(())
    }
}
