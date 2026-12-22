//! Pipsqueak, played: saves, what a failed one costs, Conditions as cards, Grit,
//! and usage (see `content/systems/pipsqueak/PLAN.md`).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::{Answerer, EntryKind, RollRecord};
use charming_rpg_engine::world::{Edit, EntityId, Value};
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{accepted, content, id};

fn burrow(seed: u64) -> Game<MemoryStorage> {
    let defs = support::load_cached(
        &content("systems/pipsqueak"),
        &content("scenarios/pipsqueak_burrow"),
    );
    Game::create_seeded(
        defs,
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        seed,
    )
    .unwrap()
}

fn text(s: &str) -> Value {
    Value::String(s.to_string())
}

fn params(pairs: &[(&str, Value)]) -> BTreeMap<String, Value> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
}

fn number(game: &Game<MemoryStorage>, who: &str, attribute: &str) -> i64 {
    match game.attribute(id(game, who), attribute).unwrap() {
        Value::Number(n) => n.to_int().unwrap(),
        other => panic!("{attribute} is {other:?}"),
    }
}

/// The rolls on the Timeline named `name`, oldest first.
fn rolls(game: &Game<MemoryStorage>, name: &str) -> Vec<RollRecord> {
    game.timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Roll {
                name: n, record, ..
            } if n == name => Some(*record.clone()),
            _ => None,
        })
        .collect()
}

/// The statuses on `who`, by name, in the order they started.
fn statuses(game: &Game<MemoryStorage>, who: &str) -> Vec<String> {
    let target = id(game, who);
    game.world()
        .instances_on(target)
        .map(|i| i.status.clone())
        .collect()
}

/// What is in `who`'s `holder`, by definition name.
fn held(game: &Game<MemoryStorage>, who: &str, holder: &str) -> Vec<String> {
    let Value::List(items) = game.attribute(id(game, who), holder).unwrap() else {
        panic!("{holder} is not a list");
    };
    items
        .into_iter()
        .map(|v| match v {
            Value::Entity(e) => game
                .world()
                .entity(e)
                .unwrap()
                .definition
                .clone()
                .unwrap_or_default(),
            other => panic!("{other:?}"),
        })
        .collect()
}

fn command(game: &mut Game<MemoryStorage>, name: &str, on: EntityId, pairs: &[(&str, Value)]) {
    let outcome = game.run_command(name, &[on], params(pairs)).unwrap();
    accepted(support::settle(game, outcome));
}

/// The GM asks, and the player answers.
fn ask_named(
    game: &mut Game<MemoryStorage>,
    name: &str,
    who: EntityId,
    pairs: &[(&str, Value)],
) -> Outcome {
    accepted(game.ask(name, &[who], params(pairs)).unwrap());
    let at = game
        .timeline()
        .unwrap()
        .iter()
        .rev()
        .find(|e| matches!(e.kind, EntryKind::Asked { .. }))
        .unwrap()
        .id;
    game.answer_ask(at, who, &Default::default(), Answerer::Player)
        .unwrap()
}

fn ask(game: &mut Game<MemoryStorage>, who: &str, pairs: &[(&str, Value)]) -> Outcome {
    let who = id(game, who);
    ask_named(game, "save", who, pairs)
}

/// The first seed at which Bracken, with a WIL of 6, fails a WIL save.
fn failing_seed(pairs: &[(&str, Value)]) -> Game<MemoryStorage> {
    for seed in 0..200 {
        let mut game = burrow(seed);
        accepted(ask(&mut game, "bracken", pairs));
        if rolls(&game, "save")[0].succeeded == Some(false) {
            return game;
        }
    }
    panic!("no seed fails a save");
}

#[test]
fn a_save_is_a_d20_under_the_attribute_with_the_edge_the_gm_gives() {
    for (edge, dice) in [
        ("Normal", "1d20"),
        ("Advantage", "2d20kl1"),
        ("Disadvantage", "2d20kh1"),
    ] {
        let mut game = burrow(3);
        accepted(ask(
            &mut game,
            "wren",
            &[("attribute", text("DEX")), ("edge", text(edge))],
        ));
        let save = rolls(&game, "save").pop().unwrap();
        assert_eq!(save.notation, dice, "{edge}");
        // Wren's DEX is 10: at or under it holds
        let held = save.total.to_int().unwrap() <= 10;
        assert_eq!(save.succeeded, Some(held), "{edge}: {save:?}");
    }
}

