//! Making characters in "Dicey" and "Lanterns" (see Creation in docs/engine/characters.md), and how a
//! finished Dicey character plays.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::draft::{self, Draft, DraftError, Request};
use charming_rpg_engine::explain::Explained;

mod support;
use support::{content, number};

fn system(name: &str) -> GameDefinition {
    charming_rpg_dsl::load_system(&content(&format!("systems/{name}")))
        .unwrap_or_else(|f| panic!("{}", f.render()))
}

struct Maker {
    game: GameDefinition,
    draft: Draft,
}

impl Maker {
    fn new(name: &str, seed: u64) -> Self {
        let game = system(name);
        let draft = draft::new_draft(&game, seed).unwrap();
        Maker { game, draft }
    }

    fn try_value(&mut self, step: &str, id: &str, value: i64) -> Result<(), DraftError> {
        let request = Request::Value {
            id: id.into(),
            value: number(value),
        };
        draft::choose(&self.game, &mut self.draft, step, &request).map(|_| ())
    }

    fn value(&mut self, step: &str, id: &str, value: i64) {
        self.try_value(step, id, value).unwrap();
    }

    fn try_name(&mut self, text: &str) -> Result<(), DraftError> {
        let request = Request::Text { text: text.into() };
        draft::choose(&self.game, &mut self.draft, "name", &request).map(|_| ())
    }

    fn name(&mut self, text: &str) {
        self.try_name(text).unwrap();
    }

    fn try_pick(&mut self, step: &str, chosen: &[&str]) -> Result<(), DraftError> {
        let chosen = chosen.iter().map(|c| c.to_string()).collect();
        let request = Request::Picked { chosen };
        draft::choose(&self.game, &mut self.draft, step, &request).map(|_| ())
    }

    fn pick(&mut self, step: &str, chosen: &[&str]) {
        self.try_pick(step, chosen).unwrap();
    }

    fn roll(&mut self, step: &str) {
        draft::roll(&self.game, &mut self.draft, step, false).unwrap();
    }

    fn view(&self) -> draft::DraftView {
        draft::view(&self.game, &self.draft).unwrap()
    }

    fn left(&self, budget: &str) -> String {
        let view = self.view();
        view.budgets
            .iter()
            .find(|b| b.id == budget)
            .unwrap()
            .left
            .clone()
    }

    fn sheet(&self, label: &str) -> String {
        let view = self.view();
        view.sheet
            .iter()
            .find(|r| r.label == label)
            .unwrap_or_else(|| panic!("no {label}"))
            .value
            .clone()
    }

    fn option(&self, step: &str, id: &str) -> draft::OptionView {
        let page = draft::options(&self.game, &self.draft, step, None, None, 1).unwrap();
        page.options.into_iter().find(|o| o.id == id).unwrap()
    }

    fn problems(&self) -> Vec<String> {
        self.view().problems.into_iter().map(|p| p.text).collect()
    }

    /// Every attribute at 3, and Brawn and Finesse at 4: all 14 points.
    fn spend_attributes(&mut self) {
        for (id, value) in [
            ("BRAWN", 4),
            ("FINESSE", 4),
            ("GRIT", 3),
            ("WITS", 3),
            ("NERVE", 3),
            ("CHARM", 3),
        ] {
            self.value("attributes", id, value);
        }
    }
}

