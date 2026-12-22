//! What a scenario says of itself, and the files it is in.

use super::*;

#[test]
fn loads_uugh_and_morning_bonk() {
    let game = match load_game(&content("systems/uugh"), &content("scenarios/morning_bonk")) {
        Ok(g) => g,
        Err(f) => panic!("{}", f.render()),
    };
    assert_eq!(game.system.name, "Uugh!");
    assert_eq!(game.system.version, "0.1.0");
    assert_eq!(game.scenario.version, "0.1.0");
    assert_eq!(game.scenario.player, "uugh");
    assert_eq!(game.actions.len(), 10);
    let branch = game.entities.iter().find(|e| e.key == "branch").unwrap();
    assert_eq!(branch.entity_type, "item");
    assert_eq!(branch.location.as_deref(), Some("cave"));
    let hit = game.action("hit").unwrap();
    assert_eq!(hit.actor, "character");
    // "Already bonked" comes from the `bonk` procedure (see procedures.charmrpg).
    assert_eq!(hit.requires.len(), 2);
    assert_eq!(game.functions.len(), 7);
    assert_eq!(game.procedures.len(), 5);
}

#[test]
fn a_scenario_need_not_say_its_version() {
    // BASE's scenario has none.
    let game = load_sources(&[("s.charmrpg", BASE)], true).unwrap();
    assert_eq!(game.scenario.version, "");
}

#[test]
fn a_scenario_says_the_least_version_of_the_system_it_needs() {
    let needs = |least: &str| format!("  system = s\n  min_system_version = \"{least}\"\n");
    let with = |system: &str, least: &str| {
        let text = BASE
            .replace(
                "  version = \"1\"\n",
                &format!("  version = \"{system}\"\n"),
            )
            .replace("  system = s\n", &needs(least));
        match load_sources(&[("test.charmrpg", &text)], true) {
            Ok(game) => {
                assert_eq!(
                    game.scenario.min_system_version.unwrap().version,
                    least,
                    "stored"
                );
                String::new()
            }
            Err(f) => f.render(),
        }
    };
    assert_eq!(with("1.0.0", "1.0.0"), "");
    assert_eq!(with("1.2.0", "1.0.0"), "");
    assert_eq!(with("2.0.0", "1.4.1"), "", "a minimum, with no upper bound");
    assert_eq!(with("0.10.0", "0.9.0"), "", "compared as numbers, not text");

    let out = with("1.2.0", "1.10.0");
    assert!(
        out.contains("scenario `sc` needs game system `s` 1.10.0 or later, and this is 1.2.0"),
        "{out}"
    );
    assert!(
        out.contains("test.charmrpg:39:24:"),
        "points at the line: {out}"
    );
    assert!(out.contains("change `min_system_version`"), "{out}");
    // A caret keeps below the next version which may break it.
    assert_eq!(with("1.9.0", "^1.4.0"), "");
    let out = with("2.0.0", "^1.4.0");
    assert!(
        out.contains("needs game system `s` 1.4.0 or later, before 2.0.0, and this is 2.0.0"),
        "{out}"
    );
    let out = with("0.3.0", "^0.2.0");
    assert!(out.contains("0.2.0 or later, before 0.3.0"), "{out}");
    // A pre-release comes before its release.
    let out = with("1.0.0-beta", "1.0.0");
    assert!(out.contains("and this is 1.0.0-beta"), "{out}");

    let out = with("1", "1.0.0");
    assert!(
        out.contains("the game system's version `1` is not in semver, so they cannot be compared"),
        "{out}"
    );
    let out = with("", "1.0.0");
    assert!(
        out.contains("but the game system gives no version"),
        "{out}"
    );

    let out = errors("  system = s\n", &needs("one point oh"));
    assert!(
        out.contains("`one point oh` is not a version in semver"),
        "{out}"
    );
    assert!(out.contains("major.minor.patch"), "{out}");
    for other in ["~1.0.0", ">= 1.0.0", "1.0"] {
        let out = errors("  system = s\n", &needs(other));
        assert!(out.contains("is not a version in semver"), "{other}: {out}");
    }
}

#[test]
fn stored_scenarios_need_no_least_system_version() {
    let game = load_sources(&[("s.charmrpg", BASE)], true).unwrap();
    assert_eq!(game.scenario.min_system_version, None);
    let mut stored = serde_json::to_value(&game.scenario).unwrap();
    stored.as_object_mut().unwrap().remove("min_system_version");
    let read: charming_rpg_dsl::model::ScenarioDef = serde_json::from_value(stored).unwrap();
    assert_eq!(read, game.scenario);
}

