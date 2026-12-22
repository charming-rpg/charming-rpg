//! Load errors for changing rolls and reactions (see Rolls in docs/engine/rolls.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

const BASE: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "REACTIONS" {
    type    = number
    default = 1
  }
  attribute "MOOD" {
    type    = string
    default = ""
  }
}
entity_type "place" {}
event "tick" {}
scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
}
entity "home" {
  type = place
}
entity "hero" {
  type     = being
  location = home
}
"#;

fn errors(extra: &str) -> String {
    let text = format!("{BASE}{extra}");
    match load_sources(&[("test.charmrpg", &text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

/// A reaction with `on`, `costs` and an effect.
fn reaction(on: &str, costs: &str, effect: &str) -> String {
    errors(&format!(
        "reaction \"r\" {{\n  actor = being\n  on    = {on}\n  costs {{\n    {costs}\n  }}\n  label = \"R?\"\n{effect}\n}}\n"
    ))
}

const ADD: &str = "  effect \"add_to_roll\" {\n    roll = trigger.roll\n    add  = -10\n  }";

#[test]
fn a_reaction_is_valid() {
    assert_eq!(reaction("engine.roll_made", "REACTIONS = 1", ADD), "");
    assert_eq!(
        errors(
            "rule \"r\" {\n  on = engine.roll_resolved\n  effect \"reroll\" {\n    roll = trigger.roll\n    dice = each.face > 90 && length(each.rerolls) == 0\n    keep = \"higher\"\n  }\n  effect \"replace_roll\" {\n    roll  = trigger.roll\n    value = trigger.roll.total + 1\n  }\n}\n"
        ),
        ""
    );
}

#[test]
fn the_start_of_a_chapter_is_not_a_roll() {
    let out = errors(
        "rule \"r\" {\n  on = engine.chapter_started\n  effect \"reroll\" {\n    roll = trigger.roll\n    keep = \"new\"\n  }\n}\n",
    );
    assert!(
        out.contains("a roll can only be changed while it is being made"),
        "{out}"
    );
    let out = reaction("engine.chapter_started", "REACTIONS = 1", ADD);
    assert!(
        out.contains("a reaction cannot be triggered by `engine.chapter_started` yet"),
        "{out}"
    );
}

/// A reaction may be on an event the game declares, as a fifth edition game's Hellish
/// Rebuke answers the damage taken, but it is no roll's moment, so it cannot
/// change a roll.
#[test]
fn a_reaction_on_the_games_own_event_changes_no_roll() {
    let set = "  effect \"set\" {\n    attribute = self.MOOD\n    value     = \"cross\"\n  }";
    assert_eq!(reaction("tick", "REACTIONS = 1", set), "");
    let out = reaction("tick", "REACTIONS = 1", ADD);
    assert!(
        out.contains("a roll can only be changed while it is being made"),
        "{out}"
    );
}

#[test]
fn engine_events_are_known() {
    let out = reaction("engine.roll_mad", "REACTIONS = 1", ADD);
    assert!(
        out.contains("unknown engine event `engine.roll_mad`"),
        "{out}"
    );
    assert!(out.contains("did you mean `engine.roll_made`?"), "{out}");
}

#[test]
fn costs_are_number_attributes_of_the_actor() {
    let out = reaction("engine.roll_made", "MOOD = 1", ADD);
    assert!(
        out.contains("cost `MOOD` must be a number attribute of being"),
        "{out}"
    );
    let out = reaction("engine.roll_made", "REACTION = 1", ADD);
    assert!(
        out.contains("cost `REACTION` is not a stored attribute of being"),
        "{out}"
    );
    assert!(out.contains("did you mean `REACTIONS`?"), "{out}");
}

#[test]
fn only_the_roll_being_made_can_be_changed() {
    let out = reaction(
        "engine.roll_made",
        "REACTIONS = 1",
        "  effect \"add_to_roll\" {\n    roll = self\n    add  = 1\n  }",
    );
    assert!(out.contains("`roll` must be `trigger.roll`"), "{out}");
    let out = errors(
        "rule \"r\" {\n  on = tick\n  effect \"add_to_roll\" {\n    roll = trigger.roll\n    add  = 1\n  }\n}\n",
    );
    assert!(
        out.contains("a roll can only be changed while it is being made"),
        "{out}"
    );
}

/// A number in quotes is text, and text added to a roll is dice: `add = "1"`
/// halted the tick the first time it was rolled, so `charming-rpg check` refuses
/// it where it is written, in a roll modifier and in `add_to_roll`, and says
/// to write the number without quotes.
#[test]
fn a_quoted_number_is_not_added_to_a_roll() {
    let out = reaction(
        "engine.roll_made",
        "REACTIONS = 1",
        "  effect \"add_to_roll\" {\n    roll = trigger.roll\n    add  = \"1\"\n  }",
    );
    assert!(
        out.contains("`add` is \"1\", which is not dice notation"),
        "{out}"
    );
    assert!(
        out.contains("write a number without quotes, e.g. `1`"),
        "{out}"
    );
    assert!(out.contains("test.charmrpg:"), "{out}");
    let out = errors(
        "roll_tag \"hit\" {}\nstatus \"bonded\" {\n  applies_to = being\n  label = \"B\"\n  roll_modifier {\n    rolls = [hit]\n    add   = \"1\"\n  }\n}\n",
    );
    assert!(out.contains("which is not dice notation"), "{out}");
    // A number, and dice in quotes, are fine
    let out = errors(
        "roll_tag \"hit\" {}\nstatus \"bonded\" {\n  applies_to = being\n  label = \"B\"\n  roll_modifier {\n    rolls = [hit]\n    add   = 1\n  }\n  roll_modifier {\n    rolls = [hit]\n    add   = \"1d4\"\n  }\n}\n",
    );
    assert_eq!(out, "");
}

#[test]
fn a_reroll_keeps_new_higher_or_lower() {
    let out = errors(
        "rule \"r\" {\n  on = engine.roll_made\n  effect \"reroll\" {\n    roll = trigger.roll\n    keep = \"choice\"\n  }\n}\n",
    );
    assert!(
        out.contains("`keep` must be \"new\", \"higher\" or \"lower\""),
        "{out}"
    );
}

/// `engine.roll_settled` hears a roll's final outcome, which a rule or a
/// reaction on it can read but not change (see The roll's moment in
/// docs/engine/rolls.md).
#[test]
fn a_settled_roll_is_read_and_not_changed() {
    let read = "rule \"r\" {\n  applies_to = being\n  on         = engine.roll_settled\n  when       = trigger.roll.succeeded == false\n  effect \"set\" {\n    attribute = self.MOOD\n    value     = \"glum\"\n  }\n}\n";
    assert_eq!(errors(read), "");
    let out = errors(
        "rule \"r\" {\n  on = engine.roll_settled\n  effect \"add_to_roll\" {\n    roll = trigger.roll\n    add  = 1\n  }\n}\n",
    );
    assert!(
        out.contains("a roll cannot be changed once it is settled"),
        "{out}"
    );
    assert!(out.contains("engine.roll_resolved"), "{out}");
    let out = reaction("engine.roll_settled", "REACTIONS = 1", ADD);
    assert!(
        out.contains("a roll cannot be changed once it is settled"),
        "{out}"
    );
}

/// `recover` gives one use of an ability back with `ability`, or runs a
/// recovery with `recovery`, not both.
#[test]
fn recover_takes_an_ability_or_a_recovery() {
    let rest = "recovery \"rest\" {\n  label      = \"Rest\"\n  applies_to = being\n}\n";
    let action = |body: &str| {
        errors(&format!(
            "{rest}action \"a\" {{\n  label = \"A\"\n  actor = being\n  effect \"recover\" {{\n{body}\n  }}\n}}\n"
        ))
    };
    assert_eq!(action("    ability = first(abilities(self))"), "");
    assert_eq!(action("    recovery = rest"), "");
    let out = action("    ability  = first(abilities(self))\n    recovery = rest");
    assert!(out.contains("not both"), "{out}");
    let out = action("");
    assert!(out.contains("or `ability` for one use of it back"), "{out}");
}
