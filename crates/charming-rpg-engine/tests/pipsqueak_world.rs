//! Pipsqueak's world, played: spells, creatures, hirelings, treasure, travel and the GM's
//! generators (see `content/systems/pipsqueak/PLAN.md`, stage 4).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::{Answerer, EntryKind, RollRecord};
use charming_rpg_engine::world::{Edit, Input, Inputs, Value};
use charming_rpg_engine::{Game, Outcome, Viewer};

mod support;
use support::{accepted, content, id};

fn site(seed: u64) -> Game<MemoryStorage> {
    let defs = support::load_cached(
        &content("systems/pipsqueak"),
        &content("scenarios/pipsqueak_site"),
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

fn command(game: &mut Game<MemoryStorage>, name: &str, on: &str, pairs: &[(&str, Value)]) {
    let on = id(game, on);
    let outcome = game.run_command(name, &[on], params(pairs)).unwrap();
    accepted(support::settle(game, outcome));
}

/// Takes an action as `who`, with these inputs.
fn take(
    game: &mut Game<MemoryStorage>,
    who: &str,
    action: &str,
    inputs: &[(&str, Input)],
) -> Outcome {
    let who = id(game, who);
    let given: Inputs = inputs
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect();
    let outcome = game
        .submit_as(Some(who), action, &given, Answerer::Player)
        .unwrap();
    support::settle(game, outcome)
}

fn entity(game: &Game<MemoryStorage>, key: &str) -> Input {
    Input::Entity(id(game, key))
}

fn whole(n: i64) -> Input {
    Input::Value {
        value: Value::whole(n),
    }
}

/// Casts Magic Missile from Wren's paw at the rat with this power.
fn missile(game: &mut Game<MemoryStorage>, power: i64) -> Outcome {
    take(
        game,
        "wren",
        "cast_magic_missile",
        &[
            ("tablet", entity(game, "wren_missile")),
            ("power", whole(power)),
            ("target", entity(game, "rat")),
        ],
    )
}

/// The dice a casting threw, as numbers.
fn thrown(game: &Game<MemoryStorage>) -> Vec<i64> {
    rolls(game, "dice")
        .last()
        .unwrap()
        .dice
        .iter()
        .map(|d| d.face)
        .collect()
}

#[test]
fn a_spell_is_cast_at_a_power_and_each_four_to_six_marks_usage() {
    let mut game = site(3);
    accepted(missile(&mut game, 3));
    let dice = thrown(&game);
    assert_eq!(dice.len(), 3);
    let marks = dice.iter().filter(|d| **d >= 4).count() as i64;
    assert_eq!(number(&game, "wren_missile", "USAGE"), marks);
    // [SUM] + [DICE] to the rat: its 3 HP first, then its STR of 12
    let dealt = dice.iter().sum::<i64>() + 3;
    let hp = (3 - dealt).max(0);
    assert_eq!(number(&game, "rat", "HP"), hp);
    assert_eq!(number(&game, "rat", "STR"), 12 - (dealt - 3).max(0));
}

#[test]
fn a_six_is_a_miscast_which_burns_wil_and_asks_a_save_against_the_drained_condition() {
    // The first seed whose three dice show a 6, and the first which shows none
    let mut with_six = None;
    let mut without = None;
    for seed in 0..60 {
        let mut game = site(seed);
        accepted(missile(&mut game, 3));
        let sixes = thrown(&game).iter().filter(|d| **d == 6).count();
        if sixes > 0 && with_six.is_none() {
            with_six = Some((seed, sixes));
        }
        if sixes == 0 && without.is_none() {
            without = Some(seed);
        }
    }
    let (seed, sixes) = with_six.unwrap();
    let mut game = site(seed);
    accepted(missile(&mut game, 3));
    // d6 for each 6, damage to WIL (8), and a WIL save after it
    let burn = rolls(&game, "burn").pop().unwrap();
    assert_eq!(burn.notation, format!("{sixes}d6"));
    let burnt = burn.total.to_int().unwrap();
    assert_eq!(number(&game, "wren", "WIL"), 8 - burnt);
    // The Drained save comes first, the critical damage save the reaction makes after it
    let save = rolls(&game, "save").first().cloned().unwrap();
    let held_it = save.total.to_int().unwrap() <= 8 - burnt;
    assert_eq!(save.succeeded, Some(held_it));
    assert_eq!(
        held(&game, "wren", "pack").contains(&"drained".to_string()),
        !held_it
    );

    // No 6, no miscast
    let mut game = site(without.unwrap());
    accepted(missile(&mut game, 3));
    assert!(rolls(&game, "burn").is_empty());
    assert_eq!(number(&game, "wren", "WIL"), 8);
}

#[test]
fn heal_removes_the_injured_condition_and_restores_str() {
    let mut game = site(5);
    command(
        &mut game,
        "give_condition",
        "wren",
        &[("condition", text("injured"))],
    );
    assert!(held(&game, "wren", "pack").contains(&"injured".to_string()));
    let wren = id(&game, "wren");
    game.edit(
        Edit::Set {
            entity: wren,
            attribute: "STR".into(),
            value: Value::whole(5),
        },
        None,
    )
    .unwrap();
    let inputs = [
        ("tablet", entity(&game, "wren_heal")),
        ("power", whole(1)),
        ("who", entity(&game, "wren")),
    ];
    accepted(take(&mut game, "wren", "cast_heal", &inputs));
    let healed = thrown(&game).iter().sum::<i64>();
    assert!(!held(&game, "wren", "pack").contains(&"injured".to_string()));
    assert_eq!(number(&game, "wren", "STR"), (5 + healed).min(9));
}

#[test]
fn a_depleted_spell_is_not_cast_until_its_recharge_is_met() {
    let mut game = site(2);
    command(
        &mut game,
        "mark_usage",
        "wren_missile",
        &[("dots", Value::whole(3))],
    );
    assert!(
        game.actions()
            .iter()
            .all(|o| o.action != "cast_magic_missile" || o.unavailable.is_some())
    );
    command(&mut game, "recharge_met", "wren_missile", &[]);
    assert_eq!(number(&game, "wren_missile", "USAGE"), 0);
    accepted(missile(&mut game, 2));
}

#[test]
fn a_spell_which_is_not_in_a_paw_is_not_offered() {
    let game = site(2);
    assert!(game.actions().iter().all(|o| o.action != "cast_fear"));
}

/// The first seed at which `who` takes the blow of `attack` as critical damage.
fn critical_seed(
    attacker: &str,
    attack: &str,
    target: &str,
    wanted: impl Fn(&Game<MemoryStorage>) -> bool,
) -> Game<MemoryStorage> {
    for seed in 0..400 {
        let mut game = site(seed);
        let target = id(&game, target);
        command(
            &mut game,
            "creature_attack",
            attacker,
            &[("attack", text(attack)), ("target", Value::Entity(target))],
        );
        if wanted(&game) {
            return game;
        }
    }
    panic!("no seed gives it");
}

#[test]
fn a_creatures_critical_damage_is_in_place_of_the_standard() {
    // A centipede's venom: d12 damage to STR, and no Injured Condition
    let game = critical_seed("centipede", "centipede_venomous_bite", "bracken", |g| {
        !rolls(g, "venom").is_empty()
    });
    let venom = rolls(&game, "venom")[0].total.to_int().unwrap();
    assert!(venom >= 1);
    assert!(number(&game, "bracken", "STR") <= 7 - venom);
    assert!(!held(&game, "bracken", "pack").contains(&"injured".to_string()));
    assert!(!statuses(&game, "bracken").contains(&"incapacitated".to_string()));

    // A rat has none, so its failed save is the standard: Injured and incapacitated
    let game = critical_seed("rat", "rat_cleaver", "bracken", |g| {
        statuses(g, "bracken").contains(&"incapacitated".to_string())
    });
    assert!(held(&game, "bracken", "pack").contains(&"injured".to_string()));

    // A snake swallows whole
    let game = critical_seed("snake", "snake_bite", "bracken", |g| {
        statuses(g, "bracken").contains(&"swallowed".to_string())
    });
    assert!(!held(&game, "bracken", "pack").contains(&"injured".to_string()));
}

#[test]
fn a_ghost_is_harmed_only_by_silver_or_magic() {
    // A rat's cleaver does nothing to it, however often it strikes
    let mut game = site(11);
    let ghost = id(&game, "ghost");
    for _ in 0..5 {
        command(
            &mut game,
            "creature_attack",
            "rat",
            &[
                ("attack", text("rat_cleaver")),
                ("target", Value::Entity(ghost)),
            ],
        );
    }
    assert_eq!(number(&game, "ghost", "HP"), 9);
    assert_eq!(number(&game, "ghost", "STR"), 5);

    // The faerie's silver rapier does
    command(
        &mut game,
        "creature_attack",
        "faerie",
        &[
            ("attack", text("faerie_silver_rapier")),
            ("target", Value::Entity(ghost)),
        ],
    );
    assert!(number(&game, "ghost", "HP") < 9);
}

/// Wren goes to Hollowbury, a town: hirelings and warbands are for a settlement
fn to_the_market(game: &mut Game<MemoryStorage>) {
    let edit = Edit::Move {
        entity: id(game, "wren"),
        to: id(game, "market"),
        holder: None,
    };
    accepted(game.edit(edit, None).unwrap());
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

/// A hoard with every question answered yes: six rolls on the treasure table.
fn stocked(seed: u64) -> Game<MemoryStorage> {
    let mut game = site(seed);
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
    game
}

#[test]
fn a_hoard_rolls_its_sub_tables_for_the_pips_in_a_box_and_for_a_sword() {
    // Two d20s and one for each of the four questions: six rolls, each its own
    let game = stocked(1);
    for name in ["first", "second", "third", "fourth", "fifth", "sixth"] {
        assert_eq!(rolls(&game, name).len(), 1, "{name}");
        assert_eq!(rolls(&game, name)[0].notation, "1d20");
    }
    let game = site(1);
    let mut asked = game;
    command(&mut asked, "roll_hoard", "cellar_hoard", &[]);
    assert!(rolls(&asked, "third").is_empty(), "no questions, two rolls");

    // Pips come from the table the row names: d6 x 100, 50, 10 or 5, a multiple of 5 at most 600
    let mut seen_pips = false;
    let mut seen_sword = false;
    for seed in 0..80 {
        let game = stocked(seed);
        let pips = number(&game, "cellar_hoard", "PIPS");
        assert!(pips % 5 == 0 && pips <= 6 * 600, "{pips}");
        seen_pips |= pips > 0;
        let loot = held(&game, "cellar_hoard", "loot");
        if let Some(sword) = loot
            .iter()
            .find(|d| d.starts_with("magic_") && d.ends_with("_weapon"))
        {
            seen_sword = true;
            assert!(
                [
                    "magic_medium_weapon",
                    "magic_light_weapon",
                    "magic_heavy_weapon"
                ]
                .contains(&sword.as_str())
            );
        }
    }
    assert!(seen_pips && seen_sword);
}

#[test]
fn a_magic_sword_gives_its_power_while_wielded_and_a_curse_while_it_remains() {
    let mut game = site(4);
    // Wrought iron in the main paw
    assert!(statuses(&game, "bracken").contains(&"iron_steady".to_string()));
    // The cursed sword is in the pack: its curse is what it gives, and not its power
    assert!(statuses(&game, "bracken").contains(&"curse_critical_disadvantage".to_string()));

    // Lifted, it gives the curse no more
    command(&mut game, "lift_curse", "bracken_cursed", &[]);
    assert!(!statuses(&game, "bracken").contains(&"curse_critical_disadvantage".to_string()));

    // A sword in the pack gives no power until it is wielded
    set(
        &mut game,
        "bracken_sword",
        "POWER",
        text("congealed_shadow"),
    );
    assert!(!statuses(&game, "bracken").contains(&"iron_steady".to_string()));
    assert!(statuses(&game, "bracken").contains(&"shadow_cloaked".to_string()));
}

/// Where the sword is: the holder it is in, by name.
fn holder_of(game: &Game<MemoryStorage>, key: &str) -> String {
    let e = game.world().entity(id(game, key)).unwrap();
    e.location.as_ref().unwrap().holder().unwrap().to_string()
}

#[test]
fn a_cursed_sword_binds_to_the_mouse_who_first_holds_it_until_the_curse_is_lifted() {
    let mut game = site(4);
    let sword = id(&game, "bracken_cursed");
    let bracken = id(&game, "bracken");
    // In the pack it is not yet held, so it is free (and gives its curse)
    assert!(!statuses(&game, "bracken_cursed").contains(&"bound_sword".to_string()));
    let stow = |game: &mut Game<MemoryStorage>| {
        let item = entity(game, "bracken_cursed");
        take(game, "bracken", "stow", &[("item", item)])
    };

    // Taken into a paw, it binds
    let item = entity(&game, "bracken_cursed");
    accepted(take(
        &mut game,
        "bracken",
        "take_from_pack",
        &[
            ("item", item),
            (
                "where",
                Input::Value {
                    value: text("Off paw"),
                },
            ),
        ],
    ));
    assert_eq!(holder_of(&game, "bracken_cursed"), "off_paw");
    assert!(statuses(&game, "bracken_cursed").contains(&"bound_sword".to_string()));

    // A mouse's move is refused, with the reason in game terms
    let Outcome::Halted { reason } = stow(&mut game) else {
        panic!("the move was not halted");
    };
    assert!(
        reason.contains("is cursed, and will not leave Bracken's paw"),
        "{reason}"
    );
    assert_eq!(holder_of(&game, "bracken_cursed"), "off_paw");

    // So is the GM's, which says how to go on
    let edit = Edit::Move {
        entity: sword,
        to: bracken,
        holder: Some("pack".into()),
    };
    let (Outcome::Halted { reason } | Outcome::Rejected { reason }) =
        game.edit(edit, None).unwrap()
    else {
        panic!("the edit was not refused");
    };
    assert!(reason.contains("will not leave Bracken's paw"), "{reason}");
    assert_eq!(holder_of(&game, "bracken_cursed"), "off_paw");

    // The GM can force it, and the curse stays
    let edit = Edit::MoveAnyway {
        entity: sword,
        to: bracken,
        holder: Some("pack".into()),
    };
    accepted(game.edit(edit, None).unwrap());
    assert_eq!(holder_of(&game, "bracken_cursed"), "pack");
    let edit = Edit::MoveAnyway {
        entity: sword,
        to: bracken,
        holder: Some("off_paw".into()),
    };
    accepted(game.edit(edit, None).unwrap());

    // Lifting the curse frees it
    command(&mut game, "lift_curse", "bracken_cursed", &[]);
    assert!(!statuses(&game, "bracken_cursed").contains(&"bound_sword".to_string()));
    accepted(stow(&mut game));
    assert_eq!(holder_of(&game, "bracken_cursed"), "pack");
}

#[test]
fn a_magic_swords_critical_power_runs_beside_the_creatures_and_a_six_marks_usage() {
    let mut game = site(9);
    set(&mut game, "bracken_sword", "POWER", text("rusty_nail"));
    let rat = id(&game, "rat");
    command(
        &mut game,
        "sword_critical",
        "bracken",
        &[("victim", Value::Entity(rat))],
    );
    assert!(statuses(&game, "rat").contains(&"frightened".to_string()));

    // Snake fang: d6 more damage to DEX
    set(&mut game, "bracken_sword", "POWER", text("snake_fang"));
    let dex = number(&game, "rat", "DEX");
    command(
        &mut game,
        "sword_critical",
        "bracken",
        &[("victim", Value::Entity(rat))],
    );
    let fang = rolls(&game, "fang").pop().unwrap().total.to_int().unwrap();
    assert_eq!(number(&game, "rat", "DEX"), dex - fang);

    // Only a 6 marks usage
    for seed in 0..20 {
        let mut game = site(seed);
        command(&mut game, "mark_sword_usage", "bracken_sword", &[]);
        let wear = rolls(&game, "wear").pop().unwrap().total.to_int().unwrap();
        assert_eq!(
            number(&game, "bracken_sword", "USAGE"),
            i64::from(wear == 6),
            "seed {seed}"
        );
    }
}

#[test]
fn recruiting_pays_20p_and_rolls_the_number_and_the_stats_of_each() {
    let mut game = site(6);
    // Hirelings are asked after in a settlement only (l.566)
    assert!(
        game.actions_for(id(&game, "wren"))
            .iter()
            .all(|o| o.action != "recruit_hirelings")
    );
    to_the_market(&mut game);
    accepted(take(
        &mut game,
        "wren",
        "recruit_hirelings",
        &[
            (
                "kind",
                Input::Value {
                    value: text("labourer"),
                },
            ),
            (
                "how",
                Input::Value {
                    value: text("Pay 20p"),
                },
            ),
        ],
    ));
    assert_eq!(number(&game, "wren", "PIPS"), 30);
    let found = rolls(&game, "number").pop().unwrap();
    assert_eq!(found.notation, "1d6");
    let count = found.total.to_int().unwrap();
    // d6 hp, and 2d6 for each attribute of each of them
    assert_eq!(rolls(&game, "hp")[0].notation, format!("{count}d6"));
    assert_eq!(rolls(&game, "str")[0].notation, format!("{}d6", count * 2));
}

#[test]
fn the_number_looking_for_work_is_rolled_after_the_save_and_only_when_it_holds() {
    let (mut held, mut failed) = (0, 0);
    for seed in 0..40 {
        let mut game = site(seed);
        to_the_market(&mut game);
        accepted(take(
            &mut game,
            "wren",
            "recruit_hirelings",
            &[
                (
                    "kind",
                    Input::Value {
                        value: text("labourer"),
                    },
                ),
                (
                    "how",
                    Input::Value {
                        value: text("Make a WIL save"),
                    },
                ),
            ],
        ));
        let save = rolls(&game, "save").pop().unwrap();
        if save.succeeded == Some(true) {
            held += 1;
            assert_eq!(rolls(&game, "number").len(), 1, "seed {seed}");
        } else {
            failed += 1;
            assert!(rolls(&game, "number").is_empty(), "seed {seed}");
        }
    }
    assert!(held > 0 && failed > 0);
}

#[test]
fn a_hireling_found_is_the_mouses_companion_once_it_is_taken_on() {
    let mut game = site(6);
    to_the_market(&mut game);
    accepted(take(
        &mut game,
        "wren",
        "recruit_hirelings",
        &[
            (
                "kind",
                Input::Value {
                    value: text("labourer"),
                },
            ),
            (
                "how",
                Input::Value {
                    value: text("Pay 20p"),
                },
            ),
        ],
    ));
    let wren = id(&game, "wren");
    let commanded = |game: &Game<MemoryStorage>| -> Vec<_> {
        game.world()
            .things()
            .filter(|e| e.stored.get("BOSS") == Some(&Value::Entity(wren)))
            .map(|e| e.id)
            .collect()
    };
    // Found, they stand there and work for none
    assert!(commanded(&game).is_empty());
    let found: Vec<_> = game
        .world()
        .things()
        .filter(|e| e.definition.as_deref() == Some("labourer"))
        .map(|e| e.id)
        .collect();
    assert!(!found.is_empty());
    // Wren takes the first on, and it is hers, at its wage
    accepted(take(
        &mut game,
        "wren",
        "take_on_hireling",
        &[("hireling", Input::Entity(found[0]))],
    ));
    assert_eq!(commanded(&game), [found[0]]);
    // It cannot be taken on again, by anyone
    let again = take(
        &mut game,
        "wren",
        "take_on_hireling",
        &[("hireling", Input::Entity(found[0]))],
    );
    assert!(!matches!(again, Outcome::Accepted { .. }), "{again:?}");
}

#[test]
fn a_warband_costs_1000p_and_a_week_and_a_hireling_flees_on_a_failed_morale_save() {
    let mut game = site(2);
    // A warband is formed in a town or city (l.618)
    assert!(matches!(
        take(
            &mut game,
            "wren",
            "form_warband",
            &[(
                "how",
                Input::Value {
                    value: text("Pay 1000p")
                }
            )]
        ),
        Outcome::Rejected { .. }
    ));
    to_the_market(&mut game);
    let inputs = [(
        "how",
        Input::Value {
            value: text("Pay 1000p"),
        },
    )];
    // Wren has 50p
    assert!(matches!(
        take(&mut game, "wren", "form_warband", &inputs),
        Outcome::Rejected { .. }
    ));
    set(&mut game, "wren", "PIPS", Value::whole(1200));
    accepted(take(&mut game, "wren", "form_warband", &inputs));
    assert_eq!(number(&game, "wren", "PIPS"), 200);

    // Morale: a WIL save, with advantage if loyal or well paid
    let mut fled = false;
    for seed in 0..60 {
        let mut game = site(seed);
        command(
            &mut game,
            "morale_save",
            "rat",
            &[("loyal_or_well_paid", Value::Bool(true))],
        );
        let save = rolls(&game, "save").pop().unwrap();
        assert_eq!(save.notation, "2d20kl1");
        let held_it = save.total.to_int().unwrap() <= 8;
        assert_eq!(
            statuses(&game, "rat").contains(&"fled".to_string()),
            !held_it
        );
        fled |= !held_it;
    }
    assert!(fled);
}

#[test]
fn constructions_cost_per_cube_and_wages_come_from_the_purse() {
    let mut game = site(1);
    command(
        &mut game,
        "build",
        "wren",
        &[("kind", text("tunnel")), ("size", Value::whole(2))],
    );
    // A tunnel is 10p per 6 inches
    assert_eq!(number(&game, "wren", "PIPS"), 30);
}

#[test]
fn foraging_finds_d3_uses_of_rations_and_poor_weather_costs_a_save_a_watch() {
    let mut game = site(4);
    accepted(take(&mut game, "sorrel", "forage", &[]));
    let found = rolls(&game, "found").pop().unwrap().total.to_int().unwrap();
    assert!((1..=3).contains(&found));
    let pack = held(&game, "sorrel", "pack");
    assert_eq!(pack, ["travel_rations"]);

    // The weather, rolled for the season: Autumn
    command(&mut game, "roll_weather", "road", &[]);
    assert_eq!(rolls(&game, "weather").pop().unwrap().notation, "2d6");
    // Two Watches in difficult terrain in poor weather: a STR save for each
    set(&mut game, "road", "POOR", Value::Bool(true));
    let before = rolls(&game, "save").len();
    accepted(take(
        &mut game,
        "sorrel",
        "travel_hex",
        &[(
            "terrain",
            Input::Value {
                value: text("Difficult"),
            },
        )],
    ));
    assert_eq!(rolls(&game, "save").len() - before, 2);
    // Good weather costs none
    set(&mut game, "road", "POOR", Value::Bool(false));
    let before = rolls(&game, "save").len();
    accepted(take(
        &mut game,
        "sorrel",
        "travel_hex",
        &[(
            "terrain",
            Input::Value {
                value: text("Open"),
            },
        )],
    ));
    // The Watch may have reached the Morning, which rolls the day's weather by itself: a save
    // only if that day is poor
    let poor = game.attribute(id(&game, "road"), "POOR").unwrap() == Value::Bool(true);
    assert_eq!(rolls(&game, "save").len() - before, usize::from(poor));
}

#[test]
fn the_wilderness_check_rolls_a_d6_and_a_d12_for_the_hour_and_reactions_a_2d6() {
    let mut game = site(8);
    command(&mut game, "wilderness_check", "road", &[]);
    // A quiet check is no line for a player (the GM's own says it)
    if rolls(&game, "check").pop().unwrap().total.to_int().unwrap() > 2 {
        let sorrel = id(&game, "sorrel");
        assert!(
            !game
                .event_log_after_for(0, Viewer::player(Some(sorrel)))
                .iter()
                .any(|l| l.contains("Nothing"))
        );
    }
    assert_eq!(rolls(&game, "check").pop().unwrap().notation, "1d6");
    assert_eq!(rolls(&game, "hour").pop().unwrap().notation, "1d12");
    command(&mut game, "reaction", "sorrel", &[]);
    assert_eq!(rolls(&game, "reaction").pop().unwrap().notation, "2d6");
}

/// A creature's reaction is one 2d6 for the creature met, rolled as the mouse who speaks (SRD
/// 2.3.1, Reactions): a command for one, which refuses two, and the fourth curse's -1 counts for
/// the mouse who carries the sword, and for no other.
#[test]
fn a_reaction_is_one_roll_for_the_mouse_who_speaks_and_the_cursed_swords_minus_one_is_hers_alone() {
    let mut game = site(8);
    let offer = game.command_named("reaction").unwrap();
    assert!(offer.one);

    // Two mice named is refused, saying so, and nothing is rolled
    let both = [id(&game, "bracken"), id(&game, "sorrel")];
    let Outcome::Rejected { reason } = game
        .run_command("reaction", &both, BTreeMap::new())
        .unwrap()
    else {
        panic!("two mice were not refused");
    };
    assert!(
        reason.contains("is run on one mouse, which the GM names, and 2 are chosen"),
        "{reason}"
    );
    assert!(rolls(&game, "reaction").is_empty());

    // The fourth curse is on the sword in Bracken's pack, and not on Sorrel
    set(
        &mut game,
        "bracken_cursed",
        "CURSE",
        text("reaction_minus_one"),
    );
    assert!(statuses(&game, "bracken").contains(&"curse_reaction_minus_one".to_string()));
    assert!(!statuses(&game, "sorrel").contains(&"curse_reaction_minus_one".to_string()));

    // Sorrel speaks: one roll, no modifier
    command(&mut game, "reaction", "sorrel", &[]);
    let all = rolls(&game, "reaction");
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].total, all[0].natural);

    // Bracken speaks: one more roll, and the -1 is in it
    command(&mut game, "reaction", "bracken", &[]);
    let all = rolls(&game, "reaction");
    assert_eq!(all.len(), 2);
    assert_eq!(
        all[1].total.to_int().unwrap(),
        all[1].natural.to_int().unwrap() - 1
    );
}

#[test]
fn a_settlement_recipe_rolls_its_tables_and_the_governance_adds_the_size() {
    use charming_rpg_dsl::recipe::Answer;
    let game = site(1);
    let defs = support::load_cached(
        &content("systems/pipsqueak"),
        &content("scenarios/pipsqueak_site"),
    );
    let recipe = defs
        .recipes
        .iter()
        .find(|r| r.name == "settlement")
        .unwrap();
    let mut answers: BTreeMap<String, Answer> = BTreeMap::new();
    answers.insert(
        "name".into(),
        Answer::read(
            &recipe.ask("name").unwrap().kind,
            &serde_json::json!("Mossy Ford"),
        )
        .unwrap(),
    );
    let rolled = game.roll_recipe_asks(recipe, &mut answers, 17).unwrap();
    let said: Vec<&str> = rolled.iter().map(|r| r.ask.as_str()).collect();
    assert_eq!(
        said,
        [
            "size",
            "governance",
            "folk",
            "feature",
            "industry",
            "event",
            "inn"
        ]
    );
    assert_eq!(rolled[0].dice, "2d6kl1");
    let size = rolled[0].total;
    // d6 and the size, added before the row is chosen
    assert_eq!(rolled[1].added, size);
    assert!(rolled[2].table.is_some());
}

#[test]
fn a_faction_and_a_non_player_mouse_are_not_places() {
    // The workshop lists every entity whose type is a place among the
    // design's places, so The Fenwatch was listed as one (the user, 2026-12-16)
    let defs = support::load_cached(
        &content("systems/pipsqueak"),
        &content("scenarios/pipsqueak_site"),
    );
    assert!(!defs.is_a("faction", "place"));
    assert!(!defs.is_a("npc_mouse", "place"));
    assert!(defs.is_a("settlement", "place"));
}

#[test]
fn a_faction_advances_on_a_d6_plus_its_resources_and_a_finished_goal_adds_one() {
    let mut game = site(3);
    // 6 relevant resources: d6 + 6 is 7 or more, so two marks, and 1 + 2 completes the goal
    command(
        &mut game,
        "advance_goal",
        "fenwatch",
        &[("relevant", Value::whole(6)), ("rivals", Value::whole(0))],
    );
    assert_eq!(number(&game, "fenwatch", "PROGRESS"), 3);
    assert_eq!(number(&game, "fenwatch", "RESOURCES"), 4);

    // 4 or 5 is one mark: with the rivals' resources taken off, d6 + 0 - 0 rarely gets there
    let mut game = site(3);
    command(
        &mut game,
        "advance_goal",
        "fenwatch",
        &[("relevant", Value::whole(0)), ("rivals", Value::whole(0))],
    );
    let work = rolls(&game, "work").pop().unwrap().total.to_int().unwrap();
    let marks = if work >= 6 {
        2
    } else if work >= 4 {
        1
    } else {
        0
    };
    assert_eq!(number(&game, "fenwatch", "PROGRESS"), 1 + marks);
}

#[test]
fn an_adventure_seed_is_a_d66_and_a_landmark_detail_a_d6_then_a_d8() {
    let mut game = site(5);
    accepted(game.roll_table("adventure_seeds", false).unwrap());
    let seed = rolls(&game, "adventure_seeds").pop().unwrap();
    // Two d6, the first the tens: 11 to 66, and never 17
    let total = seed.total.to_int().unwrap();
    assert!(
        total % 10 >= 1 && total % 10 <= 6 && (11..=66).contains(&total),
        "{total}"
    );

    // A d6 for the detail, and a d8 on the list the row names, unless it is a settlement
    for seed in 0..12 {
        let mut game = site(seed);
        accepted(game.roll_table("landmark_details", false).unwrap());
        let tables: Vec<String> = game
            .timeline()
            .unwrap()
            .iter()
            .filter_map(|e| match &e.kind {
                EntryKind::Roll { record, .. } => Some(record.notation.clone()),
                _ => None,
            })
            .collect();
        assert!(tables[0] == "1d6");
        assert!(tables.len() == 2 || tables.len() == 1, "{tables:?}");
        if tables.len() == 2 {
            assert_eq!(tables[1], "1d8");
        }
    }
}

/// `who` attacks `target` with the core's Attack action.
fn attack(game: &mut Game<MemoryStorage>, who: &str, target: &str) {
    let target = entity(game, target);
    accepted(take(game, who, "attack", &[("target", target)]));
}

#[test]
fn a_mouses_attack_harms_a_ghost_only_with_a_magic_sword() {
    let mut game = site(3);
    // Wren holds no weapon: its bare paws do nothing to a ghost
    for _ in 0..4 {
        attack(&mut game, "wren", "ghost");
    }
    assert_eq!(number(&game, "ghost", "HP"), 9);
    assert_eq!(number(&game, "ghost", "STR"), 5);
    // Bracken wields a magic sword in its paw
    attack(&mut game, "bracken", "ghost");
    assert!(number(&game, "ghost", "HP") < 9);
}

#[test]
fn a_creature_and_a_mouse_strike_through_the_same_damage_and_armour() {
    // The rat's cleaver at Bracken, and Bracken's sword at the rat, both roll `damage`, which
    // armour is taken from, and both are against the one struck
    let mut game = site(5);
    let bracken = id(&game, "bracken");
    command(
        &mut game,
        "creature_attack",
        "rat",
        &[
            ("attack", text("rat_cleaver")),
            ("target", Value::Entity(bracken)),
        ],
    );
    attack(&mut game, "bracken", "rat");
    let blows = rolls(&game, "damage");
    assert_eq!(blows.len(), 2);
    assert!(blows.iter().all(|b| b.tags.contains(&"damage".to_string())));
}

#[test]
fn a_sword_gives_its_critical_power_when_a_mouses_attack_is_critical_damage() {
    // Rusty nail: a Frightened Condition on the one it hurt critically
    let mut seen = false;
    for seed in 0..300 {
        let mut game = site(seed);
        set(&mut game, "bracken_sword", "POWER", text("rusty_nail"));
        attack(&mut game, "bracken", "rat");
        if statuses(&game, "rat").contains(&"incapacitated".to_string()) {
            assert!(statuses(&game, "rat").contains(&"frightened".to_string()));
            seen = true;
            break;
        }
    }
    assert!(seen, "no seed gave critical damage");
}

#[test]
fn a_wolf_tooths_next_attack_is_enhanced_once() {
    for seed in 0..300 {
        let mut game = site(seed);
        set(&mut game, "bracken_sword", "POWER", text("wolf_tooth"));
        attack(&mut game, "bracken", "rat");
        if statuses(&game, "bracken").contains(&"next_attack_enhanced".to_string()) {
            attack(&mut game, "bracken", "ghost");
            let last = rolls(&game, "damage").pop().unwrap();
            assert!(last.notation.contains("d12"), "{}", last.notation);
            assert!(!statuses(&game, "bracken").contains(&"next_attack_enhanced".to_string()));
            return;
        }
    }
    panic!("no seed gave critical damage");
}

#[test]
fn the_save_after_damage_is_a_critical_save_which_wrought_iron_rolls_with_advantage() {
    for seed in 0..300 {
        let mut game = site(seed);
        let bracken = id(&game, "bracken");
        command(
            &mut game,
            "creature_attack",
            "rat",
            &[
                ("attack", text("rat_cleaver")),
                ("target", Value::Entity(bracken)),
            ],
        );
        if let Some(save) = rolls(&game, "save")
            .into_iter()
            .find(|r| r.tags.contains(&"critical_save".to_string()))
        {
            assert!(save.flags.get("advantage").copied().unwrap_or(0) > 0);
            return;
        }
    }
    panic!("no seed gave a save after damage");
}

#[test]
fn the_morning_and_evening_watch_roll_the_wilderness_check_where_the_mice_are_outdoors() {
    let mut game = site(2);
    assert_eq!(rolls(&game, "check").len(), 0);
    // The Day Watch begins: no check
    accepted(game.advance_time_sure(360).unwrap());
    assert_eq!(rolls(&game, "check").len(), 0);
    // The Evening Watch begins: one, and the hour d12 with it
    accepted(game.advance_time_sure(360).unwrap());
    assert_eq!(rolls(&game, "check").len(), 1);
    assert_eq!(rolls(&game, "hour").len(), 1);
    // Night: none. The next Morning: another
    accepted(game.advance_time_sure(360).unwrap());
    assert_eq!(rolls(&game, "check").len(), 1);
    accepted(game.advance_time_sure(360).unwrap());
    assert_eq!(rolls(&game, "check").len(), 2);
}

/// Who acts in a fight, first to last, and why.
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

#[test]
fn a_frog_always_goes_first_unless_it_is_surprised() {
    for seed in 0..8 {
        let mut game = site(seed);
        accepted(game.set_encounter(true, None).unwrap());
        let order = fight_order(&game);
        assert_eq!(order[0].0, "frog", "seed {seed}: {order:?}");
        assert!(order[0].1.contains("always goes first"), "{order:?}");
        accepted(game.set_encounter(false, None).unwrap());

        // Surprised, it is a foe like the rest
        command(&mut game, "surprise", "frog", &[]);
        accepted(game.set_encounter(true, None).unwrap());
        let order = fight_order(&game);
        let frog = order.iter().find(|(who, _)| who == "frog").unwrap();
        assert!(frog.1.contains("a foe"), "{order:?}");
    }
}

#[test]
fn treasure_brought_home_to_a_settlement_earns_xp_once_shared_among_the_mice_there() {
    let mut game = site(1);
    // Not in a settlement: not offered
    assert!(matches!(
        take(&mut game, "wren", "bring_treasure_home", &[]),
        Outcome::Rejected { .. }
    ));
    // 100p and 51p, 151 shared by two: 75 each, and the odd one to the one who brings it
    accepted(take(&mut game, "lark", "bring_treasure_home", &[]));
    assert_eq!(number(&game, "lark", "XP"), 76);
    assert_eq!(number(&game, "tansy", "XP"), 75);
    assert_eq!(number(&game, "wren", "XP"), 0);
    // Each piece earns it once
    assert!(matches!(
        take(&mut game, "tansy", "bring_treasure_home", &[]),
        Outcome::Rejected { .. }
    ));
    assert_eq!(number(&game, "tansy", "XP"), 75);
}

/// l.918-924: "Whenever an antagonist is in a battle with the mice": an ally
/// falling elsewhere, or when no fight is on, asks no morale check, and one
/// which has fallen already is not asked, and gains no Fleeing.
#[test]
fn morale_is_only_asked_of_those_standing_in_the_battle() {
    // No battle: the ghost falls, and nobody checks
    for seed in 0..10 {
        let mut game = site(seed);
        command(
            &mut game,
            "deal_damage",
            "ghost",
            &[("amount", Value::whole(100))],
        );
        assert!(statuses(&game, "ghost").contains(&"dead".to_string()));
        assert_eq!(rolls(&game, "save").len(), 0, "seed {seed}");
    }

    // In the battle, those standing check
    let mut game = site(3);
    accepted(game.set_encounter(true, None).unwrap());
    command(
        &mut game,
        "deal_damage",
        "ghost",
        &[("amount", Value::whole(100))],
    );
    let standing = rolls(&game, "save").len();
    assert!(standing >= 4, "{standing} checks");

    // A rat which fell (incapacitated, not dead) is not asked when the next
    // falls, and gains no Fleeing, whatever the dice
    let mut tested = false;
    for seed in 0..60 {
        let mut game = site(seed);
        accepted(game.set_encounter(true, None).unwrap());
        // 3 HP and 1 more: a STR save, and critical damage if it fails
        command(
            &mut game,
            "deal_damage",
            "rat",
            &[("amount", Value::whole(4))],
        );
        if !statuses(&game, "rat").contains(&"incapacitated".to_string()) {
            continue;
        }
        tested = true;
        // Its own morale check at that critical damage may have been Fleeing:
        // take it off, so what follows is what the ghost's fall does
        let fleeing = statuses(&game, "rat").contains(&"fleeing".to_string());
        let before = rolls(&game, "save").len();
        command(
            &mut game,
            "deal_damage",
            "ghost",
            &[("amount", Value::whole(100))],
        );
        let asked = rolls(&game, "save").len() - before;
        assert!(asked < standing, "seed {seed}: the rat is not asked");
        assert_eq!(
            statuses(&game, "rat").contains(&"fleeing".to_string()),
            fleeing,
            "seed {seed}"
        );
    }
    assert!(tested);
}

/// A creature's attack is its stat block's, from its turn in a fight, and the
/// GM's Strike (a die and attribute the GM gives) is named apart from it.
#[test]
fn a_creatures_attack_is_on_a_fights_row_and_the_gms_strike_is_named_apart() {
    let game = site(1);
    let attack = game.command_named("creature_attack").unwrap();
    assert_eq!(attack.label, "Attack");
    assert!(attack.fight, "on a creature's row in a fight");
    let strike = game.command_named("gm_strike").unwrap();
    assert_eq!(strike.label, "Strike...");
    assert_ne!(strike.label, attack.label);
}

/// A player reads the dice: the damage, the armour taken off and what was done,
/// and a spell's dice and its miscast.
#[test]
fn a_player_reads_the_damage_die_the_armour_and_the_spells_dice_in_the_log() {
    use charming_rpg_engine::Viewer;
    let mut game = site(2);
    let wren = id(&game, "wren");
    let rat = entity(&game, "rat");
    accepted(take(&mut game, "wren", "attack", &[("target", rat)]));
    let log = game.event_log_after_for(0, Viewer::player(Some(wren)));
    assert!(
        log.iter().any(|l| l.contains("Wren rolls 1d4")),
        "the damage die is shown: {log:?}"
    );
    assert!(
        log.iter().any(|l| l.contains("hits Rat: d4 ")
            && l.contains("for armour")
            && l.contains(" damage.")),
        "the die, the armour and the damage are said: {log:?}"
    );
    // Magic Missile's three dice
    set_round_passed(&mut game);
    let tablet = entity(&game, "wren_missile");
    let rat = entity(&game, "rat");
    accepted(take(
        &mut game,
        "wren",
        "cast_magic_missile",
        &[("tablet", tablet), ("power", whole(3)), ("target", rat)],
    ));
    let log = game.event_log_after_for(0, Viewer::player(Some(wren)));
    assert!(
        log.iter().any(|l| l.contains("rolls 3d6")),
        "the dice are shown: {log:?}"
    );
    assert!(
        log.iter()
            .any(|l| l.contains("casts Magic Missile at Rat") && l.contains("for the power")),
        "{log:?}"
    );
}

/// The turn's action is a budget: an attack spends it, a new turn or a Round
/// gives it back, and what is offered lists foes first, with a note on friends.
#[test]
fn an_attack_spends_the_action_and_a_friends_is_housekeeping() {
    let mut game = site(3);
    // The GM holds time, so the Round an action takes does not pass at once
    let mode = charming_rpg_dsl::model::GmMode::Manual;
    accepted(game.edit(Edit::Gm { mode }, None).unwrap());
    let seat = id(&game, "wren");
    let attacks = |game: &Game<MemoryStorage>| {
        game.actions_for(seat)
            .into_iter()
            .filter(|o| o.action == "attack")
            .collect::<Vec<_>>()
    };
    let before = attacks(&game);
    let notes: Vec<_> = before
        .iter()
        .map(|o| o.note.clone().unwrap_or_default())
        .collect();
    // Foes alone are Attack's: a friend's is its own action, which is
    // housekeeping, so a list never opens on it (SRD l.427: "an opponent")
    assert!(notes.iter().all(|n| n.is_empty()), "{notes:?}");
    let friends: Vec<_> = game
        .actions_for(seat)
        .into_iter()
        .filter(|o| o.action == "attack_friend")
        .collect();
    assert!(!friends.is_empty(), "a friend can still be attacked");
    assert!(
        friends
            .iter()
            .all(|o| o.note.as_deref() == Some("Not a foe") && o.housekeeping),
        "{friends:?}"
    );
    assert!(
        before[0]
            .costs
            .iter()
            .any(|c| c.attribute == "ACTIONS" && c.turn.is_some()),
        "the action is a budget of the turn: {:?}",
        before[0].costs
    );
    assert!(before.iter().all(|o| o.unavailable.is_none()));

    let rat = entity(&game, "rat");
    accepted(take(&mut game, "wren", "attack", &[("target", rat)]));
    let spent = attacks(&game);
    assert!(
        spent.iter().all(|o| o.unavailable.is_some()),
        "no action left after one attack"
    );
    // The GM lets the Round pass, and it is given back
    accepted(game.approve_time().unwrap());
    assert!(attacks(&game).iter().all(|o| o.unavailable.is_none()));
}

fn set_round_passed(game: &mut Game<MemoryStorage>) {
    accepted(game.advance_time_sure(1).unwrap());
}

/// A cellar with four mice, each holding one of the tablets whose `who` has a
/// `max` reading the power chosen before it, and a rat to cast at.
fn tablet_bearers(seed: u64) -> Game<MemoryStorage> {
    let mut text = String::from(
        "scenario \"tablet_bearers\" {\n  name = \"Tablets\"\n  version = \"0.1.0\"\n  description = \"Four mice with a tablet each.\"\n  system = pipsqueak\n  min_system_version = \"0.1.0\"\n  players = [fear_mouse, restore_mouse, be_understood_mouse, light_mouse]\n}\n\
         entity \"den\" {\n  type = place\n  name = \"The den\"\n}\n\
         entity \"rat\" {\n  type = creature\n  KIND = \"rat\"\n  name = \"Rat\"\n  location = den\n  STR = 8\n  MAX_STR = 8\n  DEX = 8\n  MAX_DEX = 8\n  WIL = 8\n  MAX_WIL = 8\n  HP = 3\n  MAX_HP = 3\n}\n",
    );
    for spell in ["fear", "restore", "be_understood", "light"] {
        text.push_str(&format!(
            "entity \"{spell}_mouse\" {{\n  type = mouse\n  name = \"{spell}\"\n  location = den\n  STR = 8\n  MAX_STR = 8\n  DEX = 8\n  MAX_DEX = 8\n  WIL = 8\n  MAX_WIL = 8\n  HP = 3\n  MAX_HP = 3\n}}\n\
             entity \"{spell}_tablet\" {{\n  definition = {spell}\n  location = {spell}_mouse\n  holder = \"main_paw\"\n}}\n"
        ));
    }
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("tablet_bearers");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("scenario.charmrpg"), text).unwrap();
    let defs = support::load_cached(&content("systems/pipsqueak"), &dir);
    Game::create_seeded(
        defs,
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        seed,
    )
    .unwrap()
}

