//! Pipsqueak, made and advanced: a mouse made by the page's steps from fixed seeds (SRD l.56-99), the
//! background looked up by HP and pips, the extra items of a weak mouse, the d66 detail, and a level
//! gained with its rolls and its Grit (l.479-510). See `content/systems/pipsqueak/PLAN.md`.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::draft::{self, Draft, Finished, Request};
use charming_rpg_engine::edit;
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::{EntryKind, RollRecord};
use charming_rpg_engine::world::{Edit, Value};
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{accepted, content, id};

/// Seeds whose three rolls have a highest of 10 or more, 8 or 9, and 7 or less
const STRONG: u64 = 1;
const WEAK: u64 = 3;
const WEAKEST: u64 = 13;

fn pipsqueak() -> GameDefinition {
    support::load_system_cached(&content("systems/pipsqueak"))
}

fn int(n: i64) -> Decimal {
    Decimal::from_int(n).unwrap()
}

fn number(done: &Finished, attribute: &str) -> i64 {
    match &done.attributes[attribute] {
        Value::Number(n) => n.to_int().unwrap(),
        other => panic!("{attribute} is {other:?}"),
    }
}

/// What backgrounds.csv says of the row where HP and pips cross: its name, and its two items by
/// definition
fn background(hp: i64, pips: i64) -> (String, String, String) {
    let text = std::fs::read_to_string(content("systems/pipsqueak/backgrounds.csv")).unwrap();
    let mut lines = text.lines();
    let head: Vec<&str> = lines.next().unwrap().split(',').collect();
    let at = |name: &str| head.iter().position(|h| *h == name).unwrap();
    for line in lines {
        let cells: Vec<&str> = line.split(',').collect();
        if cells[at("HP")] == hp.to_string() && cells[at("PIPS")] == pips.to_string() {
            let last = cells.len();
            return (
                cells[at("BACKGROUND")].to_string(),
                cells[last - 3].to_string(),
                cells[last - 2].to_string(),
            );
        }
    }
    panic!("no background at {hp}, {pips}");
}

struct Maker {
    game: GameDefinition,
    draft: Draft,
}

impl Maker {
    fn new(seed: u64) -> Self {
        let game = pipsqueak();
        let draft = draft::new_draft(&game, seed).unwrap();
        Maker { game, draft }
    }

    /// Rolls a step, unless it has been rolled already
    fn roll(&mut self, step: &str) {
        if self.draft.rolls.contains_key(step) {
            return;
        }
        draft::roll(&self.game, &mut self.draft, step, false)
            .unwrap_or_else(|e| panic!("{step}: {e}"));
    }

    /// The three attribute totals, STR, DEX and WIL, in the order rolled: the one roll of `roll_scores`
    fn scores(&self) -> Vec<i64> {
        self.draft.rolls["roll_scores"]
            .each
            .iter()
            .map(|e| e.total.to_int().unwrap())
            .collect()
    }

    fn rolled(&self, step: &str) -> i64 {
        self.draft.rolls[step].total.to_string().parse().unwrap()
    }

    fn steps(&self) -> Vec<String> {
        let view = draft::view(&self.game, &self.draft).unwrap();
        view.steps.into_iter().map(|s| s.id).collect()
    }

    fn problems(&self) -> Vec<String> {
        let view = draft::view(&self.game, &self.draft).unwrap();
        view.problems
            .into_iter()
            .map(|p| format!("{}: {}", p.step, p.text))
            .collect()
    }

    fn give(&mut self, step: &str, option: &str, n: i64) {
        let request = Request::Value {
            id: option.into(),
            value: int(n),
        };
        draft::choose(&self.game, &mut self.draft, step, &request)
            .unwrap_or_else(|e| panic!("{step} {option}: {e}"));
    }

    fn pick(&mut self, step: &str, chosen: &[&str]) {
        let chosen = chosen.iter().map(|c| c.to_string()).collect();
        draft::choose(
            &self.game,
            &mut self.draft,
            step,
            &Request::Picked { chosen },
        )
        .unwrap_or_else(|e| panic!("{step}: {e}"));
    }

    /// The options of a step, by the name of each
    fn options(&self, step: &str) -> Vec<String> {
        let page = draft::options(&self.game, &self.draft, step, None, None, 1).unwrap();
        page.options.into_iter().map(|o| o.id).collect()
    }

    /// A background's hireling, if the step is asked: chosen, and its numbers rolled
    fn take_hireling(&mut self, step: &str) -> bool {
        if !self.steps().contains(&step.to_string()) {
            return false;
        }
        let only = self.options(step)[0].clone();
        self.pick(step, &[&only]);
        for what in ["hp", "str", "dex", "wil"] {
            self.roll(&format!("{step}_{what}"));
        }
        true
    }

    /// Makes a whole mouse as the steps ask, the scores as rolled, a Light weapon, and the first
    /// of Item A or B where it is a choice. Returns the three scores as they were rolled.
    fn make(&mut self, name: &str) -> [i64; 3] {
        self.roll("roll_scores");
        let scores = [self.scores()[0], self.scores()[1], self.scores()[2]];
        for (option, n) in ["MAX_STR", "MAX_DEX", "MAX_WIL"].iter().zip(scores) {
            self.give("scores", option, n);
        }
        self.roll("roll_hp");
        self.roll("roll_pips");
        self.pick("weapon", &["light_weapon"]);
        self.take_hireling("hireling");
        if self.steps().contains(&"extra_hp".to_string()) {
            self.roll("extra_hp");
            self.roll("extra_pips");
        }
        // The other background's hireling, where it has one: taken, and then the item is not
        // asked for if only one of the two is allowed
        let took = self.take_hireling("extra_hireling");
        if self.steps().contains(&"extra_item".to_string()) && !took {
            let first = self.options("extra_item")[0].clone();
            self.pick("extra_item", &[&first]);
        }
        for step in [
            "birthsign_roll",
            "colour_roll",
            "pattern_roll",
            "detail_roll",
        ] {
            self.roll(step);
        }
        let request = Request::Text { text: name.into() };
        draft::choose(&self.game, &mut self.draft, "name", &request).unwrap();
        scores
    }

