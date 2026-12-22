//! Kinetic Campus, played: the check that decks, routes and maps make a game
//! (see `content/systems/Kinetic Campus/GAME.md`).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::geometry::Point;
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::Answerer;
use charming_rpg_engine::world::{EntityId, Input, Inputs, Value};
use charming_rpg_engine::{Game, Outcome, Viewer};

mod support;
use support::{act, content, id, p};

fn campus(seed: u64) -> Game<MemoryStorage> {
    let defs = charming_rpg_dsl::load_game(
        &content("systems/Kinetic Campus"),
        &content("scenarios/campus_dash"),
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    Game::create_seeded(
        defs,
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        seed,
    )
    .unwrap()
}

fn number(game: &Game<MemoryStorage>, attribute: &str) -> i64 {
    let ren = id(game, "ren");
    match game.attribute(ren, attribute).unwrap() {
        Value::Number(n) => n.to_int().unwrap(),
        other => panic!("{attribute} is {other:?}"),
    }
}

fn list(game: &Game<MemoryStorage>, holder: &str) -> Vec<EntityId> {
    let ren = id(game, "ren");
    let Value::List(items) = game.attribute(ren, holder).unwrap() else {
        panic!("{holder}")
    };
    let ids = items.into_iter().map(|v| match v {
        Value::Entity(id) => id,
        other => panic!("{other:?}"),
    });
    ids.collect()
}

fn stands(game: &Game<MemoryStorage>) -> Point {
    game.world().position(id(game, "ren")).unwrap()
}

fn with_card(card: EntityId) -> Inputs {
    Inputs::from([("card".to_string(), Input::Entity(card))])
}

fn ok(outcome: &Outcome) {
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
}

/// Runs along the row Ren is on, as far as this turn lets them, or until
/// something stops them.
fn run(game: &mut Game<MemoryStorage>, to_x: i64) {
    let at = stands(game);
    let (x, y) = (at.x.to_int().unwrap(), at.y.to_int().unwrap());
    let steps = number(game, "STEPS").min(to_x - x);
    let path = (1..=steps)
        .map(|s| Point::whole(x + s, y).unwrap())
        .collect();
    let inputs = Inputs::from([(
        "route".to_string(),
        Input::Path {
            path,
            version: None,
        },
    )]);
    ok(&game.submit("run", &inputs).unwrap());
}

fn stunts_in_hand(game: &Game<MemoryStorage>) -> Vec<EntityId> {
    let hand = list(game, "hand");
    hand.into_iter()
        .filter(|c| game.world().entity(*c).unwrap().entity_type == "stunt")
        .collect()
}

fn tricks_in_hand(game: &Game<MemoryStorage>) -> Vec<EntityId> {
    let hand = list(game, "hand");
    hand.into_iter()
        .filter(|c| game.world().entity(*c).unwrap().entity_type == "trick")
        .collect()
}

/// Plays a stunt at what is in front of Ren. A starting deck has 4 tricks, so
/// a hand of 5 always has a stunt, and nothing is ever stuck in front of an
/// obstacle. A deck with more tricks could be (see List content in
/// docs/API.md).
fn attempt(game: &mut Game<MemoryStorage>) {
    let stunt = *stunts_in_hand(game).first().expect("a stunt in hand");
    ok(&game.submit("lead_stunt", &with_card(stunt)).unwrap());
    ok(&act(game, "go_for_it"));
}

fn is_null(game: &Game<MemoryStorage>, attribute: &str) -> bool {
    game.attribute(id(game, "ren"), attribute).unwrap() == Value::Null
}

/// Plays the whole run down one path, with no tricks.
fn play_to_the_end(seed: u64) -> Game<MemoryStorage> {
    let mut game = campus(seed);
    ok(&act(&mut game, "begin_run"));
    for _ in 0..200 {
        if game.world().ended.is_some() {
            return game;
        }
        let played = game.attribute(id(&game, "ren"), "PLAYED").unwrap() == Value::Bool(true);
        if !is_null(&game, "CAUGHT_BY") {
            ok(&act(&mut game, "own_up"));
        } else if !is_null(&game, "AGAINST") && !played {
            attempt(&mut game);
        } else if !is_null(&game, "FOE") || !is_null(&game, "FACING") {
            ok(&act(&mut game, "end_turn"));
        } else if number(&game, "STEPS") > 0 {
            run(&mut game, 21);
        } else {
            ok(&act(&mut game, "end_turn"));
        }
    }
    panic!("the run did not end");
}

#[test]
fn a_run_starts_with_a_shuffled_deck_and_a_hand_of_five() {
    let mut game = campus(1);
    assert_eq!(list(&game, "deck").len(), 12);
    ok(&act(&mut game, "begin_run"));
    assert_eq!(list(&game, "hand").len(), 5);
    assert_eq!(list(&game, "deck").len(), 7);
}

#[test]
fn entering_a_spot_stops_a_runner_who_cannot_go_on_until_it_is_resolved() {
    let mut game = campus(1);
    ok(&act(&mut game, "begin_run"));
    run(&mut game, 21);
    assert_eq!(stands(&game), Point::whole(3, 1).unwrap());
    let Value::Entity(facing) = game.attribute(id(&game, "ren"), "FACING").unwrap() else {
        panic!("nothing in the way")
    };
    // The second of the two Stage Frights on the map, so numbered (see Names
    // told apart in docs/engine/worlds.md)
    assert_eq!(game.name(facing), "Stage Fright 2");
    let at = stands(&game);
    let path = vec![Point::whole(4, 1).unwrap()];
    let inputs = Inputs::from([(
        "route".to_string(),
        Input::Path {
            path,
            version: None,
        },
    )]);
    let refused = game.submit("run", &inputs).unwrap();
    assert!(matches!(refused, Outcome::Rejected { .. }), "{refused:?}");
    assert_eq!(stands(&game), at);
}

#[test]
fn a_trick_is_paid_for_and_a_pratfall_loses_it_and_two_cool() {
    // A seed where the first stunt fails, with a trick in the opening hand.
    let found = (1..200).find_map(|seed| {
        let mut game = campus(seed);
        ok(&act(&mut game, "begin_run"));
        run(&mut game, 21);
        let stunt = *stunts_in_hand(&game).first()?;
        let trick = *tricks_in_hand(&game).first()?;
        ok(&game.submit("lead_stunt", &with_card(stunt)).unwrap());
        let before = number(&game, "COOL");
        let added = game.submit("add_trick", &with_card(trick)).unwrap();
        if !matches!(added, Outcome::Accepted { .. }) {
            return None;
        }
        assert!(number(&game, "COOL") < before, "the trick was not paid for");
        let paid = number(&game, "COOL");
        ok(&act(&mut game, "go_for_it"));
        (number(&game, "COOL") == paid - 2).then_some(game)
    });
    let game = found.expect("a seed with a pratfall");
    assert_eq!(
        game.attribute(id(&game, "ren"), "FAILED_ONE").unwrap(),
        Value::Bool(true)
    );
    assert_eq!(list(&game, "hand").len(), 5);
    assert!(list(&game, "tricks").is_empty());
}

#[test]
fn a_player_knows_what_is_in_their_deck_and_a_rival_does_not() {
    let game = after_the_break(1);
    let (ren, sam) = (id(&game, "ren"), id(&game, "sam"));
    let viewer = Viewer::player(Some(ren));
    for card in listed(&game, ren, "deck") {
        assert!(game.can_see(card, viewer));
        assert!(!game.can_see(card, Viewer::player(Some(sam))));
    }
}

#[test]
fn nothing_is_offered_before_a_new_character_has_their_deck() {
    let defs = charming_rpg_dsl::load_game(
        &content("systems/Kinetic Campus"),
        &content("scenarios/campus_enrol"),
    )
    .unwrap();
    let mut game =
        Game::create_seeded(defs, MemoryStorage::default(), Box::new(FixedClock(0)), 1).unwrap();
    let fresher = id(&game, "fresher");
    let offered = |game: &Game<MemoryStorage>| -> Vec<String> {
        let all = game.actions_for(fresher).into_iter();
        all.map(|o| o.action).collect()
    };
    assert_eq!(offered(&game), ["deal_deck"]);
    ok(&act(&mut game, "deal_deck"));
    let now = offered(&game);
    assert!(now.contains(&"begin_run".to_string()), "{now:?}");
    assert!(now.contains(&"end_turn".to_string()), "{now:?}");
    assert!(!now.contains(&"deal_deck".to_string()), "{now:?}");
}

#[test]
fn the_list_of_a_deck_is_by_name_and_gives_nothing_of_its_order() {
    let mut game = campus(3);
    ok(&act(&mut game, "begin_run"));
    let ren = id(&game, "ren");
    let viewer = Viewer::player(Some(ren));
    let view = format!("{:?}", game.view_for("play", Some(ren), viewer).unwrap());
    let deck = &view[view.find("Your deck").unwrap()..];
    let deck = &deck[..deck.find("Piles").unwrap_or(deck.len())];
    let held: Vec<String> = list(&game, "deck")
        .into_iter()
        .map(|c| game.name(c))
        .collect();
    let mut sorted = held.clone();
    sorted.sort();
    assert_ne!(held, sorted, "this seed's deck happens to be in order");
    let mut from = 0;
    for name in sorted {
        let at = deck[from..]
            .find(&name)
            .unwrap_or_else(|| panic!("{name} out of order in {deck}"));
        from += at + name.len();
    }
}

#[test]
fn every_run_ends_and_no_card_is_ever_lost() {
    for seed in 1..40 {
        let game = play_to_the_end(seed);
        let held = list(&game, "hand").len()
            + list(&game, "deck").len()
            + list(&game, "discard").len()
            + list(&game, "tricks").len();
        assert_eq!(held, 12, "seed {seed}");
    }
}

/// The heaviest game the tests play stays well under the step budget, so
/// a change which makes ticks costlier shows here before any game is halted
/// (see The budget of steps in docs/engine/ticks.md).
#[test]
fn a_run_stays_well_under_the_step_budget() {
    for seed in 1..10 {
        play_to_the_end(seed);
    }
    let most = charming_rpg_engine::budget::most_used();
    assert!(most > 0, "the steps of a tick were counted");
    assert!(
        most <= charming_rpg_engine::budget::STEP_BUDGET / 10,
        "a tick used {most} steps, more than a tenth of the budget"
    );
}

#[test]
fn the_same_seed_plays_the_same_run() {
    let cool = |seed| {
        let game = play_to_the_end(seed);
        (
            number(&game, "COOL"),
            number(&game, "MOXIE"),
            list(&game, "hand"),
        )
    };
    assert_eq!(cool(3), cool(3));
}

fn patrol_at(game: &Game<MemoryStorage>, key: &str) -> Point {
    game.world().position(id(game, key)).unwrap()
}

fn numbers_of(game: &Game<MemoryStorage>, key: &str, attribute: &str) -> i64 {
    match game.attribute(id(game, key), attribute).unwrap() {
        Value::Number(n) => n.to_int().unwrap(),
        other => panic!("{attribute} is {other:?}"),
    }
}

fn step_to(game: &mut Game<MemoryStorage>, x: i64, y: i64) {
    let inputs = Inputs::from([(
        "route".to_string(),
        Input::Path {
            path: vec![p(x, y)],
            version: None,
        },
    )]);
    ok(&game.submit("run", &inputs).unwrap());
}

/// Ren out of the way on the rooftops, so patrols are left to themselves.
fn on_the_roof() -> Game<MemoryStorage> {
    let mut game = campus(1);
    ok(&act(&mut game, "begin_run"));
    step_to(&mut game, 0, 0);
    game
}

#[test]
fn a_patrol_walks_its_route_there_and_back_and_can_be_timed() {
    let mut game = on_the_roof();
    let mut seen = Vec::new();
    for _ in 0..6 {
        ok(&act(&mut game, "end_turn"));
        seen.push(patrol_at(&game, "hall_monitor").x.to_int().unwrap());
    }
    // 3 cells a turn from 14 to 6, stopping there, then back.
    assert_eq!(seen, [11, 8, 6, 9, 12, 14]);
}

#[test]
fn the_same_seed_or_not_a_patrol_does_the_same() {
    let walk = |seed| {
        let mut game = campus(seed);
        ok(&act(&mut game, "begin_run"));
        step_to(&mut game, 0, 0);
        for _ in 0..5 {
            ok(&act(&mut game, "end_turn"));
        }
        patrol_at(&game, "hall_monitor")
    };
    assert_eq!(walk(1), walk(99));
}

#[test]
fn a_wall_hides_a_runner_and_the_open_does_not() {
    let mut game = on_the_roof();
    // Up on the rooftops, behind a wall, nothing notices.
    for _ in 0..3 {
        ok(&act(&mut game, "end_turn"));
    }
    assert_eq!(
        game.attribute(id(&game, "hall_monitor"), "QUARRY").unwrap(),
        Value::Null
    );
}

/// Ren at the second obstacle on the central path, in the open, with the
/// Hall Monitor 3 cells away and coming.
fn in_the_open() -> Game<MemoryStorage> {
    in_the_open_seeded(1)
}

fn in_the_open_seeded(seed: u64) -> Game<MemoryStorage> {
    let mut game = campus(seed);
    ok(&act(&mut game, "begin_run"));
    run(&mut game, 21);
    attempt(&mut game);
    run(&mut game, 21);
    ok(&act(&mut game, "end_turn"));
    run(&mut game, 21);
    game
}

#[test]
fn a_patrol_spots_a_runner_in_front_of_it() {
    let game = in_the_open();
    assert_eq!(stands(&game), p(8, 1));
    assert_eq!(patrol_at(&game, "hall_monitor"), p(11, 1));
    assert_eq!(
        game.attribute(id(&game, "hall_monitor"), "QUARRY").unwrap(),
        Value::Entity(id(&game, "ren"))
    );
}

#[test]
fn a_patrol_does_not_see_behind_it() {
    // At x = 6 it turns for home, so Ren at x = 2 is behind it, and in range.
    let mut game = campus(1);
    ok(&act(&mut game, "begin_run"));
    run(&mut game, 2);
    for _ in 0..4 {
        ok(&act(&mut game, "end_turn"));
    }
    assert_eq!(patrol_at(&game, "hall_monitor"), p(9, 1));
    assert_eq!(numbers_of(&game, "hall_monitor", "ALERT"), 0);
}

/// `in_the_open`, then a turn on, with the Hall Monitor caught up.
fn in_a_battle() -> Game<MemoryStorage> {
    in_a_battle_seeded(1)
}

fn in_a_battle_seeded(seed: u64) -> Game<MemoryStorage> {
    let mut game = in_the_open_seeded(seed);
    attempt(&mut game);
    ok(&act(&mut game, "end_turn"));
    game
}

#[test]
fn a_bully_who_catches_a_runner_starts_a_card_battle() {
    let game = in_a_battle();
    let monitor = id(&game, "hall_monitor");
    assert_eq!(
        game.attribute(id(&game, "ren"), "FOE").unwrap(),
        Value::Entity(monitor)
    );
    assert!(!is_null(&game, "incoming"), "an attack is face up");
}

#[test]
fn no_moving_in_a_battle_and_each_round_uses_a_turn() {
    let mut game = in_a_battle();
    let at = stands(&game);
    let x = at.x.to_int().unwrap();
    let inputs = Inputs::from([(
        "route".to_string(),
        Input::Path {
            path: vec![p(x + 1, 1)],
            version: None,
        },
    )]);
    let refused = game.submit("run", &inputs).unwrap();
    assert!(matches!(refused, Outcome::Rejected { .. }), "{refused:?}");
    let up = act(&mut game, "end_turn");
    assert!(matches!(up, Outcome::Rejected { .. }), "{up:?}");
    attempt(&mut game);
    ok(&act(&mut game, "end_turn"));
    let ended = !is_null(&game, "incoming") || is_null(&game, "FOE");
    assert!(ended, "the next round has its attack");
}

#[test]
fn a_win_deals_with_the_bully_for_good_and_gains_its_cool() {
    let finished = (1..200).find_map(|seed| {
        let mut game = campus(seed);
        ok(&act(&mut game, "begin_run"));
        let mut won = false;
        for _ in 0..60 {
            if game.world().ended.is_some() {
                break;
            }
            let played = game.attribute(id(&game, "ren"), "PLAYED").unwrap() == Value::Bool(true);
            if !is_null(&game, "CAUGHT_BY") {
                ok(&act(&mut game, "own_up"));
            } else if !is_null(&game, "AGAINST") && !played {
                attempt(&mut game);
                won = won || numbers_of(&game, "hall_monitor", "NERVE") <= 0;
            } else if !is_null(&game, "FOE")
                || !is_null(&game, "FACING")
                || number(&game, "STEPS") == 0
            {
                ok(&act(&mut game, "end_turn"));
            } else {
                run(&mut game, 21);
            }
            if won {
                return Some(game);
            }
        }
        None
    });
    let game = finished.expect("a seed with a win");
    assert!(is_null(&game, "FOE"));
    assert_eq!(
        game.attribute(id(&game, "hall_monitor"), "DONE").unwrap(),
        Value::Bool(true)
    );
}

#[test]
fn giving_in_costs_moxie_and_stops_at_zero_cool_for_those_who_cannot_pay() {
    let mut game = in_a_battle();
    let moxie = number(&game, "MOXIE");
    ok(&act(&mut game, "give_in"));
    assert_eq!(number(&game, "MOXIE"), moxie - 2);
    assert!(is_null(&game, "FOE"));
    assert!(is_null(&game, "incoming"));

    let mut game = in_a_battle();
    let ren = id(&game, "ren");
    let set = |attribute: &str, n: i64| charming_rpg_engine::world::Edit::Set {
        entity: ren,
        attribute: attribute.to_string(),
        value: Value::whole(n),
    };
    game.edit(set("MOXIE", 1), None).unwrap();
    game.edit(set("COOL", 1), None).unwrap();
    ok(&act(&mut game, "give_in"));
    assert_eq!(number(&game, "COOL"), 0);
    assert_eq!(number(&game, "MOXIE"), 1);
    assert!(
        game.world().ended.is_none(),
        "giving in never ends the game"
    );
}

#[test]
fn fleeing_gets_away_and_sets_the_bully_on_alert_or_takes_the_hit() {
    let (mut got_away, mut grabbed) = (false, false);
    for seed in 1..60 {
        let mut game = in_a_battle_seeded(seed);
        if is_null(&game, "FOE") {
            continue;
        }
        let stunt = stunts_in_hand(&game)[0];
        ok(&game.submit("lead_stunt", &with_card(stunt)).unwrap());
        let at = stands(&game);
        let cool = number(&game, "COOL");
        let hit = match game.attribute(game_incoming(&game), "HIT").unwrap() {
            Value::Number(n) => n.to_int().unwrap(),
            other => panic!("{other:?}"),
        };
        let x = at.x.to_int().unwrap();
        let path = (1..=2).map(|s| p(x - s, 1)).collect();
        let inputs = Inputs::from([(
            "route".to_string(),
            Input::Path {
                path,
                version: None,
            },
        )]);
        let outcome = game.submit("flee", &inputs).unwrap();
        ok(&outcome);
        if is_null(&game, "FOE") {
            got_away = true;
            assert_ne!(stands(&game), at);
            assert_eq!(numbers_of(&game, "hall_monitor", "ALERT"), 2);
        } else {
            grabbed = true;
            assert_eq!(stands(&game), at);
            assert_eq!(number(&game, "COOL"), cool - hit);
        }
    }
    assert!(got_away && grabbed, "{got_away} {grabbed}");
}

fn game_incoming(game: &Game<MemoryStorage>) -> EntityId {
    match game.attribute(id(game, "ren"), "incoming").unwrap() {
        Value::Entity(e) => e,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_attack_deck_is_shuffled_at_the_start_of_a_run() {
    let orders: std::collections::BTreeSet<Vec<EntityId>> = (1..12)
        .map(|seed| {
            let mut game = campus(seed);
            ok(&act(&mut game, "begin_run"));
            let deck = id(&game, "minor_attacks");
            let pile = game.world().pile(deck, "cards");
            pile.iter().map(|e| e.id).collect()
        })
        .collect();
    assert!(orders.len() > 1, "every seed gave the same order");
}

#[test]
fn the_attack_deck_is_shared_and_keeps_every_card() {
    let game = in_a_battle();
    let deck = id(&game, "minor_attacks");
    let world = game.world();
    let held = world.pile(deck, "cards").len()
        + world.pile(deck, "discard").len()
        + usize::from(!is_null(&game, "incoming"));
    assert_eq!(held, 6);
}

#[test]
fn a_chase_lasts_two_turns_then_the_patrol_goes_back_to_its_route() {
    let mut game = campus(1);
    ok(&act(&mut game, "begin_run"));
    let (ren, map) = (id(&game, "ren"), id(&game, "campus"));
    let place = |entity, at| charming_rpg_engine::world::Edit::Place {
        entity,
        map: Some(map),
        at,
        facing: None,
    };
    // Out of range, then walked in: a GM's edit sets nothing off, so being put
    // down in plain view would not count as being seen.
    game.edit(place(ren, p(7, 2)), None).unwrap();
    step_to(&mut game, 8, 2);
    assert_eq!(
        game.attribute(id(&game, "ms_ward"), "QUARRY").unwrap(),
        Value::Entity(ren)
    );
    attempt(&mut game);
    ok(&act(&mut game, "end_turn"));
    assert_eq!(numbers_of(&game, "ms_ward", "ALERT"), 1);
    // Ren is suddenly far away, so the chase runs out.
    game.edit(place(ren, p(20, 0)), None).unwrap();
    ok(&act(&mut game, "end_turn"));
    assert_eq!(
        game.attribute(id(&game, "ms_ward"), "QUARRY").unwrap(),
        Value::Null
    );
    assert_eq!(numbers_of(&game, "ms_ward", "ALERT"), 0);
    let at = patrol_at(&game, "ms_ward");
    ok(&act(&mut game, "end_turn"));
    assert_ne!(patrol_at(&game, "ms_ward"), at, "it walks its route again");
}

#[test]
fn the_bell_goes_at_turn_seven() {
    let mut game = on_the_roof();
    let start = number(&game, "COOL");
    for _ in 0..6 {
        ok(&act(&mut game, "end_turn"));
    }
    assert_eq!(number(&game, "COOL"), start, "turn 7 is still free");
    ok(&act(&mut game, "end_turn"));
    assert_eq!(number(&game, "COOL"), start - 1, "turn 8 costs 1");
}

#[test]
fn with_no_stunt_in_hand_a_runner_can_take_a_pratfall() {
    let mut game = campus(1);
    ok(&act(&mut game, "begin_run"));
    run(&mut game, 21);
    let ren = id(&game, "ren");
    for stunt in stunts_in_hand(&game) {
        let edit = charming_rpg_engine::world::Edit::Move {
            entity: stunt,
            to: ren,
            holder: Some("discard".into()),
        };
        game.edit(edit, None).unwrap();
    }
    let cool = number(&game, "COOL");
    ok(&act(&mut game, "take_a_pratfall"));
    assert_eq!(number(&game, "COOL"), cool - 2);
    assert_eq!(game.attribute(ren, "FACING").unwrap(), Value::Null);
    assert_eq!(
        game.attribute(ren, "FAILED_ONE").unwrap(),
        Value::Bool(true)
    );
}

fn rivals(seed: u64) -> Game<MemoryStorage> {
    let defs = charming_rpg_dsl::load_game(
        &content("systems/Kinetic Campus"),
        &content("scenarios/campus_rivals"),
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    let mut game = Game::create_seeded(
        defs,
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        seed,
    )
    .unwrap();
    // Turns start with the first action, and this asks whose it is first.
    ok(&game.set_encounter(true, None).unwrap());
    game
}

fn as_who(game: &mut Game<MemoryStorage>, who: EntityId, action: &str, inputs: &Inputs) -> Outcome {
    game.submit_as(Some(who), action, inputs, Answerer::Player)
        .unwrap()
}

fn listed(game: &Game<MemoryStorage>, who: EntityId, holder: &str) -> Vec<EntityId> {
    let Value::List(items) = game.attribute(who, holder).unwrap() else {
        panic!("{holder}")
    };
    let ids = items.into_iter().map(|v| match v {
        Value::Entity(id) => id,
        other => panic!("{other:?}"),
    });
    ids.collect()
}

/// The options of one action for a character, by the entity each is on.
fn options(game: &Game<MemoryStorage>, who: EntityId, action: &str) -> Vec<Inputs> {
    let all = game.actions_for(who);
    let of = all
        .into_iter()
        .filter(|o| o.action == action && o.unavailable.is_none());
    of.map(|o| o.inputs).collect()
}

/// The inputs an action can be taken with, adding each option of its next
/// input to what is chosen so far (see Several inputs in docs/dsl/actions.md).
fn then(game: &Game<MemoryStorage>, who: EntityId, action: &str, chosen: &Inputs) -> Vec<Inputs> {
    let choosing = game
        .choosing(who, action, chosen, Answerer::Player)
        .unwrap();
    let Some(next) = choosing.next else {
        return Vec::new();
    };
    let with = |o: charming_rpg_engine::InputOption| {
        let mut inputs = chosen.clone();
        inputs.insert(next.name.clone(), o.input);
        inputs
    };
    next.options.into_iter().map(with).collect()
}

/// A runner's whole break: fill four spots, set a Trap, and get ready, ending
/// their turn. The first spot which takes each card is used.
fn take_break(game: &mut Game<MemoryStorage>, who: EntityId) {
    ok(&as_who(game, who, "draw_for_the_chain", &Inputs::new()));
    while number_of(game, who, "CHAIN") > 0 {
        // Only what has a free spot is offered, so this may run out early.
        let Some(card) = options(game, who, "place_obstacle").into_iter().next() else {
            break;
        };
        let spots = then(game, who, "place_obstacle", &card);
        ok(&as_who(game, who, "place_obstacle", &spots[0]));
    }
    let trap = listed(game, who, "drafted_traps")[0];
    let on = then(game, who, "place_trap", &with_card(trap));
    ok(&as_who(game, who, "place_trap", &on[0]));
    ok(&as_who(game, who, "begin_run", &Inputs::new()));
    ok(&as_who(game, who, "end_turn", &Inputs::new()));
}

fn number_of(game: &Game<MemoryStorage>, who: EntityId, attribute: &str) -> i64 {
    match game.attribute(who, attribute).unwrap() {
        Value::Number(n) => n.to_int().unwrap(),
        other => panic!("{attribute} is {other:?}"),
    }
}

/// Both rivals through the break, in the order of their turns.
fn after_the_break(seed: u64) -> Game<MemoryStorage> {
    let mut game = rivals(seed);
    let first = game.turn_of()[0];
    take_break(&mut game, first);
    let second = game.turn_of()[0];
    assert_ne!(first, second);
    take_break(&mut game, second);
    game
}

fn on_the_map(game: &Game<MemoryStorage>) -> Vec<EntityId> {
    let map = id(game, "campus");
    let all = game.world().contents(map);
    all.filter(|e| e.entity_type == "obstacle")
        .map(|e| e.id)
        .collect()
}

#[test]
fn a_break_fills_twelve_spots_between_players_and_stock() {
    let game = after_the_break(1);
    assert_eq!(on_the_map(&game).len(), 12);
    let built = on_the_map(&game)
        .into_iter()
        .filter(|o| game.attribute(*o, "BUILDER").unwrap() != Value::Null)
        .count();
    // Each places four, unless what they drew has run out of spots.
    assert!((4..=8).contains(&built), "{built}");
    let (ren, sam) = (id(&game, "ren"), id(&game, "sam"));
    for who in [ren, sam] {
        assert!(listed(&game, who, "drafted").is_empty());
        assert!(listed(&game, who, "drafted_traps").is_empty());
        assert_eq!(listed(&game, who, "hand").len(), 5);
    }
}

#[test]
fn every_seed_gets_through_the_break() {
    for seed in 1..40 {
        let game = after_the_break(seed);
        assert_eq!(on_the_map(&game).len(), 12, "seed {seed}");
    }
}

#[test]
fn a_card_placed_on_a_spot_must_match_its_tag() {
    let game = after_the_break(2);
    for o in on_the_map(&game) {
        // A region, named as its map names it (see MVP36.md)
        let Value::Block { name: spot, .. } = game.attribute(o, "SPOT").unwrap() else {
            panic!()
        };
        let lane = spot.split('_').next().unwrap().to_string();
        let index = spot.split('_').nth(1).unwrap();
        let key = format!("{lane}_spot_{index}");
        assert_eq!(
            game.attribute(o, "TAG").unwrap(),
            game.attribute(id(&game, &key), "TAG").unwrap(),
            "{spot}"
        );
    }
}

#[test]
fn only_a_trap_setter_knows_of_it_and_their_rival_is_told_nothing() {
    let game = after_the_break(1);
    let (ren, sam) = (id(&game, "ren"), id(&game, "sam"));
    let world = game.world();
    let mut traps = world.entities.iter().filter(|e| {
        e.entity_type == "trap"
            && e.location
                .as_ref()
                .is_some_and(|l| l.holder() == Some("trap"))
    });
    let trap = traps.next().expect("a trap on an obstacle").id;
    let Value::Entity(builder) = game.attribute(trap, "BUILDER").unwrap() else {
        panic!()
    };
    let rival = if builder == ren { sam } else { ren };
    assert!(game.can_see(trap, Viewer::player(Some(builder))));
    assert!(!game.can_see(trap, Viewer::player(Some(rival))));
}

#[test]
fn a_hidden_trap_changes_the_roll_but_not_what_a_rival_is_shown() {
    let game = after_the_break(1);
    let world = game.world();
    let trap = world
        .entities
        .iter()
        .find(|e| {
            e.entity_type == "trap"
                && e.location
                    .as_ref()
                    .is_some_and(|l| l.holder() == Some("trap"))
        })
        .unwrap();
    let on = trap.location.as_ref().unwrap().parent();
    let known = game.attribute(on, "KNOWN_DIFFICULTY").unwrap();
    let real = game.attribute(on, "REAL_DIFFICULTY").unwrap();
    assert_eq!(known, game.attribute(on, "DIFFICULTY").unwrap());
    assert_ne!(known, real);
}

#[test]
fn a_rivals_hand_stays_hidden() {
    let game = after_the_break(1);
    let (ren, sam) = (id(&game, "ren"), id(&game, "sam"));
    for card in listed(&game, ren, "hand") {
        assert!(game.can_see(card, Viewer::player(Some(ren))));
        assert!(!game.can_see(card, Viewer::player(Some(sam))));
    }
}

#[test]
fn acting_out_of_turn_is_refused() {
    let mut game = rivals(1);
    let first = game.turn_of()[0];
    let (ren, sam) = (id(&game, "ren"), id(&game, "sam"));
    let other = if first == ren { sam } else { ren };
    let refused = as_who(&mut game, other, "draw_for_the_chain", &Inputs::new());
    assert!(matches!(refused, Outcome::Rejected { .. }), "{refused:?}");
}

/// Runs a rival down their path to an obstacle, and plays at it.
#[test]
fn failing_a_rivals_obstacle_pays_them_and_your_own_pays_nothing() {
    let mut paid = false;
    for seed in 1..200 {
        let mut game = after_the_break(seed);
        let who = game.turn_of()[0];
        let row = game.world().position(who).unwrap().y.to_int().unwrap();
        let rival = if who == id(&game, "ren") {
            id(&game, "sam")
        } else {
            id(&game, "ren")
        };
        let path = (1..=3).map(|x| p(x, row)).collect();
        let inputs = Inputs::from([(
            "route".to_string(),
            Input::Path {
                path,
                version: None,
            },
        )]);
        ok(&game
            .submit_as(Some(who), "run", &inputs, Answerer::Player)
            .unwrap());
        let Value::Entity(obstacle) = game.attribute(who, "FACING").unwrap() else {
            continue;
        };
        if game.attribute(obstacle, "BUILDER").unwrap() != Value::Entity(rival) {
            continue;
        }
        let moxie = number_of(&game, rival, "MOXIE");
        let hand = listed(&game, who, "hand");
        let stunt = hand
            .into_iter()
            .find(|c| game.world().entity(*c).unwrap().entity_type == "stunt")
            .unwrap();
        ok(&as_who(&mut game, who, "lead_stunt", &with_card(stunt)));
        ok(&as_who(&mut game, who, "go_for_it", &Inputs::new()));
        if game.attribute(who, "FAILED_ONE").unwrap() == Value::Bool(true) {
            assert_eq!(number_of(&game, rival, "MOXIE"), moxie + 1);
            paid = true;
            break;
        }
    }
    assert!(paid, "no seed had a rival fail");
}

#[test]
fn two_rivals_play_a_whole_run_to_the_end() {
    for seed in 1..20 {
        let mut game = after_the_break(seed);
        play_rivals_to_the_end(&mut game);
        assert!(game.world().ended.is_some(), "seed {seed} never ended");
    }
}

/// The mover runs to the first spot on their row, and plays a stunt at it.
fn to_the_first_spot(game: &mut Game<MemoryStorage>, who: EntityId) -> EntityId {
    let at = game.world().position(who).unwrap();
    let (x, row) = (at.x.to_int().unwrap(), at.y.to_int().unwrap());
    let path = (x + 1..=3).map(|x| p(x, row)).collect();
    let inputs = Inputs::from([(
        "route".to_string(),
        Input::Path {
            path,
            version: None,
        },
    )]);
    ok(&game
        .submit_as(Some(who), "run", &inputs, Answerer::Player)
        .unwrap());
    match game.attribute(who, "FACING").unwrap() {
        Value::Entity(obstacle) => obstacle,
        other => panic!("{other:?}"),
    }
}

fn play_at_it(game: &mut Game<MemoryStorage>, who: EntityId) {
    let hand = listed(game, who, "hand");
    let stunt = hand
        .into_iter()
        .find(|c| game.world().entity(*c).unwrap().entity_type == "stunt")
        .unwrap();
    ok(&as_who(game, who, "lead_stunt", &with_card(stunt)));
    ok(&as_who(game, who, "go_for_it", &Inputs::new()));
}

#[test]
fn a_trap_goes_off_once_on_the_first_to_try_it() {
    let sprung = (1..300).find_map(|seed| {
        let mut game = after_the_break(seed);
        let who = game.turn_of()[0];
        let obstacle = to_the_first_spot(&mut game, who);
        let Value::Entity(trap) = game.attribute(obstacle, "trap").unwrap() else {
            return None;
        };
        if game.attribute(trap, "BUILDER").unwrap() == Value::Entity(who) {
            return None;
        }
        play_at_it(&mut game, who);
        Some((game, obstacle, trap))
    });
    let (game, obstacle, trap) = sprung.expect("a seed with a Trap on the first spot");
    assert_eq!(game.attribute(obstacle, "trap").unwrap(), Value::Null);
    let table = id(&game, "trap_table");
    assert!(
        game.world()
            .pile(table, "discard")
            .iter()
            .any(|e| e.id == trap)
    );
    assert_eq!(game.attribute(trap, "NOTICED").unwrap(), Value::Bool(true));
    assert_eq!(
        game.attribute(obstacle, "REAL_DIFFICULTY").unwrap(),
        game.attribute(obstacle, "DIFFICULTY").unwrap()
    );
}

#[test]
fn each_runner_faces_an_obstacle_for_themselves() {
    let mut game = after_the_break(1);
    let who = game.turn_of()[0];
    let obstacle = to_the_first_spot(&mut game, who);
    play_at_it(&mut game, who);
    ok(&as_who(&mut game, who, "end_turn", &Inputs::new()));
    let other = game.turn_of()[0];
    assert_ne!(other, who);
    // Put on the same path, two cells back.
    let row = game.world().position(who).unwrap().y;
    let row = row.to_int().unwrap();
    let edit = charming_rpg_engine::world::Edit::Place {
        entity: other,
        map: Some(id(&game, "campus")),
        at: p(1, row),
        facing: None,
    };
    game.edit(edit, None).unwrap();
    let met = to_the_first_spot(&mut game, other);
    assert_eq!(met, obstacle, "it was only behind the first runner");
}

#[test]
fn a_runner_who_is_out_can_still_end_their_turn() {
    let mut game = after_the_break(1);
    let who = game.turn_of()[0];
    // As in play, it happens during something they did.
    to_the_first_spot(&mut game, who);
    play_at_it(&mut game, who);
    let edit = charming_rpg_engine::world::Edit::Set {
        entity: who,
        attribute: "OUT".to_string(),
        value: Value::Bool(true),
    };
    game.edit(edit, None).unwrap();
    ok(&as_who(&mut game, who, "end_turn", &Inputs::new()));
    assert_ne!(game.turn_of()[0], who);
}

fn in_the_break(seed: u64) -> (Game<MemoryStorage>, EntityId) {
    let game = rivals(seed);
    let who = game.turn_of()[0];
    (game, who)
}

fn with_offer(game: &Game<MemoryStorage>, key: &str) -> Inputs {
    Inputs::from([("offer".to_string(), Input::Entity(id(game, key)))])
}

fn set_number(game: &mut Game<MemoryStorage>, who: EntityId, attribute: &str, n: i64) {
    let edit = charming_rpg_engine::world::Edit::Set {
        entity: who,
        attribute: attribute.to_string(),
        value: Value::whole(n),
    };
    ok(&game.edit(edit, None).unwrap());
}

#[test]
fn buying_a_card_makes_a_new_one_in_the_deck_for_moxie() {
    let (mut game, who) = in_the_break(1);
    let before = listed(&game, who, "deck").len();
    let inputs = with_offer(&game, "offer_sprint");
    ok(&as_who(&mut game, who, "buy_card", &inputs));
    assert_eq!(number_of(&game, who, "MOXIE"), 1);
    assert_eq!(listed(&game, who, "deck").len(), before + 1);
    let refused = as_who(&mut game, who, "buy_card", &inputs);
    assert!(matches!(refused, Outcome::Rejected { .. }), "{refused:?}");
}

#[test]
fn course_credit_unlocks_cards() {
    let (mut game, who) = in_the_break(1);
    set_number(&mut game, who, "MOXIE", 20);
    let inputs = with_offer(&game, "offer_double_twist");
    let refused = as_who(&mut game, who, "buy_card", &inputs);
    assert!(matches!(refused, Outcome::Rejected { .. }), "{refused:?}");
    set_number(&mut game, who, "CREDIT", 5);
    ok(&as_who(&mut game, who, "buy_card", &inputs));
    // It stays bought, even if Credit drops.
    set_number(&mut game, who, "CREDIT", 0);
    assert_eq!(listed(&game, who, "deck").len(), 13);
}

#[test]
fn clothing_changes_max_cool_and_cool_follows_it_down() {
    let (mut game, who) = in_the_break(1);
    set_number(&mut game, who, "MOXIE", 30);
    set_number(&mut game, who, "COOL", 10);
    let jacket = with_offer(&game, "offer_jacket");
    ok(&as_who(&mut game, who, "buy_clothing", &jacket));
    assert_eq!(number_of(&game, who, "MAX_COOL"), 12);
    let shoes = with_offer(&game, "offer_shoes");
    ok(&as_who(&mut game, who, "buy_clothing", &shoes));
    assert_eq!(number_of(&game, who, "MAX_COOL"), 11);
    let again = as_who(&mut game, who, "buy_clothing", &jacket);
    assert!(matches!(again, Outcome::Rejected { .. }), "{again:?}");
    set_number(&mut game, who, "COOL", 11);
    let item = listed(&game, who, "outfit")[0];
    let off = Inputs::from([("item".to_string(), Input::Entity(item))]);
    ok(&as_who(&mut game, who, "take_off", &off));
    // Taken off, it is gone from the world
    assert!(game.world().entity(item).is_none());
    assert_eq!(number_of(&game, who, "MAX_COOL"), 9);
    assert_eq!(number_of(&game, who, "COOL"), 9);
}

#[test]
fn exchanges_lose_value_and_are_limited() {
    let (mut game, who) = in_the_break(1);
    set_number(&mut game, who, "COOL", 10);
    ok(&as_who(
        &mut game,
        who,
        "trade_on_reputation",
        &Inputs::new(),
    ));
    assert_eq!(number_of(&game, who, "COOL"), 7);
    assert_eq!(number_of(&game, who, "MOXIE"), 7);
    // 4 would be under half of 10.
    let refused = as_who(&mut game, who, "trade_on_reputation", &Inputs::new());
    assert!(matches!(refused, Outcome::Rejected { .. }), "{refused:?}");
    ok(&as_who(&mut game, who, "hang_out", &Inputs::new()));
    ok(&as_who(&mut game, who, "hang_out", &Inputs::new()));
    assert_eq!(number_of(&game, who, "COOL"), 9);
    assert_eq!(number_of(&game, who, "MOXIE"), 3);
    let third = as_who(&mut game, who, "hang_out", &Inputs::new());
    assert!(matches!(third, Outcome::Rejected { .. }), "{third:?}");
}

#[test]
fn a_second_skill_needs_course_credit() {
    let (mut game, who) = in_the_break(1);
    set_number(&mut game, who, "MOXIE", 30);
    let skill = {
        let ren = id(&game, "ren");
        with_offer(
            &game,
            if who == ren {
                "offer_acrobatics"
            } else {
                "offer_track"
            },
        )
    };
    let refused = as_who(&mut game, who, "learn_skill", &skill);
    assert!(matches!(refused, Outcome::Rejected { .. }), "{refused:?}");
    set_number(&mut game, who, "CREDIT", 2);
    ok(&as_who(&mut game, who, "learn_skill", &skill));
    assert_eq!(number_of(&game, who, "MOXIE"), 20);
}

/// Plays a whole run with no thought, for both rivals.
fn play_rivals_to_the_end(game: &mut Game<MemoryStorage>) {
    for _ in 0..600 {
        if game.world().ended.is_some() {
            return;
        }
        let who = game.turn_of()[0];
        let out = game.attribute(who, "OUT").unwrap() == Value::Bool(true);
        let played = game.attribute(who, "PLAYED").unwrap() == Value::Bool(true);
        let against = game.attribute(who, "AGAINST").unwrap() != Value::Null;
        let foe = game.attribute(who, "FOE").unwrap() != Value::Null;
        let facing = game.attribute(who, "FACING").unwrap() != Value::Null;
        let collared = game.attribute(who, "CAUGHT_BY").unwrap() != Value::Null;
        if collared && !out {
            ok(&as_who(game, who, "own_up", &Inputs::new()));
        } else if !out && against && !played {
            play_at_it(game, who);
        } else if out || foe || facing || number_of(game, who, "STEPS") == 0 {
            ok(&as_who(game, who, "end_turn", &Inputs::new()));
        } else {
            let at = game.world().position(who).unwrap();
            let (x, y) = (at.x.to_int().unwrap(), at.y.to_int().unwrap());
            let steps = number_of(game, who, "STEPS").min(21 - x);
            let path = (1..=steps).map(|s| p(x + s, y)).collect();
            let inputs = Inputs::from([(
                "route".to_string(),
                Input::Path {
                    path,
                    version: None,
                },
            )]);
            ok(&game
                .submit_as(Some(who), "run", &inputs, Answerer::Player)
                .unwrap());
        }
    }
    panic!("the run did not end");
}

fn next_run(game: &mut Game<MemoryStorage>) {
    let defs = charming_rpg_dsl::load_game(
        &content("systems/Kinetic Campus"),
        &content("scenarios/campus_rivals"),
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    game.start_scenario(defs).unwrap();
}

#[test]
fn the_next_run_carries_what_a_character_earned_and_resets_the_campus() {
    let mut game = after_the_break(3);
    let (ren, sam) = (id(&game, "ren"), id(&game, "sam"));
    play_rivals_to_the_end(&mut game);
    let moxie = number_of(&game, ren, "MOXIE");
    let cool = number_of(&game, ren, "COOL");
    next_run(&mut game);
    assert_eq!(game.world().ended, None, "the next run has not ended");
    assert_eq!(number_of(&game, ren, "MOXIE"), moxie);
    assert_eq!(number_of(&game, ren, "COOL"), cool);
    assert_eq!(number_of(&game, ren, "RUNS_DONE"), 1);
    assert_eq!(game.world().position(ren), Some(p(0, 0)));
    assert_eq!(game.world().position(sam), Some(p(0, 2)));
    assert_eq!(patrol_at(&game, "hall_monitor"), p(14, 1));
    assert_eq!(numbers_of(&game, "hall_monitor", "NERVE"), 4);
    assert!(on_the_map(&game).is_empty(), "the campus is clear");
    for s in ["roof_spot_1", "stage_spot_3", "books_spot_4"] {
        assert_eq!(
            game.attribute(id(&game, s), "FILLED").unwrap(),
            Value::Bool(false)
        );
    }
}

#[test]
fn a_bought_card_carries_into_the_next_run_and_can_be_drawn() {
    let (mut game, who) = in_the_break(3);
    let inputs = with_offer(&game, "offer_sprint");
    ok(&as_who(&mut game, who, "buy_card", &inputs));
    take_break(&mut game, who);
    let second = game.turn_of()[0];
    take_break(&mut game, second);
    play_rivals_to_the_end(&mut game);
    next_run(&mut game);
    ok(&game.set_encounter(true, None).unwrap());
    let first = game.turn_of()[0];
    take_break(&mut game, first);
    let other = game.turn_of()[0];
    take_break(&mut game, other);
    assert_eq!(on_the_map(&game).len(), 12);
    let held = listed(&game, who, "deck").len() + listed(&game, who, "hand").len();
    assert_eq!(held, 13);
    assert!(listed(&game, who, "discard").is_empty());
}

#[test]
fn a_semester_is_four_runs() {
    let mut game = after_the_break(5);
    let ren = id(&game, "ren");
    // Three more runs after the first, and the world goes on after each.
    for run in 1..=3 {
        play_rivals_to_the_end(&mut game);
        next_run(&mut game);
        assert_eq!(number_of(&game, ren, "RUNS_DONE"), run);
        assert_eq!(game.world().ended, None, "after {run} runs");
        ok(&game.set_encounter(true, None).unwrap());
        let first = game.turn_of()[0];
        take_break(&mut game, first);
        let other = game.turn_of()[0];
        take_break(&mut game, other);
    }
    // That was the fourth. Starting another ends the semester.
    play_rivals_to_the_end(&mut game);
    next_run(&mut game);
    assert_eq!(number_of(&game, ren, "RUNS_DONE"), 4);
    assert!(game.world().ended.is_some(), "the semester goes on");
}

#[test]
fn detention_takes_probation_off_and_costs_the_next_run() {
    let (mut game, who) = in_the_break(1);
    set_number(&mut game, who, "PROBATION", 2);
    ok(&as_who(&mut game, who, "detention", &Inputs::new()));
    assert_eq!(number_of(&game, who, "PROBATION"), 1);
    take_break(&mut game, who);
    let other = game.turn_of()[0];
    take_break(&mut game, other);
    assert_eq!(game.attribute(who, "OUT").unwrap(), Value::Bool(true));
    assert_eq!(game.turn_of(), vec![other]);
}

/// Ren in the library, where Ms Ward has only to reach them.
fn caught_by_ward() -> Game<MemoryStorage> {
    let mut game = campus(1);
    ok(&act(&mut game, "begin_run"));
    let edit = charming_rpg_engine::world::Edit::Place {
        entity: id(&game, "ren"),
        map: Some(id(&game, "campus")),
        at: p(13, 2),
        facing: None,
    };
    game.edit(edit, None).unwrap();
    step_to(&mut game, 14, 2);
    ok(&act(&mut game, "end_turn"));
    assert!(!is_null(&game, "CAUGHT_BY"), "not caught");
    game
}

#[test]
fn a_teacher_holds_a_runner_until_they_answer() {
    let mut game = caught_by_ward();
    let up = act(&mut game, "end_turn");
    assert!(matches!(up, Outcome::Rejected { .. }), "{up:?}");
    ok(&act(&mut game, "own_up"));
    assert!(is_null(&game, "CAUGHT_BY"));
    assert!(number(&game, "PROBATION") >= 1);
    assert!(is_null(&game, "penalty"), "a Penalty applies at once");
    let table = id(&game, "penalties");
    assert_eq!(game.world().pile(table, "discard").len(), 1);
}

#[test]
fn moxie_gets_round_a_teacher() {
    let mut game = caught_by_ward();
    let moxie = number(&game, "MOXIE");
    ok(&act(&mut game, "talk_your_way_out"));
    assert_eq!(number(&game, "MOXIE"), moxie - 3);
    assert_eq!(number(&game, "PROBATION"), 0);
}

#[test]
fn fighting_a_teacher_is_misconduct_and_a_battle() {
    let mut game = caught_by_ward();
    ok(&act(&mut game, "fight_the_teacher"));
    assert_eq!(number(&game, "PROBATION"), 2);
    assert!(!is_null(&game, "FOE"));
    assert!(!is_null(&game, "incoming"));
}

#[test]
fn five_probation_is_expulsion() {
    let mut game = caught_by_ward();
    let ren = id(&game, "ren");
    set_number(&mut game, ren, "PROBATION", 3);
    ok(&act(&mut game, "fight_the_teacher"));
    assert_eq!(number(&game, "PROBATION"), 5);
    assert!(game.world().ended.is_some(), "still enrolled");
}

#[test]
fn a_quest_pays_credit_and_moxie_for_carrying_it_across() {
    let mut paid = false;
    for seed in 1..60 {
        let mut game = rivals(seed);
        let who = game.turn_of()[0];
        let quest = id(&game, "deliver_homework");
        let inputs = Inputs::from([("quest".to_string(), Input::Entity(quest))]);
        ok(&as_who(&mut game, who, "take_quest", &inputs));
        // Straight to the far gate, by way of the pick up, with nothing else.
        set_number(&mut game, who, "COOL", 10);
        let edit = |at| charming_rpg_engine::world::Edit::Place {
            entity: who,
            map: Some(id(&game, "campus")),
            at,
            facing: None,
        };
        let to_pick_up = edit(p(14, 0));
        let to_the_gate = edit(p(20, 0));
        take_break(&mut game, who);
        let other = game.turn_of()[0];
        take_break(&mut game, other);
        let moxie = number_of(&game, who, "MOXIE");
        game.edit(to_pick_up, None).unwrap();
        while game.turn_of()[0] != who {
            let them = game.turn_of()[0];
            ok(&as_who(&mut game, them, "end_turn", &Inputs::new()));
        }
        one_step(&mut game, who, 15, 0);
        if game.attribute(who, "CARRYING").unwrap() != Value::Bool(true) {
            continue;
        }
        game.edit(to_the_gate, None).unwrap();
        one_step(&mut game, who, 21, 0);
        assert_eq!(number_of(&game, who, "CREDIT"), 1);
        assert_eq!(number_of(&game, who, "MOXIE"), moxie + 4);
        paid = true;
        break;
    }
    assert!(paid, "no seed got there");
}

fn one_step(game: &mut Game<MemoryStorage>, who: EntityId, x: i64, y: i64) {
    let inputs = Inputs::from([(
        "route".to_string(),
        Input::Path {
            path: vec![p(x, y)],
            version: None,
        },
    )]);
    ok(&game
        .submit_as(Some(who), "run", &inputs, Answerer::Player)
        .unwrap());
}

#[test]
fn a_made_character_finishes_a_draft_and_collects_a_deck_by_their_group() {
    use charming_rpg_engine::draft::{self, Request};
    let defs = charming_rpg_dsl::load_game(
        &content("systems/Kinetic Campus"),
        &content("scenarios/campus_enrol"),
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    let mut made = draft::new_draft(&defs, 1).unwrap();
    let name = Request::Text { text: "Pat".into() };
    draft::choose(&defs, &mut made, "name", &name).unwrap();
    let pick = |chosen: &str| Request::Picked {
        chosen: vec![chosen.to_string()],
    };
    draft::choose(&defs, &mut made, "group", &pick("swot")).unwrap();
    let refused = draft::choose(&defs, &mut made, "skill", &pick("pick_track"));
    assert!(refused.is_err(), "that skill is not for a Swot");
    draft::choose(&defs, &mut made, "skill", &pick("pick_debate")).unwrap();
    draft::finish(&defs, &made).unwrap();

    let mut game =
        Game::create_seeded(defs, MemoryStorage::default(), Box::new(FixedClock(0)), 1).unwrap();
    let fresher = id(&game, "fresher");
    assert_eq!(
        game.attribute(fresher, "IN_GROUP").unwrap(),
        Value::String("none yet".into()),
        "the seat leaves room for what is brought to it"
    );
    ok(&act(&mut game, "deal_deck"));
    let deck = listed(&game, fresher, "deck");
    assert_eq!(deck.len(), 12);
    let of_type = |t: &str| {
        let d = deck.iter().map(|c| game.world().entity(*c).unwrap());
        d.filter(|e| e.entity_type == t).count()
    };
    assert_eq!((of_type("stunt"), of_type("trick")), (8, 4));
}

#[test]
fn ending_a_turn_by_the_page_button_does_not_dodge_an_attack() {
    let mut game = in_a_battle();
    let ren = id(&game, "ren");
    let cool = number(&game, "COOL");
    let attack = game_incoming(&game);
    let landed = match game.attribute(attack, "HIT").unwrap() {
        Value::Number(n) => n.to_int().unwrap(),
        other => panic!("{other:?}"),
    };
    ok(&game.end_turn(Some(ren), Answerer::Player).unwrap());
    assert_eq!(number(&game, "COOL"), cool - landed);
    assert!(!is_null(&game, "incoming"), "the next round has its attack");
}

fn load_rivals_like(scenario: &str, seed: u64) -> Game<MemoryStorage> {
    let defs = charming_rpg_dsl::load_game(
        &content("systems/Kinetic Campus"),
        &content(&format!("scenarios/{scenario}")),
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    let mut game = Game::create_seeded(
        defs,
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        seed,
    )
    .unwrap();
    ok(&game.set_encounter(true, None).unwrap());
    game
}

#[test]
fn four_players_fill_two_spots_each_and_finish_a_run() {
    let mut game = load_rivals_like("campus_crowd", 2);
    for _ in 0..4 {
        let who = game.turn_of()[0];
        take_break(&mut game, who);
    }
    assert_eq!(on_the_map(&game).len(), 12);
    let built = on_the_map(&game)
        .into_iter()
        .filter(|o| game.attribute(*o, "BUILDER").unwrap() != Value::Null)
        .count();
    assert_eq!(built, 8);
    play_rivals_to_the_end(&mut game);
    assert!(game.world().ended.is_some());
}

#[test]
fn a_card_can_be_taken_from_the_discard_pile_once_for_moxie() {
    let (mut game, who) = in_the_break(1);
    ok(&as_who(
        &mut game,
        who,
        "draw_for_the_chain",
        &Inputs::new(),
    ));
    let table = id(&game, "obstacle_table");
    let cards = game.world().pile(table, "cards")[0].id;
    let edit = charming_rpg_engine::world::Edit::Move {
        entity: cards,
        to: table,
        holder: Some("discard".into()),
    };
    ok(&game.edit(edit, None).unwrap());
    let moxie = number_of(&game, who, "MOXIE");
    let before = listed(&game, who, "drafted").len();
    ok(&as_who(
        &mut game,
        who,
        "swap_from_discard",
        &with_card(cards),
    ));
    assert_eq!(number_of(&game, who, "MOXIE"), moxie - 1);
    assert_eq!(listed(&game, who, "drafted").len(), before + 1);
    assert!(options(&game, who, "swap_from_discard").is_empty());
}

#[test]
fn a_runner_can_replace_a_stock_obstacle_on_their_path_with_their_own() {
    let found = (1..200).find_map(|seed| {
        let mut game = rivals(seed);
        let first = game.turn_of()[0];
        ok(&as_who(
            &mut game,
            first,
            "draw_for_the_chain",
            &Inputs::new(),
        ));
        for _ in 0..4 {
            let card = options(&game, first, "place_obstacle").first()?.clone();
            let spots = then(&game, first, "place_obstacle", &card);
            ok(&as_who(&mut game, first, "place_obstacle", spots.last()?));
        }
        let keep = listed(&game, first, "drafted");
        let card = *keep.first()?;
        ok(&as_who(
            &mut game,
            first,
            "keep_in_reserve",
            &with_card(card),
        ));
        ok(&as_who(&mut game, first, "begin_run", &Inputs::new()));
        ok(&as_who(&mut game, first, "end_turn", &Inputs::new()));
        let second = game.turn_of()[0];
        take_break(&mut game, second);
        while game.turn_of()[0] != first {
            let them = game.turn_of()[0];
            ok(&as_who(&mut game, them, "end_turn", &Inputs::new()));
        }
        let choices = options(&game, first, "replace_stock");
        Some((game, first, choices.first()?.clone()))
    });
    let (mut game, who, choice) = found.expect("a seed with something to replace");
    let Some(Input::Entity(old)) = choice.get("obstacle") else {
        panic!("{choice:?}")
    };
    let old = *old;
    let at = game.world().position(old).unwrap();
    ok(&as_who(&mut game, who, "replace_stock", &choice));
    assert!(game.world().entity(old).is_none());
    let there: Vec<EntityId> = on_the_map(&game)
        .into_iter()
        .filter(|o| game.world().position(*o) == Some(at))
        .collect();
    assert_eq!(there.len(), 1);
    assert_eq!(
        game.attribute(there[0], "BUILDER").unwrap(),
        Value::Entity(who)
    );
    assert!(
        options(&game, who, "replace_stock").is_empty(),
        "once a run"
    );
}

#[test]
fn a_patrol_leaves_a_trap_nobody_owns_at_its_marked_waypoint() {
    let mut game = after_the_break(1);
    for _ in 0..10 {
        let who = game.turn_of()[0];
        ok(&as_who(&mut game, who, "end_turn", &Inputs::new()));
    }
    let world = game.world();
    let laid = world.entities.iter().find(|e| {
        e.entity_type == "trap"
            && e.location
                .as_ref()
                .is_some_and(|l| l.holder() == Some("trap"))
            && e.stored.get("BUILDER") == Some(&Value::Null)
    });
    let trap = laid.expect("a patrol's Trap").id;
    let (ren, sam) = (id(&game, "ren"), id(&game, "sam"));
    assert!(!game.can_see(trap, Viewer::player(Some(ren))));
    assert!(!game.can_see(trap, Viewer::player(Some(sam))));
    assert_eq!(
        game.attribute(trap, "HOME").unwrap(),
        Value::Entity(id(&game, "trap_table"))
    );
}

#[test]
fn graduating_needs_credit_and_little_probation() {
    let mut game = after_the_break(5);
    let (ren, sam) = (id(&game, "ren"), id(&game, "sam"));
    set_number(&mut game, ren, "RUNS_DONE", 3);
    set_number(&mut game, sam, "RUNS_DONE", 3);
    set_number(&mut game, ren, "CREDIT", 8);
    set_number(&mut game, sam, "CREDIT", 8);
    set_number(&mut game, sam, "PROBATION", 3);
    play_rivals_to_the_end(&mut game);
    next_run(&mut game);
    let ended = game.world().ended.clone().expect("it is over");
    let text = format!("{ended:?}");
    assert!(
        text.contains("Graduating") && text.contains("Ren"),
        "{text}"
    );
    assert!(
        !text.contains("Graduating: Sam") && !text.contains(", Sam."),
        "{text}"
    );
}

#[test]
fn a_stock_obstacle_in_plain_sight_turns_over_at_once() {
    let game = after_the_break(2);
    for who in [id(&game, "ren"), id(&game, "sam")] {
        let row = game.world().position(who).unwrap().y;
        for o in on_the_map(&game) {
            if game.world().position(o).unwrap().y == row {
                assert_eq!(
                    game.attribute(o, "FACE_UP").unwrap(),
                    Value::Bool(true),
                    "{} is on their own path",
                    game.name(o)
                );
            }
        }
    }
}

#[test]
fn a_starting_deck_leans_to_the_in_group() {
    let leaning = |group: &str, tag: &str| {
        let defs = charming_rpg_dsl::load_game(
            &content("systems/Kinetic Campus"),
            &content("scenarios/campus_enrol"),
        )
        .unwrap();
        let mut game =
            Game::create_seeded(defs, MemoryStorage::default(), Box::new(FixedClock(0)), 1)
                .unwrap();
        let fresher = id(&game, "fresher");
        let edit = charming_rpg_engine::world::Edit::Create {
            description: None,
            key: None,
            name: group.to_string(),
            entity_type: None,
            definition: Some(group.to_lowercase()),
            location: None,
            holder: None,
            values: Default::default(),
        };
        ok(&game.edit(edit, None).unwrap());
        let made = game.world().entities.last().unwrap().id;
        let into = charming_rpg_engine::world::Edit::Move {
            entity: made,
            to: fresher,
            holder: Some("group".into()),
        };
        ok(&game.edit(into, None).unwrap());
        ok(&act(&mut game, "deal_deck"));
        let deck = listed(&game, fresher, "deck");
        let stunts = deck
            .iter()
            .filter(|c| game.world().entity(**c).unwrap().entity_type == "stunt");
        stunts
            .filter(|c| game.attribute(**c, "TAG").unwrap() == Value::String(tag.into()))
            .count()
    };
    assert_eq!(leaning("Swot", "Academic"), 5);
    assert_eq!(leaning("Jock", "Physical"), 5);
    assert_eq!(leaning("Loser", "Physical"), 3);
}

#[test]
fn a_look_at_an_obstacle_gives_nothing_of_a_hidden_trap() {
    let game = after_the_break(1);
    let trap = game
        .world()
        .entities
        .iter()
        .find(|e| {
            e.entity_type == "trap"
                && e.location
                    .as_ref()
                    .is_some_and(|l| l.holder() == Some("trap"))
        })
        .unwrap();
    let obstacle = trap.location.as_ref().unwrap().parent();
    let Value::Entity(builder) = game.attribute(trap.id, "BUILDER").unwrap() else {
        panic!()
    };
    let rival = if builder == id(&game, "ren") {
        id(&game, "sam")
    } else {
        id(&game, "ren")
    };
    let seen = format!(
        "{:?}",
        game.look_for(obstacle, Viewer::player(Some(rival)))
            .unwrap()
    );
    let name = game.name(trap.id);
    assert!(!seen.contains(&name), "{seen}");
    assert!(!seen.contains("REAL"), "{seen}");
    let difficulty = game.attribute(obstacle, "REAL_DIFFICULTY").unwrap();
    let Value::Number(real) = difficulty else {
        panic!()
    };
    assert!(!seen.contains(&format!("Difficulty {real}")), "{seen}");
}

#[test]
fn a_library_character_keeps_what_is_theirs_and_leaves_the_seats_wiring() {
    let mut game = campus(1);
    let ren = id(&game, "ren");
    let table = game.attribute(ren, "PENALTIES").unwrap();
    assert_ne!(table, Value::Null);
    let attributes = std::collections::BTreeMap::from([
        ("COOL".to_string(), Value::whole(7)),
        ("PENALTIES".to_string(), Value::Null),
        ("START".to_string(), Value::Null),
        ("CHAIN".to_string(), Value::whole(9)),
    ]);
    let fit = game.fit_character(ren, &attributes, &[]);
    assert!(fit.left_out.is_empty(), "{:?}", fit.left_out);
    ok(&game
        .seat_character(ren, "Bob", &attributes, &[], None, &[])
        .unwrap());
    assert_eq!(number(&game, "COOL"), 7);
    assert_eq!(game.attribute(ren, "PENALTIES").unwrap(), table);
    assert_eq!(number(&game, "CHAIN"), 0);
    assert_eq!(game.name(ren), "Bob");
}

#[test]
fn a_seat_with_a_deck_is_not_offered_a_second_one() {
    let game = campus(1);
    let ren = id(&game, "ren");
    let all = game.actions_for(ren).into_iter();
    let offered: Vec<String> = all.map(|o| o.action).collect();
    assert!(!offered.contains(&"deal_deck".to_string()), "{offered:?}");
    assert!(offered.contains(&"begin_run".to_string()), "{offered:?}");
}
