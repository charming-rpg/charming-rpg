//! Pipsqueak's core, played: the inventory (slots, sizes, two-paw weapons and
//! encumbrance), combat (initiative, armour, damage, critical damage and
//! death), and time and rests (see `content/systems/pipsqueak/PLAN.md`).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::{Answerer, EntryKind, RollRecord};
use charming_rpg_engine::world::{Edit, EntityId, Input, Inputs, Value};
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{accepted, content, id, rejected};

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

fn flag(game: &Game<MemoryStorage>, who: &str, attribute: &str) -> bool {
    match game.attribute(id(game, who), attribute).unwrap() {
        Value::Bool(b) => b,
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

/// What is in `who`'s `holder`, by definition name.
fn held(game: &Game<MemoryStorage>, who: &str, holder: &str) -> Vec<String> {
    match game.attribute(id(game, who), holder).unwrap() {
        Value::List(items) => items.into_iter().map(name_of(game)).collect(),
        Value::Null => vec![],
        Value::Entity(e) => vec![name_of(game)(Value::Entity(e))],
        other => panic!("{other:?}"),
    }
}

fn name_of(game: &Game<MemoryStorage>) -> impl Fn(Value) -> String + '_ {
    |v| match v {
        Value::Entity(e) => game
            .world()
            .entity(e)
            .unwrap()
            .definition
            .clone()
            .unwrap_or_default(),
        other => panic!("{other:?}"),
    }
}

fn command(game: &mut Game<MemoryStorage>, name: &str, on: &str, pairs: &[(&str, Value)]) {
    let on = id(game, on);
    let outcome = game.run_command(name, &[on], params(pairs)).unwrap();
    accepted(support::settle(game, outcome));
}

/// A command whose end asks a question of a player: what is waiting, for the test to answer.
fn command_waiting(game: &mut Game<MemoryStorage>, name: &str, on: &str) -> String {
    let on = id(game, on);
    let outcome = game.run_command(name, &[on], params(&[])).unwrap();
    match outcome {
        Outcome::Waiting { question } => question,
        other => panic!("{other:?}"),
    }
}

/// The player's answer to what waits: yes with an attribute chosen, or no.
fn answer_restore(game: &mut Game<MemoryStorage>, attribute: Option<&str>) {
    let prompt = game.prompt_id().unwrap();
    let mut inputs = Inputs::new();
    if let Some(attribute) = attribute {
        inputs.insert(
            "attribute".to_string(),
            Input::Value {
                value: text(attribute),
            },
        );
    }
    accepted(
        game.answer_prompt(prompt, attribute.is_some(), &inputs, Answerer::Player)
            .unwrap(),
    );
}

/// An action by a character, with its inputs: an entity by key, or a value.
enum Pick<'a> {
    Entity(&'a str),
    Value(&'a str),
    Number(i64),
}

fn act(game: &mut Game<MemoryStorage>, who: &str, action: &str, picks: &[(&str, Pick)]) -> Outcome {
    let inputs: Inputs = picks
        .iter()
        .map(|(name, pick)| {
            let input = match pick {
                Pick::Entity(key) => Input::Entity(id(game, key)),
                Pick::Value(v) => Input::Value { value: text(v) },
                Pick::Number(n) => Input::Value {
                    value: Value::whole(*n),
                },
            };
            (name.to_string(), input)
        })
        .collect();
    let who = id(game, who);
    let outcome = game
        .submit_as(Some(who), action, &inputs, Answerer::Player)
        .unwrap();
    support::settle(game, outcome)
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

// The inventory

#[test]
fn a_two_paw_weapon_is_refused_while_the_off_paw_is_full() {
    let mut game = burrow(1);
    assert_eq!(held(&game, "hazel", "off_paw"), ["lantern"]);
    let refused = rejected(act(
        &mut game,
        "hazel",
        "take_from_pack",
        &[
            ("item", Pick::Entity("hazel_spear")),
            ("where", Pick::Value("Both paws")),
        ],
    ));
    assert!(refused.contains("no room in both paws"), "{refused}");
    assert_eq!(held(&game, "hazel", "main_paw"), Vec::<String>::new());

    // Put the lantern away (a free action), and the spear fills both paws
    accepted(act(
        &mut game,
        "hazel",
        "stow",
        &[("item", Pick::Entity("hazel_lantern"))],
    ));
    accepted(act(
        &mut game,
        "hazel",
        "take_from_pack",
        &[
            ("item", Pick::Entity("hazel_spear")),
            ("where", Pick::Value("Both paws")),
        ],
    ));
    assert_eq!(held(&game, "hazel", "main_paw"), ["spear"]);
    // One thing, read in the paw it fills as well
    assert_eq!(held(&game, "hazel", "off_paw"), ["spear"]);
    assert!(flag(&game, "hazel_spear", "TWO_PAWS"));
}

#[test]
fn a_medium_weapon_does_d8_in_both_paws_and_needs_the_off_paw_free() {
    let mut game = burrow(1);
    // The axe is on the body; the lantern fills the off paw
    let refused = rejected(act(
        &mut game,
        "hazel",
        "wield",
        &[
            ("item", Pick::Entity("hazel_axe")),
            ("where", Pick::Value("Both paws")),
        ],
    ));
    assert!(refused.contains("no room"), "{refused}");
    // In the main paw alone it is a d6 weapon
    accepted(act(
        &mut game,
        "hazel",
        "wield",
        &[
            ("item", Pick::Entity("hazel_axe")),
            ("where", Pick::Value("Main paw")),
        ],
    ));
    assert!(!flag(&game, "hazel_axe", "TWO_PAWS"));
    // Free the off paw, and put it in both
    accepted(act(
        &mut game,
        "hazel",
        "stow",
        &[("item", Pick::Entity("hazel_lantern"))],
    ));
    accepted(act(
        &mut game,
        "hazel",
        "wear",
        &[("item", Pick::Entity("hazel_axe"))],
    ));
    accepted(act(
        &mut game,
        "hazel",
        "wield",
        &[
            ("item", Pick::Entity("hazel_axe")),
            ("where", Pick::Value("Both paws")),
        ],
    ));
    assert!(flag(&game, "hazel_axe", "TWO_PAWS"));
    assert_eq!(held(&game, "hazel", "off_paw"), ["axe"]);
}

#[test]
fn light_armour_fills_a_body_slot_and_the_off_paw() {
    let game = burrow(1);
    assert_eq!(held(&game, "wren", "body_1"), ["light_armour"]);
    assert_eq!(held(&game, "wren", "off_paw"), ["light_armour"]);
    assert_eq!(number(&game, "wren", "WORN_ARMOUR"), 1);
}

#[test]
fn an_overfilled_pack_is_encumbered_and_saves_with_disadvantage() {
    let mut game = burrow(2);
    assert!(!flag(&game, "bracken", "ENCUMBERED"));
    // A ration, and six Conditions, are seven slots of six
    for _ in 0..6 {
        command(
            &mut game,
            "give_condition",
            "bracken",
            &[("condition", text("exhausted"))],
        );
    }
    assert!(flag(&game, "bracken", "ENCUMBERED"));

    let bracken = id(&game, "bracken");
    accepted(ask_named(
        &mut game,
        "save",
        bracken,
        &[("attribute", text("STR"))],
    ));
    let save = rolls(&game, "save").pop().unwrap();
    assert_eq!(save.notation, "2d20kh1");
    assert_eq!(save.flags.get("disadvantage"), Some(&1));

    // It cannot run
    let refused = rejected(act(&mut game, "bracken", "run", &[]));
    assert!(refused.contains("cannot run"), "{refused}");
    // A mouse which is not encumbered can
    accepted(act(&mut game, "wren", "run", &[]));
}

#[test]
fn the_pips_in_the_purse_take_slots_past_the_first_250() {
    let mut game = burrow(1);
    // Hazel has 300 pips: one slot. A spear is two, the oil one: four of six
    assert_eq!(number(&game, "hazel", "PURSE_SLOTS"), 1);
    assert!(!flag(&game, "hazel", "ENCUMBERED"));
    assert_eq!(number(&game, "wren", "PURSE_SLOTS"), 0);
    // Three more Conditions make seven
    for _ in 0..3 {
        command(
            &mut game,
            "give_condition",
            "hazel",
            &[("condition", text("frightened"))],
        );
    }
    assert!(flag(&game, "hazel", "ENCUMBERED"));
}

#[test]
fn a_hireling_has_a_pack_of_two() {
    let mut game = burrow(1);
    for _ in 0..2 {
        command(
            &mut game,
            "give_condition",
            "torchbearer",
            &[("condition", text("hungry"))],
        );
    }
    assert!(!flag(&game, "torchbearer", "ENCUMBERED"));
    command(
        &mut game,
        "give_condition",
        "torchbearer",
        &[("condition", text("hungry"))],
    );
    assert!(flag(&game, "torchbearer", "ENCUMBERED"));
}

#[test]
fn swapping_a_worn_item_with_a_paw_item_is_free() {
    let mut game = burrow(1);
    accepted(act(
        &mut game,
        "hazel",
        "swap",
        &[
            ("worn", Pick::Entity("hazel_axe")),
            ("carried", Pick::Entity("hazel_lantern")),
        ],
    ));
    assert_eq!(held(&game, "hazel", "off_paw"), ["axe"]);
    assert_eq!(held(&game, "hazel", "body_1"), ["lantern"]);
    assert_eq!(held(&game, "hazel", "pack"), ["spear", "oil"]);
}

#[test]
fn the_bank_and_repairs_are_for_a_settlement_and_cost_what_the_srd_says() {
    let mut game = burrow(1);
    // The burrow has no bank
    let refused = rejected(act(
        &mut game,
        "hazel",
        "deposit_pips",
        &[("pips", Pick::Number(100))],
    ));
    // A bank is not offered where there is none
    assert!(refused.contains("not available"), "{refused}");
    accepted(act(
        &mut game,
        "hazel",
        "enter_room",
        &[("room", Pick::Entity("market"))],
    ));
    // 100 pips in, and out again for a fee of 1%, 1p
    let deposit = |game: &mut Game<MemoryStorage>, n: i64| {
        let who = id(game, "hazel");
        let input = Input::Value {
            value: Value::whole(n),
        };
        let inputs = Inputs::from([("pips".to_string(), input)]);
        game.submit_as(Some(who), "deposit_pips", &inputs, Answerer::Player)
            .unwrap()
    };
    let withdraw = |game: &mut Game<MemoryStorage>, n: i64| {
        let who = id(game, "hazel");
        let input = Input::Value {
            value: Value::whole(n),
        };
        let inputs = Inputs::from([("pips".to_string(), input)]);
        game.submit_as(Some(who), "withdraw_pips", &inputs, Answerer::Player)
            .unwrap()
    };
    accepted(deposit(&mut game, 100));
    assert_eq!(number(&game, "hazel", "PIPS"), 200);
    assert_eq!(number(&game, "hazel", "BANKED"), 100);
    accepted(withdraw(&mut game, 100));
    assert_eq!(number(&game, "hazel", "BANKED"), 0);
    assert_eq!(number(&game, "hazel", "PIPS"), 299);
    // The fee is rounded up: 1% of 50p is 0.5p, which is 1p
    accepted(deposit(&mut game, 50));
    accepted(withdraw(&mut game, 50));
    assert_eq!(number(&game, "hazel", "PIPS"), 298);

    // An axe (20p) with two dots marked: a dot is 10%, 2p
    command(
        &mut game,
        "mark_usage",
        "hazel_axe",
        &[("dots", Value::whole(2))],
    );
    let who = id(&game, "hazel");
    let inputs = Inputs::from([
        ("item".to_string(), Input::Entity(id(&game, "hazel_axe"))),
        (
            "dots".to_string(),
            Input::Value {
                value: Value::whole(2),
            },
        ),
    ]);
    accepted(
        game.submit_as(Some(who), "repair", &inputs, Answerer::Player)
            .unwrap(),
    );
    assert_eq!(number(&game, "hazel_axe", "USAGE"), 0);
    assert_eq!(number(&game, "hazel", "PIPS"), 294);
}

// Combat

/// The order of a fight, first to last, with why each is where it is.
fn fight_order(game: &Game<MemoryStorage>) -> Vec<(String, String)> {
    let turns = game.world().time.turns.as_ref().unwrap();
    turns
        .slots
        .iter()
        .map(|s| {
            (
                game.world()
                    .entity(s.rolled_by)
                    .unwrap()
                    .key
                    .clone()
                    .unwrap_or_default(),
                s.ranked.clone().unwrap_or_default(),
            )
        })
        .collect()
}

/// SRD l.425: "make a DEX save to act before your opponents". The mice save:
/// those who pass act before the foes, those who fail after, whatever the foes
/// rolled.
#[test]
fn mice_who_pass_their_dex_save_act_before_the_foes_and_those_who_fail_after() {
    let (mut passed, mut failed) = (0, 0);
    for seed in 0..12 {
        let mut game = burrow(seed);
        accepted(game.set_encounter(true, None).unwrap());
        let order = fight_order(&game);
        assert_eq!(order.len(), 5, "{order:?}");
        // 3 = a mouse which passed, 2 = a foe, 1 = a mouse which failed
        let group: Vec<u8> = order
            .iter()
            .map(|(_, why)| {
                if why.contains("a foe") {
                    2
                } else if why.contains("passed its DEX save") {
                    3
                } else {
                    assert!(why.contains("failed its DEX save"), "{order:?}");
                    1
                }
            })
            .collect();
        assert!(group.contains(&2), "seed {seed}: there are foes: {order:?}");
        assert!(
            group.windows(2).all(|w| w[0] >= w[1]),
            "seed {seed}: passed mice, then foes, then failed mice: {order:?}"
        );
        passed += group.iter().filter(|g| **g == 3).count();
        failed += group.iter().filter(|g| **g == 1).count();
        // Only the mice save: a foe has no roll to show, and no number
        let saves = rolls(&game, "initiative");
        assert_eq!(saves.len(), 4, "seed {seed}: the mice and no foe");
        for roll in saves {
            assert_eq!(roll.notation, "1d20");
        }
    }
    assert!(passed > 0 && failed > 0, "{passed} passed, {failed} failed");
}

#[test]
fn an_encumbered_mouse_rolls_initiative_with_disadvantage() {
    let mut game = burrow(3);
    for _ in 0..6 {
        command(
            &mut game,
            "give_condition",
            "bracken",
            &[("condition", text("exhausted"))],
        );
    }
    accepted(game.set_encounter(true, None).unwrap());
    let notations: Vec<String> = rolls(&game, "initiative")
        .into_iter()
        .map(|r| r.notation)
        .collect();
    assert!(notations.contains(&"2d20kh1".to_string()), "{notations:?}");
    assert!(notations.contains(&"1d20".to_string()), "{notations:?}");
}

#[test]
fn an_ambush_puts_the_ambushers_first_whatever_they_roll() {
    for seed in 0..8 {
        let mut game = burrow(seed);
        command(&mut game, "ambush", "rat", &[]);
        accepted(game.set_encounter(true, None).unwrap());
        let order = fight_order(&game);
        assert_eq!(order[0].0, "rat", "seed {seed}: {order:?}");
        assert!(order[0].1.contains("ambush"), "{order:?}");
        // The ambush lasts the fight
        accepted(game.set_encounter(false, None).unwrap());
        assert!(!has_status(&game, "rat", "ambushing"));
    }
}

fn has_status(game: &Game<MemoryStorage>, who: &str, status: &str) -> bool {
    let target = id(game, who);
    game.world()
        .instances_on(target)
        .any(|i| i.status == status)
}

#[test]
fn an_attack_does_its_die_minus_armour_and_never_less_than_nothing() {
    let mut saw_stopped = false;
    for seed in 0..40 {
        let mut game = burrow(seed);
        // Bracken's needle is a d6; Wren's light armour prevents 1
        accepted(act(
            &mut game,
            "bracken",
            "attack_friend",
            &[("target", Pick::Entity("wren"))],
        ));
        let roll = rolls(&game, "damage").pop().unwrap();
        assert_eq!(roll.notation, "1d6");
        let total = roll.total.to_int().unwrap();
        let dealt = (total - 1).max(0);
        let hp_loss = dealt.min(3);
        assert_eq!(number(&game, "wren", "HP"), 3 - hp_loss, "seed {seed}");
        assert_eq!(
            number(&game, "wren", "STR"),
            9 - (dealt - hp_loss),
            "seed {seed}"
        );
        saw_stopped |= total == 1;
        // No armour, no reduction
        let mut game = burrow(seed);
        accepted(act(
            &mut game,
            "wren",
            "attack_friend",
            &[("target", Pick::Entity("bracken"))],
        ));
        let total = rolls(&game, "damage")[0].total.to_int().unwrap();
        assert!((1..=6).contains(&total));
        let hp_loss = total.min(2);
        assert_eq!(number(&game, "bracken", "HP"), 2 - hp_loss, "seed {seed}");
    }
    assert!(saw_stopped, "a 1 on the d6 was stopped by the armour");
}

/// The GM starts a status on someone, as the list of statuses does.
fn start_status(game: &mut Game<MemoryStorage>, who: &str, status: &str) {
    let entity = id(game, who);
    game.edit(
        Edit::StartStatus {
            until: None,
            entity,
            status: status.into(),
            lasts: None,
            anyway: false,
            source: None,
        },
        None,
    )
    .unwrap();
}

#[test]
fn impaired_attacks_roll_a_d4_and_enhanced_ones_a_d12() {
    let attack = |setup: &dyn Fn(&mut Game<MemoryStorage>)| {
        let mut game = burrow(1);
        setup(&mut game);
        accepted(act(
            &mut game,
            "bracken",
            "attack",
            &[("target", Pick::Entity("rat"))],
        ));
        rolls(&game, "damage").pop().unwrap().notation
    };
    assert_eq!(attack(&|_| {}), "1d6");
    // Fighting while grappled, or firing into cover (l.433)
    assert_eq!(attack(&|g| start_status(g, "bracken", "grappled")), "1d4");
    assert_eq!(attack(&|g| start_status(g, "rat", "in_cover")), "1d4");
    // A vulnerable opponent
    assert_eq!(attack(&|g| start_status(g, "rat", "vulnerable")), "1d12");
    // Both cancel, and the weapon's die is rolled
    assert_eq!(
        attack(&|g| {
            start_status(g, "bracken", "grappled");
            start_status(g, "rat", "vulnerable");
        }),
        "1d6"
    );
}

#[test]
fn a_gambit_which_holds_leaves_the_next_attack_enhanced_once() {
    let mut worked = false;
    for seed in 0..30 {
        let mut game = burrow(seed);
        accepted(act(
            &mut game,
            "bracken",
            "gambit",
            &[
                ("target", Pick::Entity("rat")),
                ("attribute", Pick::Value("DEX")),
            ],
        ));
        let held = rolls(&game, "save").pop().unwrap().succeeded == Some(true);
        assert_eq!(has_status(&game, "rat", "exposed"), held);
        if held {
            worked = true;
            for expect in ["1d12", "1d6"] {
                accepted(act(
                    &mut game,
                    "bracken",
                    "attack",
                    &[("target", Pick::Entity("rat"))],
                ));
                assert_eq!(rolls(&game, "damage").pop().unwrap().notation, expect);
            }
            break;
        }
    }
    assert!(worked);
}

#[test]
fn two_light_weapons_roll_both_dice_and_keep_the_best() {
    let mut game = burrow(1);
    // The torchbearer has a dagger in each paw
    accepted(act(
        &mut game,
        "torchbearer",
        "attack",
        &[("target", Pick::Entity("rat"))],
    ));
    let roll = rolls(&game, "damage").pop().unwrap();
    assert_eq!(roll.notation, "2d6kh1");
    assert_eq!(roll.dice.len(), 2);
}

#[test]
fn damage_goes_to_hp_then_str_and_a_failed_save_after_it_is_critical_damage() {
    let (mut failed, mut held) = (None, None);
    for seed in 0..60 {
        let mut game = burrow(seed);
        // Bracken has 2 HP and 7 STR: 5 damage is 2 to HP and 3 to STR
        command(
            &mut game,
            "deal_damage",
            "bracken",
            &[("amount", Value::whole(5))],
        );
        assert_eq!(number(&game, "bracken", "HP"), 0);
        assert_eq!(number(&game, "bracken", "STR"), 4);
        let save = rolls(&game, "save").pop().unwrap();
        assert_eq!(save.succeeded, Some(save.total.to_int().unwrap() <= 4));
        let critical = has_status(&game, "bracken", "incapacitated");
        assert_eq!(critical, save.succeeded == Some(false));
        if critical {
            // Said to the table, so a friend's fall is told, not only found in the Log
            assert!(
                game.event_log()
                    .iter()
                    .any(|l| l.contains("is down: incapacitated")),
                "{:?}",
                game.event_log()
            );
            assert!(has_status(&game, "bracken", "injured"));
            assert!(held_cards(&game, "bracken").contains(&"injured".to_string()));
            failed.get_or_insert(seed);
        } else {
            assert!(!has_status(&game, "bracken", "injured"));
            held.get_or_insert(seed);
        }
    }
    assert!(failed.is_some() && held.is_some());

    // Damage which HP takes all of is no save at all
    let mut game = burrow(1);
    command(
        &mut game,
        "deal_damage",
        "wren",
        &[("amount", Value::whole(3))],
    );
    assert_eq!(number(&game, "wren", "HP"), 0);
    assert_eq!(number(&game, "wren", "STR"), 9);
    assert!(rolls(&game, "save").is_empty());
}

fn held_cards(game: &Game<MemoryStorage>, who: &str) -> Vec<String> {
    held(game, who, "pack")
}

/// The first seed at which Bracken, taking 5 damage, fails the STR save.
fn critical_game() -> Game<MemoryStorage> {
    for seed in 0..200 {
        let mut game = burrow(seed);
        command(
            &mut game,
            "deal_damage",
            "bracken",
            &[("amount", Value::whole(5))],
        );
        if has_status(&game, "bracken", "incapacitated") {
            return game;
        }
    }
    panic!("no seed fails the save");
}

#[test]
fn untended_for_six_turns_an_incapacitated_mouse_dies() {
    let mut game = critical_game();
    assert!(!has_status(&game, "bracken", "dead"));
    // 59 Rounds is not 6 Turns
    accepted(game.advance_time(59).unwrap());
    assert!(!has_status(&game, "bracken", "dead"));
    assert_eq!(number(&game, "bracken", "STR"), 4);
    accepted(game.advance_time(1).unwrap());
    assert!(has_status(&game, "bracken", "dead"));
    assert_eq!(number(&game, "bracken", "STR"), 0);
}

#[test]
fn tending_stops_the_death_and_a_short_rest_ends_the_incapacity() {
    let mut game = critical_game();
    // It cannot tend itself
    let refused = rejected(act(
        &mut game,
        "bracken",
        "tend",
        &[("who", Pick::Entity("bracken"))],
    ));
    assert!(!refused.is_empty());
    accepted(act(
        &mut game,
        "wren",
        "tend",
        &[("who", Pick::Entity("bracken"))],
    ));
    accepted(game.advance_time(100).unwrap());
    assert!(!has_status(&game, "bracken", "dead"));
    assert_eq!(number(&game, "bracken", "STR"), 4);
    // Tended, but still down until it rests
    assert!(has_status(&game, "bracken", "incapacitated"));
    command(&mut game, "short_rest", "bracken", &[]);
    assert!(!has_status(&game, "bracken", "incapacitated"));
    // The Injured card stays until a full rest
    assert!(has_status(&game, "bracken", "injured"));
}

#[test]
fn a_short_rest_does_not_end_incapacity_which_nobody_tended() {
    let mut game = critical_game();
    command(&mut game, "short_rest", "bracken", &[]);
    // The rest took a Turn, 10 Rounds, and no one tended: still down
    assert!(has_status(&game, "bracken", "incapacitated"));
}

#[test]
fn a_creatures_own_critical_damage_replaces_the_standard_one() {
    let mut worked = false;
    for seed in 0..60 {
        let mut game = burrow(seed);
        let (rat, bracken) = (id(&game, "rat"), id(&game, "bracken"));
        let outcome = game
            .run_command(
                "gm_strike",
                &[rat],
                params(&[
                    ("target", Value::Entity(bracken)),
                    ("die", Value::whole(12)),
                    ("critical", text("carried_away")),
                ]),
            )
            .unwrap();
        accepted(support::settle(&mut game, outcome));
        // 2 HP and a d12: enough to reach STR, where the save is made
        if rolls(&game, "save")
            .pop()
            .is_none_or(|s| s.succeeded != Some(false))
        {
            continue;
        }
        worked = true;
        // Its own critical damage was sent, and the standard one was not
        let sent = game
            .timeline()
            .unwrap()
            .iter()
            .any(|e| format!("{:?}", e.kind).contains("own_critical"));
        assert!(sent);
        assert!(!has_status(&game, "bracken", "incapacitated"));
        assert!(!has_status(&game, "bracken", "injured"));
        break;
    }
    assert!(worked);
}

#[test]
fn a_creature_loses_heart_at_its_first_critical_damage_or_when_an_ally_falls() {
    let mut fled = false;
    for seed in 0..80 {
        let mut game = burrow(seed);
        // The Rat: a WIL save when outmatched (the GM's word)
        command(&mut game, "outmatched", "rat", &[]);
        let save = rolls(&game, "save").pop().unwrap();
        assert_eq!(
            has_status(&game, "rat", "fleeing"),
            save.succeeded == Some(false),
            "seed {seed}"
        );
        fled |= has_status(&game, "rat", "fleeing");
    }
    assert!(fled);
}

#[test]
fn a_warband_hits_the_small_hard_and_is_hit_for_nothing_by_them() {
    let mut game = burrow(1);
    let (rat, band, wren) = (id(&game, "rat"), id(&game, "band"), id(&game, "wren"));
    // The GM's strike is on what is in the place: the band is brought to the burrow
    let edit = charming_rpg_engine::world::Edit::Move {
        entity: band,
        to: id(&game, "burrow"),
        holder: None,
    };
    accepted(game.edit(edit, None).unwrap());
    // The rat's bite on the warband is ignored (l.628)
    let outcome = game
        .run_command(
            "gm_strike",
            &[rat],
            params(&[("target", Value::Entity(band)), ("die", Value::whole(12))]),
        )
        .unwrap();
    accepted(support::settle(&mut game, outcome));
    assert_eq!(number(&game, "band", "HP"), 6);
    // The warband's attack on a mouse is enhanced, a d12
    let outcome = game
        .run_command(
            "gm_strike",
            &[band],
            params(&[("target", Value::Entity(wren)), ("die", Value::whole(6))]),
        )
        .unwrap();
    accepted(support::settle(&mut game, outcome));
    assert_eq!(rolls(&game, "damage").pop().unwrap().notation, "1d12");
    // The GM can still hurt it (something destructive or large scale)
    command(
        &mut game,
        "deal_damage",
        "band",
        &[("amount", Value::whole(2))],
    );
    assert_eq!(number(&game, "band", "HP"), 4);
}

#[test]
fn a_warband_is_broken_by_critical_damage_and_routed_at_half_strength() {
    let (mut broken, mut routed) = (false, false);
    for seed in 0..80 {
        let mut game = burrow(seed);
        // 6 HP, then 3 to STR 10, which leaves 7
        command(
            &mut game,
            "deal_damage",
            "band",
            &[("amount", Value::whole(9))],
        );
        let save = rolls(&game, "save").pop().unwrap();
        let is_broken = has_status(&game, "band", "broken");
        assert_eq!(is_broken, save.succeeded == Some(false), "seed {seed}");
        // A warband takes no Injured card and is not incapacitated
        assert!(!has_status(&game, "band", "incapacitated"));
        assert!(!has_status(&game, "band", "injured"));
        if is_broken {
            broken = true;
            command(&mut game, "rally", "band", &[]);
            assert!(!has_status(&game, "band", "broken"));
        }
        // Then 3 more is STR 4, under half of 10
        command(
            &mut game,
            "deal_damage",
            "band",
            &[("amount", Value::whole(3))],
        );
        routed |= has_status(&game, "band", "routed");
    }
    assert!(broken && routed);
}

#[test]
fn what_was_used_in_a_fight_rolls_for_usage_after_it() {
    let mut marked = (false, false);
    for seed in 0..30 {
        let mut game = burrow(seed);
        // Wren's dagger is used, and the armour of Wren is hit
        accepted(act(
            &mut game,
            "wren",
            "attack_friend",
            &[("target", Pick::Entity("bracken"))],
        ));
        if has_status(&game, "bracken", "incapacitated") {
            continue;
        }
        accepted(act(
            &mut game,
            "bracken",
            "attack_friend",
            &[("target", Pick::Entity("wren"))],
        ));
        assert!(flag(&game, "wren_dagger", "FOUGHT"));
        if has_status(&game, "wren", "incapacitated") {
            continue;
        }
        accepted(game.set_encounter(true, None).unwrap());
        assert!(rolls(&game, "usage").is_empty());
        accepted(game.set_encounter(false, None).unwrap());
        // A d6 for each item used: Wren's dagger and the armour which was hit,
        // and Bracken's needle. 4 to 6 marks it
        let usage = rolls(&game, "usage");
        assert_eq!(usage.len(), 3);
        assert!(!flag(&game, "wren_dagger", "FOUGHT"));
        let marks: Vec<bool> = usage
            .iter()
            .map(|r| r.total.to_int().unwrap() >= 4)
            .collect();
        assert_eq!(number(&game, "wren_dagger", "USAGE"), i64::from(marks[0]));
        assert_eq!(number(&game, "wren_armour", "USAGE"), i64::from(marks[1]));
        assert_eq!(
            number(&game, "bracken_needle", "USAGE"),
            i64::from(marks[2])
        );
        marked.0 |= marks[0];
        marked.1 |= !marks[0];
    }
    assert!(marked.0 && marked.1);
}

// Time

#[test]
fn a_torch_marks_usage_every_six_turns_while_lit_and_burns_out() {
    let mut game = burrow(1);
    accepted(act(
        &mut game,
        "wren",
        "light",
        &[("light", Pick::Entity("wren_torches"))],
    ));
    assert!(flag(&game, "wren_torches", "LIT"));
    // Lighting it is a free action, and takes no time
    accepted(game.advance_time(59).unwrap());
    assert_eq!(number(&game, "wren_torches", "USAGE"), 0);
    accepted(game.advance_time(1).unwrap());
    assert_eq!(number(&game, "wren_torches", "USAGE"), 1);
    accepted(game.advance_time_sure(60).unwrap());
    assert_eq!(number(&game, "wren_torches", "USAGE"), 2);
    // Put out, it burns no more
    accepted(act(
        &mut game,
        "wren",
        "snuff",
        &[("light", Pick::Entity("wren_torches"))],
    ));
    accepted(game.advance_time_sure(120).unwrap());
    assert_eq!(number(&game, "wren_torches", "USAGE"), 2);
    // Lit again, the third mark uses it up
    accepted(act(
        &mut game,
        "wren",
        "light",
        &[("light", Pick::Entity("wren_torches"))],
    ));
    accepted(game.advance_time_sure(61).unwrap());
    assert!(game.by_key("wren_torches").is_none(), "burnt out");
}

#[test]
fn a_lantern_goes_out_when_depleted_and_is_refilled_with_oil() {
    let mut game = burrow(1);
    accepted(act(
        &mut game,
        "hazel",
        "light",
        &[("light", Pick::Entity("hazel_lantern"))],
    ));
    accepted(game.advance_time_sure(180).unwrap());
    assert_eq!(number(&game, "hazel_lantern", "USAGE"), 3);
    assert!(!flag(&game, "hazel_lantern", "LIT"));
    accepted(act(
        &mut game,
        "hazel",
        "refill",
        &[
            ("light", Pick::Entity("hazel_lantern")),
            ("fuel", Pick::Entity("hazel_oil")),
        ],
    ));
    assert_eq!(number(&game, "hazel_lantern", "USAGE"), 0);
    assert_eq!(number(&game, "hazel_oil", "USAGE"), 1);
}

#[test]
fn the_watch_and_the_day_pass_on_the_party() {
    let mut game = burrow(1);
    let watch =
        |game: &Game<MemoryStorage>| match game.attribute(id(game, "party"), "WATCH").unwrap() {
            Value::String(s) => s,
            other => panic!("{other:?}"),
        };
    assert_eq!(watch(&game), "Morning");
    accepted(game.advance_time_sure(360).unwrap());
    assert_eq!(watch(&game), "Day");
    accepted(game.advance_time_sure(1080).unwrap());
    assert_eq!(watch(&game), "Morning");
    assert_eq!(number(&game, "party", "DAY"), 2);
}

#[test]
fn an_encounter_is_checked_every_three_turns_on_a_site_and_when_the_gm_says_noise() {
    let mut game = burrow(4);
    accepted(act(
        &mut game,
        "wren",
        "enter_room",
        &[("room", Pick::Entity("hall"))],
    ));
    // The step into the room took a Turn
    assert_eq!(number(&game, "party", "TURNS"), 1);
    assert!(rolls(&game, "check").is_empty());
    accepted(game.advance_time(20).unwrap());
    assert_eq!(rolls(&game, "check").len(), 1);
    let check = rolls(&game, "check").pop().unwrap();
    assert_eq!(check.notation, "1d6");
    accepted(game.advance_time(30).unwrap());
    assert_eq!(rolls(&game, "check").len(), 2);
    // Noise is a check at once
    command(&mut game, "make_noise", "party", &[]);
    assert_eq!(rolls(&game, "check").len(), 3);
}

#[test]
fn no_encounter_checks_are_rolled_off_a_site() {
    let mut game = burrow(4);
    accepted(game.advance_time(100).unwrap());
    assert!(rolls(&game, "check").is_empty());
}

#[test]
fn a_fight_ends_at_the_next_turn() {
    let mut game = burrow(1);
    accepted(game.set_encounter(true, None).unwrap());
    assert!(game.world().time.turns.is_some());
    accepted(game.advance_time(10).unwrap());
    assert!(game.world().time.turns.is_none(), "the Turn ended it");
}

#[test]
fn a_day_without_a_meal_or_a_rest_is_hungry_and_exhausted() {
    let mut game = burrow(1);
    // The first day is free, and after the second, none has eaten or rested
    accepted(game.advance_time_sure(1440).unwrap());
    assert!(held(&game, "wren", "pack").iter().all(|c| c != "hungry"));
    accepted(game.advance_time_sure(1440).unwrap());
    let pack = held(&game, "wren", "pack");
    assert!(pack.contains(&"hungry".to_string()), "{pack:?}");
    assert!(pack.contains(&"exhausted".to_string()), "{pack:?}");
    // A meal clears Hungry, and marks the ration
    accepted(act(
        &mut game,
        "wren",
        "eat",
        &[("ration", Pick::Entity("wren_ration"))],
    ));
    let pack = held(&game, "wren", "pack");
    assert!(!pack.contains(&"hungry".to_string()), "{pack:?}");
    assert!(pack.contains(&"exhausted".to_string()));
    assert_eq!(number(&game, "wren_ration", "USAGE"), 1);
}

// Rests

#[test]
fn a_short_rest_heals_d6_plus_1_and_clears_frightened() {
    let mut game = burrow(1);
    command(
        &mut game,
        "deal_damage",
        "wren",
        &[("amount", Value::whole(3))],
    );
    command(
        &mut game,
        "give_condition",
        "wren",
        &[("condition", text("frightened"))],
    );
    command(
        &mut game,
        "give_condition",
        "wren",
        &[("condition", text("exhausted"))],
    );
    let before = game.world().time.now;
    command(&mut game, "short_rest", "wren", &[]);
    // A Turn
    assert_eq!(game.world().time.now - before, 10);
    let rolled = rolls(&game, "heal").pop().unwrap().total.to_int().unwrap();
    assert_eq!(number(&game, "wren", "HP"), (rolled + 1).min(3));
    let pack = held(&game, "wren", "pack");
    assert!(!pack.contains(&"frightened".to_string()), "{pack:?}");
    assert!(pack.contains(&"exhausted".to_string()), "{pack:?}");
}

#[test]
fn a_long_rest_with_a_ration_heals_all_hp_and_marks_it() {
    let mut game = burrow(1);
    command(
        &mut game,
        "deal_damage",
        "wren",
        &[("amount", Value::whole(2))],
    );
    command(
        &mut game,
        "give_condition",
        "wren",
        &[("condition", text("exhausted"))],
    );
    let before = game.world().time.now;
    command(&mut game, "long_rest", "wren", &[]);
    // A Watch
    assert_eq!(game.world().time.now - before, 360);
    assert_eq!(number(&game, "wren", "HP"), 3);
    assert_eq!(number(&game, "wren_ration", "USAGE"), 1);
    assert!(!held(&game, "wren", "pack").contains(&"exhausted".to_string()));
    assert!(!flag(&game, "wren", "RESTORE_OWED"));
}

#[test]
fn a_long_rest_with_no_ration_heals_nothing() {
    let mut game = burrow(1);
    command(
        &mut game,
        "deal_damage",
        "hazel",
        &[("amount", Value::whole(2))],
    );
    command(
        &mut game,
        "give_condition",
        "hazel",
        &[("condition", text("exhausted"))],
    );
    command(&mut game, "long_rest", "hazel", &[]);
    assert_eq!(number(&game, "hazel", "HP"), 2);
    // The sleep still clears Exhausted
    assert!(!held(&game, "hazel", "pack").contains(&"exhausted".to_string()));
}

#[test]
fn a_long_rest_at_full_hp_owes_a_d6_to_an_attribute_the_player_chooses() {
    // Bracken takes 3 damage: 2 to HP and 1 to STR, and the save holds
    let mut game = (0..100)
        .map(|seed| {
            let mut g = burrow(seed);
            command(
                &mut g,
                "deal_damage",
                "bracken",
                &[("amount", Value::whole(3))],
            );
            g
        })
        .find(|g| !has_status(g, "bracken", "incapacitated"))
        .unwrap();
    assert_eq!(number(&game, "bracken", "STR"), 6);
    // The first long rest heals the HP, and owes nothing
    command(&mut game, "long_rest", "bracken", &[]);
    assert_eq!(number(&game, "bracken", "HP"), 2);
    assert!(!flag(&game, "bracken", "RESTORE_OWED"));
    assert_eq!(number(&game, "bracken", "STR"), 6);
    // HP is now full: the next long rest, with another ration, owes the d6
    let bracken = id(&game, "bracken");
    game.edit(
        Edit::Create {
            description: None,
            key: Some("spare_ration".into()),
            name: "Ration".into(),
            entity_type: None,
            definition: Some("travel_rations".into()),
            location: Some(bracken),
            holder: Some("pack".into()),
            values: BTreeMap::new(),
        },
        None,
    )
    .unwrap();
    // The rest's end asks Bracken which score the d6 goes to: he says not now
    let question = command_waiting(&mut game, "long_rest", "bracken");
    assert!(
        question.contains("roll a d6 to restore a score"),
        "{question}"
    );
    answer_restore(&mut game, None);
    assert!(flag(&game, "bracken", "RESTORE_OWED"));
    // The most hurt is offered first: STR is 1 down
    // It names the score, and offers only the scores which are down: DEX and WIL are whole
    let restores: Vec<_> = game
        .actions_for(bracken)
        .into_iter()
        .filter(|o| o.action == "restore_attribute")
        .collect();
    assert_eq!(restores.len(), 1, "{restores:?}");
    assert_eq!(restores[0].label, "Restore STR by the rest's d6");
    assert!(question.contains("No keeps the d6 for later"), "{question}");
    accepted(act(
        &mut game,
        "bracken",
        "restore_attribute",
        &[("attribute", Pick::Value("STR"))],
    ));
    let rolled = rolls(&game, "restore").pop().unwrap();
    assert_eq!(rolled.notation, "1d6");
    assert_eq!(
        number(&game, "bracken", "STR"),
        (6 + rolled.total.to_int().unwrap()).min(7)
    );
    assert!(!flag(&game, "bracken", "RESTORE_OWED"));
}

#[test]
fn a_long_rest_owes_nothing_where_every_score_is_whole() {
    // Wren has HP full and every score whole: no question, nothing owed, no Restore offered
    let mut game = burrow(1);
    command(&mut game, "long_rest", "wren", &[]);
    assert!(!flag(&game, "wren", "RESTORE_OWED"));
    let wren = id(&game, "wren");
    assert!(
        game.actions_for(wren)
            .into_iter()
            .all(|o| o.action != "restore_attribute" || o.unavailable.is_some()),
        "Restore is offered with nothing to restore"
    );
}

#[test]
fn the_long_rests_d6_is_asked_of_each_mouse_for_its_own_scores() {
    let mut game = burrow(1);
    set_score(&mut game, "wren", "DEX", 2);
    let before = number(&game, "wren", "DEX");
    command_waiting(&mut game, "long_rest", "wren");
    answer_restore(&mut game, Some("DEX"));
    let rolled = rolls(&game, "restore")
        .pop()
        .unwrap()
        .total
        .to_int()
        .unwrap();
    assert_eq!(
        number(&game, "wren", "DEX"),
        (before + rolled).min(number(&game, "wren", "MAX_DEX"))
    );
    assert!(!flag(&game, "wren", "RESTORE_OWED"));
}

/// A command which is held at a question; what waits.
fn waiting_prompt(game: &mut Game<MemoryStorage>, name: &str, on: &str, pairs: &[(&str, Value)]) {
    let on = id(game, on);
    let outcome = game.run_command(name, &[on], params(pairs)).unwrap();
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
}

#[test]
fn the_save_after_damage_to_a_score_is_put_to_its_player_who_cannot_say_no() {
    // SRD l.441: "After taking STR damage, the creature must make a STR save"
    let mut game = burrow(3);
    waiting_prompt(
        &mut game,
        "deal_damage",
        "bracken",
        &[("amount", Value::whole(5))],
    );
    assert!(
        rolls(&game, "save").is_empty(),
        "rolled before it was asked"
    );
    let prompt = game.prompt().unwrap();
    assert!(prompt.required);
    let summary = game.summary();
    let asked = summary.prompt.unwrap();
    assert!(asked.required);
    // The question says what hit, as the hit is on the Timeline only once the save is rolled
    assert!(
        asked.waiting.contains("takes 3 damage to STR, leaving"),
        "{}",
        asked.waiting
    );
    // No is refused, for the player and for the GM, and it still waits
    let id = game.prompt_id().unwrap();
    for by in [Answerer::Player, Answerer::Gm] {
        let refused = game
            .answer_prompt(id, false, &Default::default(), by)
            .unwrap();
        assert!(
            matches!(&refused, Outcome::Rejected { reason } if reason.contains("cannot be answered no")),
            "{refused:?}"
        );
    }
    assert!(matches!(
        game.cancel_prompt().unwrap(),
        Outcome::Rejected { .. }
    ));
    assert_eq!(game.prompt_id(), Some(id));
    // Yes makes the one save
    accepted(
        game.answer_prompt(id, true, &Default::default(), Answerer::Gm)
            .unwrap(),
    );
    assert_eq!(rolls(&game, "save").len(), 1);
    assert_eq!(game.prompt_id(), None);
    // The Log says whether the save held
    let said: Vec<String> = game
        .event_log()
        .into_iter()
        .filter(|l| l.contains("rolls the STR save"))
        .collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("It holds.") || said[0].contains("It fails."),
        "{said:?}"
    );
}

#[test]
fn every_way_to_damage_a_score_gets_the_save_once() {
    // A mouse hurt by the GM, a creature's attack, an insensible mouse, a hireling, a creature
    // nobody plays: each makes one save for the damage to its score, and none is asked twice
    let mut game = burrow(4);
    command(
        &mut game,
        "deal_damage",
        "bracken",
        &[("amount", Value::whole(3))],
    );
    assert_eq!(rolls(&game, "save").len(), 1);
    // The rat, a creature nobody plays, is rolled for by the rules, with no question
    let before = rolls(&game, "save").len();
    let rat = id(&game, "rat");
    let outcome = game
        .run_command(
            "deal_damage",
            &[rat],
            params(&[("amount", Value::whole(6))]),
        )
        .unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(rolls(&game, "save").len(), before + 1);
    // A creature's attack on a mouse
    set_score(&mut game, "wren", "HP", 0);
    let (rat, wren) = (id(&game, "rat"), id(&game, "wren"));
    let before = rolls(&game, "save").len();
    let outcome = game
        .run_command(
            "gm_strike",
            &[rat],
            params(&[("target", Value::Entity(wren)), ("die", Value::whole(12))]),
        )
        .unwrap();
    let outcome = support::settle(&mut game, outcome);
    accepted(outcome);
    assert_eq!(rolls(&game, "save").len(), before + 1);
    // A mouse who is insensible, and a hireling, are asked too
    let mut game = insensible_wren();
    waiting_prompt(
        &mut game,
        "deal_damage",
        "wren",
        &[("amount", Value::whole(1)), ("attribute", text("STR"))],
    );
    assert!(game.prompt().unwrap().required);
    let id_now = game.prompt_id().unwrap();
    accepted(
        game.answer_prompt(id_now, true, &Default::default(), Answerer::Player)
            .unwrap(),
    );
    assert_eq!(rolls(&game, "save").len(), 1);
    let mut game = burrow(5);
    let hazel = id(&game, "hazel");
    let outcome = game
        .run_command(
            "deal_damage",
            &[hazel],
            params(&[("amount", Value::whole(6))]),
        )
        .unwrap();
    accepted(support::settle(&mut game, outcome));
    assert_eq!(rolls(&game, "save").len(), 1);
}

#[test]
fn a_fights_time_waits_for_a_save_which_is_asked() {
    let mut game = burrow(6);
    waiting_prompt(
        &mut game,
        "deal_damage",
        "bracken",
        &[("amount", Value::whole(5))],
    );
    let waiting = game.advance_time(10).unwrap();
    assert!(
        !matches!(waiting, Outcome::Accepted { .. }),
        "time passed with a save waiting: {waiting:?}"
    );
}

#[test]
fn a_full_rest_is_a_week_and_restores_every_attribute_and_clears_every_condition() {
    // Wren is hurt in every way, and the saves hold
    let mut game = (0..100)
        .map(|seed| {
            let mut g = burrow(seed);
            command(
                &mut g,
                "deal_damage",
                "wren",
                &[("amount", Value::whole(5)), ("attribute", text("DEX"))],
            );
            command(
                &mut g,
                "deal_damage",
                "wren",
                &[("amount", Value::whole(1)), ("attribute", text("WIL"))],
            );
            g
        })
        .find(|g| !has_status(g, "wren", "incapacitated"))
        .unwrap();
    assert_eq!(number(&game, "wren", "DEX"), 8);
    for condition in ["injured", "frightened", "hungry", "drained"] {
        command(
            &mut game,
            "give_condition",
            "wren",
            &[("condition", text(condition))],
        );
    }
    let before = game.world().time.now;
    command(&mut game, "full_rest", "wren", &[]);
    // A week of Rounds, passed in one answer, though it is over 10,000
    assert_eq!(game.world().time.now - before, 10_080);
    assert_eq!(number(&game, "wren", "HP"), 3);
    assert_eq!(number(&game, "wren", "DEX"), 10);
    assert_eq!(number(&game, "wren", "WIL"), 8);
    assert_eq!(held(&game, "wren", "pack"), ["torches", "travel_rations"]);
    assert!(!has_status(&game, "wren", "incapacitated"));
    // Wren is in the burrow, so there is no board to pay
    assert_eq!(number(&game, "wren", "PIPS"), 20);
}

#[test]
fn a_full_rest_in_a_settlement_costs_20p() {
    let mut game = burrow(1);
    accepted(act(
        &mut game,
        "hazel",
        "enter_room",
        &[("room", Pick::Entity("market"))],
    ));
    command(&mut game, "full_rest", "hazel", &[]);
    assert_eq!(number(&game, "hazel", "PIPS"), 280);
    // A mouse with less than 20p pays what it has
    let mut game = burrow(1);
    accepted(act(
        &mut game,
        "bracken",
        "enter_room",
        &[("room", Pick::Entity("market"))],
    ));
    command(&mut game, "full_rest", "bracken", &[]);
    assert_eq!(number(&game, "bracken", "PIPS"), 0);
}

#[test]
fn a_creature_makes_a_morale_check_at_its_first_critical_damage_only() {
    let mut checked = false;
    for seed in 0..100 {
        let mut game = burrow(seed);
        // In a battle with the mice (l.918)
        accepted(game.set_encounter(true, None).unwrap());
        // The Rat has 3 HP and 12 STR: 5 damage is 3 and 2 to STR
        command(
            &mut game,
            "deal_damage",
            "rat",
            &[("amount", Value::whole(5))],
        );
        let saves = rolls(&game, "save");
        if saves[0].succeeded != Some(false) {
            assert_eq!(saves.len(), 1);
            continue;
        }
        // The failed STR save was critical damage, and then the WIL save
        assert_eq!(saves.len(), 2, "seed {seed}");
        let morale = &saves[1];
        assert_eq!(
            has_status(&game, "rat", "fleeing"),
            morale.succeeded == Some(false)
        );
        checked = true;
        // A second critical damage asks nothing more
        command(
            &mut game,
            "deal_damage",
            "rat",
            &[("amount", Value::whole(1))],
        );
        let more = rolls(&game, "save").len() - 2;
        assert!(more <= 1, "only the STR save, not another morale check");
    }
    assert!(checked);
}

/// l.918: morale is of "an antagonist in a battle with the mice", so no fight,
/// no check at critical damage.
#[test]
fn a_creature_out_of_the_battle_makes_no_morale_check_at_critical_damage() {
    for seed in 0..40 {
        let mut game = burrow(seed);
        command(
            &mut game,
            "deal_damage",
            "rat",
            &[("amount", Value::whole(5))],
        );
        assert_eq!(
            rolls(&game, "save").len(),
            1,
            "seed {seed}: the STR save only"
        );
        assert!(!has_status(&game, "rat", "fleeing"));
    }
}

/// Wren's WIL burnt to nothing, with her saves left to chance: a seed at
/// which she is insensible and not incapacitated (the burn is not STR).
fn insensible_wren() -> Game<MemoryStorage> {
    let mut game = burrow(1);
    command(
        &mut game,
        "deal_damage",
        "wren",
        &[("amount", Value::whole(20)), ("attribute", text("WIL"))],
    );
    assert_eq!(number(&game, "wren", "WIL"), 0);
    assert!(has_status(&game, "wren", "insensible"));
    game
}

fn set_score(game: &mut Game<MemoryStorage>, who: &str, attribute: &str, to: i64) {
    let edit = Edit::Set {
        entity: id(game, who),
        attribute: attribute.into(),
        value: Value::whole(to),
    };
    accepted(game.edit(edit, None).unwrap());
}

#[test]
fn wil_back_above_zero_ends_insensible_and_acting_returns() {
    // SRD l.449: WIL reduced to zero is insensibility, and nothing else holds it
    let mut game = insensible_wren();
    let wren = id(&game, "wren");
    let stopped = game
        .actions_for(wren)
        .into_iter()
        .find(|o| o.action == "major_action")
        .unwrap();
    // The page is told which status stops her, and how it ends
    let why = stopped.unavailable.unwrap();
    assert!(why.starts_with("Wren cannot act now: Insensible"), "{why}");
    assert!(why.contains("above zero"), "{why}");
    set_score(&mut game, "wren", "WIL", 4);
    // An edit sets nothing off: the next Pass, here the GM's next command, sees it
    command(
        &mut game,
        "deal_damage",
        "wren",
        &[("amount", Value::whole(0))],
    );
    assert!(!has_status(&game, "wren", "insensible"));
    let search = game
        .actions_for(wren)
        .into_iter()
        .find(|o| o.action == "major_action")
        .unwrap();
    assert_eq!(search.unavailable, None);
}

#[test]
fn a_full_rest_ends_insensible() {
    let mut game = insensible_wren();
    command(&mut game, "full_rest", "wren", &[]);
    assert!(number(&game, "wren", "WIL") > 0);
    assert!(!has_status(&game, "wren", "insensible"));
}

#[test]
fn a_long_rests_restored_d6_to_wil_ends_insensible() {
    // HP is full and Wren is insensible: the d6 of the long rest is the rest's, not an
    // action, so she can take it (l.458)
    let mut game = insensible_wren();
    set_score(&mut game, "wren", "HP", 3);
    // The question comes to her though she cannot act, and her answer is the d6 on WIL
    command_waiting(&mut game, "long_rest", "wren");
    answer_restore(&mut game, Some("WIL"));
    assert!(!flag(&game, "wren", "RESTORE_OWED"));
    assert!(number(&game, "wren", "WIL") > 0);
    // The status goes at the end of the Pass which restored it
    assert!(!has_status(&game, "wren", "insensible"));
}

#[test]
fn dex_back_above_zero_ends_unable_to_move_and_dead_stays_dead() {
    let mut game = burrow(1);
    command(
        &mut game,
        "deal_damage",
        "wren",
        &[("amount", Value::whole(20)), ("attribute", text("DEX"))],
    );
    assert!(has_status(&game, "wren", "unable_to_move"));
    set_score(&mut game, "wren", "DEX", 3);
    command(
        &mut game,
        "deal_damage",
        "wren",
        &[("amount", Value::whole(0))],
    );
    assert!(!has_status(&game, "wren", "unable_to_move"));
    // A mouse at STR 0 is dead, and a roll up a new mouse follows (l.451)
    command(
        &mut game,
        "deal_damage",
        "wren",
        &[("amount", Value::whole(20)), ("attribute", text("STR"))],
    );
    assert!(has_status(&game, "wren", "dead"));
    set_score(&mut game, "wren", "STR", 3);
    command(
        &mut game,
        "deal_damage",
        "wren",
        &[("amount", Value::whole(0))],
    );
    assert!(has_status(&game, "wren", "dead"));
}