fn refused(result: Result<(), DraftError>) -> String {
    match result {
        Err(DraftError::Refused(m)) => m,
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn a_name_is_plain_text_on_one_line() {
    let mut m = Maker::new("dicey", 1);
    assert_eq!(
        refused(m.try_name("<b>Ash</b>")),
        "Name cannot have < or > in it"
    );
    assert_eq!(
        refused(m.try_name("Ash\nWren")),
        "Name is one line of text, without tabs or other control characters"
    );
    assert_eq!(
        refused(m.try_name(&"a".repeat(61))),
        "Name is at most 60 characters"
    );
    m.name("Ash Wren-Ó'Dell & co.");
}

#[test]
fn points_buy_attributes_and_the_top_ranks_cost_more() {
    let mut m = Maker::new("dicey", 1);
    assert_eq!(m.left("attribute_points"), "14");
    assert_eq!(
        m.option("attributes", "BRAWN").raise.unwrap().cost.unwrap(),
        "1 point"
    );
    m.value("attributes", "BRAWN", 4);
    assert_eq!(m.left("attribute_points"), "11");
    assert_eq!(
        m.option("attributes", "BRAWN").raise.unwrap().cost.unwrap(),
        "2 points"
    );
    m.value("attributes", "BRAWN", 6);
    assert_eq!(m.left("attribute_points"), "7");
    assert_eq!(
        m.option("attributes", "BRAWN")
            .raise
            .unwrap()
            .unavailable
            .unwrap(),
        "6 is the most"
    );
    assert_eq!(
        m.option("attributes", "GRIT")
            .lower
            .unwrap()
            .unavailable
            .unwrap(),
        "1 is the least"
    );
    m.value("attributes", "BRAWN", 5);
    assert_eq!(m.left("attribute_points"), "9");
}

#[test]
fn a_budget_cannot_be_overspent_directly() {
    let mut m = Maker::new("dicey", 1);
    m.value("attributes", "BRAWN", 5);
    m.value("attributes", "FINESSE", 4);
    m.value("attributes", "GRIT", 3);
    m.value("attributes", "WITS", 3);
    m.value("attributes", "NERVE", 2);
    assert_eq!(m.left("attribute_points"), "1");
    let raise = m.option("attributes", "FINESSE").raise.unwrap();
    assert_eq!(
        raise.unavailable.unwrap(),
        "Needs 2 points, with 1 point left"
    );
    assert!(raise.blocked_by[0].budget);
    assert_eq!(raise.blocked_by[0].label, "Attribute points");
    let why = refused(m.try_value("attributes", "FINESSE", 5));
    assert!(why.contains("more points"), "{why}");
    assert_eq!(m.sheet("Finesse"), "4");
}

#[test]
fn a_value_outside_its_limits_is_refused() {
    let mut m = Maker::new("dicey", 1);
    assert_eq!(
        refused(m.try_value("attributes", "BRAWN", 7)),
        "Brawn is from 1 to 6"
    );
    assert!(refused(m.try_value("attributes", "THROW", 2)).contains("not an option"));
}

#[test]
fn derived_attributes_follow_choices() {
    let mut m = Maker::new("dicey", 1);
    assert_eq!(m.sheet("Stamina"), "10");
    assert_eq!(m.sheet("Guard"), "9");
    m.value("attributes", "GRIT", 2);
    m.value("attributes", "FINESSE", 2);
    assert_eq!(m.sheet("Stamina"), "12");
    assert_eq!(m.sheet("Guard"), "10");
    m.value("attributes", "WITS", 2);
    assert_eq!(m.left("skill_points"), "4");
}

#[test]
fn skills_say_what_is_in_the_way_and_only_that() {
    let mut m = Maker::new("dicey", 1);
    m.spend_attributes();
    m.value("attributes", "CHARM", 2);
    let raise = m.option("skills", "HAGGLING").raise.unwrap();
    assert_eq!(raise.unavailable.unwrap(), "Needs Charm 3");
    assert_eq!(raise.blocked_by.len(), 1);
    assert_eq!(raise.blocked_by[0].label, "Charm");
    assert_eq!(raise.blocked_by[0].needs.as_deref(), Some("3"));

    // Finesse is 4, so only Prowling is in the way of Tumbling
    let raise = m.option("skills", "TUMBLING").raise.unwrap();
    assert_eq!(
        raise
            .blocked_by
            .iter()
            .map(|b| b.label.as_str())
            .collect::<Vec<_>>(),
        ["Prowling"]
    );
    assert_eq!(
        refused(m.try_value("skills", "TUMBLING", 1)),
        "Needs Finesse 3 and Prowling 1"
    );
}

#[test]
fn either_side_of_an_or_is_in_the_way() {
    let m = Maker::new("dicey", 1);
    let raise = m.option("skills", "FENCING").raise.unwrap();
    let labels: Vec<_> = raise.blocked_by.iter().map(|b| b.label.as_str()).collect();
    assert_eq!(labels, ["Brawn", "Finesse"]);
}

#[test]
fn coin_is_rolled_once_and_logged() {
    let mut m = Maker::new("dicey", 1);
    m.spend_attributes();
    m.roll("coin");
    let first = m.draft.rolls["coin"].clone();
    assert_eq!(first.dice, "5d6");
    assert_eq!(m.left("coin"), first.total.to_string());
    let again = draft::roll(&m.game, &mut m.draft, "coin", false);
    assert_eq!(refused(again), "that has been rolled already");
    assert!(
        m.draft.log[0].starts_with("Rolled 5d6: "),
        "{:?}",
        m.draft.log
    );

    // The same seed and choices give the same coin
    let mut other = Maker::new("dicey", 1);
    other.spend_attributes();
    other.roll("coin");
    assert_eq!(other.draft.rolls["coin"], first);
}

#[test]
fn a_change_to_the_dice_owes_one_more_roll_or_keeping_what_was_rolled() {
    let mut m = Maker::new("dicey", 1);
    m.spend_attributes();
    m.roll("coin");
    m.value("attributes", "CHARM", 2);
    assert!(
        m.problems()
            .iter()
            .any(|p| p == "Coin was rolled as 5d6, and is now 4d6")
    );
    let total = m.draft.rolls["coin"].total;
    draft::roll(&m.game, &mut m.draft, "coin", true).unwrap();
    assert_eq!(m.draft.rolls["coin"].total, total);
    assert_eq!(m.draft.rolls["coin"].dice, "4d6");
    assert!(m.draft.log.last().unwrap().starts_with("Kept"));

    m.value("attributes", "CHARM", 3);
    m.roll("coin");
    assert_eq!(m.draft.rolls["coin"].dice, "5d6");
    assert_eq!(m.draft.rolls["coin"].replaced, 1);
    let more = draft::roll(&m.game, &mut m.draft, "coin", false);
    assert_eq!(refused(more), "that has been rolled already");
}

/// A character with coin, for the first seed with at least this much.
fn shopping(skills: &[(&str, i64)], coin: i64) -> Maker {
    (1..)
        .find_map(|seed| {
            let mut m = Maker::new("dicey", seed);
            m.name("Sable");
            m.spend_attributes();
            for (id, value) in skills {
                m.value("skills", id, *value);
            }
            m.roll("coin");
            (m.draft.rolls["coin"].total >= number(coin)).then_some(m)
        })
        .unwrap()
}

#[test]
fn haggling_lowers_prices_but_nothing_is_free() {
    let mut m = shopping(&[("HAGGLING", 2)], 15);
    assert_eq!(m.option("armour", "scale_shirt").cost.unwrap(), "9 coin");
    assert_eq!(m.option("weapon", "paring_knife").cost.unwrap(), "1 coin");
    let purse = m.left("coin").parse::<i64>().unwrap();
    m.pick("armour", &["scale_shirt"]);
    assert_eq!(m.left("coin"), (purse - 9).to_string());
    m.pick("armour", &[]);
    assert_eq!(m.left("coin"), purse.to_string());
}

#[test]
fn losing_haggling_raises_the_price_of_what_was_bought() {
    let mut m = shopping(&[("HAGGLING", 2)], 13);
    m.pick("weapon", &["maul"]);
    let left = m.left("coin").parse::<i64>().unwrap();
    m.value("skills", "HAGGLING", 1);
    assert_eq!(m.left("coin"), (left - 1).to_string());
}

#[test]
fn an_item_can_be_too_heavy_and_says_so() {
    let mut m = Maker::new("dicey", 1);
    m.value("attributes", "FINESSE", 6);
    m.value("attributes", "CHARM", 4);
    m.value("attributes", "GRIT", 3);
    m.value("attributes", "WITS", 2);
    m.roll("coin");
    let maul = m.option("weapon", "maul");
    assert_eq!(maul.unavailable.unwrap(), "Needs Brawn 3");
    assert_eq!(maul.blocked_by[0].label, "Brawn");
    assert_eq!(refused(m.try_pick("weapon", &["maul"])), "Needs Brawn 3");
}

#[test]
fn replacing_a_single_pick_refunds_it_for_the_check() {
    let mut m = (1..)
        .find_map(|seed| {
            let mut m = Maker::new("dicey", seed);
            m.spend_attributes();
            m.roll("coin");
            let total = m.draft.rolls["coin"].total;
            (total >= number(12) && total < number(15)).then_some(m)
        })
        .unwrap();
    m.pick("weapon", &["cudgel"]);
    assert_eq!(m.option("weapon", "maul").unavailable, None);
    m.pick("weapon", &["maul"]);
    assert_eq!(
        m.view()
            .steps
            .iter()
            .find(|s| s.id == "weapon")
            .unwrap()
            .chosen
            .clone()
            .unwrap(),
        ["maul"]
    );
}

/// A change which leaves a later choice impossible takes it off, and says
/// what it took off; the player is asked first on the page (see Changing your mind in docs/engine/characters.md). What is left to do is still flagged, and stops
/// finishing.
#[test]
fn an_earlier_change_takes_off_what_it_leaves_impossible() {
    let mut m = shopping(&[("PROWLING", 1), ("TUMBLING", 1), ("HAGGLING", 1)], 13);
    m.pick("weapon", &["maul"]);
    assert_eq!(m.problems(), Vec::<String>::new());

    // Asked first, Charm 2 says what it would take off, and changes nothing
    let lower = Request::Value {
        id: "CHARM".into(),
        value: Decimal::from_int(2).unwrap(),
    };
    let asked = draft::takes_off(&m.game, &m.draft, "attributes", &lower).unwrap();
    assert_eq!(
        asked,
        [draft::TakenOff {
            step: "skills".into(),
            label: "Skills".into(),
            chosen: vec!["Haggling 1".into()],
        }]
    );
    assert_eq!(m.sheet("Haggling"), "1");

    for (id, value) in [("WITS", 1), ("CHARM", 2), ("BRAWN", 2), ("FINESSE", 2)] {
        m.value("attributes", id, value);
    }
    // Haggling, Tumbling and the maul are gone; Prowling, which Finesse 2
    // still allows, stays
    assert_eq!(m.sheet("Haggling"), "0");
    assert_eq!(m.sheet("Tumbling"), "0");
    assert_eq!(m.sheet("Prowling"), "1");
    assert!(!m.option("weapon", "maul").chosen);
    let problems = m.problems();
    assert!(
        problems.iter().any(|p| p == "7 points still to spend"),
        "{problems:?}"
    );
    assert!(
        !problems.iter().any(|p| p.starts_with("Maul")),
        "{problems:?}"
    );
    assert!(!m.view().can_finish);

    // Put right, it can be finished
    m.value("attributes", "BRAWN", 3);
    m.value("attributes", "CHARM", 3);
    m.value("attributes", "FINESSE", 3);
    m.value("attributes", "GRIT", 5);
    m.value("attributes", "NERVE", 4);
    assert_eq!(m.problems(), Vec::<String>::new());
    draft::finish(&m.game, &m.draft).unwrap();
}

#[test]
fn an_earlier_change_can_overspend_a_budget_a_later_step_spends() {
    // Prowling needs no Wits, so lowering Wits takes nothing off: it only
    // leaves fewer points
    let mut m = Maker::new("dicey", 1);
    m.spend_attributes();
    m.value("skills", "PROWLING", 2);
    m.value("skills", "FENCING", 1);
    assert_eq!(m.left("skill_points"), "1");
    m.value("attributes", "WITS", 1);
    assert_eq!(m.left("skill_points"), "-1");
    let problems = m.problems();
    assert!(
        problems.iter().any(|p| p == "1 point overspent"),
        "{problems:?}"
    );
    // But the step which spends it cannot make that worse
    assert!(refused(m.try_value("skills", "FENCING", 2)).contains("more points"));
    m.value("skills", "FENCING", 0);
    assert_eq!(m.left("skill_points"), "0");
}

#[test]
fn next_is_stopped_by_what_is_unfinished_and_finish_by_anything() {
    let mut m = Maker::new("dicey", 1);
    let view = m.view();
    let attributes = view.steps.iter().find(|s| s.id == "attributes").unwrap();
    assert_eq!(attributes.unfinished, ["14 points still to spend"]);
    let refused_step = draft::reach(&m.game, &mut m.draft, "skills");
    assert!(refused(refused_step) == "Name is needed");
    m.name("Sable");
    m.spend_attributes();
    draft::reach(&m.game, &mut m.draft, "skills").unwrap();
    assert!(
        m.view()
            .steps
            .iter()
            .find(|s| s.id == "skills")
            .unwrap()
            .reached
    );
}

#[test]
fn a_finished_character_keeps_what_it_chose() {
    let mut m = shopping(&[("FENCING", 2)], 10);
    m.pick("weapon", &["cudgel"]);
    m.pick("armour", &["padded_coat"]);
    let left = m.left("coin");
    let done = draft::finish(&m.game, &m.draft).unwrap();
    assert_eq!(done.name, "Sable");
    assert_eq!(done.entity_type, "hero");
    assert_eq!(
        done.attributes["FENCING"].clone(),
        charming_rpg_engine::world::Value::whole(2)
    );
    // Life is set from Stamina, and what was not spent is kept
    assert_eq!(
        done.attributes["LIFE"].clone(),
        charming_rpg_engine::world::Value::whole(14)
    );
    assert_eq!(
        done.attributes["COIN"].clone(),
        charming_rpg_engine::world::Value::whole(left.parse().unwrap())
    );
    let held: Vec<_> = done
        .items
        .iter()
        .map(|i| (i.definition.as_str(), i.holder.as_str()))
        .collect();
    assert_eq!(held, [("cudgel", "weapon"), ("padded_coat", "armour")]);
}

#[test]
fn items_change_the_sheet_and_explain_themselves() {
    let mut m = shopping(&[], 12);
    assert_eq!(m.sheet("Weapon"), "none");
    m.pick("weapon", &["cudgel"]);
    assert_eq!(m.sheet("Attack pool (d6)"), "6");
    let view = m.view();
    let row = view.sheet.iter().find(|r| r.label == "Weapon").unwrap();
    assert_eq!(row.value, "Cudgel");
    assert_eq!(
        row.help.as_deref(),
        Some("Cudgel: A plain length of oak. Swings on Brawn. 2 pool dice. Weight 3.")
    );
}

#[test]
fn a_preview_says_what_a_choice_would_do_and_changes_nothing() {
    let mut m = shopping(&[], 12);
    let before = m.draft.clone();
    let request = Request::Picked {
        chosen: vec!["cudgel".into()],
    };
    let preview = draft::preview(&m.game, &m.draft, "weapon", &request).unwrap();
    assert_eq!(m.draft, before);
    let row = |label: &str| {
        preview
            .rows
            .iter()
            .find(|(l, _)| l == label)
            .unwrap()
            .1
            .clone()
    };
    assert_eq!(row("Attack pool (d6)"), "6");

    // It is exactly what choosing it then gives
    m.pick("weapon", &["cudgel"]);
    assert_eq!(row("Attack pool (d6)"), m.sheet("Attack pool (d6)"));
    assert_eq!(row("Carrying"), m.sheet("Carrying"));
    let left = preview.budgets.iter().find(|(id, _)| id == "coin").unwrap();
    assert_eq!(left.1, m.left("coin"));
}

#[test]
fn hidden_values_are_not_on_the_sheet_or_in_a_preview() {
    let m = Maker::new("dicey", 1);
    let view = m.view();
    assert!(
        view.sheet
            .iter()
            .all(|r| r.label != "PURSE" && r.label != "ATTACK_SCORE")
    );
    // Life is not worth showing until it is set
    assert!(view.sheet.iter().all(|r| r.label != "Life"));
}

#[test]
fn what_the_module_is_sent_has_no_scenario_rules_or_dice() {
    let game =
        charming_rpg_dsl::load_game(&content("systems/dicey"), &content("scenarios/dicey_start"))
            .unwrap();
    let cut = draft::for_module(&game);
    assert!(cut.actions.is_empty() && cut.entities.is_empty() && cut.roll_modifiers.is_empty());
    assert_eq!(cut.sources.files.len(), 0);

    // It is enough to work out a draft, the same as with everything
    let mut m = Maker::new("dicey", 1);
    m.spend_attributes();
    let whole = draft::view(&game, &m.draft).unwrap();
    assert_eq!(draft::view(&cut, &m.draft).unwrap(), whole);
}

#[test]
fn lanterns_steps_come_and_go_and_take_their_choices_with_them() {
    let mut m = Maker::new("lanterns", 1);
    m.name("Wren");
    let steps = |m: &Maker| {
        m.view()
            .steps
            .iter()
            .map(|s| s.id.clone())
            .collect::<Vec<_>>()
    };
    assert!(!steps(&m).contains(&"kit".to_string()));
    m.pick("calling", &["medic"]);
    assert!(steps(&m).contains(&"kit".to_string()));
    assert!(
        m.view()
            .steps
            .iter()
            .find(|s| s.id == "kit")
            .unwrap()
            .is_new
    );
    m.pick("kit", &["laudanum"]);
    assert_eq!(m.sheet("Kit"), "Laudanum");

    // A diver has no kit: the step goes, and takes its choice with it, so
    // a medic again chooses again (see Changing your mind in docs/engine/characters.md)
    m.pick("calling", &["diver"]);
    assert!(!steps(&m).contains(&"kit".to_string()));
    assert_eq!(m.sheet("Kit"), "none");
    assert_eq!(m.sheet("Harm you can take"), "5");

    m.pick("calling", &["medic"]);
    assert_eq!(m.sheet("Kit"), "none");
}

#[test]
fn lanterns_values_are_handed_out_and_swap() {
    let mut m = Maker::new("lanterns", 1);
    m.pick("calling", &["diver"]);
    assert_eq!(
        m.problems()
            .iter()
            .filter(|p| p.as_str() == "4 still to give")
            .count(),
        1
    );
    m.value("stats", "SALT", 2);
    m.value("stats", "SHADOW", 1);
    m.value("stats", "SHADOW", 2);
    assert_eq!(m.sheet("Shadow"), "2");
    assert_eq!(m.sheet("Salt"), "1");
    m.value("stats", "HEART", 2);
    assert_eq!(m.sheet("Shadow"), "nothing");
    assert!(refused(m.try_value("stats", "HEART", 5)).contains("not one of the values"));
}

/// Lanterns hands out modifiers, written +2, and Dicey's ratings are plain:
/// the page writes values as the step says, knowing no game.
#[test]
fn a_step_says_how_its_values_are_written() {
    let format = |name: &str, step: &str| {
        let m = Maker::new(name, 1);
        let view = draft::view(&m.game, &m.draft).unwrap();
        view.steps
            .into_iter()
            .find(|s| s.id == step)
            .unwrap()
            .format
    };
    assert_eq!(format("lanterns", "stats").as_deref(), Some("signed"));
    assert_eq!(format("dicey", "attributes"), None);
}

#[test]
fn lanterns_long_lists_page_filter_and_search() {
    let mut m = Maker::new("lanterns", 1);
    m.pick("calling", &["medic"]);
    let page =
        |group, query, n| draft::options(&m.game, &m.draft, "moves", group, query, n).unwrap();
    assert_eq!(
        (page(None, None, 1).total, page(None, None, 1).pages),
        (28, 2)
    );
    assert_eq!(page(None, None, 1).options.len(), 24);
    assert_eq!(page(None, None, 2).options.len(), 4);
    assert_eq!(page(Some("Shore"), None, 1).total, 9);
    assert_eq!(page(None, Some("BONE"), 1).options[0].label, "Set the bone");
    let view = m.view();
    let groups = &view.steps.iter().find(|s| s.id == "moves").unwrap().groups;
    assert_eq!(groups, &["Sea", "Shore", "Trade"]);
}

#[test]
fn lanterns_a_change_of_calling_takes_off_a_move_only_for_it() {
    let mut m = Maker::new("lanterns", 1);
    m.name("Wren");
    m.pick("calling", &["medic"]);
    m.pick("kit", &["needle"]);
    for (i, id) in ["SALT", "SHADOW", "HEART", "SENSE"].iter().enumerate() {
        m.value("stats", id, 2 - i as i64);
    }
    m.pick("moves", &["set_the_bone", "hold_your_breath"]);
    assert_eq!(m.problems(), Vec::<String>::new());
    assert!(
        refused(m.try_pick("moves", &["set_the_bone", "bring_them_up"]))
            .contains("Only for a diver")
    );
    // A diver loses the medic's move and kit, and chooses again
    m.pick("calling", &["diver"]);
    assert_eq!(m.problems(), ["Choose 1 more"]);
    m.pick("moves", &["hold_your_breath", "bring_them_up"]);
    assert_eq!(m.problems(), Vec::<String>::new());
    let done = draft::finish(&m.game, &m.draft).unwrap();
    assert_eq!(done.items.len(), 3);
}

/// A game where a calling says how many moves are chosen, by `count`.
fn counted(count: &str) -> Result<GameDefinition, String> {
    calling_game(count, "")
}

/// The game of `counted`, with `budget` in its process.
fn calling_game(count: &str, budget: &str) -> Result<GameDefinition, String> {
    let text = r#"
system "counted" {
  name    = "Counted"
  version = "1"
}
entity_type "hero" {
  slot "calling" {
    holds = calling
  }
  container "moves" {
    holds = move
  }
}
entity_type "calling" {
  attribute "MOVES" {
    type    = number
    default = 2
  }
}
entity_type "move" {}
definition "diver" {
  type        = calling
  description = "Two moves."
}
definition "medic" {
  type        = calling
  description = "Three moves."
  MOVES       = 3
}
definition "swim" {
  type        = move
  description = "Swim."
}
definition "dive" {
  type        = move
  description = "Dive."
}
definition "mend" {
  type        = move
  description = "Mend."
}
panel "sheet" {
  kind = "attributes"
}
view "character_sheet" {
  subject_type = hero
  panels       = [sheet]
}
choice_process "c" {
  label   = "Make"
  creates = hero
  sheet   = character_sheet
  BUDGET
  step "name" {
    kind      = "text"
    attribute = self.name
  }
  step "calling" {
    kind = "choose"
    from = calling
    to   = self.calling
    min  = 1
  }
  step "moves" {
    kind = "choose"
    from = move
    to   = self.moves
    COUNT
  }
}
"#
    .replace("COUNT", count)
    .replace("BUDGET", budget);
    charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], false).map_err(|f| f.render())
}

