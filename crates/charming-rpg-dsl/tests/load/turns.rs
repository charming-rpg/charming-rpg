//! Seats, turns and encounters.

use super::*;

#[test]
fn a_scenario_names_its_seats() {
    assert_eq!(errors("player = hero", "players = [hero]"), "");
    let text = BASE.replace("player = hero", "players = [hero, friend]")
        + "entity \"friend\" {\n  type     = being\n  location = home\n  STR      = 2\n}\n";
    let game = load_sources(&[("test.charmrpg", &text)], true).unwrap();
    assert_eq!(game.scenario.seats(), ["hero", "friend"]);
    assert_eq!(game.scenario.player, "hero");
}

#[test]
fn one_seat_needs_no_list() {
    let game = load_sources(&[("test.charmrpg", BASE)], true).unwrap();
    assert_eq!(game.scenario.seats(), ["hero"]);
}

#[test]
fn a_design_loads_with_its_party_still_to_come() {
    // A design just made names no seat: its forms load it all the same,
    // with none, while checking it still asks for one
    let text = BASE.replace("player = hero", "");
    assert!(load_sources(&[("test.charmrpg", &text)], true).is_err());
    let game = charming_rpg_dsl::load_design_sources(&[("test.charmrpg", &text)]).unwrap();
    assert!(game.scenario.seats().is_empty());
    // Anything else wrong is still wrong
    let wrong = BASE
        .replace("player = hero", "")
        .replace("STR      = 2", "STR      = \"two\"");
    assert!(charming_rpg_dsl::load_design_sources(&[("test.charmrpg", &wrong)]).is_err());
}

#[test]
fn seats_are_checked() {
    assert!(errors("player = hero", "").contains("needs `player` or `players`"));
    // In words first, as a design just made has it, with how to give it
    let none = errors("player = hero", "");
    assert!(none.contains("has no characters to play yet"), "{none}");
    assert!(none.contains("e.g. `players = [hero]`"), "{none}");
    assert!(errors("player = hero", "player = hero\n  players = [hero]").contains("both `player`"));
    assert!(errors("player = hero", "players = hero").contains("must be a list"));
    assert!(errors("player = hero", "players = []").contains("at least one"));
    assert!(errors("player = hero", "players = [hero, hero]").contains("twice"));
    assert!(errors("player = hero", "players = [nobody]").contains("nobody"));
}

#[test]
fn turns_are_checked() {
    let turns = |block: &str| {
        let text = BASE.replace(
            "system \"s\" {",
            &format!("system \"s\" {{\n  turns {{\n{block}\n  }}"),
        );
        match load_sources(&[("test.charmrpg", &text)], true) {
            Ok(_) => String::new(),
            Err(f) => f.render(),
        }
    };
    let roll = "roll \"i\" {\n dice = \"1d20\"\n}";
    assert_eq!(
        turns(&format!("mode = \"always\"\nfrom = being\n{roll}")),
        ""
    );
    assert!(turns(&format!("mode = \"never\"\nfrom = being\n{roll}")).contains("`mode` must"));
    assert!(turns(&format!("mode = \"always\"\n{roll}")).contains("needs `from`"));
    assert!(turns("mode = \"always\"\nfrom = being").contains("one `roll`"));
    assert!(
        turns(&format!(
            "mode = \"always\"\nfrom = being\nfills = self.NOPE\n{roll}"
        ))
        .contains("NOPE")
    );
    assert_eq!(
        turns(&format!(
            "mode = \"always\"\nfrom = being\nrolled = \"each_round\"\n{roll}"
        )),
        ""
    );
    assert!(
        turns(&format!(
            "mode = \"always\"\nfrom = being\nrolled = \"daily\"\n{roll}"
        ))
        .contains("`rolled` must be \"once\" or \"each_round\"")
    );
}

#[test]
fn joining_and_leaving_are_checked() {
    let check = |effect: &str| {
        let text = BASE
            .replace(
                "system \"s\" {",
                "system \"s\" {\n  turns {\n    mode = \"encounter\"\n    from = being\n    roll \"i\" {\n      dice = \"1d20\"\n    }\n  }",
            )
            .replace(
                "effect \"change\" {\n    attribute = self.LIF\n    by        = -1\n  }",
                effect,
            );
        match load_sources(&[("test.charmrpg", &text)], true) {
            Ok(_) => String::new(),
            Err(f) => f.render(),
        }
    };
    assert_eq!(
        check("effect \"join_encounter\" {\n    entity = self\n  }"),
        ""
    );
    assert_eq!(
        check("effect \"leave_encounter\" {\n    entity = self\n  }"),
        ""
    );
    assert_eq!(
        check("effect \"start_encounter\" {\n    with = [self]\n  }"),
        ""
    );
    assert!(check("effect \"join_encounter\" {}").contains("entity"));
    let place = check("effect \"join_encounter\" {\n    entity = entity.home\n  }");
    assert!(place.contains("needs a being"), "{place}");
    let with = check("effect \"start_encounter\" {\n    with = 3\n  }");
    assert!(with.contains("`with` must be a list of entities"), "{with}");
}

#[test]
fn an_encounter_needs_turns() {
    let text = BASE.replace(
        "effect \"change\" {\n    attribute = self.LIF\n    by        = -1\n  }",
        "effect \"start_encounter\" {}",
    );
    let Err(failed) = load_sources(&[("test.charmrpg", &text)], true) else {
        panic!("it loaded");
    };
    assert!(failed.render().contains("no turns"), "{}", failed.render());
}
