//! Pipsqueak's treasure, advancement and sheet, on The Dinner Bell: taking and sharing a hoard,
//! giving, XP for treasure worn or held, a level gained, Grit.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::Viewer;
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::{Answerer, EntryKind, Segment};
use charming_rpg_engine::world::{Edit, EntityId, Input, Inputs, Value};
use charming_rpg_engine::{Game, Outcome};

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
    Many(Vec<&'a str>),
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

/// The Log's lines, as words.
fn log(game: &Game<MemoryStorage>) -> Vec<String> {
    fn words(segments: &[Segment], into: &mut String) {
        for s in segments {
            match s {
                Segment::Text(t) | Segment::Named(_, t) => into.push_str(t),
                Segment::Gm(inner) | Segment::Told(_, inner) => words(inner, into),
                Segment::Entity(_) => into.push('?'),
            }
        }
    }
    game.timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Message { message } => {
                let mut line = String::new();
                words(message, &mut line);
                Some(line)
            }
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
                Arg::Many(keys) => {
                    Input::List(keys.iter().map(|k| Input::Entity(id(game, k))).collect())
                }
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

/// A torch lit in the dark cellar, as a mouse which can see the hoard has.
fn lit(game: &mut Game<MemoryStorage>, who: &str, torches: &str) {
    take(game, who, "light", &[("light", entity(torches))]);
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

#[test]
fn a_mouse_next_to_a_hoard_takes_from_it_into_a_paw_the_body_or_the_pack() {
    let mut game = bell(11);
    all_go(&mut game, "toolshed");
    stand(&mut game, "tuck", (30, 3));
    stand(&mut game, "nettle", (3, 3));
    lit(&mut game, "tuck", "tuck_torches");
    // Out of reach, nothing is offered
    assert!(matches!(
        try_take(
            &mut game,
            "nettle",
            "take_treasure",
            &[
                ("from", entity("tool_chest_hoard")),
                ("item", entity("hoard_ring")),
                ("where", words("Pack")),
            ]
        ),
        Outcome::Rejected { .. }
    ));
    // Next to it, a ring is worn on the body, a thimble goes in the pack, the sword in a paw
    take(
        &mut game,
        "tuck",
        "take_treasure",
        &[
            ("from", entity("tool_chest_hoard")),
            ("item", entity("hoard_ring")),
            ("where", words("Body")),
        ],
    );
    take(
        &mut game,
        "tuck",
        "take_treasure",
        &[
            ("from", entity("tool_chest_hoard")),
            ("item", entity("hoard_thimble")),
            ("where", words("Pack")),
        ],
    );
    assert!(held(&game, "tuck", "pack").contains(&"found_treasure".to_string()));
    assert_eq!(slot(&game, "tuck", "body_1"), "found_treasure");
    let left = held(&game, "tool_chest_hoard", "loot");
    assert_eq!(left, vec!["magic_medium_weapon".to_string()]);
}

#[test]
fn a_full_paw_refuses_what_is_taken_into_it_and_says_why() {
    let mut game = bell(12);
    all_go(&mut game, "toolshed");
    stand(&mut game, "bramble", (30, 3));
    stand(&mut game, "tuck", (29, 3));
    lit(&mut game, "tuck", "tuck_torches");
    // Bramble's pickaxe fills his main paw and his off paw is free: the sword goes where it fits
    let outcome = try_take(
        &mut game,
        "bramble",
        "take_treasure",
        &[
            ("from", entity("tool_chest_hoard")),
            ("item", entity("hoard_sword")),
            ("where", words("Main paw")),
        ],
    );
    let Outcome::Rejected { reason, .. } = outcome else {
        panic!("a full paw took it: {outcome:?}");
    };
    // A full paw is not among the places offered, so sending it is refused as not a choice
    assert!(
        format!("{reason:?}").contains("cannot be chosen"),
        "{reason:?}"
    );
}

#[test]
fn the_players_share_out_a_hoards_pips_and_what_is_left_stays() {
    let mut game = bell(13);
    all_go(&mut game, "toolshed");
    for (who, at) in [("nettle", (30, 3)), ("bramble", (31, 3)), ("tuck", (29, 3))] {
        stand(&mut game, who, at);
    }
    lit(&mut game, "tuck", "tuck_torches");
    let before: Vec<i64> = ["nettle", "bramble", "tuck"]
        .iter()
        .map(|w| number(&game, w, "PIPS"))
        .collect();
    let sharers = Arg::Many(vec!["nettle", "bramble", "tuck"]);
    // 240 among three is 80 each
    take(
        &mut game,
        "nettle",
        "share_hoard_pips",
        &[("from", entity("tool_chest_hoard")), ("sharers", sharers)],
    );
    for (i, who) in ["nettle", "bramble", "tuck"].iter().enumerate() {
        assert_eq!(number(&game, who, "PIPS"), before[i] + 80, "{who}");
    }
    assert_eq!(number(&game, "tool_chest_hoard", "PIPS"), 0);
}

#[test]
fn the_gm_shares_a_hoard_in_one_press() {
    let mut game = bell(14);
    all_go(&mut game, "toolshed");
    let before: Vec<i64> = ["nettle", "bramble", "tuck"]
        .iter()
        .map(|w| number(&game, w, "PIPS"))
        .collect();
    command(&mut game, "share_hoard", "tool_chest_hoard", &[]);
    for (i, who) in ["nettle", "bramble", "tuck"].iter().enumerate() {
        assert_eq!(number(&game, who, "PIPS"), before[i] + 80, "{who}");
    }
    assert!(held(&game, "tool_chest_hoard", "loot").is_empty());
    // The thimble, the ring and the sword, one to each mouse, in the order the mice are in
    let dealt: usize = ["nettle", "bramble", "tuck"]
        .iter()
        .map(|w| {
            held(&game, w, "pack")
                .iter()
                .filter(|d| ["found_treasure", "magic_medium_weapon"].contains(&d.as_str()))
                .count()
        })
        .sum();
    assert_eq!(dealt, 3);
}

#[test]
fn a_mouse_gives_an_item_or_pips_to_one_next_to_it_and_not_to_one_far_off() {
    let mut game = bell(15);
    all_go(&mut game, "toolshed");
    stand(&mut game, "nettle", (10, 3));
    stand(&mut game, "bramble", (11, 3));
    stand(&mut game, "tuck", (30, 3));
    lit(&mut game, "tuck", "tuck_torches");
    stand(&mut game, "tuck", (15, 3));
    put(&mut game, "hoard_ring", "nettle", Some("pack"));
    let nettle_pips = number(&game, "nettle", "PIPS");
    let bramble_pips = number(&game, "bramble", "PIPS");
    take(
        &mut game,
        "nettle",
        "give_item",
        &[("to", entity("bramble")), ("item", entity("hoard_ring"))],
    );
    assert!(held(&game, "bramble", "pack").contains(&"found_treasure".to_string()));
    take(
        &mut game,
        "nettle",
        "give_pips",
        &[("to", entity("bramble")), ("pips", whole(5))],
    );
    assert_eq!(number(&game, "nettle", "PIPS"), nettle_pips - 5);
    assert_eq!(number(&game, "bramble", "PIPS"), bramble_pips + 5);
    assert!(matches!(
        try_take(
            &mut game,
            "nettle",
            "give_pips",
            &[("to", entity("tuck")), ("pips", whole(1))]
        ),
        Outcome::Rejected { .. }
    ));
}

#[test]
fn treasure_worn_or_held_earns_its_xp_at_home_as_well_as_treasure_in_the_pack() {
    let mut game = bell(16);
    // The bell in the pack (1,500p), the ring on the body (150p), a sword in a paw (no price)
    put(&mut game, "bell", "tuck", Some("pack"));
    put(&mut game, "hoard_ring", "nettle", Some("body_1"));
    take(
        &mut game,
        "tuck",
        "stow",
        &[("item", entity("tuck_tablet"))],
    );
    put(&mut game, "hoard_sword", "tuck", Some("off_paw"));
    take(&mut game, "tuck", "bring_treasure_home", &[]);
    // 1,650p among three is 550 each, from 700
    for who in ["nettle", "bramble", "tuck"] {
        assert_eq!(number(&game, who, "XP"), 1250, "{who}");
    }
    // The mice who share are named as English lists them: "A, B and C"
    let said = log(&game)
        .into_iter()
        .rev()
        .find(|l| l.contains("pieces of treasure home"))
        .unwrap_or_default();
    assert!(
        said.contains("to Nettle Whitlow, Bramble Hale and Tuck Pennywhistle."),
        "{said}"
    );
    // Each earns once: the ring worn, brought home again, is nothing more
    assert!(matches!(
        try_take(&mut game, "nettle", "bring_treasure_home", &[]),
        Outcome::Rejected { .. }
    ));
}

#[test]
fn a_level_gained_by_the_gm_says_its_new_values_and_adds_to_the_most_before_hp() {
    for seed in 20..30 {
        let mut game = bell(seed);
        // Nettle has 2 of 8, and Bramble 0 of 8: the level adds the same to the most and to HP
        for who in ["nettle", "bramble"] {
            set(&mut game, who, "MAX_HP", Value::whole(8));
        }
        set(&mut game, "nettle", "HP", Value::whole(2));
        set(&mut game, "bramble", "HP", Value::whole(0));
        for (who, hp) in [("nettle", 2), ("bramble", 0)] {
            command(&mut game, "gain_level", who, &[]);
            let most = number(&game, who, "MAX_HP");
            assert!(most > 8, "seed {seed}: {who}");
            assert_eq!(
                number(&game, who, "HP"),
                hp + most - 8,
                "seed {seed}: {who}"
            );
            let said = log(&game)
                .into_iter()
                .rev()
                .find(|l| l.contains("is now level"))
                .unwrap();
            assert!(
                said.contains("is now level 2")
                    && said.contains(&format!("with {most} HP most and Grit 1")),
                "{said}"
            );
        }
    }
}

#[test]
fn a_player_gains_a_level_when_the_xp_is_there_and_the_dice_are_said() {
    let mut game = bell(21);
    // 700 XP is short of the 1,000 for the second level: nothing is offered
    assert!(matches!(
        try_take(&mut game, "nettle", "gain_level", &[]),
        Outcome::Rejected { .. }
    ));
    set(&mut game, "nettle", "XP", Value::whole(1000));
    take(&mut game, "nettle", "gain_level", &[]);
    assert_eq!(number(&game, "nettle", "LEVEL"), 2);
    assert_eq!(number(&game, "nettle", "GRIT"), 1);
    let said = log(&game)
        .into_iter()
        .rev()
        .find(|l| l.contains("is now level"))
        .unwrap();
    assert!(
        said.contains("Rolled a d20 for STR,")
            && said.contains("DEX,")
            && said.contains("WIL,")
            && said.contains("Hit Dice"),
        "{said}"
    );
    // Level 3 needs 3,000, not 1,000 again
    assert!(matches!(
        try_take(&mut game, "nettle", "gain_level", &[]),
        Outcome::Rejected { .. }
    ));
}

#[test]
fn a_share_which_leaves_a_pip_says_where_it_went() {
    let mut game = bell(22);
    all_go(&mut game, "toolshed");
    for (who, at) in [("nettle", (5, 6)), ("bramble", (6, 5)), ("tuck", (4, 5))] {
        stand(&mut game, who, at);
    }
    lit(&mut game, "tuck", "tuck_torches");
    // 40 among three is 13 each, and 1 stays
    take(
        &mut game,
        "bramble",
        "share_hoard_pips",
        &[
            ("from", entity("bench_scatter")),
            ("sharers", Arg::Many(vec!["nettle", "bramble", "tuck"])),
        ],
    );
    assert_eq!(number(&game, "bench_scatter", "PIPS"), 1);
    let said = log(&game)
        .into_iter()
        .rev()
        .find(|l| l.contains("shares out the pips"))
        .unwrap();
    assert!(
        said.contains("13p each, and 1p which does not share evenly stays in it"),
        "{said}"
    );
}

#[test]
fn a_hoards_sword_is_not_called_magic_before_it_is_known_and_a_paw_which_is_full_is_not_offered() {
    let mut game = bell(23);
    all_go(&mut game, "toolshed");
    for (who, at) in [("nettle", (30, 3)), ("bramble", (31, 3)), ("tuck", (29, 3))] {
        stand(&mut game, who, at);
    }
    lit(&mut game, "tuck", "tuck_torches");
    let from: Inputs = [(
        "from".to_string(),
        Input::Entity(id(&game, "tool_chest_hoard")),
    )]
    .into_iter()
    .collect();
    let things: Vec<String> = game
        .choosing(
            id(&game, "bramble"),
            "take_treasure",
            &from,
            Answerer::Player,
        )
        .unwrap()
        .next
        .unwrap()
        .options
        .into_iter()
        .map(|o| o.label)
        .collect();
    assert!(
        things.iter().any(|t| t.contains("wrought iron")),
        "{things:?}"
    );
    assert!(!things.iter().any(|t| t.contains("Magic")), "{things:?}");
    // Bramble's pickaxe fills his main paw: Main paw is not among the places for the sword
    let chosen: Inputs = [
        (
            "from".to_string(),
            Input::Entity(id(&game, "tool_chest_hoard")),
        ),
        ("item".to_string(), Input::Entity(id(&game, "hoard_sword"))),
    ]
    .into_iter()
    .collect();
    let choosing = game
        .choosing(
            id(&game, "bramble"),
            "take_treasure",
            &chosen,
            Answerer::Player,
        )
        .unwrap();
    let places: Vec<String> = choosing
        .next
        .unwrap()
        .options
        .into_iter()
        .map(|o| o.label)
        .collect();
    assert!(!places.iter().any(|p| p == "Main paw"), "{places:?}");
}

#[test]
fn a_mouse_gives_pips_or_an_item_to_a_creature_next_to_it_for_a_bribe_or_a_trade() {
    let mut game = bell(24);
    all_go(&mut game, "toolshed");
    stand(&mut game, "nettle", (30, 4));
    stand(&mut game, "bramble", (31, 3));
    stand(&mut game, "tuck", (29, 3));
    lit(&mut game, "tuck", "tuck_torches");
    stand(&mut game, "rat_1", (31, 4));
    stand(&mut game, "rat_2", (27, 3));
    let pips = number(&game, "nettle", "PIPS");
    take(
        &mut game,
        "nettle",
        "give_pips_to_creature",
        &[("to", entity("rat_1")), ("pips", whole(5))],
    );
    assert_eq!(number(&game, "nettle", "PIPS"), pips - 5);
    assert_eq!(number(&game, "rat_1", "PIPS"), 5);
    put(&mut game, "hoard_ring", "nettle", Some("pack"));
    take(
        &mut game,
        "nettle",
        "give_item_to_creature",
        &[("to", entity("rat_1")), ("item", entity("hoard_ring"))],
    );
    assert!(held(&game, "rat_1", "gifts").contains(&"found_treasure".to_string()));
    // One two cells off is too far, as a mouse is
    assert!(matches!(
        try_take(
            &mut game,
            "nettle",
            "give_pips_to_creature",
            &[("to", entity("rat_2")), ("pips", whole(1))]
        ),
        Outcome::Rejected { .. }
    ));
}

#[test]
fn tending_wants_the_ally_next_to_the_mouse_which_is_down() {
    let mut game = (0..200)
        .map(|seed| {
            let mut g = bell(seed);
            all_go(&mut g, "toolshed");
            stand(&mut g, "nettle", (10, 3));
            stand(&mut g, "bramble", (11, 3));
            stand(&mut g, "tuck", (20, 3));
            lit(&mut g, "tuck", "tuck_torches");
            command(
                &mut g,
                "deal_damage",
                "bramble",
                &[("amount", Value::whole(9))],
            );
            g
        })
        .find(|g| statuses_of(g, "bramble").contains(&"incapacitated".to_string()))
        .unwrap();
    // Tuck is nine inches off: he cannot tend him
    assert!(matches!(
        try_take(&mut game, "tuck", "tend", &[("who", entity("bramble"))]),
        Outcome::Rejected { .. }
    ));
    // Nettle is next to him
    take(&mut game, "nettle", "tend", &[("who", entity("bramble"))]);
}

/// A page of a mouse's sheet as the mouse's player sees it, as JSON text to look in.
fn sheet_text(game: &Game<MemoryStorage>, who: &str, page: &str) -> String {
    let who = id(game, who);
    let model = game
        .sheet_for("mouse", who, Some(page), Viewer::player(Some(who)))
        .unwrap();
    serde_json::to_string(&model).unwrap()
}

/// The card of a Condition in a mouse's pack, by the key of its definition.
fn card(game: &Game<MemoryStorage>, who: &str, holder: &str, definition: &str) -> Option<EntityId> {
    let Value::List(items) = game.attribute(id(game, who), holder).unwrap() else {
        return None;
    };
    items.into_iter().find_map(|v| match v {
        Value::Entity(e)
            if game.world().entity(e).unwrap().definition.as_deref() == Some(definition) =>
        {
            Some(e)
        }
        _ => None,
    })
}

#[test]
fn a_mouse_puts_a_condition_in_grit_while_it_has_grit_to_spare_and_cannot_take_it_out() {
    let mut game = bell(17);
    // No Grit at the first level: nothing is offered
    command(
        &mut game,
        "give_condition",
        "nettle",
        &[("condition", text("hungry"))],
    );
    let hungry = card(&game, "nettle", "pack", "hungry").unwrap();
    assert!(matches!(
        try_take(
            &mut game,
            "nettle",
            "use_grit",
            &[("card", Arg::Id(hungry))]
        ),
        Outcome::Rejected { .. }
    ));
    // At the second level, one Grit: one Condition goes in, and gives nothing there
    command(&mut game, "gain_level", "nettle", &[]);
    assert_eq!(number(&game, "nettle", "GRIT"), 1);
    assert!(statuses_of(&game, "nettle").contains(&"hungry".to_string()));
    take(
        &mut game,
        "nettle",
        "use_grit",
        &[("card", Arg::Id(hungry))],
    );
    assert!(card(&game, "nettle", "grit", "hungry").is_some());
    assert!(card(&game, "nettle", "pack", "hungry").is_none());
    assert!(!statuses_of(&game, "nettle").contains(&"hungry".to_string()));
    // A second has no Grit to spare, and says so
    command(
        &mut game,
        "give_condition",
        "nettle",
        &[("condition", text("frightened"))],
    );
    let frightened = card(&game, "nettle", "pack", "frightened").unwrap();
    let outcome = try_take(
        &mut game,
        "nettle",
        "use_grit",
        &[("card", Arg::Id(frightened))],
    );
    let Outcome::Rejected { reason, .. } = outcome else {
        panic!("{outcome:?}");
    };
    assert!(
        format!("{reason:?}").contains("no Grit to spare"),
        "{reason:?}"
    );
    // Nothing takes it out but clearing it: a full rest does
    command(&mut game, "full_rest", "nettle", &[]);
    if game.time_request().is_some() {
        accepted(game.approve_time_sure().unwrap());
    }
    assert!(card(&game, "nettle", "grit", "hungry").is_none());
}

#[test]
fn the_sheet_shows_usage_dots_in_the_pack_the_paws_and_on_the_body_and_the_weapon_held() {
    let mut game = bell(18);
    // Be Understood in Tuck's off paw, cast twice of three; the dagger in his main paw
    set(&mut game, "tuck_tablet", "USAGE", Value::whole(2));
    set(&mut game, "tuck_dagger", "USAGE", Value::whole(1));
    let mouse = sheet_text(&game, "tuck", "mouse");
    assert!(mouse.contains("Be Understood ●●○"), "{mouse}");
    assert!(mouse.contains("Dagger (d6) ●○○"), "{mouse}");
    assert!(mouse.contains("Dagger, d6 damage"), "{mouse}");
    // And in the pack, on the Gear page
    take(
        &mut game,
        "tuck",
        "stow",
        &[("item", entity("tuck_tablet"))],
    );
    let gear = sheet_text(&game, "tuck", "gear");
    assert!(gear.contains("Be Understood ●●○"), "{gear}");
    // A Condition has no dots
    command(
        &mut game,
        "give_condition",
        "tuck",
        &[("condition", text("hungry"))],
    );
    let gear = sheet_text(&game, "tuck", "gear");
    assert!(
        gear.contains("\"Hungry\"") && !gear.contains("Hungry ○"),
        "{gear}"
    );
}

#[test]
fn the_conditions_on_the_sheet_say_what_they_do_and_how_they_end() {
    let mut game = bell(19);
    command(
        &mut game,
        "give_condition",
        "tuck",
        &[("condition", text("hungry"))],
    );
    let mouse = sheet_text(&game, "tuck", "mouse");
    assert!(mouse.contains("A meal, which marks a ration."), "{mouse}");
}

#[test]
fn the_light_counts_down_by_the_part_of_a_dot_burnt_and_keeps_it_when_put_out() {
    let mut game = bell(20);
    let burning = |game: &Game<MemoryStorage>| sheet_text(game, "tuck", "mouse");
    // Torches are three dots of six Turns: 18 Turns, then 16 two Turns after it was lit
    take(
        &mut game,
        "tuck",
        "stow",
        &[("item", entity("tuck_tablet"))],
    );
    take(
        &mut game,
        "tuck",
        "light",
        &[("light", entity("tuck_torches"))],
    );
    assert!(
        burning(&game).contains("Torches, 18 Turns left"),
        "{}",
        burning(&game)
    );
    accepted(game.advance_time(20).unwrap());
    assert!(
        burning(&game).contains("Torches, 16 Turns left"),
        "{}",
        burning(&game)
    );
    // Put out, the 20 Rounds burnt are kept, and it burns on from them
    take(
        &mut game,
        "tuck",
        "snuff",
        &[("light", entity("tuck_torches"))],
    );
    accepted(game.advance_time(100).unwrap());
    take(
        &mut game,
        "tuck",
        "light",
        &[("light", entity("tuck_torches"))],
    );
    assert!(
        burning(&game).contains("Torches, 16 Turns left"),
        "{}",
        burning(&game)
    );
    // The dot is marked after the 40 Rounds which are left of it, not 60
    accepted(game.advance_time(40).unwrap());
    assert_eq!(number(&game, "tuck_torches", "USAGE"), 1);
    assert!(
        burning(&game).contains("Torches, 12 Turns left"),
        "{}",
        burning(&game)
    );
}

#[test]
fn a_critical_blow_from_a_dagger_has_no_sword_to_take_its_toll() {
    // Tuck's dagger fells a rat at 0 HP and a failed save is critical damage: nothing is said
    // of a sword
    let mut crit = None;
    for seed in 0..200 {
        let mut game = bell(seed);
        all_go(&mut game, "toolshed");
        stand(&mut game, "tuck", (15, 19));
        lit(&mut game, "tuck", "tuck_torches");
        set(&mut game, "rat_1", "HP", Value::whole(0));
        take(&mut game, "tuck", "attack", &[("target", entity("rat_1"))]);
        if statuses_of(&game, "rat_1").contains(&"incapacitated".to_string()) {
            crit = Some(game);
            break;
        }
    }
    let game = crit.expect("a seed with critical damage");
    assert!(
        !log(&game).iter().any(|l| l.contains("takes its toll")),
        "{:?}",
        log(&game)
    );
}

#[test]
fn a_magic_swords_critical_power_says_its_toll_and_the_gm_command_needs_one() {
    let mut game = bell(21);
    // Tuck holds a dagger: the GM's command skips it, and nothing is said
    let tuck = id(&game, "tuck");
    let rat = id(&game, "rat_1");
    let params: BTreeMap<String, Value> = [("victim".to_string(), Value::Entity(rat))].into();
    accepted(
        game.run_command("sword_critical", &[tuck], params.clone())
            .unwrap(),
    );
    assert!(!log(&game).iter().any(|l| l.contains("takes its toll")));
    // With a snake-fang sword in the paw, it says whose sword and whose toll
    take(
        &mut game,
        "tuck",
        "stow",
        &[("item", entity("tuck_tablet"))],
    );
    set(&mut game, "hoard_sword", "POWER", text("snake_fang"));
    put(&mut game, "hoard_sword", "tuck", Some("off_paw"));
    accepted(game.run_command("sword_critical", &[tuck], params).unwrap());
    let said = log(&game);
    assert!(
        said.iter().any(|l| l.contains("sword takes its toll on")),
        "{said:?}"
    );
}

/// What is on `who`, by status key.
fn statuses_of(game: &Game<MemoryStorage>, who: &str) -> Vec<String> {
    let target = id(game, who);
    game.world()
        .instances_on(target)
        .map(|i| i.status.clone())
        .collect()
}

/// A hireling made in play, in `at`, hired by `boss` or not.
fn hireling(game: &mut Game<MemoryStorage>, key: &str, at: &str, boss: Option<&str>) {
    let mut values = BTreeMap::new();
    for a in [
        "STR", "MAX_STR", "DEX", "MAX_DEX", "WIL", "MAX_WIL", "HP", "MAX_HP",
    ] {
        values.insert(a.to_string(), Value::whole(7));
    }
    if let Some(boss) = boss {
        values.insert("BOSS".to_string(), Value::Entity(id(game, boss)));
    }
    let location = Some(id(game, at));
    let made = Edit::Create {
        description: None,
        key: Some(key.into()),
        name: key.into(),
        entity_type: Some("hireling".into()),
        definition: None,
        location,
        holder: None,
        values,
    };
    let outcome = game.edit(made, None).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
}

// the SRD 2.3.1, l.483: treasure brought to safety is "divided equally amongst the party",
// and l.600-603: a hireling gains XP from the pips it is given, not from this
#[test]
fn treasure_brought_home_is_shared_by_the_player_mice_and_not_the_hirelings_standing_by() {
    let mut game = bell(17);
    hireling(&mut game, "idle_one", "thimble_green", None);
    hireling(&mut game, "idle_two", "thimble_green", None);
    hireling(&mut game, "hired_one", "thimble_green", Some("nettle"));
    // The hired one carried the bell home, and the ring is worn by Nettle
    put(&mut game, "bell", "hired_one", Some("pack"));
    put(&mut game, "hoard_ring", "nettle", Some("body_1"));
    for who in ["nettle", "bramble", "tuck"] {
        assert_eq!(number(&game, who, "XP"), 700, "{who}");
    }
    take(&mut game, "tuck", "bring_treasure_home", &[]);
    for who in ["nettle", "bramble", "tuck"] {
        assert_eq!(number(&game, who, "XP"), 1250, "{who}");
    }
    for who in ["idle_one", "idle_two", "hired_one"] {
        assert_eq!(number(&game, who, "XP"), 0, "{who}");
    }
    let said = log(&game)
        .into_iter()
        .rev()
        .find(|l| l.contains("brings"))
        .unwrap();
    assert!(
        said.contains("550 XP each, to Nettle") && said.contains("Tuck"),
        "{said}"
    );
    assert!(!said.contains("idle"), "{said}");
}

// A hoard may be shared with a hireling who is hired (l.603), and not with one nobody has hired
#[test]
fn a_hoard_is_shared_with_a_hired_hireling_and_not_an_unhired_one() {
    let mut game = bell(18);
    all_go(&mut game, "toolshed");
    hireling(&mut game, "idle_one", "toolshed", None);
    hireling(&mut game, "hired_one", "toolshed", Some("nettle"));
    command(&mut game, "share_hoard", "tool_chest_hoard", &[]);
    // 240p among four
    assert_eq!(number(&game, "hired_one", "PIPS"), 60);
    assert_eq!(number(&game, "idle_one", "PIPS"), 0);
}

/// Why a choice of a thing from the toolshed's hoard is refused, as it is
/// taken and as the inputs are chosen, which say the same.
fn why_not(game: &mut Game<MemoryStorage>, who: &str, item: EntityId) -> String {
    let from = id(game, "tool_chest_hoard");
    let inputs: Inputs = [
        ("from".to_string(), Input::Entity(from)),
        ("item".to_string(), Input::Entity(item)),
    ]
    .into_iter()
    .collect();
    let mouse = id(game, who);
    let choosing = game
        .choosing(mouse, "take_treasure", &inputs, Answerer::Player)
        .unwrap()
        .unavailable
        .unwrap();
    let outcome = try_take(
        game,
        who,
        "take_treasure",
        &[
            ("from", entity("tool_chest_hoard")),
            ("item", Arg::Id(item)),
            ("where", words("Pack")),
        ],
    );
    let Outcome::Rejected { reason, .. } = outcome else {
        panic!("it was taken twice: {outcome:?}");
    };
    assert_eq!(reason, choosing);
    choosing
}

#[test]
fn the_second_to_reach_for_a_hoards_ring_is_told_who_has_it_also_where_it_was_the_last_thing() {
    let mut game = bell(25);
    all_go(&mut game, "toolshed");
    for (who, at) in [("nettle", (30, 3)), ("bramble", (31, 3)), ("tuck", (29, 3))] {
        stand(&mut game, who, at);
    }
    lit(&mut game, "tuck", "tuck_torches");
    let (ring, thimble, sword) = (
        id(&game, "hoard_ring"),
        id(&game, "hoard_thimble"),
        id(&game, "hoard_sword"),
    );
    let take_it = |game: &mut Game<MemoryStorage>, item: EntityId| {
        take(
            game,
            "nettle",
            "take_treasure",
            &[
                ("from", entity("tool_chest_hoard")),
                ("item", Arg::Id(item)),
                ("where", words("Pack")),
            ],
        );
    };
    take_it(&mut game, ring);
    let name = game.name(ring);
    assert_eq!(
        why_not(&mut game, "bramble", ring),
        format!("Nettle Whitlow has {name} now, so it cannot be chosen.")
    );
    // Not of a thing one has oneself
    assert_eq!(
        why_not(&mut game, "nettle", ring),
        "That cannot be chosen for item."
    );
    // The last of it taken, the hoard is offered no more, and it is still said who has it
    take_it(&mut game, thimble);
    take_it(&mut game, sword);
    assert!(held(&game, "tool_chest_hoard", "loot").is_empty());
    assert_eq!(
        why_not(&mut game, "bramble", ring),
        format!("Nettle Whitlow has {name} now, so it cannot be chosen.")
    );
}