#[test]
fn how_many_can_be_chosen_follows_an_earlier_choice() {
    // A medic learns three moves, anyone else two
    let count = "default(self.calling.MOVES, 2)";
    let game = counted(&format!("min = {count}\n max = {count}")).unwrap();
    let draft = draft::new_draft(&game, 1).unwrap();
    let mut m = Maker { game, draft };
    m.name("Wren");
    m.pick("calling", &["diver"]);
    let counts = |m: &Maker| {
        let view = m.view();
        let step = view.steps.iter().find(|s| s.id == "moves").unwrap();
        (step.min, step.max)
    };
    assert_eq!(counts(&m), (Some(2), Some(2)));
    let three = ["swim", "dive", "mend"];
    assert_eq!(
        refused(m.try_pick("moves", &three)),
        "2 can be chosen at most"
    );
    m.pick("moves", &three[..2]);
    assert_eq!(m.problems(), Vec::<String>::new());

    m.pick("calling", &["medic"]);
    assert_eq!(counts(&m), (Some(3), Some(3)));
    assert_eq!(m.problems(), ["Choose 1 more"]);
    m.pick("moves", &three);
    assert_eq!(m.problems(), Vec::<String>::new());

    // Back to a diver: the third is kept, and flagged
    m.pick("calling", &["diver"]);
    assert_eq!(m.problems(), ["Only 2 can be chosen now: take 1 off"]);
    draft::finish(&m.game, &m.draft).unwrap_err();
}