#[test]
fn a_failed_save_gives_its_consequence_and_a_held_one_does_not() {
    // d6 damage goes to HP, then the attribute
    let game = failing_seed(&[
        ("attribute", text("WIL")),
        ("consequence", text("damage_d6")),
        ("damages", text("DEX")),
    ]);
    let hit = rolls(&game, "damage")[0].total.to_int().unwrap();
    let hp = (2 - hit).max(0);
    assert_eq!(number(&game, "bracken", "HP"), hp);
    assert_eq!(number(&game, "bracken", "DEX"), 12 - (hit - 2).max(0));

    // A Condition is a card in the pack, which gives its status
    let game = failing_seed(&[
        ("attribute", text("WIL")),
        ("consequence", text("exhausted")),
    ]);
    assert_eq!(
        held(&game, "bracken", "pack"),
        ["travel_rations", "exhausted"]
    );
    assert_eq!(statuses(&game, "bracken"), ["exhausted"]);

    // A save which holds costs nothing
    let mut game = burrow(1);
    accepted(ask(
        &mut game,
        "wren",
        &[
            ("attribute", text("STR")),
            ("edge", text("Advantage")),
            ("consequence", text("damage_d20")),
        ],
    ));
    let save = rolls(&game, "save").pop().unwrap();
    if save.succeeded == Some(true) {
        assert_eq!(number(&game, "wren", "HP"), 3);
        assert!(rolls(&game, "damage").is_empty());
    }
}

#[test]
fn a_save_says_what_it_needed_and_how_it_went_once_in_the_log() {
    let mut game = burrow(3);
    accepted(ask(&mut game, "wren", &[("attribute", text("DEX"))]));
    let said: Vec<String> = game
        .event_log()
        .into_iter()
        .filter(|l| l.contains("makes a DEX save"))
        .collect();
    assert_eq!(said.len(), 1, "{said:?}");
    // Wren's DEX is 10
    assert!(
        said[0].contains("needing 10 or less. It holds.")
            || said[0].contains("needing 10 or less. It fails."),
        "{said:?}"
    );
}

#[test]
fn conditions_are_cards_which_stack_and_are_cleared_by_what_clears_them() {
    let mut game = burrow(5);
    let bracken = id(&game, "bracken");
    for _ in 0..2 {
        command(
            &mut game,
            "give_condition",
            bracken,
            &[("condition", text("exhausted"))],
        );
    }
    command(
        &mut game,
        "give_condition",
        bracken,
        &[("condition", text("frightened"))],
    );
    assert_eq!(
        held(&game, "bracken", "pack"),
        ["travel_rations", "exhausted", "exhausted", "frightened"]
    );
    // Two Exhausted, each its own instance, and a Frightened
    assert_eq!(
        statuses(&game, "bracken"),
        ["exhausted", "exhausted", "frightened"]
    );

    // A short rest clears Frightened, and not Exhausted
    command(
        &mut game,
        "clear_conditions",
        bracken,
        &[("by", text("short rest"))],
    );
    assert_eq!(
        held(&game, "bracken", "pack"),
        ["travel_rations", "exhausted", "exhausted"]
    );
    assert_eq!(statuses(&game, "bracken"), ["exhausted", "exhausted"]);

    // A long rest clears both
    command(
        &mut game,
        "clear_conditions",
        bracken,
        &[("by", text("long rest"))],
    );
    assert_eq!(held(&game, "bracken", "pack"), ["travel_rations"]);
    assert!(statuses(&game, "bracken").is_empty());
}

#[test]
fn the_gm_starting_a_condition_from_the_status_list_makes_its_card() {
    // Each Condition status names its card and the pack (`carried_by`, `carried_in`), so the GM's
    // Start makes the card, which takes a slot, and the GM's End takes it away again
    let mut game = burrow(5);
    let bracken = id(&game, "bracken");
    let start = |game: &mut Game<MemoryStorage>, status: &str| {
        let edit = Edit::StartStatus {
            entity: id(game, "bracken"),
            status: status.into(),
            lasts: None,
            anyway: false,
            until: None,
            source: None,
        };
        accepted(game.edit(edit, None).unwrap());
    };
    start(&mut game, "frightened");
    assert_eq!(
        held(&game, "bracken", "pack"),
        ["travel_rations", "frightened"]
    );
    assert_eq!(statuses(&game, "bracken"), ["frightened"]);
    // The card is its own entity, in the pack, and the status is given by it
    let Value::List(pack) = game.attribute(bracken, "pack").unwrap() else {
        panic!("pack is not a list");
    };
    let Value::Entity(card) = pack[1] else {
        panic!("not an entity")
    };
    let instance = game.world().instances_on(bracken).next().unwrap();
    assert_eq!(instance.source, Some(card));

    // A rat has no pack, and takes the status alone
    let rat = id(&game, "rat");
    let edit = Edit::StartStatus {
        entity: rat,
        status: "frightened".into(),
        lasts: None,
        anyway: false,
        until: None,
        source: None,
    };
    accepted(game.edit(edit, None).unwrap());
    assert_eq!(statuses(&game, "rat"), ["frightened"]);

    let edit = Edit::EndStatus {
        entity: bracken,
        status: "frightened".into(),
    };
    accepted(game.edit(edit, None).unwrap());
    assert_eq!(held(&game, "bracken", "pack"), ["travel_rations"]);
    assert!(statuses(&game, "bracken").is_empty());
}