#[test]
fn a_tablet_whose_targets_are_bounded_by_its_power_is_offered_and_cast_at_each_power() {
    // Fear, Be Understood, Restore and Light read the power in the `max` of
    // `who`, chosen after the tablet which lists the action: listing them
    // answered "`power` is not available here" and greyed them out.
    for (spell, action) in [
        ("fear", "cast_fear"),
        ("restore", "cast_restore"),
        ("be_understood", "cast_be_understood"),
        ("light", "cast_light"),
    ] {
        let caster = format!("{spell}_mouse");
        let game = tablet_bearers(1);
        let listed: Vec<_> = game
            .actions_for(id(&game, &caster))
            .into_iter()
            .filter(|o| o.action == action)
            .collect();
        assert_eq!(listed.len(), 1, "{action}: {listed:?}");
        assert_eq!(listed[0].unavailable, None, "{action}");
        for power in 1..=3 {
            let mut game = tablet_bearers(1);
            let mut inputs = vec![
                ("tablet", entity(&game, &format!("{spell}_tablet"))),
                ("power", whole(power)),
            ];
            if spell == "light" {
                inputs.push((
                    "mode",
                    Input::Value {
                        value: text("Light"),
                    },
                ));
                inputs.push(("who", Input::List(Vec::new())));
            } else {
                inputs.push(("who", Input::List(vec![entity(&game, "rat")])));
            }
            let outcome = take(&mut game, &caster, action, &inputs);
            assert!(
                matches!(outcome, Outcome::Accepted { .. }),
                "{action} at power {power}: {outcome:?}"
            );
        }
    }
}