#[test]
fn a_budget_applies_only_when_its_when_is_true() {
    // A medic has two tokens for moves; a diver has none, and no budget
    let budget = r#"budget "tokens" {
    short   = "For moves."
    unit    = "token"
    total   = 2
    when    = is_a(self.calling, definition.medic)
    unspent = "must_spend"
  }"#;
    let game = calling_game("min = 0\n max = 3\n cost = { tokens = 1 }", budget).unwrap();
    let draft = draft::new_draft(&game, 1).unwrap();
    let mut m = Maker { game, draft };
    m.name("Wren");
    assert!(m.view().budgets.is_empty());
    m.pick("calling", &["medic"]);
    assert_eq!(m.left("tokens"), "2");
    assert_eq!(m.problems(), ["2 tokens still to spend"]);
    m.pick("moves", &["swim", "dive"]);
    assert_eq!(m.left("tokens"), "0");
    assert_eq!(m.problems(), Vec::<String>::new());

    // A diver has nothing to spend, so what the medic chose is overspent
    m.pick("calling", &["diver"]);
    assert!(m.view().budgets.is_empty());
    assert_eq!(m.problems(), ["2 tokens overspent"]);
    assert_eq!(
        refused(m.try_pick("moves", &["swim", "dive", "mend"])),
        "Costs 1 token, with 0 tokens left"
    );
    m.pick("moves", &[]);
    assert_eq!(m.problems(), Vec::<String>::new());
}

