//! A random walk through a test game: every scenario in `content/`, and the
//! page tests' own, by actions, turns, time, statuses, swaps, the GM's edits
//! and moves, undo and restarts. A test file which walks declares this
//! module beside `fuzz` (the DSL's tests' support) and `support`.

#![allow(dead_code)]

use std::path::PathBuf;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::Point;
use charming_rpg_engine::Game;
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::Answerer;
use charming_rpg_engine::world::{Edit, EntityId, Value};

use crate::fuzz::Rng;
use crate::support::content;

pub type Played = Game<MemoryStorage>;

/// Every scenario in `content/`, and the page tests' own in the dark, where
/// fog and sight change what each seat sees.
pub const GAMES: [(&str, &str); 19] = [
    ("uugh", "morning_bonk"),
    ("uugh", "bunny_trouble"),
    ("uugh", "two_bonk"),
    ("uugh", "gm_bonk"),
    ("uugh", "next_morning"),
    ("uugh", "bonk_field"),
    ("uugh", "woolly_morning"),
    ("uugh", "swap_bonk"),
    ("dicey", "dicey_start"),
    ("lanterns", "lanterns_quay"),
    ("Kinetic Campus", "campus_dash"),
    ("Kinetic Campus", "campus_rivals"),
    ("Kinetic Campus", "campus_enrol"),
    ("Kinetic Campus", "campus_crowd"),
    ("vigil", "vigil_night"),
    ("whiskers", "cheese_run"),
    ("web:duel", "web:duel_dark_square"),
    ("web:duel", "web:duel_dark_hex"),
    ("web:duel", "web:duel_traps"),
];

fn dir(kind: &str, name: &str) -> PathBuf {
    match name.strip_prefix("web:") {
        Some(name) => PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../web-tests/content")
            .join(kind)
            .join(name),
        None => content(&format!("{kind}/{name}")),
    }
}

pub fn new_world(system: &str, scenario: &str, seed: u64) -> Played {
    let defs = charming_rpg_dsl::load_game(&dir("systems", system), &dir("scenarios", scenario))
        .unwrap_or_else(|f| panic!("{}", f.render()));
    Game::create_seeded(
        defs,
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        seed,
    )
    .unwrap()
}

/// One random step, of any kind a world goes through, and what it was.
pub fn step(game: &mut Played, rng: &mut Rng) -> String {
    if let Some(prompt) = game.prompt().cloned() {
        let id = game.prompt_id().unwrap();
        if !prompt.dice.is_empty() {
            game.roll_by_generator(id, Answerer::Gm).unwrap();
            return "dice rolled".into();
        }
        let yes = !rng.chance(3);
        game.answer(yes, Answerer::Gm).unwrap();
        return format!("answer {yes}");
    }
    let ids: Vec<EntityId> = game.world().things().map(|e| e.id).collect();
    let seats = game.played();
    let maps: Vec<EntityId> = game.world().maps.keys().copied().collect();
    match rng.below(24) {
        0..=7 if !seats.is_empty() => {
            let seat = *rng.pick(&seats);
            let options: Vec<_> = game
                .actions_for(seat)
                .into_iter()
                .filter(|o| o.wants.is_empty())
                .collect();
            if options.is_empty() {
                return "no actions".into();
            }
            let o = rng.pick(&options).clone();
            game.submit_as(Some(seat), &o.action, &o.inputs, Answerer::Player)
                .unwrap();
            format!("{} by {seat:?}", o.label)
        }
        8 | 9 => {
            game.end_turn(None, Answerer::Gm).unwrap();
            "end turn".into()
        }
        10 => {
            let start = game.world().time.turns.is_none();
            game.set_encounter(start, None).unwrap();
            format!("encounter {start}")
        }
        11 | 12 if !maps.is_empty() => {
            // A move by the GM, so what each seat sees changes
            let map = *rng.pick(&maps);
            let on_map: Vec<EntityId> = ids
                .iter()
                .copied()
                .filter(|id| game.world().map_of(game.definition(), *id) == Some(map))
                .filter(|id| *id != map)
                .collect();
            if on_map.is_empty() {
                return "nothing on a map".into();
            }
            let entity = *rng.pick(&on_map);
            let at = Point::whole(rng.below(10) as i64, rng.below(7) as i64).unwrap();
            let place = Edit::Place {
                entity,
                map: Some(map),
                at,
                facing: None,
            };
            let done = game.edit(place, Some("walk".into())).ok();
            format!("place {entity:?} at {at:?}: {done:?}")
        }
        13 | 14 => {
            let id = *rng.pick(&ids);
            let numbers: Vec<String> = game.world().entity(id).map_or(Vec::new(), |e| {
                let numbers = e
                    .stored
                    .iter()
                    .filter(|(_, v)| matches!(v, Value::Number(_)));
                numbers.map(|(k, _)| k.clone()).collect()
            });
            if numbers.is_empty() {
                return "nothing to set".into();
            }
            let attribute = rng.pick(&numbers).clone();
            let value = Value::Number(Decimal::from_int(rng.below(30) as i64 - 3).unwrap());
            let set = Edit::Set {
                entity: id,
                attribute: attribute.clone(),
                value,
            };
            game.edit(set, Some("walk".into())).ok();
            format!("set {attribute} of {id:?}")
        }
        15 => {
            let statuses: Vec<String> = game
                .definition()
                .statuses
                .iter()
                .map(|s| s.name.clone())
                .collect();
            if statuses.is_empty() {
                return "no statuses".into();
            }
            let status = rng.pick(&statuses).clone();
            let entity = *rng.pick(&ids);
            let edit = if rng.chance(3) {
                Edit::EndStatus {
                    entity,
                    status: status.clone(),
                }
            } else {
                Edit::StartStatus {
                    until: None,
                    entity,
                    status: status.clone(),
                    lasts: Some(rng.below(5) as u64 + 1),
                    anyway: true,
                    source: None,
                }
            };
            game.edit(edit, Some("walk".into())).ok();
            format!("status {status} on {entity:?}")
        }
        16 => {
            let entity = *rng.pick(&ids);
            let rename = Edit::Rename {
                entity,
                name: format!("Renamed {}", rng.below(100)),
            };
            game.edit(rename, Some("walk".into())).ok();
            format!("rename {entity:?}")
        }
        17 if !game.seats().is_empty() => {
            // A seat plays something else, or stops
            let seat = *rng.pick(&game.seats());
            let edit = if rng.chance(2) {
                Edit::EndPlay { seat }
            } else {
                Edit::Play {
                    seat,
                    entity: Some(*rng.pick(&ids)),
                    lasts: None,
                }
            };
            game.edit(edit, Some("walk".into())).ok();
            format!("play {seat:?}")
        }
        18 | 19 => {
            if game.time_request().is_some() {
                game.approve_time().unwrap();
                "approve time".into()
            } else {
                let n = rng.below(5) as u64 + 1;
                game.advance_time(n).unwrap();
                format!("advance {n}")
            }
        }
        20 | 21 => {
            let undoable = game.undoable().unwrap();
            if undoable.is_empty() {
                return "nothing to undo".into();
            }
            let to = rng.pick(&undoable).tick;
            game.undo(to).unwrap();
            format!("undo {to}")
        }
        22 if rng.chance(4) => {
            game.restart().unwrap();
            "restart".into()
        }
        _ => "nothing".into(),
    }
}
