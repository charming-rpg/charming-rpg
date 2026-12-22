//! Pipsqueak's mice on a map: walking by the rules with free move off, what a
//! party sees together, and the free actions of a mouse's gear (see
//! `content/systems/pipsqueak/moving.charmrpg`).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::geometry::Point;
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::Answerer;
use charming_rpg_engine::world::{Edit, EntityId, Input, Inputs, Value};
use charming_rpg_engine::{Game, Outcome, Viewer};

mod support;
use support::{accepted, content, id};

fn bell(seed: u64) -> Game<MemoryStorage> {
    let defs = support::load_cached(
        &content("systems/pipsqueak"),
        &content("scenarios/pipsqueak_bell"),
    );
    let mut game = Game::create_seeded(
        defs,
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        seed,
    )
    .unwrap();
    accepted(game.run_chapter_event().unwrap());
    game
}

fn put(game: &mut Game<MemoryStorage>, who: &str, to: &str) {
    let (entity, to) = (id(game, who), id(game, to));
    let edit = Edit::Move {
        entity,
        to,
        holder: None,
    };
    accepted(game.edit(edit, None).unwrap());
}

fn stand(game: &mut Game<MemoryStorage>, who: &str, at: (i64, i64)) {
    let entity = id(game, who);
    let edit = Edit::Place {
        entity,
        map: None,
        at: support::p(at.0, at.1),
        facing: None,
    };
    accepted(game.edit(edit, None).unwrap());
}

fn number(game: &Game<MemoryStorage>, who: &str, attribute: &str) -> i64 {
    match game.attribute(id(game, who), attribute).unwrap() {
        Value::Number(n) => n.to_int().unwrap(),
        other => panic!("{attribute} is {other:?}"),
    }
}

/// Nettle is in the drain mouth of the toolshed's cellar, at (2, 21).
fn in_the_cellar() -> Game<MemoryStorage> {
    let mut game = bell(3);
    for who in ["nettle", "bramble", "tuck"] {
        put(&mut game, who, "toolshed");
    }
    stand(&mut game, "nettle", (2, 21));
    stand(&mut game, "bramble", (3, 22));
    stand(&mut game, "tuck", (2, 23));
    // The cellar is dark, and a mouse walks where it can see
    let light = id(&game, "nettle_torches");
    let nettle = id(&game, "nettle");
    accepted(
        game.submit_as(
            Some(nettle),
            "light",
            &Inputs::from([("light".to_string(), Input::Entity(light))]),
            Answerer::Player,
        )
        .unwrap(),
    );
    game
}

/// A walk along the drain mouth's rows: east along row 21, back along row 20.
fn route(steps: usize) -> Vec<Point> {
    let mut cells: Vec<(i64, i64)> = (3..=8).map(|x| (x, 21)).collect();
    cells.extend((1..=8).rev().map(|x| (x, 20)));
    cells
        .into_iter()
        .take(steps)
        .map(|(x, y)| Point::whole(x, y).unwrap())
        .collect()
}

fn walk(game: &mut Game<MemoryStorage>, who: &str, steps: usize) -> Outcome {
    let who = id(game, who);
    let route = Input::Path {
        path: route(steps),
        version: None,
    };
    game.submit_as(
        Some(who),
        "walk",
        &Inputs::from([("route".to_string(), route)]),
        Answerer::Player,
    )
    .unwrap()
}

fn offered(game: &Game<MemoryStorage>, who: &str, action: &str) -> bool {
    let who: EntityId = id(game, who);
    game.actions_for(who).iter().any(|o| o.action == action)
}

#[test]
fn a_mouse_walks_as_far_as_it_likes_out_of_a_fight_and_asks_for_no_time() {
    let mut game = in_the_cellar();
    assert!(offered(&game, "nettle", "walk"), "a walk is offered");
    // Fourteen cells, more than the 12" of a fight's turn
    accepted(walk(&mut game, "nettle", 14));
    assert!(game.time_request().is_none(), "a walk asks for no time");
    let at = game.world().position(id(&game, "nettle"));
    assert_eq!(at, Some(Point::whole(1, 20).unwrap()));
}

#[test]
fn in_a_fight_a_turn_moves_12_inches_and_no_more() {
    let mut game = in_the_cellar();
    accepted(game.set_encounter(true, None).unwrap());
    // Whoever has the turn goes to where the route starts
    let mover = *game.turn_of().first().expect("someone has the turn");
    let who = game.world().entity(mover).unwrap().key.clone().unwrap();
    stand(&mut game, &who, (2, 21));
    if who != "nettle" {
        stand(&mut game, "nettle", (2, 24));
    }
    assert_eq!(number(&game, &who, "MOVE_LEFT"), 12);
    // Past 12" is refused, as the route's limit
    assert!(
        matches!(walk(&mut game, &who, 13), Outcome::Rejected { .. }),
        "13 inches is more than a turn's move"
    );
    accepted(walk(&mut game, &who, 12));
    assert_eq!(number(&game, &who, "MOVE_LEFT"), 0);
    assert!(!offered(&game, &who, "walk"), "nothing left to walk with");
}

#[test]
fn friends_out_of_the_light_are_seen_by_the_party() {
    let mut game = in_the_cellar();
    // Tuck is far from Nettle, but carries a lit torch of his own
    stand(&mut game, "tuck", (36, 3));
    let nettle = Viewer::player(Some(id(&game, "nettle")));
    let tuck = id(&game, "tuck");
    let outcome = {
        let who = id(&game, "tuck");
        let light = id(&game, "tuck_torches");
        game.submit_as(
            Some(who),
            "light",
            &Inputs::from([("light".to_string(), Input::Entity(light))]),
            Answerer::Player,
        )
        .unwrap()
    };
    accepted(outcome);
    assert!(
        game.can_see(tuck, nettle),
        "Nettle sees what Tuck sees: his light is the party's"
    );
}