    fn finish(&self) -> Finished {
        draft::finish(&self.game, &self.draft).unwrap_or_else(|e| panic!("{e}"))
    }
}

/// The definitions held in a holder of a finished mouse, in order
fn held<'f>(done: &'f Finished, holder: &str) -> Vec<&'f str> {
    done.items
        .iter()
        .filter(|i| i.holder == holder)
        .map(|i| i.definition.as_str())
        .collect()
}

#[test]
fn a_mouse_rolls_its_attributes_in_order_keeping_the_two_highest_dice() {
    let mut m = Maker::new(STRONG);
    m.make("Wren");
    // The steps come in the SRD's order: attributes, then HP and pips, then the background's
    // items, then details and the name
    let steps = m.steps();
    let at = |s: &str| steps.iter().position(|x| x == s).unwrap();
    assert!(at("roll_scores") < at("scores") && at("scores") < at("roll_hp"));
    assert!(at("roll_hp") < at("roll_pips") && at("roll_pips") < at("weapon"));
    assert!(at("weapon") < at("birthsign_roll") && at("detail") < at("name"));
    // One roll of 3d6, keeping the two highest, three times
    let roll = &m.draft.rolls["roll_scores"];
    assert_eq!(roll.dice, "3d6kh2");
    assert_eq!(roll.each.len(), 3);
    for each in &roll.each {
        let faces: Vec<i64> = each
            .shown
            .iter()
            .zip(&each.kept)
            .filter(|(_, k)| **k)
            .map(|(d, _)| d.parse().unwrap())
            .collect();
        assert_eq!(faces.len(), 2);
        assert_eq!(each.total.to_int().unwrap(), faces[0] + faces[1]);
        assert!((2..=12).contains(&each.total.to_int().unwrap()));
    }
    // The log keeps the three at once, then HP and pips
    let log: Vec<&str> = m.draft.log.iter().map(|l| l.as_str()).collect();
    assert!(log[0].starts_with("Rolled 3d6kh2 3 times"), "{log:?}");
    assert!(log[1].starts_with("Rolled 1d6") && log[2].starts_with("Rolled 1d6"));
    assert!(m.problems().is_empty(), "{:?}", m.problems());
}

#[test]
fn the_scores_may_be_swapped_and_the_background_is_found_by_hp_and_pips() {
    let mut m = Maker::new(STRONG);
    for step in ["roll_scores", "roll_hp", "roll_pips"] {
        m.roll(step);
    }
    let (s, d, w) = (m.scores()[0], m.scores()[1], m.scores()[2]);
    // Swapping STR and DEX
    m.give("scores", "MAX_STR", d);
    m.give("scores", "MAX_DEX", s);
    m.give("scores", "MAX_WIL", w);
    m.pick("weapon", &["medium_weapon"]);
    for step in [
        "birthsign_roll",
        "colour_roll",
        "pattern_roll",
        "detail_roll",
    ] {
        m.roll(step);
    }
    // The highest is 10 or more, so no other background is rolled
    assert!(!m.steps().contains(&"extra_hp".to_string()));
    let request = Request::Text {
        text: "Bracken".into(),
    };
    draft::choose(&m.game, &mut m.draft, "name", &request).unwrap();
    assert!(m.problems().is_empty(), "{:?}", m.problems());
    let done = m.finish();
    assert_eq!(
        (
            number(&done, "MAX_STR"),
            number(&done, "MAX_DEX"),
            number(&done, "MAX_WIL")
        ),
        (d, s, w)
    );
    assert_eq!((number(&done, "STR"), number(&done, "DEX")), (d, s));

    // HP and pips are each a d6, and found the background where they cross
    let (hp, pips) = (m.rolled("roll_hp"), m.rolled("roll_pips"));
    assert!((1..=6).contains(&hp) && (1..=6).contains(&pips));
    assert_eq!(number(&done, "MAX_HP"), hp);
    assert_eq!(number(&done, "HP"), hp);
    assert_eq!(number(&done, "PIPS"), pips);
    let (name, item_a, item_b) = background(hp, pips);
    assert_eq!(done.attributes["BACKGROUND"], Value::String(name));

    // Both its items, the torches and rations, and the weapon of choice in the main paw
    let items = held(&done, "pack");
    assert!(
        item_a.is_empty()
            || items.contains(&item_a.as_str())
            || held(&done, "body_1").contains(&item_a.as_str())
    );
    assert!(items.contains(&item_b.as_str()) || held(&done, "body_1").contains(&item_b.as_str()));
    assert!(items.contains(&"torches") && items.contains(&"travel_rations"));
    assert_eq!(held(&done, "main_paw"), ["medium_weapon"]);
}

/// The three backgrounds with a hireling (l.112, 113, 122), by HP and pips, and what each gives
const HIRELINGS: [(i64, i64, &str, &str); 3] = [
    (2, 2, "Beetleherd", "loyal_beetle"),
    (2, 3, "Ale brewer", "drunken_torchbearer"),
    (3, 6, "Merchant", "pack_rat"),
];