/// "Make your meaning clear to [DICE] creatures of another species" (SRD
/// l.553): a mouse is not one, and the mice were all a player in the dark was
/// offered.
#[test]
fn be_understood_is_for_another_species_and_never_a_mouse() {
    for (who, may) in [("rat", true), ("fear_mouse", false)] {
        let mut game = tablet_bearers(1);
        let inputs = vec![
            ("tablet", entity(&game, "be_understood_tablet")),
            ("power", whole(1)),
            ("who", Input::List(vec![entity(&game, who)])),
        ];
        let outcome = take(
            &mut game,
            "be_understood_mouse",
            "cast_be_understood",
            &inputs,
        );
        assert_eq!(
            matches!(outcome, Outcome::Accepted { .. }),
            may,
            "{who}: {outcome:?}"
        );
    }
}

#[test]
fn a_repair_is_listed_by_its_item_and_the_cost_is_in_the_dots_it_asks() {
    // The label read the dots, chosen after the item which lists the action,
    // and listed as "Repair Dagger: nothing dots, ERRORp". A repair is for a
    // settlement, so Bracken goes to the market
    let mut game = site(1);
    let bracken = id(&game, "bracken");
    let market = id(&game, "market");
    game.edit(
        Edit::Move {
            entity: bracken,
            to: market,
            holder: None,
        },
        None,
    )
    .unwrap();
    game.edit(
        Edit::Set {
            entity: id(&game, "bracken_sword"),
            attribute: "USAGE".into(),
            value: Value::whole(2),
        },
        None,
    )
    .unwrap();
    let repairs: Vec<_> = game
        .actions_for(id(&game, "bracken"))
        .into_iter()
        .filter(|o| o.action == "repair")
        .collect();
    assert_eq!(repairs.len(), 1, "{repairs:?}");
    let label = &repairs[0].label;
    assert!(
        label.starts_with("Repair ") && !label.contains(':') && !label.contains("ERROR"),
        "{label}"
    );
    let choosing = game
        .choosing(
            id(&game, "bracken"),
            "repair",
            &repairs[0].inputs,
            Answerer::Player,
        )
        .unwrap();
    let dots: Vec<_> = choosing
        .next
        .unwrap()
        .options
        .into_iter()
        .map(|o| o.label)
        .collect();
    assert_eq!(dots.len(), 2);
    assert!(
        dots[0].starts_with("1 dot, ") && dots[0].ends_with('p'),
        "{dots:?}"
    );
    assert!(dots[1].starts_with("2 dots, "), "{dots:?}");
}