#[test]
fn a_scenario_says_what_it_holds_in_content_notes() {
    // See Content notes in docs/dsl/scenarios.md
    let with = |notes: &str| format!("  system = s\n  content_notes = {notes}\n");
    let text = BASE.replace(
        "  system = s\n",
        &with(r#"["horror", " spiders ", "harm to children"]"#),
    );
    let game = load_sources(&[("test.charmrpg", &text)], true).unwrap();
    assert_eq!(
        game.scenario.content_notes,
        ["horror", "spiders", "harm to children"],
        "kept in order, trimmed"
    );
    // None said, none kept, and nothing more stored than before
    let bare = load_sources(&[("test.charmrpg", BASE)], true).unwrap();
    assert!(bare.scenario.content_notes.is_empty());
    let stored = serde_json::to_value(&bare.scenario).unwrap();
    assert!(stored.get("content_notes").is_none(), "{stored}");

    let out = errors("  system = s\n", &with(r#""horror""#));
    assert!(
        out.contains("`content_notes` must be a list of text in quotes"),
        "{out}"
    );
    let out = errors("  system = s\n", &with("[horror]"));
    assert!(out.contains("each content note is text in quotes"), "{out}");
    let out = errors("  system = s\n", &with(r#"["horror", "  "]"#));
    assert!(out.contains("a content note is empty"), "{out}");
    let out = errors("  system = s\n", &with(r#"["Spiders", "spiders"]"#));
    assert!(
        out.contains("content note \"spiders\" is said twice"),
        "{out}"
    );
    let long = "a".repeat(61);
    let out = errors("  system = s\n", &with(&format!(r#"["{long}"]"#)));
    assert!(out.contains("at most 60 characters"), "{out}");
    // Every error, not only the first
    let out = errors("  system = s\n", &with(r#"["", 3]"#));
    assert!(
        out.contains("is empty") && out.contains("text in quotes"),
        "{out}"
    );
}

#[test]
fn a_scenario_says_the_least_age_it_suits() {
    // See Content notes in docs/dsl/scenarios.md
    let with = |age: &str| format!("  system = s\n  min_age = {age}\n");
    let text = BASE.replace("  system = s\n", &with("16"));
    let game = load_sources(&[("test.charmrpg", &text)], true).unwrap();
    assert_eq!(game.scenario.min_age, Some(16));
    // None said, none kept, and nothing more stored than before
    let bare = load_sources(&[("test.charmrpg", BASE)], true).unwrap();
    assert_eq!(bare.scenario.min_age, None);
    let stored = serde_json::to_value(&bare.scenario).unwrap();
    assert!(stored.get("min_age").is_none(), "{stored}");
    for wrong in ["0", "100", "16.5", "\"16\"", "-3"] {
        let out = errors("  system = s\n", &with(wrong));
        assert!(
            out.contains("`min_age` is a whole number from 1 to 99"),
            "{wrong}: {out}"
        );
    }
    assert_eq!(
        charming_rpg_dsl::scenario_min_age_in("scenario \"a\" {\n  min_age = 18\n}\n"),
        Some(18)
    );
    assert_eq!(
        charming_rpg_dsl::scenario_min_age_in("scenario \"a\" {\n  min_age = 200\n}\n"),
        None
    );
    assert_eq!(
        charming_rpg_dsl::scenario_min_age_in("scenario \"a\" {\n}\n"),
        None
    );
}

#[test]
fn a_second_scenario_block_says_where_it_is() {
    // The error points at the second one, so the author knows which to drop.
    let out = errors(
        "scenario \"sc\" {",
        "scenario \"other\" {\n  name   = \"Other\"\n  system = s\n  player = hero\n}\nscenario \"sc\" {",
    );
    assert!(
        out.contains("more than one `scenario` block found"),
        "{out}"
    );
    assert!(out.contains("test.charmrpg:"), "says where: {out}");
}

#[test]
fn no_scenario_block_says_what_is_needed() {
    let out = errors(
        "scenario \"sc\" {\n  name   = \"Sc\"\n  system = s\n  player = hero\n}",
        "",
    );
    assert!(out.contains("no `scenario` block found"), "{out}");
    assert!(
        out.contains("scenario.charmrpg"),
        "says what to write: {out}"
    );
}

/// A file is DSL whatever the case of its extension, so `Rules.CHARMRPG` is
/// loaded, not passed over without a word.
#[test]
fn a_file_ending_in_upper_case_hcl_is_loaded() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("upper_case_hcl");
    let system = dir.join("system");
    std::fs::create_dir_all(&system).unwrap();
    for entry in std::fs::read_dir(content("systems/uugh")).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            // Each of Uugh's files, with its extension in upper case
            let name = name
                .strip_suffix(".charmrpg")
                .map_or(name.clone(), |n| format!("{n}.CHARMRPG"));
            std::fs::copy(&path, system.join(name)).unwrap();
        }
    }
    // Its texts, as they are
    std::fs::create_dir_all(system.join("text")).unwrap();
    for entry in std::fs::read_dir(content("systems/uugh/text")).unwrap() {
        let path = entry.unwrap().path();
        std::fs::copy(&path, system.join("text").join(path.file_name().unwrap())).unwrap();
    }
    let game = load_game(&system, &content("scenarios/morning_bonk"))
        .unwrap_or_else(|f| panic!("{}", f.render()));
    assert_eq!(game.system.name, "Uugh!");
    assert_eq!(game.actions.len(), 10);
}

/// A scenario built from another with `extends` has the other's blocks,
/// with its own added, and its own replacing one of the same kind and name
/// (see A scenario built from another in MVP36.md).
#[test]
fn a_scenario_is_built_from_another_beside_it() {
    let root = std::env::temp_dir().join(format!("charming-extends-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (system, base, built) = (
        root.join("systems/s"),
        root.join("scenarios/base"),
        root.join("scenarios/built"),
    );
    for d in [&system, &base, &built] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(
        system.join("system.charmrpg"),
        "system \"s\" {\n  name    = \"S\"\n  version = \"1\"\n}\nentity_type \"place\" {}\nentity_type \"being\" {\n  attribute \"STR\" {\n    type    = number\n    default = 1\n  }\n}\n",
    )
    .unwrap();
    std::fs::write(
        base.join("scenario.charmrpg"),
        "scenario \"base\" {\n  name   = \"Base\"\n  system = s\n  player = hero\n}\nentity \"home\" {\n  type = place\n}\nentity \"hero\" {\n  type     = being\n  location = home\n  STR      = 2\n}\n",
    )
    .unwrap();
    std::fs::write(
        built.join("scenario.charmrpg"),
        "scenario \"built\" {\n  extends = \"base\"\n  name    = \"Built\"\n  system  = s\n  player  = hero\n}\nentity \"hero\" {\n  type     = being\n  location = home\n  STR      = 5\n}\nentity \"friend\" {\n  type     = being\n  location = home\n}\n",
    )
    .unwrap();
    let game =
        charming_rpg_dsl::load_game(&system, &built).unwrap_or_else(|f| panic!("{}", f.render()));
    assert_eq!(game.scenario.id, "built");
    let keys: Vec<&str> = game.entities.iter().map(|e| e.key.as_str()).collect();
    assert!(
        keys.contains(&"home") && keys.contains(&"friend"),
        "{keys:?}"
    );
    let hero: Vec<_> = game.entities.iter().filter(|e| e.key == "hero").collect();
    assert_eq!(hero.len(), 1);
    assert!(hero[0].values.iter().any(|(n, v)| n == "STR" && matches!(v.kind, charming_rpg_dsl::expr::ExprKind::Number(n) if n == charming_rpg_dsl::decimal::Decimal::from_int(5).unwrap())));

    std::fs::write(
        built.join("scenario.charmrpg"),
        "scenario \"built\" {\n  extends = \"nowhere\"\n  name    = \"Built\"\n  system  = s\n  player  = hero\n}\n",
    )
    .unwrap();
    let out = charming_rpg_dsl::load_game(&system, &built)
        .err()
        .unwrap()
        .render();
    assert!(
        out.contains(
            "scenario `built` extends `nowhere`, which is no scenario in a folder beside it"
        ),
        "{out}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_scenarios_content_notes_are_read_without_loading_it() {
    let text = r#"
scenario "cellar" {
  name          = "The Cellar"
  system        = quiet
  content_notes = ["spiders", "the dark", 3]
}
"#;
    assert_eq!(
        charming_rpg_dsl::scenario_content_notes_in(text),
        Some(vec!["spiders".to_string(), "the dark".to_string()])
    );
    assert_eq!(
        charming_rpg_dsl::scenario_content_notes_in("scenario \"a\" {\n}\n"),
        None
    );
    assert_eq!(
        charming_rpg_dsl::scenario_content_notes_in("not hcl {{"),
        None
    );
}

#[test]
fn a_game_system_says_what_it_is_for() {
    let kind = |said: &str| {
        let text = BASE.replace(
            "  version = \"1\"\n}",
            &format!("  version = \"1\"\n{said}}}"),
        );
        load_sources(&[("test.charmrpg", &text)], true).map(|g| g.system.kind)
    };
    use charming_rpg_dsl::model::SystemKind;
    // A game when it says nothing
    assert_eq!(kind("").unwrap(), SystemKind::Game);
    assert_eq!(kind("  kind = \"game\"\n").unwrap(), SystemKind::Game);
    assert_eq!(kind("  kind = \"example\"\n").unwrap(), SystemKind::Example);
    assert_eq!(kind("  kind = \"test\"\n").unwrap(), SystemKind::Test);
    let e = kind("  kind = \"toy\"\n").unwrap_err().render();
    assert!(
        e.contains("`kind` must be \"game\", \"example\" or \"test\", not \"toy\""),
        "{e}"
    );
}