#[test]
fn a_budgets_when_is_checked() {
    let budget = r#"budget "tokens" {
    short = "For moves."
    total = 2
    when  = self.calling.MOVSE > 2
  }"#;
    let errors = calling_game("cost = { tokens = 1 }", budget).unwrap_err();
    assert!(errors.contains("MOVSE"), "{errors}");
}

#[test]
fn how_many_can_be_chosen_is_checked() {
    let errors = counted("min = self.calling.MOVSE\n max = 3").unwrap_err();
    assert!(errors.contains("MOVSE"), "{errors}");
    let errors = counted("min = 3\n max = 2").unwrap_err();
    assert!(errors.contains("has `min` above `max`"), "{errors}");
}

#[test]
fn a_game_with_no_budgets_has_none_to_show() {
    let m = Maker::new("lanterns", 1);
    assert!(m.view().budgets.is_empty());
}

#[test]
fn a_new_version_keeps_a_draft_and_flags_what_has_gone() {
    let mut m = Maker::new("dicey", 1);
    m.name("Sable");
    m.spend_attributes();
    m.roll("coin");
    m.pick("trinket", &["iron_charm"]);

    // A later version of the game with no Iron charm
    let mut newer = m.game.clone();
    newer.system.version = "0.2.0".into();
    newer.definitions.retain(|d| d.name != "iron_charm");
    let view = draft::view(&newer, &m.draft).unwrap();
    assert_eq!(view.version, "0.2.0");
    let gone: Vec<_> = view
        .problems
        .iter()
        .map(|p| (p.step.as_str(), p.text.as_str()))
        .collect();
    assert_eq!(gone, [("trinket", "iron_charm is no longer in this game")]);
    assert_eq!(
        view.sheet
            .iter()
            .find(|r| r.label == "Trinket")
            .unwrap()
            .value,
        "none"
    );
    draft::finish(&newer, &m.draft).unwrap_err();
}