#[test]
fn a_card_in_grit_is_held_and_gives_nothing_until_it_is_cleared() {
    let mut game = burrow(1);
    assert_eq!(held(&game, "wren", "grit"), ["frightened"]);
    assert!(statuses(&game, "wren").is_empty());

    // The same card in the pack gives its status
    let wren = id(&game, "wren");
    command(
        &mut game,
        "give_condition",
        wren,
        &[("condition", text("frightened"))],
    );
    assert_eq!(statuses(&game, "wren"), ["frightened"]);

    // A rest clears it from Grit as well
    command(
        &mut game,
        "clear_conditions",
        wren,
        &[("by", text("short rest"))],
    );
    assert!(held(&game, "wren", "grit").is_empty());
    assert!(
        held(&game, "wren", "pack")
            .iter()
            .all(|d| d != "frightened")
    );
    assert!(statuses(&game, "wren").is_empty());
}

#[test]
fn a_creature_with_no_pack_takes_the_status_alone() {
    let mut game = burrow(1);
    let rat = id(&game, "rat");
    command(
        &mut game,
        "give_condition",
        rat,
        &[("condition", text("frightened"))],
    );
    assert_eq!(statuses(&game, "rat"), ["frightened"]);
    command(
        &mut game,
        "clear_conditions",
        rat,
        &[("by", text("short rest"))],
    );
    assert!(statuses(&game, "rat").is_empty());
}

#[test]
fn usage_is_marked_by_the_gm_and_a_used_up_item_is_gone_when_depleted() {
    let mut game = burrow(1);
    let torches = id(&game, "wren_torches");
    command(
        &mut game,
        "mark_usage",
        torches,
        &[("dots", Value::whole(2))],
    );
    assert_eq!(number(&game, "wren_torches", "USAGE"), 2);
    // The last dot uses them up
    command(
        &mut game,
        "mark_usage",
        torches,
        &[("dots", Value::whole(1))],
    );
    assert!(game.by_key("wren_torches").is_none(), "used up");

    // A dagger is depleted, and stays
    let dagger = id(&game, "wren_dagger");
    command(
        &mut game,
        "mark_usage",
        dagger,
        &[("dots", Value::whole(3))],
    );
    assert_eq!(
        game.attribute(dagger, "DEPLETED").unwrap(),
        Value::Bool(true)
    );
}

#[test]
fn a_mouse_wears_its_best_armour_and_opposed_saves_roll_both_sides() {
    let mut game = burrow(2);
    assert_eq!(number(&game, "wren", "WORN_ARMOUR"), 1);
    assert_eq!(number(&game, "bracken", "WORN_ARMOUR"), 0);

    let (wren, rat) = (id(&game, "wren"), id(&game, "rat"));
    let given_pairs = [
        ("opponent", Value::Entity(rat)),
        ("attribute", text("STR")),
        ("their_attribute", text("STR")),
    ];
    accepted(ask_named(&mut game, "opposed_save", wren, &given_pairs));
    let contest = rolls(&game, "contest");
    assert!(!contest.is_empty());
    let last = contest.last().unwrap();
    // Wren's STR is 9 and the Rat's 12
    let mine = last.total.to_int().unwrap();
    assert_eq!(last.notation, "1d20");
    if last.succeeded == Some(true) {
        assert!(mine <= 9);
    }
}

#[test]
fn a_luck_roll_is_a_d6_at_or_under_the_chance() {
    let mut game = burrow(4);
    let wren = id(&game, "wren");
    accepted(ask_named(
        &mut game,
        "luck",
        wren,
        &[("chance", Value::whole(2))],
    ));
    let luck = rolls(&game, "luck").pop().unwrap();
    assert_eq!(luck.notation, "1d6");
    assert_eq!(luck.succeeded, Some(luck.total.to_int().unwrap() <= 2));
}

#[test]
fn the_save_ask_offers_its_consequences_by_key_and_names_them_in_words() {
    let game = burrow(1);
    let save = game.asks().into_iter().find(|a| a.ask == "save").unwrap();
    let consequence = save
        .params
        .iter()
        .find(|p| p.name == "consequence")
        .unwrap();
    let options = consequence.options.as_ref().unwrap();
    let labels = consequence.labels.as_ref().unwrap();
    assert_eq!(options.len(), labels.len());
    let at = options
        .iter()
        .position(|v| *v == text("damage_d4"))
        .unwrap();
    assert_eq!(labels[at], "d4 damage");
    let at = options
        .iter()
        .position(|v| *v == text("lost_time"))
        .unwrap();
    assert_eq!(labels[at], "Lost time (a Turn)");
    // The key is what is sent: the GM's word is refused as a value
    let mut values = BTreeMap::new();
    values.insert("attribute".to_string(), text("STR"));
    values.insert("consequence".to_string(), text("d4 damage"));
    let who = id(&game, "wren");
    let mut game = game;
    let why = support::rejected(game.ask("save", &[who], values).unwrap());
    assert!(
        why.contains("must be one of none, d4 damage, d6 damage"),
        "{why}"
    );
}
