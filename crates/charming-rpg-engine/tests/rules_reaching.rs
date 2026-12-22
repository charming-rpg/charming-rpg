//! What a change of rules reaches in characters already made: what each may
//! now take up, what it was never asked, and what it chose which the rules no
//! longer allow, in a small game written here (see Characters made before the
//! rules changed in docs/engine/characters.md). Nothing in a character
//! changes; taking it up is an edit under the new rules.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::Game;
use charming_rpg_engine::draft::{self, Draft, Request, reaching};
use charming_rpg_engine::edit::{self, Current};
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::world::Value;
use std::collections::BTreeMap;

/// The game as the table has it: three languages, two of which a hero knows.
const SYSTEM: &str = r#"
system "grove" {
  name    = "Grove"
  version = "1"
}
entity_type "place" {}
entity_type "hero" {
  attribute "RANK" {
    type    = number
    default = 0
  }
  container "languages" {
    holds = language
  }
  container "oaths" {
    holds = oath
  }
}
entity_type "language" {
  attribute "RARE" {
    type    = bool
    default = false
  }
}
entity_type "oath" {}
definition "common" {
  type = language
  name = "Common"
  description = "Common."
}
definition "elvish" {
  type = language
  name = "Elvish"
  description = "Elvish."
}
definition "dwarvish" {
  type = language
  name = "Dwarvish"
  description = "Dwarvish."
}
sheet "hero_sheet" {
  subject_type = hero
  page "main" {
    label = "Main"
  }
}
view "hero_view" {
  subject = viewer
  sheet   = hero_sheet
}
choice_process "making" {
  label   = "Make one"
  creates = hero
  sheet   = hero_view
  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.name
  }
  step "languages" {
    kind  = "choose"
    label = "Languages"
    short = "Choose two."
    from  = language
    to    = self.languages
    min   = 2
    max   = 2
  }
  finish {
    RANK = 1
  }
}
"#;

const SCENARIO: &str = r#"
scenario "grove_end" {
  name    = "Grove End"
  version = "1"
  system  = grove
  players = [fern]
}
entity "glade" {
  type = place
  name = "The glade"
}
entity "fern" {
  type     = hero
  name     = "Fern"
  location = glade
}
"#;

/// What the house rules add: Sylvan, a language.
const SYLVAN: &str = r#"
definition "sylvan" {
  type = language
  name = "Sylvan"
  description = "Sylvan."
}
"#;

fn load(system: &str, with_scenario: bool) -> GameDefinition {
    let mut sources = vec![("system.charmrpg", system)];
    if with_scenario {
        sources.push(("scenario.charmrpg", SCENARIO));
    }
    charming_rpg_dsl::load_sources(&sources, with_scenario)
        .unwrap_or_else(|f| panic!("{}", f.render()))
}

fn pick(game: &GameDefinition, d: &mut Draft, step: &str, chosen: &[&str]) {
    let chosen = chosen.iter().map(|c| c.to_string()).collect();
    draft::choose(game, d, step, &Request::Picked { chosen }).unwrap();
}

/// Fern, who knows Common and Elvish.
fn fern(game: &GameDefinition) -> Draft {
    let mut d = draft::new_draft(game, 1).unwrap();
    let name = Request::Text {
        text: "Fern".into(),
    };
    draft::choose(game, &mut d, "name", &name).unwrap();
    pick(game, &mut d, "languages", &["common", "elvish"]);
    d
}

fn lines(old: &GameDefinition, new: &GameDefinition, d: &Draft) -> Vec<String> {
    reaching(old, new, d).unwrap().lines("The house rules")
}

#[test]
fn rules_which_change_nothing_reach_no_one() {
    let game = load(SYSTEM, false);
    let d = fern(&game);
    assert!(reaching(&game, &game, &d).unwrap().is_empty());
    // Another option nobody chooses from, in another step's type, is no news
    let more = load(
        &format!(
            "{SYSTEM}definition \"vow\" {{\n  type = oath\n  name = \"Vow\"\n  description = \"A vow.\"\n}}\n"
        ),
        false,
    );
    assert!(reaching(&game, &more, &d).unwrap().is_empty());
}