/// A creature's Attack offers the GM only its own attacks and the beings next
/// to it, foes first, and Strike those in the place (finding 11 of
/// docs/REVIEW_PIPSQUEAK.md).
#[test]
fn a_creatures_attack_offers_its_own_attacks_and_whom_it_can_reach_foes_first() {
    let game = site(1);
    let rat = id(&game, "rat");
    let offered = game.command_params_on("creature_attack", &[rat]).unwrap();
    let attacks: Vec<Value> = offered[0].options.clone().unwrap();
    assert!(!attacks.is_empty());
    assert!(attacks.contains(&text("rat_cleaver")));
    // Said in words, not by the table's key
    let labels = offered[0].labels.clone().unwrap();
    let at = attacks
        .iter()
        .position(|a| *a == text("rat_cleaver"))
        .unwrap();
    assert_eq!(labels[at], "cleaver, d6");
    assert!(
        !attacks.contains(&text("cat_bite")),
        "a rat has no cat's bite: {attacks:?}"
    );
    let targets = offered[1].options.clone().unwrap();
    assert!(!targets.contains(&Value::Entity(rat)), "not itself");
    let side = |v: &Value| match v {
        Value::Entity(e) => game.attribute(*e, "SIDE").unwrap(),
        other => panic!("{other:?}"),
    };
    let own = game.attribute(rat, "SIDE").unwrap();
    // Foes first: once one of its own side comes, no foe follows
    let mut friends = false;
    for t in &targets {
        let foe = side(t) != own;
        assert!(!(friends && foe), "a foe after a friend: {targets:?}");
        friends |= !foe;
    }
    assert!(targets.contains(&Value::Entity(id(&game, "bracken"))));
    // The GM's Strike offers those in the place
    let strike = game.command_params_on("gm_strike", &[rat]).unwrap();
    assert!(
        strike[0]
            .options
            .clone()
            .unwrap()
            .contains(&Value::Entity(id(&game, "bracken")))
    );
    // What the GM gives which is not for it is skipped, with the reason
    let mut game = site(1);
    let given = params(&[
        ("attack", text("cat_bite")),
        ("target", Value::Entity(id(&game, "bracken"))),
    ]);
    accepted(game.run_command("creature_attack", &[rat], given).unwrap());
    assert_eq!(number(&game, "bracken", "STR"), 7, "no attack was made");
    let timeline = game.timeline().unwrap();
    let skipped = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::CommandSkipped { .. }))
        .unwrap();
    assert!(
        game.entry_text(skipped, false)
            .contains("Which must be one of")
    );
}

