//! What the engine's tests share. Each test file is its own crate, and uses
//! only some of this.

#![allow(dead_code)]

use std::path::PathBuf;

pub mod field_game;
pub mod pages;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::Point;
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::world::{EntityId, Value};
use charming_rpg_engine::{Game, Outcome};

/// A directory of `content/`.
pub fn content(dir: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(dir)
}

/// A game system and scenario loaded, once for the whole test program and
/// cloned for each test, as loading and checking a big game (a fifth edition game's takes
/// seconds) is most of what a small test costs. A clone is the same as a
/// fresh load: the definitions hold no state which a world changes.
pub fn load_cached(
    system: &std::path::Path,
    scenario: &std::path::Path,
) -> charming_rpg_dsl::model::GameDefinition {
    use std::collections::BTreeMap;
    use std::sync::{Mutex, OnceLock};
    type Loaded = BTreeMap<(PathBuf, PathBuf), charming_rpg_dsl::model::GameDefinition>;
    static LOADED: OnceLock<Mutex<Loaded>> = OnceLock::new();
    let mut loaded = LOADED
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    loaded
        .entry((system.to_path_buf(), scenario.to_path_buf()))
        .or_insert_with(|| {
            charming_rpg_dsl::load_game(system, scenario)
                .unwrap_or_else(|f| panic!("{}", f.render()))
        })
        .clone()
}

/// A game system alone, loaded once and cloned, as `load_cached` does.
pub fn load_system_cached(system: &std::path::Path) -> charming_rpg_dsl::model::GameDefinition {
    use std::collections::BTreeMap;
    use std::sync::{Mutex, OnceLock};
    static LOADED: OnceLock<Mutex<BTreeMap<PathBuf, charming_rpg_dsl::model::GameDefinition>>> =
        OnceLock::new();
    let mut loaded = LOADED
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    loaded
        .entry(system.to_path_buf())
        .or_insert_with(|| {
            charming_rpg_dsl::load_system(system).unwrap_or_else(|f| panic!("{}", f.render()))
        })
        .clone()
}

/// A world of a game written out in a test.
pub fn world(text: &str, seed: u64) -> Game<MemoryStorage> {
    let defs = charming_rpg_dsl::load_sources(&[("game.charmrpg", text)], true)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    Game::create_seeded(
        defs,
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        seed,
    )
    .unwrap()
}

/// A world of Morning Bonk.
pub fn seeded(seed: u64) -> Game<MemoryStorage> {
    let defs =
        charming_rpg_dsl::load_game(&content("systems/uugh"), &content("scenarios/morning_bonk"))
            .unwrap_or_else(|f| panic!("{}", f.render()));
    Game::create_seeded(
        defs,
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        seed,
    )
    .unwrap()
}

pub fn act(game: &mut Game<MemoryStorage>, action: &str) -> Outcome {
    game.submit(action, &Default::default()).unwrap()
}

pub fn id(game: &Game<MemoryStorage>, key: &str) -> EntityId {
    game.by_key(key).unwrap()
}

/// Takes the player's option of an action whose label starts so.
pub fn act_on(game: &mut Game<MemoryStorage>, action: &str, label: &str) -> Outcome {
    let option = game
        .actions()
        .into_iter()
        .find(|o| o.action == action && o.label.starts_with(label))
        .unwrap_or_else(|| panic!("no {action} {label}: {:?}", game.actions()));
    game.submit(action, &option.inputs).unwrap()
}

pub fn p(x: i64, y: i64) -> Point {
    Point::whole(x, y).unwrap()
}

/// The player's answer yes to each required question the outcome waits on (a save which must
/// be made), until the tick is done: the table answers them as it comes to them. A question
/// which may be answered no, and what is not a question, is left as it is.
pub fn settle(game: &mut Game<MemoryStorage>, mut outcome: Outcome) -> Outcome {
    while matches!(outcome, Outcome::Waiting { .. }) && game.prompt().is_some_and(|p| p.required) {
        let id = game.prompt_id().unwrap();
        outcome = game
            .answer_prompt(
                id,
                true,
                &Default::default(),
                charming_rpg_engine::timeline::Answerer::Player,
            )
            .unwrap();
    }
    outcome
}

pub fn accepted(outcome: Outcome) {
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
}

pub fn rejected(outcome: Outcome) -> String {
    let Outcome::Rejected { reason } = outcome else {
        panic!("{outcome:?}");
    };
    reason
}

pub fn read(game: &Game<MemoryStorage>, key: &str, attribute: &str) -> Value {
    game.attribute(id(game, key), attribute).unwrap()
}

pub fn night() -> Game<MemoryStorage> {
    let defs =
        charming_rpg_dsl::load_game(&content("systems/vigil"), &content("scenarios/vigil_night"))
            .unwrap_or_else(|f| panic!("{}", f.render()));
    Game::create_seeded(defs, MemoryStorage::default(), Box::new(FixedClock(0)), 1).unwrap()
}

pub fn private(dir: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../private")
        .join(dir)
}

pub fn number(n: i64) -> Decimal {
    Decimal::from_int(n).unwrap()
}