#[test]
fn a_language_the_rules_add_is_offered_and_taking_it_gives_up_another() {
    let old = load(SYSTEM, false);
    let new = load(&format!("{SYSTEM}{SYLVAN}"), false);
    let d = fern(&old);
    assert_eq!(
        lines(&old, &new, &d),
        [
            "The house rules add Sylvan: you may choose it under Languages. \
          You have all 2 it allows, so taking it gives up another."
        ]
    );
    // A character made after has it offered, and nothing is news
    let mut later = draft::new_draft(&new, 2).unwrap();
    pick(&new, &mut later, "languages", &["common", "sylvan"]);
    assert!(reaching(&new, &new, &later).unwrap().is_empty());

    // The character keeps what it chose, until its player takes it up
    let finished = draft::finish(&old, &d).unwrap();
    let held: Vec<_> = finished
        .items
        .iter()
        .map(|i| i.definition.as_str())
        .collect();
    assert_eq!(held, ["common", "elvish"]);
    let now: Current = finished.into();

    // Taking it up: an edit under the new rules, held to the step's count
    let mut edit = edit::start(&new, &d, "fern", "Fern", None);
    let three = Request::Picked {
        chosen: vec!["common".into(), "elvish".into(), "sylvan".into()],
    };
    let refused = draft::choose(&new, &mut edit, "languages", &three);
    assert!(
        refused.is_err() || !draft::view(&new, &edit).unwrap().problems.is_empty(),
        "a third language past the step's count is a problem or refused"
    );
    let mut edit = edit::start(&new, &d, "fern", "Fern", None);
    pick(&new, &mut edit, "languages", &["common", "sylvan"]);
    let change = edit::change(&new, &edit, &now).unwrap();
    assert!(change.problems.is_empty(), "{:?}", change.problems);
    let added: Vec<_> = change
        .added
        .iter()
        .map(|i| i.item.definition.as_str())
        .collect();
    let removed: Vec<_> = change
        .removed
        .iter()
        .map(|i| i.item.definition.as_str())
        .collect();
    assert_eq!((added, removed), (["sylvan"].to_vec(), ["elvish"].to_vec()));
    // And once taken, it is no longer news
    assert!(
        reaching(&old, &new, &edit)
            .unwrap()
            .steps
            .iter()
            .all(|s| s.added.is_empty())
    );
}

#[test]
fn a_layer_which_gives_one_more_language_keeps_what_the_character_has() {
    let old = load(SYSTEM, false);
    let more = SYSTEM.replace("max   = 2", "max   = 3");
    let new = load(&format!("{more}{SYLVAN}"), false);
    let d = fern(&old);
    assert_eq!(
        lines(&old, &new, &d),
        [
            "The house rules add Sylvan: you may choose it under Languages. \
          It allows 3 now, so taking it gives up nothing."
        ]
    );
    let now: Current = draft::finish(&old, &d).unwrap().into();
    let mut edit = edit::start(&new, &d, "fern", "Fern", None);
    pick(
        &new,
        &mut edit,
        "languages",
        &["common", "elvish", "sylvan"],
    );
    let change = edit::change(&new, &edit, &now).unwrap();
    assert!(change.problems.is_empty(), "{:?}", change.problems);
    assert_eq!(change.added.len(), 1);
    assert!(change.removed.is_empty());
}

#[test]
fn a_count_which_falls_leaves_the_character_with_more_than_allowed_and_says_so() {
    let old = load(SYSTEM, false);
    let new = load(
        &SYSTEM.replace("min   = 2\n    max   = 2", "min   = 1\n    max   = 1"),
        false,
    );
    let d = fern(&old);
    let said = lines(&old, &new, &d);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].contains("change how many you may choose, from 2 to 1. You have 2 choices."));
    assert!(said[1].contains("Only 1 can be chosen now: take 1 off. You keep what you chose"));
    // Nothing was taken from the character
    let held = draft::finish(&old, &d).unwrap().items.len();
    assert_eq!(held, 2);
}