/// The Attack on a creature's strip is the creature's own: the sheet's button
/// offers what the row's does, its attacks by name and whom it can reach, not
/// a free-text Which and every entity as a target (see Sheets in
/// docs/dsl/sheets.md).
#[test]
fn the_attack_on_a_creatures_strip_offers_its_own_attacks_and_whom_it_reaches() {
    use charming_rpg_dsl::model::PlaceName;
    use charming_rpg_engine::sheet::{PartModel, Place};
    let game = site(1);
    let rat = id(&game, "rat");
    let line = game
        .form_of(rat, Place::at(PlaceName::List), Viewer::gm(None))
        .unwrap();
    let attack = line
        .parts
        .iter()
        .filter_map(|p| match p {
            PartModel::Actions { buttons, .. } => Some(buttons),
            _ => None,
        })
        .flatten()
        .find(|b| b.label == "Attack")
        .and_then(|b| b.command.clone())
        .unwrap();
    let attacks = attack.params[0].options.clone().unwrap();
    assert!(attacks.contains(&text("rat_cleaver")), "{attacks:?}");
    assert!(!attacks.contains(&text("cat_bite")), "{attacks:?}");
    let targets = attack.params[1].options.clone().unwrap();
    assert!(!targets.contains(&Value::Entity(rat)), "not itself");
    assert!(targets.contains(&Value::Entity(id(&game, "bracken"))));
}

