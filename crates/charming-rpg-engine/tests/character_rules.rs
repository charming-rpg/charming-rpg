//! What a scenario requires and prefers of the character made for it (see
//! Characters fitting a scenario in docs/dsl/scenarios.md), with Tryout's
//! cellar and veterans, which ask things of their heroes (`web-tests/content`).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::path::PathBuf;

use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::draft::{self, Draft, Request};

fn game(scenario: &str) -> GameDefinition {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web-tests/content");
    let game = charming_rpg_dsl::load_game(
        &root.join("systems/tryout"),
        &root.join("scenarios").join(scenario),
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    // As the draft's own game, with nothing of the scenario's world in it
    draft::for_module(&game)
}

fn plain() -> GameDefinition {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web-tests/content");
    charming_rpg_dsl::load_system(&root.join("systems/tryout")).unwrap()
}

fn made(game: &GameDefinition) -> Draft {
    let mut d = draft::new_draft(game, 7).unwrap();
    let name = Request::Text {
        text: "Moth".into(),
    };
    draft::choose(game, &mut d, "name", &name).unwrap();
    d
}

fn wares(game: &GameDefinition, d: &Draft) -> Vec<draft::OptionView> {
    draft::options(game, d, "wares", None, None, 1)
        .unwrap()
        .options
}

fn pick(game: &GameDefinition, d: &mut Draft, ware: &[&str]) -> Result<(), draft::DraftError> {
    let chosen = ware.iter().map(|w| w.to_string()).collect();
    draft::choose(game, d, "wares", &Request::Picked { chosen }).map(|_| ())
}

#[test]
fn what_a_scenario_prefers_is_listed_first_and_marked_with_its_reason() {
    let game = game("tryout_cellar");
    let d = made(&game);
    let options = wares(&game, &d);
    let ids: Vec<&str> = options.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(ids, ["candle", "rope", "lamp"], "{ids:?}");
    assert_eq!(
        options[0].preferred.as_deref(),
        Some("The cellar is dark: this scenario suits a candle.")
    );
    assert!(options[1..].iter().all(|o| o.preferred.is_none()));
    // The scenario's patch reached the option the maker lists
    assert_eq!(
        options[2].short.as_deref(),
        Some("Light for the dark, but dim here.")
    );
    // The game alone lists them as its author did, and marks none
    let plain = plain();
    let d = made(&plain);
    let options = wares(&plain, &d);
    assert!(options.iter().all(|o| o.preferred.is_none()), "{options:?}");
    assert_eq!(options[0].id, "rope");
    assert_eq!(options[1].short.as_deref(), Some("Light for the dark."));
}

#[test]
fn what_a_scenario_requires_is_refused_with_its_reason_and_a_preference_is_not() {
    let game = game("tryout_cellar");
    let mut d = made(&game);
    let lamp = wares(&game, &d)
        .into_iter()
        .find(|o| o.id == "lamp")
        .unwrap();
    assert_eq!(
        lamp.unavailable.as_deref(),
        Some("The cellar's warden lets in nothing dear.")
    );
    let refused = pick(&game, &mut d, &["lamp"]).unwrap_err().to_string();
    assert!(refused.contains("nothing dear"), "{refused}");
    // A rope is allowed, though it is not what the scenario suits
    pick(&game, &mut d, &["rope"]).unwrap();
    let view = draft::view(&game, &d).unwrap();
    assert!(view.can_finish || !view.problems.iter().any(|p| p.text.contains("dear")));
    assert_eq!(
        view.steps
            .iter()
            .find(|s| s.id == "wares")
            .unwrap()
            .scenario,
        [
            "The cellar's warden lets in nothing dear.",
            "The cellar is dark: this scenario suits a candle."
        ]
    );
}

#[test]
fn a_character_against_a_preference_is_allowed_and_said() {
    let game = game("tryout_cellar");
    let mut d = made(&game);
    pick(&game, &mut d, &["candle"]).unwrap();
    assert!(draft::view(&game, &d).unwrap().against.is_empty());
    pick(&game, &mut d, &["rope"]).unwrap();
    let view = draft::view(&game, &d).unwrap();
    assert_eq!(
        view.against,
        [
            "Rope (Wares) is not what this scenario suits. The cellar is dark: this scenario suits a candle."
        ]
    );
    // It stops nothing: the preference is the scenario's advice
    assert!(view.problems.iter().all(|p| !p.text.contains("suits")));
}

#[test]
fn a_library_character_is_held_to_the_same_rules_and_told_what_does_not_fit() {
    let cellar = game("tryout_cellar");
    // Made by the game alone, taking a lamp, which the cellar would refuse
    let plain = plain();
    let mut d = made(&plain);
    pick(&plain, &mut d, &["lamp"]).unwrap();
    let fit = draft::fit_of_library(&cellar, "Moth", Some(&d));
    assert_eq!(
        fit.needs,
        ["Lamp (Wares): The cellar's warden lets in nothing dear."]
    );
    assert_eq!(
        fit.against,
        [
            "Lamp (Wares) is not what this scenario suits. The cellar is dark: this scenario suits a candle."
        ]
    );
    // A candle fits both
    let mut d = made(&plain);
    pick(&plain, &mut d, &["candle"]).unwrap();
    assert!(draft::fit_of_library(&cellar, "Moth", Some(&d)).is_empty());
    // A game whose scenario asks nothing says nothing
    assert!(draft::fit_of_library(&plain, "Moth", Some(&d)).is_empty());
    // A character whose choices are not kept cannot be told
    let fit = draft::fit_of_library(&cellar, "Moth", None);
    assert!(fit.needs.is_empty() && fit.against[0].contains("could not be checked"));
}

#[test]
fn a_starting_level_is_asked_of_the_draft_and_a_level_added_meets_it() {
    let game = game("tryout_veterans");
    let d = made(&game);
    let view = draft::view(&game, &d).unwrap();
    let problem = view.problems.iter().find(|p| p.level).unwrap();
    assert!(
        problem
            .text
            .contains("start at level 2, and this one is at level 1: add 1 level"),
        "{}",
        problem.text
    );
    assert!(!view.can_finish);
    let fit = draft::fit(&game, &d).unwrap();
    assert_eq!(fit.needs.len(), 1);
    // The game alone asks for no level
    let plain = plain();
    let d = made(&plain);
    assert!(
        draft::view(&plain, &d)
            .unwrap()
            .problems
            .iter()
            .all(|p| !p.level)
    );
}