/// A game with a list of 500 options, of which the first few are chosen.
fn long_list() -> GameDefinition {
    let mut text = String::from(
        r#"system "long" {
  name    = "Long"
  version = "1"
}
entity_type "hero" {
  container "skills" {
    holds = skill
  }
}
entity_type "skill" {
  attribute "GROUP" {
    type = string
  }
}
panel "sheet" {
  kind = "attributes"
}
panel "known" {
  kind  = "entity_list"
  title = "Known"
  list "Skills" {
    items = subject.skills
  }
}
view "character_sheet" {
  subject_type = hero
  panels       = [sheet, known]
}
choice_process "c" {
  label   = "Make"
  creates = hero
  sheet   = character_sheet
  step "name" {
    kind      = "text"
    attribute = self.name
  }
  step "skills" {
    kind  = "choose"
    from  = skill
    to    = self.skills
    max   = 20
    filter_by = this.option.GROUP
  }
}
"#,
    );
    for i in 0..500 {
        text.push_str(&format!(
            "definition \"skill_{i}\" {{\n  type = skill\n  name = \"Skill {i}\"\n  description = \"Number {i}.\"\n  GROUP = \"Group {}\"\n}}\n",
            i % 10
        ));
    }
    charming_rpg_dsl::load_sources(&[("long.charmrpg", &text)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()))
}