#[test]
fn a_hirelings_background_makes_it_a_companion_with_a_typical_hirelings_numbers() {
    for (hp, pips, background_name, hireling) in HIRELINGS {
        let mut m = made_before_the_weapon(hp, pips);
        m.pick("weapon", &["light_weapon"]);
        // Not asked for until the background is known, and then one hireling to take
        assert_eq!(m.options("hireling"), [hireling], "{background_name}");
        let (name, item_a, _) = background(hp, pips);
        assert_eq!(name, background_name);
        // The hireling is no item: Item A of the row is empty
        assert_eq!(item_a, "");
        m.pick("hireling", &[hireling]);
        // Its numbers are owed, rolled as a typical hireling's: d6 HP, 2d6 for STR, DEX and WIL
        let owed = m.problems().join("; ");
        assert!(owed.contains("Not rolled yet"), "{owed}");
        completed(&mut m);
        let done = m.finish();
        let companion = done.items.iter().find(|i| i.companion).unwrap();
        assert_eq!(companion.definition, hireling);
        assert_eq!(companion.of_holder, ["BOSS"]);
        for (step, dice, attribute, most) in [
            ("hireling_hp", "1d6", "HP", "MAX_HP"),
            ("hireling_str", "2d6", "STR", "MAX_STR"),
            ("hireling_dex", "2d6", "DEX", "MAX_DEX"),
            ("hireling_wil", "2d6", "WIL", "MAX_WIL"),
        ] {
            assert_eq!(m.draft.rolls[step].dice, dice, "{step}");
            let rolled = m.rolled(step);
            // One roll is its current value and its most
            assert_eq!(
                companion.values[attribute],
                Value::Number(int(rolled)),
                "{step}"
            );
            assert_eq!(companion.values[most], Value::Number(int(rolled)), "{step}");
        }
    }
}

#[test]
fn a_background_without_a_hireling_asks_for_none() {
    let m = made_before_the_weapon(1, 1);
    assert!(!m.steps().contains(&"hireling".to_string()));
    assert!(!m.steps().contains(&"hireling_hp".to_string()));
}

/// Finds a seed whose HP and pips roll the background wanted, from `from` on
fn seed_for(from: u64, hp: i64, pips: i64) -> u64 {
    (from..from + 20000)
        .find(|seed| {
            let mut m = Maker::new(*seed);
            m.roll("roll_scores");
            m.roll("roll_hp");
            m.roll("roll_pips");
            (m.rolled("roll_hp"), m.rolled("roll_pips")) == (hp, pips)
        })
        .unwrap()
}

#[test]
fn a_mouse_with_a_highest_of_9_or_less_takes_one_item_of_another_background() {
    let mut m = Maker::new(WEAK);
    m.roll("roll_scores");
    let highest = *m.scores().iter().max().unwrap();
    assert!((8..=9).contains(&highest), "{highest}");
    m.make("Pip");
    // It rolls HP and pips again, and chooses one item; not both
    let steps = m.steps();
    assert!(steps.contains(&"extra_hp".to_string()));
    assert!(steps.contains(&"extra_pips".to_string()));
    assert!(steps.contains(&"extra_item".to_string()));
    assert!(!steps.contains(&"extra_items".to_string()));
    let (hp, pips) = (m.rolled("extra_hp"), m.rolled("extra_pips"));
    let (_, item_a, item_b) = background(hp, pips);
    // The two it can choose from are Item A and Item B of that row
    assert_eq!(m.options("extra_item").len(), 2);
    let done = m.finish();
    let own = {
        let (_, a, b) = background(m.rolled("roll_hp"), m.rolled("roll_pips"));
        [a, b]
    };
    let carried: Vec<&str> = held(&done, "pack")
        .into_iter()
        .chain(held(&done, "body_1"))
        .collect();
    // Its own two, the torches and rations, and one of the other row's: not both unless it is Item A
    // and Item B at once
    let extra = [&item_a, &item_b]
        .iter()
        .filter(|i| carried.contains(&i.as_str()) && !own.contains(i))
        .count();
    assert!(extra <= 1, "{carried:?} {item_a} {item_b} {own:?}");
    assert!(
        carried.contains(&item_a.as_str()) || carried.contains(&item_b.as_str()),
        "{carried:?}"
    );
    // The HP and pips of the other background are not the mouse's
    assert_eq!(number(&done, "MAX_HP"), m.rolled("roll_hp"));
    assert_eq!(number(&done, "PIPS"), m.rolled("roll_pips"));
}

#[test]
fn a_mouse_with_a_highest_of_7_or_less_takes_both_items_of_another_background() {
    let mut m = Maker::new(WEAKEST);
    m.roll("roll_scores");
    let highest = *m.scores().iter().max().unwrap();
    assert!(highest <= 7, "{highest}");
    m.make("Dot");
    let steps = m.steps();
    assert!(steps.contains(&"extra_hp".to_string()));
    assert!(!steps.contains(&"extra_item".to_string()));
    let (hp, pips) = (m.rolled("extra_hp"), m.rolled("extra_pips"));
    let (_, item_a, item_b) = background(hp, pips);
    let done = m.finish();
    let carried: Vec<&str> = held(&done, "pack")
        .into_iter()
        .chain(held(&done, "body_1"))
        .collect();
    assert!(carried.contains(&item_a.as_str()), "{carried:?} {item_a}");
    assert!(carried.contains(&item_b.as_str()), "{carried:?} {item_b}");
}

#[test]
fn a_mouse_with_a_highest_of_10_or_more_rolls_no_other_background() {
    let mut m = Maker::new(STRONG);
    m.make("Rowan");
    assert!(!m.draft.rolls.contains_key("extra_hp"));
    assert!(!m.draft.rolls.contains_key("extra_pips"));
    // The others' ids are not even steps
    let steps = m.steps();
    assert!(!steps.iter().any(|s| s.starts_with("extra")));
}

