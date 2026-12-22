//! What a player is told of a change to their own mouse in Pipsqueak: a Condition
//! gained or cleared, a light going out, treasure in the pack, Hit Protection gone
//! and a level. The page says the Event Log's lines as notices, the mouse's own
//! first, so each change has a line of its own (see Playing in docs/page/playing.md,
//! and finding 24 of docs/REVIEW_PIPSQUEAK.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::Answerer;
use charming_rpg_engine::world::{Input, Inputs, Value};
use charming_rpg_engine::{Game, Viewer};

mod support;
use support::{accepted, content, id};

fn game(scenario: &str, seed: u64) -> Game<MemoryStorage> {
    let defs = support::load_cached(
        &content("systems/pipsqueak"),
        &content(&format!("scenarios/{scenario}")),
    );
    Game::create_seeded(
        defs,
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        seed,
    )
    .unwrap()
}

fn burrow(seed: u64) -> Game<MemoryStorage> {
    game("pipsqueak_burrow", seed)
}

/// The Event Log's lines after entry `after`, as the player of `who` reads them.
fn told(game: &Game<MemoryStorage>, who: &str, after: u64) -> Vec<String> {
    game.event_log_after_for(after, Viewer::player(Some(id(game, who))))
}

fn last(game: &Game<MemoryStorage>) -> u64 {
    game.summary().last_entry
}

fn command(game: &mut Game<MemoryStorage>, name: &str, on: &str, pairs: &[(&str, Value)]) {
    let on = id(game, on);
    let given: BTreeMap<String, Value> = pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect();
    let outcome = game.run_command(name, &[on], given).unwrap();
    accepted(support::settle(game, outcome));
}

fn act(game: &mut Game<MemoryStorage>, who: &str, action: &str, picks: &[(&str, &str)]) {
    let inputs: Inputs = picks
        .iter()
        .map(|(name, key)| (name.to_string(), Input::Entity(id(game, key))))
        .collect();
    let who = id(game, who);
    accepted(
        game.submit_as(Some(who), action, &inputs, Answerer::Player)
            .unwrap(),
    );
}

fn said(lines: &[String], what: &str) -> bool {
    lines.iter().any(|l| l.contains(what))
}

#[test]
fn a_day_without_a_meal_or_a_rest_says_hungry_and_exhausted_to_the_mouse_it_comes_to() {
    let mut game = burrow(1);
    accepted(game.advance_time_sure(1440).unwrap());
    let before = last(&game);
    accepted(game.advance_time_sure(1440).unwrap());
    let lines = told(&game, "wren", before);
    assert!(
        said(
            &lines,
            "Wren gains Hungry: it takes a pack slot, and a meal or a full rest clears it."
        ),
        "{lines:?}"
    );
    assert!(
        said(
            &lines,
            "Wren gains Exhausted: it takes a pack slot, and a long rest, a full rest or the spell Restore clears it."
        ),
        "{lines:?}"
    );
}

#[test]
fn a_meal_says_which_condition_it_cleared() {
    let mut game = burrow(1);
    accepted(game.advance_time_sure(2880).unwrap());
    let before = last(&game);
    act(&mut game, "wren", "eat", &[("ration", "wren_ration")]);
    let lines = told(&game, "wren", before);
    assert!(
        said(&lines, "Wren is rid of Hungry, by a meal."),
        "{lines:?}"
    );
    // A meal clears nothing else, so says nothing of it
    assert!(!said(&lines, "Exhausted"), "{lines:?}");
}

#[test]
fn a_command_which_clears_nothing_says_nothing_of_clearing() {
    let mut game = burrow(1);
    let before = last(&game);
    command(
        &mut game,
        "clear_conditions",
        "wren",
        &[("by", Value::String("meal".into()))],
    );
    let lines = told(&game, "wren", before);
    assert!(!said(&lines, "is rid of"), "{lines:?}");
}

#[test]
fn a_lantern_which_burns_out_is_said_to_its_mouse_by_name() {
    let mut game = burrow(1);
    act(&mut game, "hazel", "light", &[("light", "hazel_lantern")]);
    let before = last(&game);
    accepted(game.advance_time_sure(180).unwrap());
    let lines = told(&game, "hazel", before);
    assert!(said(&lines, "Hazel's Lantern is depleted."), "{lines:?}");
    assert!(said(&lines, "Hazel's Lantern goes out."), "{lines:?}");
}

#[test]
fn a_mouse_at_no_hp_is_told_so_once() {
    let mut game = burrow(1);
    let before = last(&game);
    command(
        &mut game,
        "deal_damage",
        "wren",
        &[("amount", Value::whole(3))],
    );
    let lines = told(&game, "wren", before);
    assert!(
        said(&lines, "Wren has no HP left: damage now goes to STR."),
        "{lines:?}"
    );
    // Hurt again, it is not told again
    let again = last(&game);
    command(
        &mut game,
        "deal_damage",
        "wren",
        &[("amount", Value::whole(1))],
    );
    assert!(!said(&told(&game, "wren", again), "no HP left"));
}

#[test]
fn a_level_says_the_values_the_mouse_has_now() {
    let mut game = burrow(1);
    let who = id(&game, "bracken");
    command(
        &mut game,
        "award_xp",
        "bracken",
        &[("amount", Value::whole(1000))],
    );
    let before = last(&game);
    accepted(
        game.run_command("gain_level", &[who], BTreeMap::new())
            .unwrap(),
    );
    let lines = told(&game, "bracken", before);
    assert!(said(&lines, "Bracken is now level 2, with "), "{lines:?}");
}

#[test]
fn treasure_dealt_into_a_pack_is_said_to_its_mouse() {
    let mut game = game("pipsqueak_site", 4);
    command(
        &mut game,
        "roll_hoard",
        "cellar_hoard",
        &[
            ("former_mouse_place", Value::Bool(true)),
            ("magical", Value::Bool(true)),
            ("guarded", Value::Bool(true)),
            ("adversity", Value::Bool(true)),
        ],
    );
    let before = last(&game);
    command(&mut game, "share_hoard", "cellar_hoard", &[]);
    let lines = game.event_log_after_for(before, Viewer::everything());
    assert!(said(&lines, " in the pack."), "{lines:?}");
}