#[test]
fn a_list_of_hundreds_stays_usable() {
    let game = long_list();
    let mut draft = draft::new_draft(&game, 1).unwrap();
    let chosen: Vec<String> = (0..20).map(|i| format!("skill_{i}")).collect();
    let request = Request::Picked { chosen };
    draft::choose(&game, &mut draft, "skills", &request).unwrap();

    let page = draft::options(&game, &draft, "skills", None, None, 1).unwrap();
    assert_eq!((page.total, page.pages, page.options.len()), (500, 21, 24));
    let filtered = draft::options(&game, &draft, "skills", Some("Group 3"), None, 1).unwrap();
    assert_eq!(filtered.total, 50);
    let found = draft::options(&game, &draft, "skills", None, Some("skill 499"), 1).unwrap();
    assert_eq!(found.options[0].id, "skill_499");
    let view = draft::view(&game, &draft).unwrap();
    assert_eq!(view.steps[1].groups.len(), 10);

    let started = std::time::Instant::now();
    for _ in 0..24 {
        draft::preview(&game, &draft, "skills", &request).unwrap();
    }
    println!("24 previews of 500 options took {:?}", started.elapsed());
}

#[test]
fn choice_processes_are_checked() {
    let game = |creation: &str| {
        let text = format!(
            r#"system "s" {{
  name    = "S"
  version = "1"
}}
entity_type "hero" {{
  attribute "A" {{
    type    = number
    default = 0
    short   = "A."
  }}
  slot "held" {{
    holds = thing
  }}
}}
entity_type "thing" {{}}
entity_type "other" {{}}
definition "stick" {{
  type        = thing
  name        = "Stick"
  description = "A stick."
}}
panel "sheet" {{
  kind = "attributes"
}}
panel "log" {{
  kind = "log"
}}
view "character_sheet" {{
  subject_type = hero
  panels       = [sheet]
}}
view "bad_sheet" {{
  subject_type = hero
  panels       = [log]
}}
{creation}"#
        );
        charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], false)
            .map(|_| ())
            .map_err(|f| f.render())
    };
    let name = r#"step "name" {
    kind      = "text"
    attribute = self.name
  }"#;
    let good = format!(
        r#"choice_process "c" {{
  label   = "Make"
  creates = hero
  sheet   = character_sheet
  {name}
}}"#
    );
    game(&good).unwrap();
    for (bad, expected) in [
        (good.replace(&name.to_string(), ""), "no step gives the character a name"),
        (good.replace("character_sheet", "bad_sheet"), "which a character being made cannot have"),
        (good.replace("creates = hero", "creates = nothing"), "unknown"),
        (
            good.replace(name, &format!("{name}\n  budget \"b\" {{\n    short = \"B.\"\n    total = 1\n  }}")),
            "nothing spends budget `b`",
        ),
        (
            good.replace(name, &format!("{name}\n  budget \"b\" {{\n    total = 1\n  }}")),
            "budget `b` needs `short` help",
        ),
        (
            good.replace(name, &format!("{name}\n  step \"x\" {{\n    kind = \"assign\"\n    min = 0\n    max = 1\n    option \"B\" {{}}\n  }}")),
            "has no attribute `B`",
        ),
        (
            good.replace(name, &format!("{name}\n  step \"x\" {{\n    kind = \"assign\"\n    min = 0\n    max = 1\n    cost = {{ nope = 1 }}\n    option \"A\" {{}}\n  }}")),
            "there is no budget `nope`",
        ),
        (
            good.replace(name, &format!("{name}\n  step \"x\" {{\n    kind = \"choose\"\n    from = other\n    to = self.held\n  }}")),
            "holds thing entities, not other",
        ),
        (
            good.replace(name, &format!("{name}\n  step \"x\" {{\n    kind = \"choose\"\n    from = thing\n    to = self.nowhere\n  }}")),
            "no slot or container `nowhere`",
        ),
        (
            good.replace(name, &format!("{name}\n  step \"x\" {{\n    kind = \"wizardry\"\n  }}")),
            "needs `kind`",
        ),
    ] {
        let rendered = game(&bad).unwrap_err();
        assert!(rendered.contains(expected), "{expected}:\n{rendered}");
    }
}