#[test]
fn every_background_is_found_at_its_hp_and_pips() {
    // The 36 rows of the SRD's table, each reached by the two dice which cross at it
    for hp in 1..=6 {
        for pips in 1..=6 {
            let seed = seed_for(1, hp, pips);
            let mut m = Maker::new(seed);
            m.make("Any");
            let done = m.finish();
            assert_eq!(
                done.attributes["BACKGROUND"],
                Value::String(background(hp, pips).0),
                "{hp}, {pips}"
            );
            // Both its items are carried, and armour is worn in a body slot
            let (_, a, b) = background(hp, pips);
            // A hireling is no item: Item A is empty where the background gives one
            for item in [a, b].into_iter().filter(|i| !i.is_empty()) {
                let worn = held(&done, "body_1").contains(&item.as_str());
                let packed = held(&done, "pack").contains(&item.as_str());
                assert!(worn || packed, "{hp}, {pips}: {item}");
                assert_eq!(
                    worn,
                    ["lead_coat", "shield_and_jerkin"].contains(&item.as_str())
                );
            }
        }
    }
}

#[test]
fn the_details_are_rolled_on_a_d66_and_the_roll_is_chosen_until_another_is() {
    let mut m = Maker::new(STRONG);
    m.make("Hazel");
    let done = m.finish();
    // The detail is one of the 36 of a d66: tens 1 to 6, units 1 to 6
    let detail = number(&done, "DETAIL_ROLL");
    assert!(
        (1..=6).contains(&(detail / 10)) && (1..=6).contains(&(detail % 10)),
        "{detail}"
    );
    let roll = &m.draft.rolls["detail_roll"];
    assert_eq!(roll.dice, "1d[d66]");
    // Every d66 roll lands on a face of the die: 11 to 66, never 17 or 20
    for seed in 1..200 {
        let mut m = Maker::new(seed);
        m.roll("detail_roll");
        let n = m.rolled("detail_roll");
        assert!(
            (1..=6).contains(&(n / 10)) && (1..=6).contains(&(n % 10)),
            "{seed}: {n}"
        );
    }
    // The birthsign, coat colour and pattern are each a d6
    for attribute in ["SIGN_ROLL", "COLOUR_ROLL", "PATTERN_ROLL"] {
        assert!((1..=6).contains(&number(&done, attribute)), "{attribute}");
    }
    // Nothing was chosen, so each option the roll found is what the mouse has (l.97)
    let found = |table: &str, roll: i64| -> String {
        let text =
            std::fs::read_to_string(content(&format!("systems/pipsqueak/{table}.csv"))).unwrap();
        text.lines()
            .skip(1)
            .map(|l| l.split(',').collect::<Vec<_>>())
            .find(|c| c[1] == roll.to_string())
            .unwrap()[0]
            .to_string()
    };
    assert_eq!(
        held(&done, "birthsign"),
        [found("birthsigns", number(&done, "SIGN_ROLL")).as_str()]
    );
    assert_eq!(
        held(&done, "coat_colour"),
        [found("coat_colours", number(&done, "COLOUR_ROLL")).as_str()]
    );
    assert_eq!(
        held(&done, "coat_pattern"),
        [found("coat_patterns", number(&done, "PATTERN_ROLL")).as_str()]
    );
    assert_eq!(held(&done, "detail"), [found("details", detail).as_str()]);
    assert_eq!(done.name, "Hazel");
}

#[test]
fn a_birthsign_may_be_chosen_in_place_of_the_roll_and_the_roll_stays_shown() {
    let mut m = Maker::new(STRONG);
    m.make("Hazel");
    let rolled = number(&m.finish(), "SIGN_ROLL");
    // Choosing a sign other than the one the roll found replaces it
    let other = if rolled == 1 {
        "sign_wheel"
    } else {
        "sign_star"
    };
    m.pick("birthsign", &[other]);
    let done = m.finish();
    assert_eq!(held(&done, "birthsign"), [other]);
    // The roll is still there, and still the step's roll
    assert_eq!(number(&done, "SIGN_ROLL"), rolled);
    assert!(m.draft.rolls.contains_key("birthsign_roll"));
    assert!(m.problems().is_empty(), "{:?}", m.problems());
    // Choosing none is a choice too, and the step needs one
    m.pick("birthsign", &[]);
    assert!(
        m.problems().iter().any(|p| p.starts_with("birthsign")),
        "{:?}",
        m.problems()
    );
}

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

fn read(game: &Game<MemoryStorage>, who: &str, attribute: &str) -> i64 {
    match game.attribute(id(game, who), attribute).unwrap() {
        Value::Number(n) => n.to_int().unwrap(),
        other => panic!("{attribute} is {other:?}"),
    }
}

fn params(pairs: &[(&str, Value)]) -> BTreeMap<String, Value> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
}

fn award(game: &mut Game<MemoryStorage>, who: &[&str], amount: i64) {
    let who: Vec<_> = who.iter().map(|w| id(game, w)).collect();
    accepted(
        game.run_command(
            "award_xp",
            &who,
            params(&[("amount", Value::Number(int(amount)))]),
        )
        .unwrap(),
    );
}

/// The GM levels a mouse a scenario wrote as values, which the page's advancement cannot reach
fn gain_level(game: &mut Game<MemoryStorage>, who: &str) -> Outcome {
    let who = id(game, who);
    game.run_command("gain_level", &[who], BTreeMap::new())
        .unwrap()
}