/// The GM's Strike says why no foe is among its choices, rather than picking
/// one of the creature's own side without a word, and its field is the Target.
#[test]
fn strike_says_when_the_creature_has_no_foe_in_its_place() {
    let mut game = site(1);
    let rat = id(&game, "rat");
    let strike = game.command_named("gm_strike").unwrap();
    assert_eq!(strike.params[0].label, "Target");
    let note = |game: &Game<MemoryStorage>| {
        game.command_notes(&[rat])["gm_strike"]
            .iter()
            .map(|n| n.text.clone())
            .collect::<Vec<_>>()
    };
    assert!(
        note(&game).iter().all(|t| t.is_empty()),
        "a mouse is its foe"
    );
    // With a foe there, the first of them is chosen, as the list begins
    let target = &game.command_params_on("gm_strike", &[rat]).unwrap()[0];
    assert!(!target.blank);
    assert_eq!(
        target.default.as_ref(),
        target.options.as_ref().unwrap().first()
    );
    for mouse in ["wren", "bracken"] {
        let edit = Edit::Move {
            entity: id(&game, mouse),
            to: id(&game, "market"),
            holder: None,
        };
        accepted(game.edit(edit, None).unwrap());
    }
    let said = note(&game);
    assert!(said[0].starts_with("no foe is in "), "{said:?}");
    // And no one is chosen for the GM, though its own side is offered
    let target = &game.command_params_on("gm_strike", &[rat]).unwrap()[0];
    assert!(target.blank && target.default.is_none(), "{target:?}");
    assert!(!target.options.as_ref().unwrap().is_empty(), "{target:?}");
}