#[test]
fn a_creature_is_not_on_the_party_side_and_moves_12_inches() {
    let game = bell(3);
    assert_eq!(number(&game, "rat_1", "MOVE"), 12);
    assert_eq!(number(&game, "nettle", "MOVE"), 12);
    let side = |who: &str| game.attribute(id(&game, who), "SIDE").unwrap();
    assert_eq!(side("nettle"), Value::String("party".into()));
    assert_eq!(side("rat_1"), Value::String("foes".into()));
}

fn do_it(game: &mut Game<MemoryStorage>, action: &str, inputs: &[(&str, EntityId)]) {
    let nettle = id(game, "nettle");
    let given: Inputs = inputs
        .iter()
        .map(|(k, v)| (k.to_string(), Input::Entity(*v)))
        .collect();
    accepted(
        game.submit_as(Some(nettle), action, &given, Answerer::Player)
            .unwrap(),
    );
    assert!(
        game.time_request().is_none(),
        "{action} asks the GM for no round"
    );
}

#[test]
fn gear_and_lights_are_free_out_of_a_fight_and_ask_for_no_round() {
    let mut game = in_the_cellar();
    let nettle = id(&game, "nettle");
    let torch = id(&game, "nettle_torches");
    let Value::Entity(held) = game.attribute(nettle, "main_paw").unwrap() else {
        panic!("Nettle holds something in her main paw");
    };
    do_it(&mut game, "stow", &[("item", held)]);
    // Out of a fight, finding it in the pack is no round either
    let given = Inputs::from([
        ("item".to_string(), Input::Entity(held)),
        (
            "where".to_string(),
            Input::Value {
                value: Value::String("Main paw".into()),
            },
        ),
    ]);
    accepted(
        game.submit_as(Some(nettle), "take_from_pack", &given, Answerer::Player)
            .unwrap(),
    );
    assert!(game.time_request().is_none(), "no round for the pack");
    do_it(&mut game, "snuff", &[("light", torch)]);
    do_it(&mut game, "light", &[("light", torch)]);
}

#[test]
fn a_bank_a_safebox_repairs_and_selling_a_spell_are_offered_in_a_settlement_only() {
    let mut game = bell(3);
    let things = [
        "deposit_pips",
        "withdraw_pips",
        "deposit_item",
        "repair",
        "sell_spell",
    ];
    // Nettle starts in the hamlet, with pips, a spell, and gear to put away
    let mut home: Vec<&str> = things
        .iter()
        .copied()
        .filter(|a| offered(&game, "nettle", a))
        .collect();
    home.sort_unstable();
    assert!(home.contains(&"deposit_pips"), "{home:?}");
    assert!(home.contains(&"sell_spell"), "{home:?}");
    put(&mut game, "nettle", "toolshed");
    for action in things {
        assert!(
            !offered(&game, "nettle", action),
            "{action} is not offered in the cellar"
        );
    }
}

fn labels(game: &Game<MemoryStorage>, who: &str, action: &str) -> Vec<String> {
    let who = id(game, who);
    game.actions_for(who)
        .iter()
        .filter(|o| o.action == action)
        .map(|o| o.label.clone())
        .collect()
}

#[test]
fn with_both_paws_full_the_pack_item_is_swapped_in_and_the_words_say_where_things_go() {
    let mut game = in_the_cellar();
    // Nettle holds a spell and a needle; the torches are in the pack
    let torches = id(&game, "nettle_torches");
    let needle = id(&game, "nettle_needle");
    assert!(
        labels(&game, "nettle", "take_from_pack")
            .iter()
            .all(|l| !l.is_empty()),
        "taking from the pack is listed"
    );
    // No paw is free, so no paw is offered: the thing can only go on the body
    let given = Inputs::from([
        ("item".to_string(), Input::Entity(torches)),
        (
            "where".to_string(),
            Input::Value {
                value: Value::String("Main paw".into()),
            },
        ),
    ]);
    let nettle = id(&game, "nettle");
    assert!(matches!(
        game.submit_as(Some(nettle), "take_from_pack", &given, Answerer::Player)
            .unwrap(),
        Outcome::Rejected { .. }
    ));
    let swap = labels(&game, "nettle", "swap_with_pack");
    assert!(
        swap.iter().any(|l| l.starts_with("Swap Torches for ")),
        "{swap:?}"
    );
    do_it(
        &mut game,
        "swap_with_pack",
        &[("item", torches), ("carried", needle)],
    );
    let held = |slot: &str| game.attribute(nettle, slot).unwrap();
    assert_eq!(held("off_paw"), Value::Entity(torches));
    let Value::List(pack) = game.attribute(nettle, "pack").unwrap() else {
        panic!("the pack is a list");
    };
    assert!(
        pack.contains(&Value::Entity(needle)),
        "the needle waits in the pack"
    );
    // The words of Wear and Wield say where a thing goes
    let hold = labels(&game, "nettle", "wield");
    let put_on = labels(&game, "nettle", "wear");
    assert!(hold.iter().all(|l| l.ends_with("in a paw")), "{hold:?}");
    assert!(
        put_on.iter().all(|l| l.ends_with("on the body")),
        "{put_on:?}"
    );
}
