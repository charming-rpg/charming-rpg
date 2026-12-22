//! A companion type, which goes with whoever commands it, and a step which
//! makes one, with a roll for its value (see Companions in
//! docs/dsl/choice-processes.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;
use charming_rpg_dsl::model::StepKind;

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "hero" {}
entity_type "mate" {
  companion    = true
  commanded_by = self.BOSS
  attribute "BOSS" {
    type    = hero
    default = null
  }
  attribute "PLUCK" {
    type    = number
    default = 0
  }
  attribute "TAG" {
    type    = string
    default = ""
  }
}
entity_type "pup" {
  extends = mate
}
definition "terrier" {
  type        = mate
  name        = "Terrier"
  description = "Bites ankles."
}
panel "sheet" {
  kind  = "attributes"
  title = "Sheet"
}
view "hero_view" {
  subject = viewer
  panels  = [sheet]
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
  step "mate" {
    kind      = "choose"
    label     = "Mate"
    from      = mate
    companion = true
  }
  step "pluck" {
    kind      = "roll"
    label     = "Pluck"
    on        = "mate"
    dice      = "1d6"
    attribute = self.PLUCK
  }
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
}
entity "home" {
  type = place
}
entity "hero" {
  type     = hero
  location = home
}
"#;

fn errors(replace: &str, with: &str) -> String {
    assert!(GAME.contains(replace), "{replace}");
    let game = GAME.replace(replace, with);
    load_sources(&[("s/game.charmrpg", game.as_str())], true)
        .err()
        .map(|f| f.render())
        .unwrap_or_default()
}

#[test]
fn a_companion_step_and_a_roll_for_it_load() {
    let game = load_sources(&[("s/game.charmrpg", GAME)], true)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let process = game.choice_process.as_ref().unwrap();
    let StepKind::Choose(mate) = &process.steps[1].kind else {
        panic!("choose");
    };
    assert!(mate.makes_companions());
    // It puts nothing anywhere, learns nothing and readies nothing
    assert!(!mate.learns() && !mate.readies() && !mate.advances() && !mate.forgets());
    let StepKind::Roll(pluck) = &process.steps[2].kind else {
        panic!("roll");
    };
    assert_eq!(pluck.on.as_deref(), Some("mate"));
    // The type, and what extends it, go with whoever commands them
    assert!(game.is_companion("mate") && game.is_companion("pup"));
    assert!(!game.is_companion("hero"));
    assert_eq!(game.companion_attribute("pup"), Some("BOSS"));
}

#[test]
fn a_companion_is_a_type_which_says_so() {
    let e = errors(
        "    from      = mate\n    companion = true",
        "    from      = hero\n    companion = true",
    );
    assert!(e.contains("`hero` is not a `companion` type"), "{e}");
}

#[test]
fn a_companion_names_its_commander_in_an_attribute_of_its_own() {
    let e = errors(
        "  commanded_by = self.BOSS",
        "  commanded_by = self.BOSS.BOSS",
    );
    assert!(
        e.contains("so its `commanded_by` must be an attribute of its own"),
        "{e}"
    );
    let e = errors(
        "    type    = hero\n    default = null\n  }\n  attribute \"PLUCK\"",
        "    type    = string\n    default = \"\"\n  }\n  attribute \"PLUCK\"",
    );
    assert!(e.contains("must be an attribute of type `hero`"), "{e}");
}

#[test]
fn a_companion_step_puts_and_learns_nothing() {
    for (key, line) in [
        ("to", "to        = self.pack"),
        ("ready", "ready     = true"),
        ("source", "source    = self.name"),
    ] {
        let e = errors(
            "    from      = mate\n    companion = true",
            &format!("    from      = mate\n    companion = true\n    {line}"),
        );
        assert!(e.contains(&format!("so it has no `{key}`")), "{key}: {e}");
    }
    // A step which is not a choice has none
    let e = errors(
        "    attribute = self.name\n  }",
        "    attribute = self.name\n    companion = true\n  }",
    );
    assert!(
        e.contains("`companion` says whether a `choose` step makes companions"),
        "{e}"
    );
}

#[test]
fn a_roll_on_a_companion_names_its_step_and_a_value_of_it() {
    let e = errors("    on        = \"mate\"", "    on        = \"name\"");
    assert!(e.contains("which is no `companion` step before it"), "{e}");
    let e = errors("    on        = \"mate\"", "    on        = \"later\"");
    assert!(e.contains("which is no `companion` step before it"), "{e}");
    let e = errors("    attribute = self.PLUCK", "    attribute = self.NOPE");
    assert!(e.contains("`mate` has no attribute `NOPE`"), "{e}");
    let e = errors("    attribute = self.PLUCK", "    attribute = self.TAG");
    assert!(
        e.contains("`TAG` of a mate is text, so this step cannot set it"),
        "{e}"
    );
    // It rolls once, so for one companion
    let e = errors(
        "    from      = mate\n    companion = true",
        "    from      = mate\n    companion = true\n    max       = 2",
    );
    assert!(e.contains("which may make more than one"), "{e}");
    let e = errors(
        "    attribute = self.PLUCK",
        "    attribute = self.PLUCK\n    times     = 2",
    );
    assert!(e.contains("so it rolls once"), "{e}");
}

#[test]
fn only_a_roll_step_has_on() {
    let e = errors(
        "    from      = mate\n    companion = true",
        "    from      = mate\n    companion = true\n    on        = \"mate\"",
    );
    assert!(
        e.contains("`on` is the companion step whose companion"),
        "{e}"
    );
}