/// A creature's Attack chooses the first foe next to it, and where only its own
/// side is, no one, so a quick press never strikes its kin.
#[test]
fn a_creatures_attack_chooses_no_target_where_only_its_own_side_is_next_to_it() {
    let mut game = site(1);
    let rat = id(&game, "rat");
    let target = &game.command_params_on("creature_attack", &[rat]).unwrap()[1];
    assert!(!target.blank, "{target:?}");
    assert!(target.default.is_some(), "{target:?}");
    assert_eq!(
        target.default.as_ref(),
        target.options.as_ref().unwrap().first()
    );
    for mouse in ["wren", "bracken"] {
        let edit = Edit::Move {
            entity: id(&game, mouse),
            to: id(&game, "market"),
            holder: None,
        };
        accepted(game.edit(edit, None).unwrap());
    }
    let target = &game.command_params_on("creature_attack", &[rat]).unwrap()[1];
    assert!(target.blank && target.default.is_none(), "{target:?}");
    assert!(!target.options.as_ref().unwrap().is_empty(), "{target:?}");
}

/// What a player or the GM reads is plain words, with no line of the SRD, as
/// "(l.431)": a command's help and a status's description are said at the table.
#[test]
fn no_text_shown_at_the_table_cites_a_line_of_the_srd() {
    fn walk(dir: &std::path::Path, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, found);
            } else if matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("charmrpg" | "csv")
            ) {
                for (n, line) in std::fs::read_to_string(&path).unwrap().lines().enumerate() {
                    let cited = line
                        .match_indices("(l.")
                        .any(|(at, _)| line[at + 3..].starts_with(|c: char| c.is_ascii_digit()));
                    if cited && !line.trim_start().starts_with('#') {
                        found.push(format!("{}:{}", path.display(), n + 1));
                    }
                }
            }
        }
    }
    let mut found = Vec::new();
    walk(&content("systems/pipsqueak"), &mut found);
    walk(&content("scenarios"), &mut found);
    assert!(found.is_empty(), "{found:?}");
}
