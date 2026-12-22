//! The Marmalade Tax, played: a warband against the cat (see `content/systems/pipsqueak/PLAN.md`,
//! stage 5, and the SRD's Warbands and Cat).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::Game;
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::{EntryKind, RollRecord};
use charming_rpg_engine::world::Value;

mod support;
use support::{accepted, content, id};

fn cat(seed: u64) -> Game<MemoryStorage> {
    let defs = support::load_cached(
        &content("systems/pipsqueak"),
        &content("scenarios/pipsqueak_cat"),
    );
    let mut game = Game::create_seeded(
        defs,
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        seed,
    )
    .unwrap();
    // The scenario is `gm = "manual"`, so the world's clock starts when the GM says (the Watch,
    // the Turn and the day are started by `engine.world_started`)
    accepted(game.run_chapter_event().unwrap());
    game
}

fn text(s: &str) -> Value {
    Value::String(s.to_string())
}

fn number(game: &Game<MemoryStorage>, who: &str, attribute: &str) -> i64 {
    match game.attribute(id(game, who), attribute).unwrap() {
        Value::Number(n) => n.to_int().unwrap(),
        other => panic!("{attribute} is {other:?}"),
    }
}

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

fn command(game: &mut Game<MemoryStorage>, name: &str, on: &str, pairs: &[(&str, Value)]) {
    let on = id(game, on);
    let params: BTreeMap<String, Value> = pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect();
    let outcome = game.run_command(name, &[on], params).unwrap();
    accepted(support::settle(game, outcome));
}

#[test]
fn a_warbands_blow_on_a_cat_is_a_d6_because_a_cat_is_a_warband_scale_creature_too() {
    let mut game = cat(1);
    let marmalade = id(&game, "marmalade");
    command(
        &mut game,
        "warband_attack",
        "hedge_guard",
        &[("target", Value::Entity(marmalade))],
    );
    // The warband's d6 (l.621) is enhanced only against a creature which is not warband scale
    // (l.630), and a cat is: so a d6, the cat's armour of 1 taking one from it, then HP and STR
    let hit = rolls(&game, "damage").pop().unwrap();
    assert_eq!(hit.notation, "1d6", "{hit:?}");
    let dealt = (hit.total.to_int().unwrap() - 1).max(0);
    assert_eq!(number(&game, "marmalade", "HP"), (15 - dealt).max(0));
    assert_eq!(number(&game, "marmalade", "STR"), 15 - (dealt - 15).max(0));
}

#[test]
fn a_warband_is_on_the_mices_side_and_the_cat_is_their_foe() {
    // A warband is mice formed into one (l.610-616), so it shares what the
    // party sees and is no foe of theirs: `is_foe` reads the side
    let game = cat(1);
    let side = |who: &str| game.attribute(id(&game, who), "SIDE").unwrap();
    assert_eq!(side("hedge_guard"), text("party"));
    assert_eq!(side("sorrel"), text("party"));
    assert_eq!(side("marmalade"), text("foes"));
}

#[test]
fn the_cats_bite_hurts_a_warband_at_its_own_scale() {
    let mut game = cat(2);
    let band = id(&game, "hedge_guard");
    // The cat bites what is next to it
    for (who, at) in [("marmalade", (5, 5)), ("hedge_guard", (5, 6))] {
        let edit = charming_rpg_engine::world::Edit::Place {
            entity: id(&game, who),
            map: None,
            at: support::p(at.0, at.1),
            facing: None,
        };
        accepted(game.edit(edit, None).unwrap());
    }
    command(
        &mut game,
        "creature_attack",
        "marmalade",
        &[
            ("attack", text("cat_bite")),
            ("target", Value::Entity(band)),
        ],
    );
    // A cat is a warband-scale creature, so its damage is not ignored: 8 at most, less the
    // warband's armour of none, to HP 5 first and then STR 10
    let hurt = 5 - number(&game, "hedge_guard", "HP") + (10 - number(&game, "hedge_guard", "STR"));
    assert!((1..=8).contains(&hurt), "{hurt}");
}

#[test]
fn the_herald_asks_for_the_cats_reaction_and_the_bribe_ends_it_in_fealty() {
    let mut game = cat(3);
    command(&mut game, "reaction", "pimm", &[]);
    assert_eq!(rolls(&game, "reaction").pop().unwrap().notation, "2d6");
    // More than the heap's 450p is a bribe, and the story's end is Fealty
    let heap = id(&game, "tithe_heap");
    accepted(
        game.edit(
            charming_rpg_engine::world::Edit::Set {
                entity: heap,
                attribute: "PIPS".into(),
                value: Value::whole(850),
            },
            None,
        )
        .unwrap(),
    );
    let endings = game.endings();
    let fealty = endings.iter().find(|e| e.name == "fealty").unwrap();
    assert!(fealty.likely, "{endings:?}");
}