#[test]
fn a_choice_the_rules_no_longer_allow_is_kept_and_said() {
    let old = load(SYSTEM, false);
    let new = load(
        &SYSTEM.replace(
            "    max   = 2\n  }",
            "    max   = 2\n    where = this.option.name != \"Elvish\"\n  }",
        ),
        false,
    );
    let d = fern(&old);
    let said = lines(&old, &new, &d);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("Languages: Elvish cannot be chosen now. You keep what you chose"),
        "{said:?}"
    );
}

#[test]
fn a_step_the_rules_add_is_said_to_a_character_which_never_answered_it() {
    let old = load(SYSTEM, false);
    let with = SYSTEM.replace(
        "  finish {",
        "  step \"oath\" {\n    kind  = \"choose\"\n    label = \"Oath\"\n    from  = oath\n    to    = self.oaths\n    min   = 1\n    max   = 1\n  }\n  finish {",
    ) + "definition \"vow\" {\n  type = oath\n  name = \"Vow\"\n  description = \"A vow.\"\n}\n";
    let new = load(&with, false);
    let d = fern(&old);
    let said = lines(&old, &new, &d);
    assert_eq!(
        said,
        [
            "The house rules add Vow: you may choose it under Oath.",
            "Oath: The house rules give you a new choice, which you have not made."
        ]
    );
    // It stops the character finishing again until answered, as any step does
    let mut edit = edit::start(&new, &d, "fern", "Fern", None);
    assert!(!draft::view(&new, &edit).unwrap().problems.is_empty());
    pick(&new, &mut edit, "oath", &["vow"]);
    assert!(draft::view(&new, &edit).unwrap().problems.is_empty());
}

/// A world: each seated character, as the GM's preview of new rules lists it,
/// and nothing changed by the preview.
#[test]
fn the_preview_lists_each_character_it_reaches() {
    let old = load(SYSTEM, true);
    let new = load(&format!("{SYSTEM}{SYLVAN}"), true);
    let mut game = Game::create_seeded(
        old.clone(),
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        1,
    )
    .unwrap();
    let seat = game.by_key("fern").unwrap();
    let d = fern(&old);
    let finished = draft::finish(&old, &d).unwrap();
    game.seat_library_character(
        seat,
        "GM",
        "lib-1",
        "Fern",
        &BTreeMap::<String, Value>::new(),
        &finished.items,
        Some(&d),
        None,
        &[],
        &[],
    )
    .unwrap();
    let report = game.check_layers(new.clone());
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert_eq!(report.characters.len(), 1);
    let fern_reached = &report.characters[0];
    assert_eq!(fern_reached.character, "fern");
    assert_eq!(fern_reached.name, "Fern");
    assert_eq!(fern_reached.steps, ["languages"]);
    assert!(fern_reached.lines[0].starts_with("The house rules add Sylvan"));
    // Changing keeps what the character chose, and says the same
    let done = game.change_layers(new.clone()).unwrap();
    assert_eq!(done.characters, report.characters);
    assert_eq!(game.seat_choices(seat).unwrap().made_from, d);
    // The player is told, as the world is now, set beside what it was made by
    let told = game.reach_of(seat, &old).unwrap().unwrap();
    assert_eq!(told.lines.len(), 1);
    assert_eq!(
        told.lines[0],
        fern_reached.lines[0].replace("The house rules", "The world's rules")
    );
    // A character made under the new rules has nothing to be told
    assert!(game.reach_of(seat, &new).unwrap().unwrap().lines.is_empty());
}

#[test]
fn an_option_the_rules_take_away_is_said_by_its_name_not_its_key() {
    let old = load(SYSTEM, false);
    let gone = r#"definition "elvish" {
  type = language
  name = "Elvish"
  description = "Elvish."
}
"#;
    assert!(SYSTEM.contains(gone));
    let new = load(&SYSTEM.replace(gone, ""), false);
    let d = fern(&old);
    let said = lines(&old, &new, &d);
    assert!(
        said.iter()
            .any(|l| l.contains("Elvish is no longer in this game")),
        "{said:?}"
    );
    assert!(said.iter().all(|l| !l.contains("elvish")), "{said:?}");
}
