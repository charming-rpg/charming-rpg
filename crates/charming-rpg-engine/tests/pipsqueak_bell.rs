//! The Dinner Bell, played: Pipsqueak's table, from the hamlet over the meadow and into the
//! toolshed's cellar and home again (see `content/systems/pipsqueak/PLAN.md`, stage 5).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::{Answerer, EntryKind, RollRecord};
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
    // The scenario is `gm = "manual"`, so the world's clock starts when the GM says (the Watch,
    // the Turn and the day are started by `engine.world_started`)
    accepted(game.run_chapter_event().unwrap());
    game
}

/// What is in a slot of `who`, by definition name.
fn slot(game: &Game<MemoryStorage>, who: &str, slot: &str) -> String {
    match game.attribute(id(game, who), slot).unwrap() {
        Value::Entity(e) => game
            .world()
            .entity(e)
            .unwrap()
            .definition
            .clone()
            .unwrap_or_default(),
        other => panic!("{slot} is {other:?}"),
    }
}

fn text(s: &str) -> Value {
    Value::String(s.to_string())
}

/// What an action is given: a thing by its key, or a value.
enum Arg<'a> {
    Entity(&'a str),
    Id(EntityId),
    Value(Value),
}

fn whole(n: i64) -> Arg<'static> {
    Arg::Value(Value::whole(n))
}

fn words(s: &str) -> Arg<'static> {
    Arg::Value(text(s))
}

fn entity(key: &str) -> Arg<'_> {
    Arg::Entity(key)
}

fn number(game: &Game<MemoryStorage>, who: &str, attribute: &str) -> i64 {
    match game.attribute(id(game, who), attribute).unwrap() {
        Value::Number(n) => n.to_int().unwrap(),
        other => panic!("{attribute} is {other:?}"),
    }
}