#[test]
fn a_draft_explains_its_values_and_which_step_set_them() {
    let mut m = shopping(&[], 12);
    m.pick("armour", &["padded_coat"]);
    let e = draft::explain(&m.game, &m.draft, "GUARD").unwrap();
    // 8, Finesse 4 and the coat's 1
    assert_eq!(e.value, "13");
    let Explained::Derived { formula, reads, .. } = &e.start else {
        panic!("{e:?}")
    };
    // The module has no sources, so a draft never gives the formula
    assert_eq!(*formula, None);
    let shown: Vec<String> = reads
        .iter()
        .map(|r| format!("{} {}", r.label.clone().unwrap(), r.value.clone().unwrap()))
        .collect();
    assert!(shown.contains(&"Finesse 4".to_string()), "{shown:?}");
    assert!(shown.contains(&"Guard 1".to_string()), "{shown:?}");

    let e = draft::explain(&m.game, &m.draft, "FINESSE").unwrap();
    let Explained::Stored { latest, .. } = &e.start else {
        panic!("{e:?}")
    };
    assert_eq!(latest.as_ref().unwrap().cause, "chosen at Attributes");
    let e = draft::explain(&m.game, &m.draft, "PURSE").unwrap();
    let Explained::Stored { latest, .. } = &e.start else {
        panic!("{e:?}")
    };
    assert!(
        latest.as_ref().unwrap().cause.starts_with("rolled at "),
        "{e:?}"
    );

    // The module's rules give the same
    let cut = draft::for_module(&m.game);
    assert_eq!(
        draft::explain(&cut, &m.draft, "GUARD").unwrap(),
        draft::explain(&m.game, &m.draft, "GUARD").unwrap()
    );
    assert!(draft::explain(&m.game, &m.draft, "NOTHING").is_err());
}