/// Whether the level is due: the advancement's `available`, which only a player is held to
fn due(game: &Game<MemoryStorage>, who: &str) -> bool {
    game.level_due(id(game, who)).unwrap()
}

fn rolls(game: &Game<MemoryStorage>) -> Vec<(String, RollRecord)> {
    game.timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Roll { name, record, .. } => Some((name.clone(), *record.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn the_gm_awards_xp_and_shares_it_among_the_mice() {
    let mut game = burrow(1);
    award(&mut game, &["wren", "bracken"], 1001);
    // 1001 between two: the first gets the one left over
    assert_eq!(read(&game, "wren", "XP"), 501);
    assert_eq!(read(&game, "bracken", "XP"), 500);
}

#[test]
fn a_level_is_due_only_with_the_xp() {
    let mut game = burrow(1);
    award(&mut game, &["bracken"], 999);
    assert!(!due(&game, "bracken"));
    award(&mut game, &["bracken"], 1);
    assert!(due(&game, "bracken"));
    assert_eq!(read(&game, "bracken", "LEVEL"), 1);
}

#[test]
fn the_gms_level_rolls_a_d20_for_each_attribute_and_the_hit_dice_and_raises_what_they_beat() {
    let mut game = burrow(1);
    let before =
        ["MAX_STR", "MAX_DEX", "MAX_WIL", "MAX_HP", "HP"].map(|a| read(&game, "bracken", a));
    award(&mut game, &["bracken"], 1000);
    accepted(gain_level(&mut game, "bracken"));
    let made = rolls(&game);
    let names: Vec<&str> = made.iter().map(|(n, _)| n.as_str()).collect();
    // A d20 for STR, DEX and WIL, in that order, then the 2d6 of the new level
    let at = |n: &str| names.iter().position(|x| *x == n).unwrap();
    assert!(at("str") < at("dex") && at("dex") < at("wil") && at("wil") < at("hit_dice"));
    let total = |n: &str| {
        made.iter()
            .find(|(x, _)| x == n)
            .unwrap()
            .1
            .total
            .to_int()
            .unwrap()
    };
    for (name, attribute, was) in [
        ("str", "MAX_STR", before[0]),
        ("dex", "MAX_DEX", before[1]),
        ("wil", "MAX_WIL", before[2]),
    ] {
        let rolled = total(name);
        assert!((1..=20).contains(&rolled));
        let expected = was + i64::from(rolled > was);
        assert_eq!(
            read(&game, "bracken", attribute),
            expected,
            "{name} {rolled} over {was}"
        );
    }
    // A higher total of the Hit Dice replaces HP, and otherwise HP is 1 more
    let dice = total("hit_dice");
    assert!((2..=12).contains(&dice));
    let expected_hp = if dice > before[3] {
        dice
    } else {
        before[3] + 1
    };
    assert_eq!(read(&game, "bracken", "MAX_HP"), expected_hp);
    assert_eq!(read(&game, "bracken", "LEVEL"), 2);
    assert_eq!(read(&game, "bracken", "GRIT"), 1);
}

/// A mouse made by the page, seated as Wren, with 1000 XP, and the level its steps made
fn levelled_in_a_world(seed: u64) -> (Game<MemoryStorage>, Finished, Finished) {
    levelled_hurt_in_a_world(seed, None)
}

/// The same, with the mouse brought down to `hp` HP before it gains the level
fn levelled_hurt_in_a_world(
    seed: u64,
    hp: Option<i64>,
) -> (Game<MemoryStorage>, Finished, Finished) {
    let defs = support::load_cached(
        &content("systems/pipsqueak"),
        &content("scenarios/pipsqueak_burrow"),
    );
    let mut m = Maker::new(seed);
    m.make("Pip");
    let made = m.draft.clone();
    let done = m.finish();
    let mut game = Game::create_seeded(
        defs.clone(),
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        seed,
    )
    .unwrap();
    let seat = game.by_key("wren").unwrap();
    game.seat_character(
        seat,
        &done.name,
        &done.attributes,
        &done.items,
        Some(&made),
        &[],
    )
    .unwrap();
    award(&mut game, &["wren"], 1000);
    assert!(due(&game, "wren"));
    if let Some(hp) = hp {
        let wren = id(&game, "wren");
        let hurt = Edit::Set {
            entity: wren,
            attribute: "HP".into(),
            value: Value::Number(int(hp)),
        };
        accepted(game.edit(hurt, None).unwrap());
    }

    let made_from = game.seat_choices(seat).unwrap().made_from.clone();
    let mut level = edit::start_level(&defs, &made_from, "wren", "Pip", None).unwrap();
    // No class to choose: every step is asked from the first
    let steps: Vec<String> = draft::view(&defs, &level)
        .unwrap()
        .steps
        .into_iter()
        .map(|s| s.id)
        .collect();
    assert_eq!(steps, ["str_up", "dex_up", "wil_up", "hit_dice", "review"]);
    for step in ["str_up", "dex_up", "wil_up", "hit_dice"] {
        draft::roll(&defs, &mut level, step, false).unwrap();
    }
    let after = draft::finish(&defs, &level).unwrap();
    let change = edit::change(&defs, &level, &game.current_character(seat)).unwrap();
    assert!(change.can_apply(), "{change:?}");
    let applied = edit::AppliedEdit {
        at: 0,
        world: None,
        change,
    };
    let rolls = edit::rolled(&level);
    let out = game
        .apply_character_edit(
            seat,
            "Level".into(),
            applied,
            edit::made_from(&level),
            &rolls,
        )
        .unwrap();
    accepted(out);
    (game, done, after)
}

#[test]
fn a_mouse_made_by_the_page_levels_by_its_steps_and_the_rolls_are_on_the_timeline() {
    for seed in [1, 3, 13] {
        let (game, before, level) = levelled_in_a_world(seed);
        // The four rolls of the level are on the Timeline, with the edit: a d20 for each attribute,
        // then the new level's 2d6
        let lines: Vec<String> = game
            .timeline()
            .unwrap()
            .iter()
            .filter_map(|e| match &e.kind {
                EntryKind::EditRolled { line } => Some(line.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(lines.len(), 4, "seed {seed}: {lines:?}");
        assert!(
            lines[..3].iter().all(|l| l.contains("1d20")) && lines[3].contains("2d6"),
            "{lines:?}"
        );
        // Each attribute went up by one if its d20 was over it, as the level's draft worked out
        for attribute in ["MAX_STR", "MAX_DEX", "MAX_WIL"] {
            let was = number(&before, attribute);
            let now = read(&game, "wren", attribute);
            assert!(now == was || now == was + 1, "seed {seed}: {attribute}");
            assert_eq!(now, number(&level, attribute), "seed {seed}: {attribute}");
        }
        // Higher Hit Dice replace the HP, and otherwise it is 1 more
        let was = number(&before, "MAX_HP");
        let now = read(&game, "wren", "MAX_HP");
        assert!(now > was, "seed {seed}");
        assert_eq!(now, number(&level, "MAX_HP"), "seed {seed}");
        assert_eq!(read(&game, "wren", "HP"), now, "seed {seed}");
        assert_eq!(read(&game, "wren", "LEVEL"), 2);
        assert_eq!(read(&game, "wren", "GRIT"), 1);
    }
}

#[test]
fn a_hurt_mouse_gains_what_a_level_adds_to_its_most_and_to_its_hp_by_the_steps() {
    // HP is brought down to 1 (and 0) first: the level adds to the most and to HP by the same
    // difference, so it is no better for the level, and the most is the same as a whole mouse's
    for seed in [1, 3, 13] {
        for hp in [1, 0] {
            let (game, before, level) = levelled_hurt_in_a_world(seed, Some(hp));
            let added = number(&level, "MAX_HP") - number(&before, "MAX_HP");
            assert!(added >= 1, "seed {seed}");
            assert_eq!(read(&game, "wren", "MAX_HP"), number(&level, "MAX_HP"));
            assert_eq!(
                read(&game, "wren", "HP"),
                hp + added,
                "seed {seed}, hp {hp}"
            );
        }
    }
}

#[test]
fn a_levels_attributes_rise_by_a_d20_over_them_and_the_hit_dice_replace_hp_or_add_one() {
    // The rule, held to the level's own rolls over many seeds: each attribute rises by one when
    // its d20 is over it, and the new HP is the Hit Dice when they are more, else 1 more
    let (mut ups, mut replaced, mut added) = (0, 0, 0);
    for seed in 1..40 {
        let defs = pipsqueak();
        let mut m = Maker::new(seed);
        m.make("Pip");
        let before = m.finish();
        let mut level = edit::start_level(&defs, &m.draft, "pip", "Pip", None).unwrap();
        for step in ["str_up", "dex_up", "wil_up", "hit_dice"] {
            draft::roll(&defs, &mut level, step, false).unwrap();
        }
        let after = draft::finish(&defs, &level).unwrap();
        for (step, attribute) in [
            ("str_up", "MAX_STR"),
            ("dex_up", "MAX_DEX"),
            ("wil_up", "MAX_WIL"),
        ] {
            let rolled = level.rolls[step].total.to_int().unwrap();
            let was = number(&before, attribute);
            assert_eq!(number(&after, attribute), was + i64::from(rolled > was));
            ups += i64::from(rolled > was);
        }
        let dice = level.rolls["hit_dice"].total.to_int().unwrap();
        let was = number(&before, "MAX_HP");
        if dice > was {
            assert_eq!(number(&after, "MAX_HP"), dice, "seed {seed}");
            replaced += 1;
        } else {
            assert_eq!(number(&after, "MAX_HP"), was + 1, "seed {seed}");
            added += 1;
        }
        assert_eq!(number(&after, "HP"), number(&after, "MAX_HP"));
        assert_eq!(number(&after, "LEVEL"), 2);
        assert_eq!(number(&after, "GRIT"), 1);
    }
    // Both branches were met
    assert!(
        ups > 0 && replaced > 0 && added > 0,
        "{ups} {replaced} {added}"
    );
}

#[test]
fn the_hit_dice_replace_hp_when_higher_and_add_one_when_not() {
    for seed in 1..30 {
        // Wren is level 2 with 3 HP, so the 3rd level's 3d6 is nearly always more, and replaces it
        let mut game = burrow(seed);
        award(&mut game, &["wren"], 3000);
        accepted(gain_level(&mut game, "wren"));
        let dice = rolls(&game)
            .iter()
            .find(|(n, _)| n == "hit_dice")
            .unwrap()
            .1
            .total
            .to_int()
            .unwrap();
        assert_eq!(
            read(&game, "wren", "MAX_HP"),
            if dice > 3 { dice } else { 4 }
        );

        // Another with 18 HP, which 3d6 cannot beat: 1 more
        let mut game = burrow(seed);
        let wren = id(&game, "wren");
        let set = Edit::Set {
            entity: wren,
            attribute: "MAX_HP".into(),
            value: Value::Number(int(18)),
        };
        accepted(game.edit(set, None).unwrap());
        award(&mut game, &["wren"], 3000);
        accepted(gain_level(&mut game, "wren"));
        assert_eq!(read(&game, "wren", "MAX_HP"), 19, "seed {seed}");
        // HP goes up as the most does, so a hurt mouse is not healed by a level
        assert_eq!(read(&game, "wren", "HP"), 4, "seed {seed}");
    }
}

#[test]
fn the_xp_of_each_level_follows_the_table() {
    // 1000, 3000, 6000, and then 5000 more for each level
    let mut game = burrow(1);
    // Wren is at the 2nd level already
    for (level, xp) in [(3, 3000), (4, 6000), (5, 11000), (6, 16000)] {
        let have = read(&game, "wren", "XP");
        // Just short of it, no level; at it, a level
        award(&mut game, &["wren"], xp - 1 - have);
        assert!(!due(&game, "wren"), "level {level}");
        award(&mut game, &["wren"], 1);
        assert!(due(&game, "wren"), "level {level}");
        accepted(gain_level(&mut game, "wren"));
        assert_eq!(read(&game, "wren", "LEVEL"), level);
    }
    // Grit: 1 at the 2nd level, 2 at the 3rd and 4th, 3 from the 5th
    assert_eq!(read(&game, "wren", "GRIT"), 3);
}

#[test]
fn grit_holds_as_many_conditions_as_the_level_gives() {
    let mut game = burrow(1);
    let bracken = id(&game, "bracken");
    assert_eq!(read(&game, "bracken", "GRIT"), 0);
    award(&mut game, &["bracken"], 1000);
    accepted(gain_level(&mut game, "bracken"));
    assert_eq!(read(&game, "bracken", "GRIT"), 1);
    // A Condition card is put in Grit, and gives nothing there
    accepted(
        game.run_command(
            "give_condition",
            &[bracken],
            params(&[("condition", Value::String("frightened".into()))]),
        )
        .unwrap(),
    );
    let card = |game: &Game<MemoryStorage>, holder: &str| match game
        .attribute(bracken, holder)
        .unwrap()
    {
        Value::List(items) => items
            .into_iter()
            .filter_map(|v| match v {
                Value::Entity(e) => Some(e),
                _ => None,
            })
            .find(|e| game.world().entity(*e).unwrap().definition.as_deref() == Some("frightened")),
        other => panic!("{other:?}"),
    };
    let frightened = card(&game, "pack").unwrap();
    let outcome = game
        .edit(
            Edit::Move {
                entity: frightened,
                to: bracken,
                holder: Some("grit".into()),
            },
            None,
        )
        .unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert!(card(&game, "grit").is_some());
    assert!(
        game.world()
            .instances_on(bracken)
            .all(|i| i.status != "frightened")
    );
}

#[test]
fn spending_pips_selflessly_is_one_xp_for_ten() {
    let mut game = burrow(1);
    let wren = id(&game, "wren");
    accepted(
        game.run_command(
            "spend_selflessly",
            &[wren],
            params(&[("pips", Value::Number(int(10)))]),
        )
        .unwrap(),
    );
    // 10 pips are 1 XP, and 50 are 5
    assert_eq!(read(&game, "wren", "XP"), 1);
    assert_eq!(read(&game, "wren", "PIPS"), 10);
    accepted(
        game.run_command(
            "spend_selflessly",
            &[wren],
            params(&[("pips", Value::Number(int(10)))]),
        )
        .unwrap(),
    );
    assert_eq!(read(&game, "wren", "XP"), 2);
}

/// A mouse made with these rolls, ready for its weapon
fn made_before_the_weapon(hp: i64, pips: i64) -> Maker {
    let mut m = Maker::new(seed_for(1, hp, pips));
    m.roll("roll_scores");
    let scores = [m.scores()[0], m.scores()[1], m.scores()[2]];
    for (option, n) in ["MAX_STR", "MAX_DEX", "MAX_WIL"].iter().zip(scores) {
        m.give("scores", option, n);
    }
    m.roll("roll_hp");
    m.roll("roll_pips");
    m
}

/// Finishes a mouse which `made_with` began: the rest rolled, and a name
fn completed(m: &mut Maker) {
    m.take_hireling("hireling");
    if m.steps().contains(&"extra_hp".to_string()) {
        m.roll("extra_hp");
        m.roll("extra_pips");
    }
    let took = m.take_hireling("extra_hireling");
    if m.steps().contains(&"extra_item".to_string()) && !took {
        let first = m.options("extra_item")[0].clone();
        m.pick("extra_item", &[&first]);
    }
    for step in [
        "birthsign_roll",
        "colour_roll",
        "pattern_roll",
        "detail_roll",
    ] {
        m.roll(step);
    }
    let request = Request::Text { text: "Pip".into() };
    draft::choose(&m.game, &mut m.draft, "name", &request).unwrap();
}

#[test]
fn what_a_mouse_is_made_with_fills_the_slots_as_the_inventory_says() {
    // Shield & jerkin (Light armour) is worn in a body slot and fills the off paw (l.346), so a
    // weapon of both paws is not offered with it, and a weapon of one paw is
    let forager = made_before_the_weapon(1, 2);
    let offered = forager.options("weapon");
    assert!(offered.contains(&"light_weapon".to_string()), "{offered:?}");
    assert!(
        offered.contains(&"medium_weapon".to_string()),
        "{offered:?}"
    );
    assert!(
        !offered.contains(&"heavy_weapon".to_string()),
        "{offered:?}"
    );
    assert!(
        !offered.contains(&"heavy_ranged".to_string()),
        "{offered:?}"
    );

    // Heavy armour fills both body slots, and leaves the paws: a Heavy weapon is offered, put in
    // the main paw, and fills both
    let (hp, pips) = (1, 1);
    let mut m = made_before_the_weapon(hp, pips);
    assert!(m.options("weapon").contains(&"heavy_weapon".to_string()));
    m.pick("weapon", &["heavy_weapon"]);
    completed(&mut m);
    let done = m.finish();
    assert_eq!(held(&done, "main_paw"), ["heavy_weapon"]);
    assert_eq!(held(&done, "body_1"), ["lead_coat"]);
}

#[test]
fn only_one_swap_of_two_attributes_is_allowed_and_a_rotation_is_refused() {
    // Not equal rolls: STR 9, DEX 7, WIL 11, as thrown (the order is kept)
    let rolled = (1..2000u64)
        .find(|seed| {
            let mut m = Maker::new(*seed);
            m.roll("roll_scores");
            let s = m.scores();
            s[0] != s[1] && s[1] != s[2] && s[0] != s[2]
        })
        .unwrap();
    let mut m = Maker::new(rolled);
    m.roll("roll_scores");
    let [s, d, w] = [m.scores()[0], m.scores()[1], m.scores()[2]];
    // The totals stay in the order thrown, which says which is which
    assert_eq!(
        m.draft.rolls["roll_scores"]
            .each
            .iter()
            .map(|e| e.total.to_int().unwrap())
            .collect::<Vec<_>>(),
        [s, d, w]
    );
    // As rolled: STR, DEX, WIL
    m.give("scores", "MAX_STR", s);
    m.give("scores", "MAX_DEX", d);
    m.give("scores", "MAX_WIL", w);
    // A swap of two, STR and DEX, is allowed: giving STR the DEX total swaps them
    m.give("scores", "MAX_STR", d);
    assert!(m.problems().iter().all(|p| !p.starts_with("scores")));
    // Now STR 7, DEX 9, WIL 11. A third attribute moving as well, a rotation, is refused with why
    let request = Request::Value {
        id: "MAX_WIL".into(),
        value: int(s),
    };
    let refused = draft::choose(&m.game, &mut m.draft, "scores", &request)
        .unwrap_err()
        .to_string();
    assert!(refused.contains("Swap only two"), "{refused}");
    // Nothing changed
    let done_scores = |m: &Maker| -> Vec<i64> {
        let Some(draft::Choice::Values(v)) = m.draft.choices.get("scores") else {
            panic!("no values")
        };
        ["MAX_STR", "MAX_DEX", "MAX_WIL"]
            .iter()
            .map(|a| v[*a].unwrap().to_int().unwrap())
            .collect()
    };
    assert_eq!(done_scores(&m), [d, s, w]);
    // Giving the swap back is allowed, and so is the other swap, DEX and WIL
    m.give("scores", "MAX_STR", s);
    m.give("scores", "MAX_DEX", w);
    assert_eq!(done_scores(&m), [s, w, d]);
}

#[test]
fn equal_rolls_allow_every_arrangement_which_is_a_swap() {
    // Two equal rolls: any placing of them is one swap or none
    let seed = (1..5000u64)
        .find(|seed| {
            let mut m = Maker::new(*seed);
            m.roll("roll_scores");
            let s = m.scores();
            s[0] == s[1] && s[1] != s[2]
        })
        .unwrap();
    let mut m = Maker::new(seed);
    m.roll("roll_scores");
    let [s, _, w] = [m.scores()[0], m.scores()[1], m.scores()[2]];
    m.give("scores", "MAX_STR", s);
    m.give("scores", "MAX_DEX", s);
    m.give("scores", "MAX_WIL", w);
    // WIL and STR trade places: two moved
    m.give("scores", "MAX_STR", w);
    m.give("scores", "MAX_WIL", s);
}

#[test]
fn a_beetleherds_beetle_goes_with_its_mouse_into_a_world_with_the_numbers_rolled() {
    let defs = support::load_cached(
        &content("systems/pipsqueak"),
        &content("scenarios/pipsqueak_burrow"),
    );
    let mut m = made_before_the_weapon(2, 2);
    m.pick("weapon", &["light_weapon"]);
    completed(&mut m);
    let done = m.finish();
    let mut game =
        Game::create_seeded(defs, MemoryStorage::default(), Box::new(FixedClock(0)), 1).unwrap();
    let seat = game.by_key("wren").unwrap();
    game.seat_character(
        seat,
        &done.name,
        &done.attributes,
        &done.items,
        Some(&m.draft),
        &[],
    )
    .unwrap();
    let beetle = game
        .world()
        .things()
        .find(|e| e.stored.get("BOSS") == Some(&Value::Entity(seat)))
        .expect("the beetle is beside the mouse");
    assert_eq!(beetle.definition.as_deref(), Some("loyal_beetle"));
    for (attribute, most, step) in [
        ("HP", "MAX_HP", "hireling_hp"),
        ("STR", "MAX_STR", "hireling_str"),
    ] {
        let rolled = Value::Number(int(m.rolled(step)));
        assert_eq!(beetle.stored.get(attribute), Some(&rolled), "{attribute}");
        assert_eq!(beetle.stored.get(most), Some(&rolled), "{most}");
    }
}

#[test]
fn a_new_draft_is_shown_with_nothing_rolled_and_nothing_wrong_with_the_game() {
    let m = Maker::new(1);
    let view = draft::view(&m.game, &m.draft).unwrap();
    assert!(view.errors.is_empty(), "{:?}", view.errors);
    // Nothing is rolled, so the swap says no totals
    let swap = view.steps.iter().find(|s| s.id == "scores").unwrap();
    assert!(!swap.short.clone().unwrap_or_default().contains("Rolled:"));
}