fn set_poor(game: &mut Game<MemoryStorage>) {
    set(game, "overland", "POOR", Value::Bool(true));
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

fn statuses(game: &Game<MemoryStorage>, who: &str) -> Vec<String> {
    let target = id(game, who);
    game.world()
        .instances_on(target)
        .map(|i| i.status.clone())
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

/// A mouse takes an action, and the GM approves the time it asks for, as the table does.
fn take(game: &mut Game<MemoryStorage>, who: &str, action: &str, inputs: &[(&str, Arg)]) {
    let outcome = try_take(game, who, action, inputs);
    accepted(outcome);
    if game.time_request().is_some() {
        accepted(game.approve_time_sure().unwrap());
    }
}

fn try_take(
    game: &mut Game<MemoryStorage>,
    who: &str,
    action: &str,
    inputs: &[(&str, Arg)],
) -> Outcome {
    let who = id(game, who);
    let given: Inputs = inputs
        .iter()
        .map(|(k, v)| {
            let input = match v {
                Arg::Entity(key) => Input::Entity(id(game, key)),
                Arg::Id(found) => Input::Entity(*found),
                Arg::Value(value) => Input::Value {
                    value: value.clone(),
                },
            };
            (k.to_string(), input)
        })
        .collect();
    let outcome = game
        .submit_as(Some(who), action, &given, Answerer::Player)
        .unwrap();
    support::settle(game, outcome)
}

fn set(game: &mut Game<MemoryStorage>, who: &str, attribute: &str, value: Value) {
    let entity = id(game, who);
    let edit = Edit::Set {
        entity,
        attribute: attribute.into(),
        value,
    };
    game.edit(edit, None).unwrap();
}

/// The GM puts something somewhere: a mouse walks to another map, a find goes into a pack.
fn put(game: &mut Game<MemoryStorage>, what: &str, to: &str, holder: Option<&str>) {
    let (entity, to) = (id(game, what), id(game, to));
    let edit = Edit::Move {
        entity,
        to,
        holder: holder.map(str::to_string),
    };
    let outcome = game.edit(edit, None).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
}

fn all_go(game: &mut Game<MemoryStorage>, to: &str) {
    for who in ["nettle", "bramble", "tuck"] {
        put(game, who, to, None);
    }
}

/// Stands `who` at a cell of the map it is on.
fn stand(game: &mut Game<MemoryStorage>, who: &str, at: (i64, i64)) {
    let entity = id(game, who);
    let edit = Edit::Place {
        entity,
        map: None,
        at: support::p(at.0, at.1),
        facing: None,
    };
    let outcome = game.edit(edit, None).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
}

/// The party is down the drain, on the toolshed's map at the mouth, with Nettle's torch lit: the
/// cellar is dark, and a mouse acts on what it can see (the map has no light of its own)
fn at_the_drain(game: &mut Game<MemoryStorage>) {
    all_go(game, "toolshed");
    stand(game, "nettle", (2, 21));
    stand(game, "bramble", (3, 21));
    stand(game, "tuck", (2, 22));
    take(
        game,
        "nettle",
        "light",
        &[("light", entity("nettle_torches"))],
    );
}

#[test]
fn three_mice_start_in_the_hamlet_and_one_has_every_attribute_7_or_less() {
    let game = bell(1);
    for who in ["nettle", "bramble", "tuck"] {
        assert_eq!(
            game.attribute(id(&game, who), "location").unwrap(),
            Value::Entity(id(&game, "thimble_green"))
        );
    }
    let top = |who: &str| {
        ["STR", "DEX", "WIL"]
            .iter()
            .map(|a| number(&game, who, a))
            .max()
            .unwrap()
    };
    assert_eq!(top("tuck"), 7, "Tuck's highest score is 7 or less");
    assert!(top("nettle") > 7 && top("bramble") > 7);
    // Nettle's Magic Missile and Tuck's Be understood are in a paw, where a tablet is cast
    assert_eq!(slot(&game, "nettle", "main_paw"), "magic_missile");
    assert_eq!(slot(&game, "tuck", "off_paw"), "be_understood");
}

/// "Ask around for mouse-at-armss": a plural made by adding an s said "armss" and
/// "Armourer/blacksmiths" (b56-check p-04); the label names the kind as it is.
#[test]
fn asking_around_for_hirelings_never_makes_a_plural_of_a_kind() {
    let game = bell(2);
    let offered = game.actions_for(id(&game, "bramble"));
    let asks: Vec<_> = offered
        .iter()
        .filter(|o| o.action == "recruit_hirelings")
        .collect();
    assert!(!asks.is_empty(), "asking around is offered in the hamlet");
    for ask in asks {
        assert!(
            ask.label.starts_with("Ask around for hirelings"),
            "{}",
            ask.label
        );
        assert!(!ask.label.contains("armss"), "{}", ask.label);
    }
}

#[test]
fn the_hamlet_hires_banks_buys_and_repairs() {
    let mut game = bell(2);
    // Hiring: Bramble pays 20p, and the number looking for work is rolled
    take(
        &mut game,
        "bramble",
        "recruit_hirelings",
        &[("kind", words("labourer")), ("how", words("Pay 20p"))],
    );
    assert_eq!(number(&game, "bramble", "PIPS"), 12);
    assert_eq!(rolls(&game, "number").pop().unwrap().notation, "1d6");
    // Those found stand in the hamlet, and Bramble takes one on as a companion, who is his
    let found = game
        .world()
        .entities
        .iter()
        .find(|e| e.entity_type == "hireling" && e.key.is_none())
        .map(|e| e.id)
        .expect("a hireling was found");
    take(
        &mut game,
        "bramble",
        "take_on_hireling",
        &[("hireling", Arg::Id(found))],
    );
    assert_eq!(
        game.attribute(found, "BOSS").unwrap(),
        Value::Entity(id(&game, "bramble"))
    );
    // The bank: 25p in, and out again for a fee of 1%, rounded up to 1p
    take(&mut game, "bramble", "deposit_pips", &[("pips", whole(10))]);
    assert_eq!(number(&game, "bramble", "BANKED"), 10);
    take(
        &mut game,
        "bramble",
        "withdraw_pips",
        &[("pips", whole(10))],
    );
    assert_eq!(number(&game, "bramble", "PIPS"), 11);
    // Buying is the GM's: the price is taken, and the thing made in the pack
    set(&mut game, "tuck", "PIPS", Value::whole(0));
    let tuck = id(&game, "tuck");
    let outcome = game
        .edit(
            Edit::Create {
                key: None,
                name: "Torches".into(),
                description: None,
                entity_type: None,
                definition: Some("torches".into()),
                location: Some(tuck),
                holder: Some("pack".into()),
                values: BTreeMap::new(),
            },
            None,
        )
        .unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(
        held(&game, "tuck", "pack")
            .iter()
            .filter(|d| *d == "torches")
            .count(),
        2
    );
    // Repairs: a pickaxe is 20p, a dot is 10%, 2p for each of two
    command(
        &mut game,
        "mark_usage",
        "bramble_pickaxe",
        &[("dots", Value::whole(2))],
    );
    set(&mut game, "bramble", "PIPS", Value::whole(12));
    take(
        &mut game,
        "bramble",
        "repair",
        &[("item", entity("bramble_pickaxe")), ("dots", whole(2))],
    );
    assert_eq!(number(&game, "bramble_pickaxe", "USAGE"), 0);
    assert_eq!(number(&game, "bramble", "PIPS"), 8);
}

#[test]
fn the_journey_has_weather_a_poor_weather_save_foraging_and_the_morning_check() {
    let mut game = bell(3);
    all_go(&mut game, "overland");
    command(&mut game, "roll_weather", "overland", &[]);
    assert_eq!(rolls(&game, "weather").pop().unwrap().notation, "2d6");
    // The ford is difficult ground, two Watches, each a STR save in poor weather
    set(&mut game, "overland", "POOR", Value::Bool(true));
    let before = rolls(&game, "save").len();
    take(
        &mut game,
        "bramble",
        "travel_hex",
        &[("terrain", words("Difficult"))],
    );
    assert_eq!(rolls(&game, "save").len() - before, 2);
    // Foraging a Watch finds d3 uses of rations
    take(&mut game, "tuck", "forage", &[]);
    let found = rolls(&game, "found").pop().unwrap().total.to_int().unwrap();
    assert!((1..=3).contains(&found));
    assert_eq!(
        held(&game, "tuck", "pack")
            .iter()
            .filter(|d| *d == "travel_rations")
            .count(),
        2
    );
    // Two Watches have gone, the second at Day, so the Evening begins soon: the check is
    // rolled by the Watch at the Evening, and the next Morning
    let checks = rolls(&game, "check").len();
    accepted(game.advance_time_sure(360 * 3).unwrap());
    assert!(rolls(&game, "check").len() > checks);
    assert!(!rolls(&game, "hour").is_empty());
}

#[test]
fn a_watch_of_poor_weather_is_a_save_for_each_mouse_who_travelled_it_once_as_it_passes() {
    let mut game = bell(3);
    all_go(&mut game, "overland");
    set_poor(&mut game);
    let before = rolls(&game, "save").len();
    // Two presses before the GM answers are one Watch, and no save is rolled at the press
    let open = [("terrain", words("Open"))];
    accepted(try_take(&mut game, "nettle", "travel_hex", &open));
    accepted(try_take(&mut game, "nettle", "travel_hex", &open));
    assert_eq!(rolls(&game, "save").len(), before);
    accepted(game.approve_time_sure().unwrap());
    assert_eq!(rolls(&game, "save").len() - before, 1);
    // Two mice who travel the Watch save once each
    let before = rolls(&game, "save").len();
    accepted(try_take(&mut game, "nettle", "travel_hex", &open));
    accepted(try_take(&mut game, "bramble", "travel_hex", &open));
    accepted(game.approve_time_sure().unwrap());
    assert_eq!(rolls(&game, "save").len() - before, 2);
    // A mouse which did not set out does not save
    let before = rolls(&game, "save").len();
    accepted(game.advance_time_sure(360).unwrap());
    assert_eq!(rolls(&game, "save").len(), before);
}

#[test]
fn a_lantern_used_up_is_refilled_with_the_oil_in_the_pack() {
    // Bramble's case: his lantern burnt out, with oil in his pack (SRD l.366)
    let mut game = bell(3);
    command(
        &mut game,
        "mark_usage",
        "bramble_lantern",
        &[("dots", Value::whole(3))],
    );
    assert_eq!(number(&game, "bramble_lantern", "USAGE"), 3);
    let offered = game.actions_for(id(&game, "bramble"));
    let refill = offered
        .iter()
        .find(|o| o.action == "refill")
        .expect("Refill is offered");
    assert_eq!(refill.label, "Refill Lantern");
    take(
        &mut game,
        "bramble",
        "refill",
        &[
            ("light", entity("bramble_lantern")),
            ("fuel", entity("bramble_oil")),
        ],
    );
    assert_eq!(number(&game, "bramble_lantern", "USAGE"), 0);
    assert_eq!(number(&game, "bramble_oil", "USAGE"), 1);
}

#[test]
fn on_the_site_a_torch_burns_out_and_a_check_is_rolled_every_third_turn() {
    let mut game = bell(4);
    all_go(&mut game, "toolshed");
    take(
        &mut game,
        "nettle",
        "light",
        &[("light", entity("nettle_torches"))],
    );
    let before = rolls(&game, "check").len();
    // Nine Turns: a check at the third, sixth and ninth
    accepted(game.advance_time_sure(90).unwrap());
    assert_eq!(rolls(&game, "check").len() - before, 3);
    // A torch marks a dot every 6 Turns, and three use it up
    assert_eq!(number(&game, "nettle_torches", "USAGE"), 1);
    accepted(game.advance_time_sure(90).unwrap());
    assert!(game.by_key("nettle_torches").is_none(), "burnt out");
    assert_eq!(rolls(&game, "check").len() - before, 6);
}

#[test]
fn in_the_dark_nobody_can_see_a_foe_and_by_a_torch_the_rats_fight_through_the_same_strike() {
    let mut game = bell(5);
    all_go(&mut game, "toolshed");
    stand(&mut game, "bramble", (3, 21));
    stand(&mut game, "nettle", (2, 21));
    stand(&mut game, "rat_1", (5, 21));
    let nobody = id(&game, "bramble");
    let rat = id(&game, "rat_1");
    // The party sees itself, as friends do, but no foe: nothing is seen without light
    assert!(
        game.actions_for(nobody)
            .iter()
            .all(|o| o.action != "attack" || o.inputs.get("target") != Some(&Input::Entity(rat))),
        "nothing is seen without light"
    );
    at_the_drain(&mut game);
    // Next to Bramble: a blow is struck from the next cell (SRD l.427, Pipsqueak's reading)
    stand(&mut game, "rat_1", (4, 21));
    let bramble = id(&game, "bramble");
    command(
        &mut game,
        "creature_attack",
        "rat_1",
        &[
            ("attack", text("rat_cleaver")),
            ("target", Value::Entity(bramble)),
        ],
    );
    // A rat's cleaver is d6, to HP first, then STR
    assert!(number(&game, "bramble", "HP") < 4 || number(&game, "bramble", "STR") < 11);
    // Bramble strikes back with the pickaxe in his main paw
    take(
        &mut game,
        "bramble",
        "attack",
        &[("target", entity("rat_1"))],
    );
    let hp = number(&game, "rat_1", "HP");
    let str = number(&game, "rat_1", "STR");
    assert!(hp < 3 || str < 12);
}

/// The targets an attack offers a mouse, by their keys.
fn attack_targets(game: &Game<MemoryStorage>, who: &str) -> Vec<String> {
    targets_of(game, who, "attack")
}

/// The targets of one action, by their keys.
fn targets_of(game: &Game<MemoryStorage>, who: &str, action: &str) -> Vec<String> {
    let seat = id(game, who);
    game.actions_for(seat)
        .iter()
        .filter(|o| o.action == action)
        .filter_map(|o| match o.inputs.get("target") {
            Some(Input::Entity(e)) => Some(
                game.world()
                    .entity(*e)
                    .unwrap()
                    .key
                    .clone()
                    .unwrap_or_default(),
            ),
            _ => None,
        })
        .collect()
}

/// SRD l.427 and l.308-318: a blow is struck at what is next to the mouse, and a
/// ranged weapon reaches what it can see. Attack is on foes, a friend's is its own action.
#[test]
fn a_melee_blow_reaches_what_is_next_to_the_mouse_and_foes_come_first() {
    let mut game = bell(5);
    at_the_drain(&mut game);
    // Bramble (pickaxe, a melee weapon) at (3,21), Nettle at (2,21), a rat two cells off
    stand(&mut game, "rat_1", (5, 21));
    let targets = attack_targets(&game, "bramble");
    assert!(!targets.contains(&"rat_1".to_string()), "{targets:?}");
    assert!(
        targets_of(&game, "bramble", "attack_friend").contains(&"nettle".to_string()),
        "a friend next to him"
    );
    assert!(!targets.contains(&"nettle".to_string()), "{targets:?}");
    // The rat steps up: it is offered, and before the friend
    stand(&mut game, "rat_1", (4, 21));
    let targets = attack_targets(&game, "bramble");
    assert!(targets.contains(&"rat_1".to_string()), "{targets:?}");
    assert!(!targets.contains(&"nettle".to_string()), "{targets:?}");
    // A sling in the off paw reaches what Tuck can see, however far
    stand(&mut game, "rat_1", (6, 21));
    assert!(!attack_targets(&game, "tuck").contains(&"rat_1".to_string()));
    take(
        &mut game,
        "tuck",
        "stow",
        &[("item", entity("tuck_dagger"))],
    );
    let tuck_id = id(&game, "tuck");
    let made = game
        .edit(
            Edit::Create {
                key: Some("tuck_sling".into()),
                name: "Sling".into(),
                description: None,
                entity_type: None,
                definition: Some("light_ranged".into()),
                location: Some(tuck_id),
                holder: Some("main_paw".into()),
                values: BTreeMap::new(),
            },
            None,
        )
        .unwrap();
    assert!(matches!(made, Outcome::Accepted { .. }), "{made:?}");
    assert!(
        attack_targets(&game, "tuck").contains(&"rat_1".to_string()),
        "a sling shoots across the cells"
    );
    // The GM's strike for a creature is refused at five cells: it bites what is next to it
    let bramble = id(&game, "bramble");
    let rat = id(&game, "rat_1");
    let (hp, str) = (
        number(&game, "bramble", "HP"),
        number(&game, "bramble", "STR"),
    );
    let refused = game
        .run_command(
            "creature_attack",
            &[rat],
            [
                ("attack".to_string(), Value::String("rat_cleaver".into())),
                ("target".to_string(), Value::Entity(bramble)),
            ]
            .into_iter()
            .collect(),
        )
        .unwrap();
    // A command which does not hold is skipped, with its reason, and does nothing
    let _ = refused;
    assert_eq!(
        (
            number(&game, "bramble", "HP"),
            number(&game, "bramble", "STR")
        ),
        (hp, str)
    );
    assert!(rolls(&game, "damage").is_empty(), "no blow was struck");
}

/// The thrown dice of the last casting.
fn thrown(game: &Game<MemoryStorage>) -> Vec<i64> {
    rolls(game, "dice")
        .last()
        .unwrap()
        .dice
        .iter()
        .map(|d| d.face)
        .collect()
}

/// Old Weft comes to the light, as a spider in the dark does
fn at_the_weft(game: &mut Game<MemoryStorage>) {
    at_the_drain(game);
    stand(game, "old_weft", (6, 22));
}

fn missile_at_weft(game: &mut Game<MemoryStorage>, power: i64) -> Outcome {
    try_take(
        game,
        "nettle",
        "cast_magic_missile",
        &[
            ("tablet", entity("nettle_missile")),
            ("power", whole(power)),
            ("target", entity("old_weft")),
        ],
    )
}

#[test]
fn magic_missile_at_power_3_hurts_the_spider_and_a_six_is_a_miscast() {
    let mut with_six = None;
    let mut without = None;
    for seed in 0..60 {
        let mut game = bell(seed);
        at_the_weft(&mut game);
        accepted(missile_at_weft(&mut game, 3));
        let dice = thrown(&game);
        assert_eq!(dice.len(), 3);
        let sixes = dice.iter().filter(|d| **d == 6).count();
        if sixes > 0 && with_six.is_none() {
            with_six = Some((seed, sixes));
        }
        if sixes == 0 && without.is_none() {
            without = Some(seed);
        }
    }
    // [SUM] + [DICE] to the spider: its 6 HP first, then its STR of 8
    let (seed, sixes) = with_six.unwrap();
    let mut game = bell(seed);
    at_the_weft(&mut game);
    accepted(missile_at_weft(&mut game, 3));
    let dealt = thrown(&game).iter().sum::<i64>() + 3;
    assert_eq!(number(&game, "old_weft", "HP"), (6 - dealt).max(0));
    assert_eq!(number(&game, "old_weft", "STR"), 8 - (dealt - 6).max(0));
    // A six burns d6 of WIL for each, then a WIL save, a failure giving Drained
    let burn = rolls(&game, "burn").pop().unwrap();
    assert_eq!(burn.notation, format!("{sixes}d6"));
    assert_eq!(
        number(&game, "nettle", "WIL"),
        8 - burn.total.to_int().unwrap()
    );
    assert!(!rolls(&game, "save").is_empty());
    // No six, no miscast
    let mut game = bell(without.unwrap());
    at_the_weft(&mut game);
    accepted(missile_at_weft(&mut game, 3));
    assert!(rolls(&game, "burn").is_empty());
    assert_eq!(number(&game, "nettle", "WIL"), 8);
}

#[test]
fn the_hoards_sword_gives_its_power_when_wielded_and_not_from_the_pack() {
    let mut game = bell(6);
    put(&mut game, "hoard_sword", "bramble", Some("pack"));
    assert!(!statuses(&game, "bramble").contains(&"iron_steady".to_string()));
    // The pickaxe is put away, free, and the sword taken from the pack into the main paw
    take(
        &mut game,
        "bramble",
        "stow",
        &[("item", entity("bramble_pickaxe"))],
    );
    take(
        &mut game,
        "bramble",
        "take_from_pack",
        &[
            ("item", entity("hoard_sword")),
            ("where", words("Main paw")),
        ],
    );
    assert_eq!(slot(&game, "bramble", "main_paw"), "magic_medium_weapon");
    assert!(statuses(&game, "bramble").contains(&"iron_steady".to_string()));
}

#[test]
fn home_with_the_bell_is_xp_for_each_a_level_and_grit() {
    let mut game = bell(7);
    // The bell in Tuck's pack takes three slots, and it is brought home to the hamlet: 1,500p,
    // 500 XP to each of the three in it, which takes each from 700 to 1,200
    put(&mut game, "bell", "tuck", Some("pack"));
    assert_eq!(number(&game, "tuck", "XP"), 700);
    take(&mut game, "tuck", "bring_treasure_home", &[]);
    for who in ["nettle", "bramble", "tuck"] {
        assert_eq!(number(&game, who, "XP"), 1200, "{who}");
    }
    // A level: Level 2, with one Grit, and 2d6 hit dice
    command(&mut game, "gain_level", "nettle", &[]);
    assert_eq!(number(&game, "nettle", "LEVEL"), 2);
    assert_eq!(number(&game, "nettle", "GRIT"), 1);
    // Each piece earns its XP once
    assert!(matches!(
        try_take(&mut game, "bramble", "bring_treasure_home", &[]),
        Outcome::Rejected { .. }
    ));
}

#[test]
fn rests_heal_and_clear_what_they_clear() {
    let mut game = bell(8);
    command(
        &mut game,
        "give_condition",
        "tuck",
        &[("condition", text("frightened"))],
    );
    assert!(held(&game, "tuck", "pack").contains(&"frightened".to_string()));
    // A short rest clears Frightened
    command(&mut game, "short_rest", "tuck", &[]);
    if game.time_request().is_some() {
        accepted(game.approve_time_sure().unwrap());
    }
    assert!(!held(&game, "tuck", "pack").contains(&"frightened".to_string()));
    // A long rest, with a ration, heals all HP and marks the ration
    set(&mut game, "bramble", "HP", Value::whole(1));
    command(&mut game, "long_rest", "bramble", &[]);
    if game.time_request().is_some() {
        accepted(game.approve_time_sure().unwrap());
    }
    assert_eq!(number(&game, "bramble", "HP"), 4);
    assert_eq!(number(&game, "bramble_ration", "USAGE"), 1);
}

/// The Weather table rolled from the Dice tab sets the day's weather where the party is, as the
/// command does (SRD l.876-888): the table says which command rolls it, and where it may run, so
/// a poor day costs each Watch of travel a save without the GM asking each by hand.
#[test]
fn the_weather_table_is_rolled_by_the_weather_command_which_sets_it_where_the_party_is() {
    let mut game = bell(3);
    let by = |game: &Game<MemoryStorage>| {
        game.random_tables()
            .into_iter()
            .find(|t| t.name == "weather")
            .unwrap()
            .command
            .unwrap()
    };
    assert_eq!(by(&game).name, "roll_weather");
    all_go(&mut game, "overland");
    assert_eq!(by(&game).on, vec![id(&game, "overland")]);

    // Some seed's weather is poor: the roll sets it, and the save follows without any edit
    let mut poor = None;
    for seed in 1..80 {
        let mut game = bell(seed);
        all_go(&mut game, "overland");
        command(&mut game, "roll_weather", "overland", &[]);
        let Value::String(weather) = game.attribute(id(&game, "overland"), "WEATHER").unwrap()
        else {
            panic!("no weather");
        };
        assert!(!weather.is_empty(), "the roll sets WEATHER");
        let row = rolls(&game, "weather").pop().unwrap().table.unwrap().row;
        let Value::Object(row) = row else {
            panic!("no row")
        };
        let Value::String(season) = game.attribute(id(&game, "overland"), "SEASON").unwrap() else {
            panic!("no season");
        };
        let season_poor = row
            .get(&format!("{}_POOR", season.to_uppercase()))
            .unwrap()
            .clone();
        assert_eq!(
            game.attribute(id(&game, "overland"), "POOR").unwrap(),
            season_poor,
            "POOR is the row's, in the place's season"
        );
        if season_poor == Value::Bool(true) {
            poor = Some(game);
            break;
        }
    }
    let mut game = poor.expect("a poor day among 80 seeds");
    let before = rolls(&game, "save").len();
    take(
        &mut game,
        "bramble",
        "travel_hex",
        &[("terrain", words("Difficult"))],
    );
    assert_eq!(rolls(&game, "save").len() - before, 2);
    // The notice is one line, in the season of the place, not the four seasons' row
    let lines = game.event_log_after_for(0, Viewer::player(Some(id(&game, "bramble"))));
    let notice: Vec<&String> = lines
        .iter()
        .filter(|l| l.contains("The weather is"))
        .collect();
    assert_eq!(notice.len(), 1, "{lines:?}");
    assert!(notice[0].contains("poor for travel"), "{notice:?}");
    assert!(
        !lines
            .iter()
            .any(|l| l.contains("Summer:") && l.contains("Winter:")),
        "{lines:?}"
    );
}

/// The SRD rolls the weather each day: the Watch's rule rolls it at the start of the Morning Watch
/// where the mice are in a wilderness, and nowhere else.
#[test]
fn the_weather_is_rolled_each_morning_where_the_mice_are_in_the_wilderness_and_nowhere_else() {
    let mut game = bell(3);
    // In the hamlet, a day passes and no weather is rolled
    accepted(game.advance_time_sure(360 * 4).unwrap());
    assert!(rolls(&game, "weather").is_empty());
    all_go(&mut game, "overland");
    // The Morning Watch comes round: the weather is rolled, once
    accepted(game.advance_time_sure(360 * 4).unwrap());
    assert_eq!(rolls(&game, "weather").len(), 1);
    let Value::String(weather) = game.attribute(id(&game, "overland"), "WEATHER").unwrap() else {
        panic!("no weather");
    };
    assert!(!weather.is_empty());
    let lines = game.event_log_after_for(0, Viewer::player(Some(id(&game, "bramble"))));
    assert_eq!(
        lines
            .iter()
            .filter(|l| l.contains("The weather is"))
            .count(),
        1,
        "{lines:?}"
    );
}

/// Bramble takes a hireling on in the hamlet, as the table does.
fn hire(game: &mut Game<MemoryStorage>) -> EntityId {
    take(
        game,
        "bramble",
        "recruit_hirelings",
        &[("kind", words("labourer")), ("how", words("Pay 20p"))],
    );
    let found = game
        .world()
        .entities
        .iter()
        .find(|e| e.entity_type == "hireling" && e.key.is_none())
        .map(|e| e.id)
        .expect("a hireling was found");
    take(
        game,
        "bramble",
        "take_on_hireling",
        &[("hireling", Arg::Id(found))],
    );
    found
}

fn map_of(game: &Game<MemoryStorage>, who: EntityId) -> String {
    let map = game
        .world()
        .map_of(game.definition(), who)
        .expect("it is on a map");
    game.world().entity(map).unwrap().key.clone().unwrap()
}

#[test]
fn a_hireling_goes_with_its_mouse_to_another_map() {
    let mut game = bell(2);
    let hireling = hire(&mut game);
    assert_eq!(map_of(&game, hireling), "thimble_green");
    put(&mut game, "bramble", "overland", None);
    assert_eq!(map_of(&game, id(&game, "bramble")), "overland");
    assert_eq!(map_of(&game, hireling), "overland", "left behind");
    // Another mouse's move leaves it where it is
    put(&mut game, "nettle", "toolshed", None);
    assert_eq!(map_of(&game, hireling), "overland");
}

#[test]
fn bring_the_others_stands_them_beside_the_one_who_went_with_a_hireling_too() {
    let mut game = bell(2);
    let hireling = hire(&mut game);
    // Nettle comes out onto a hex of the meadow, and the other two, with Bramble's hireling,
    // are still in the hamlet
    put(&mut game, "nettle", "overland", None);
    stand(&mut game, "nettle", (5, 1));
    let overland = id(&game, "overland");
    let outcome = game
        .edit(
            Edit::Bring {
                map: overland,
                leave_out: vec![id(&game, "tuck")],
            },
            None,
        )
        .unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    let near = |who: EntityId| {
        let at = game.world().position(who).expect("placed");
        let nettle = game.world().position(id(&game, "nettle")).unwrap();
        let apart = |a: charming_rpg_dsl::decimal::Decimal,
                     b: charming_rpg_dsl::decimal::Decimal| {
            a.thousandths().abs_diff(b.thousandths())
        };
        apart(at.x, nettle.x) <= 2000 && apart(at.y, nettle.y) <= 2000
    };
    let bramble = id(&game, "bramble");
    assert_eq!(map_of(&game, bramble), "overland");
    assert!(near(bramble), "Bramble is beside Nettle");
    assert_eq!(map_of(&game, hireling), "overland", "the hireling came");
    assert!(near(hireling), "the hireling is beside them");
    // Tuck stayed, as asked
    assert_eq!(map_of(&game, id(&game, "tuck")), "thimble_green");
}

#[test]
fn a_long_rest_clears_its_hirelings_exhausted_as_it_does_the_mouses() {
    let mut game = bell(8);
    let hireling = hire(&mut game);
    let held_by = |game: &Game<MemoryStorage>, who: EntityId| -> Vec<String> {
        let Value::List(items) = game.attribute(who, "pack").unwrap() else {
            panic!("pack is not a list");
        };
        items
            .into_iter()
            .filter_map(|v| match v {
                Value::Entity(e) => game.world().entity(e).unwrap().definition.clone(),
                _ => None,
            })
            .collect()
    };
    for who in [id(&game, "bramble"), hireling] {
        let outcome = game
            .run_command(
                "give_condition",
                &[who],
                BTreeMap::from([("condition".to_string(), text("exhausted"))]),
            )
            .unwrap();
        accepted(outcome);
        assert!(held_by(&game, who).contains(&"exhausted".to_string()));
    }
    // The party's long rest is run on the mouse, and the hireling sleeps where it sleeps
    command(&mut game, "long_rest", "bramble", &[]);
    if game.time_request().is_some() {
        accepted(game.approve_time_sure().unwrap());
    }
    assert!(!held_by(&game, id(&game, "bramble")).contains(&"exhausted".to_string()));
    assert!(
        !held_by(&game, hireling).contains(&"exhausted".to_string()),
        "the hireling is still Exhausted"
    );
    // And is owed no d6 to an attribute, which a player would be asked for
    assert_eq!(
        game.attribute(hireling, "RESTORE_OWED").unwrap(),
        Value::Bool(false)
    );
}
