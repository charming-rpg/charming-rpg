//! Changing an action as it is chosen: an action's settings, and action
//! modifiers, listed, taken and recorded (see Action modifiers in docs/dsl/actions.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::{Input, Value};
use charming_rpg_engine::{ActionOption, Game, Outcome};

mod support;
use support::{id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {
  attribute "ACTIONS" {
    type    = number
    default = 1
  }
  attribute "BONUS" {
    type    = number
    default = 1
  }
  attribute "POINTS" {
    type    = number
    default = 3
  }
  attribute "FAR" {
    type    = number
    default = 0
  }
  attribute "MARK" {
    type    = number
    default = 0
  }
  attribute "TRICKS" {
    type    = list(string)
    default = ["far", "quick"]
  }
}

# A bolt reaches what is no further than its range
action "bolt" {
  label = "Bolt at ${input.target.name}"
  actor = being
  settings {
    range = 100
  }
  input "target" {
    options = [for e in contents(self.location) : e if e != self && e.FAR <= setting.range]
  }
  costs {
    ACTIONS = 1
  }
  message = "Zap."
  effect "set" {
    attribute = self.MARK
    value     = setting.range
  }
}

action "rest" {
  label = "Rest"
  actor = being
}

action_modifier "far" {
  label = "Far"
  actor = being
  group = "Knacks"
  fits  = setting.range != null
  when  = contains(self.TRICKS, "far")
  costs {
    POINTS = 1
  }
  settings {
    range = setting.range * 2
  }
  message = " Far."
}

action_modifier "quick" {
  label = "Quick"
  actor = being
  group = "Knacks"
  when  = contains(self.TRICKS, "quick")
  require {
    condition = self.POINTS >= 2
    reason    = "Needs 2 points."
  }
  costs {
    POINTS  = 2
    ACTIONS = -1
    BONUS   = 1
  }
}

scenario "t" {
  name   = "T"
  system = s
  player = hero
}
entity "field" {
  type = place
  name = "Field"
}
entity "hero" {
  type     = being
  name     = "Hero"
  location = field
}
entity "near" {
  type     = being
  name     = "Near"
  location = field
  FAR      = 50
}
entity "far" {
  type     = being
  name     = "Far one"
  location = field
  FAR      = 150
}
"#;

fn labels(options: &[ActionOption]) -> Vec<String> {
    options.iter().map(|o| o.label.clone()).collect()
}

fn with(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

fn number(game: &Game<MemoryStorage>, attribute: &str) -> Value {
    game.attribute(id(game, "hero"), attribute).unwrap()
}

fn take(game: &mut Game<MemoryStorage>, option: &ActionOption) -> Outcome {
    game.submit(&option.action, &option.inputs).unwrap()
}

#[test]
fn an_action_with_no_modifier_is_as_written() {
    let game = world(GAME, 1);
    let hero = id(&game, "hero");
    assert_eq!(labels(&game.actions_for(hero)), ["Bolt at Near", "Rest"]);
    let offered: Vec<String> = game
        .modifiers_for(hero)
        .into_iter()
        .map(|m| m.name)
        .collect();
    assert_eq!(offered, ["far", "quick"]);
}

#[test]
fn a_modifier_changes_what_the_inputs_read() {
    let mut game = world(GAME, 1);
    let hero = id(&game, "hero");
    let far = game.actions_changed(hero, &with(&["far"]));
    // Only what it fits, with the target the doubled range reaches
    assert_eq!(labels(&far), ["Bolt at Near, Far", "Bolt at Far one, Far"]);
    let option = far.iter().find(|o| o.label.contains("Far one")).unwrap();
    assert_eq!(
        option.inputs["with"],
        Input::List(vec![Input::of(&Value::String("far".into()))])
    );
    let outcome = take(&mut game, option);
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(number(&game, "MARK"), Value::whole(200));
    assert_eq!(number(&game, "POINTS"), Value::whole(2));
    assert_eq!(number(&game, "ACTIONS"), Value::whole(0));
    // Recorded with what changed it, and its message after the action's
    let recorded = game.timeline().unwrap().iter().find_map(|e| match &e.kind {
        EntryKind::Action { inputs, .. } => Some(inputs.clone()),
        _ => None,
    });
    assert!(recorded.unwrap().contains_key("with"));
    let said = game.timeline().unwrap().iter().any(|e| {
        matches!(&e.kind, EntryKind::Message { message } if game.render(message) == "Zap. Far.")
    });
    assert!(said);
}

#[test]
fn a_modifier_changes_what_an_action_costs_before_it_is_paid() {
    let mut game = world(GAME, 1);
    let hero = id(&game, "hero");
    let spent = charming_rpg_engine::world::Edit::Set {
        entity: hero,
        attribute: "ACTIONS".into(),
        value: Value::whole(0),
    };
    game.edit(spent, None).unwrap();
    let plain = game.actions_for(hero);
    assert!(plain[0].unavailable.is_some(), "{plain:?}");
    // With no action left, a quick bolt costs a bonus one in its place
    let quick = game.actions_changed(hero, &with(&["quick"]));
    assert_eq!(quick[0].unavailable, None, "{quick:?}");
    assert!(matches!(
        take(&mut game, &quick[0]),
        Outcome::Accepted { .. }
    ));
    assert_eq!(number(&game, "ACTIONS"), Value::whole(0));
    assert_eq!(number(&game, "BONUS"), Value::whole(0));
    assert_eq!(number(&game, "POINTS"), Value::whole(1));
    // And now it cannot be paid for
    let quick = game.actions_changed(hero, &with(&["quick"]));
    assert_eq!(quick[0].unavailable.as_deref(), Some("Needs 2 points."));
}

#[test]
fn what_cannot_be_used_or_does_not_fit_is_not_listed() {
    let mut game = world(GAME, 1);
    let hero = id(&game, "hero");
    // Two of a group, an unknown one, and Rest, which has no settings
    assert!(
        game.actions_changed(hero, &with(&["far", "quick"]))
            .is_empty()
    );
    assert!(game.actions_changed(hero, &with(&["nowhere"])).is_empty());
    let unknown = game.actions_for(hero)[0].clone();
    let mut inputs = unknown.inputs.clone();
    inputs.insert(
        "with".into(),
        Input::List(vec![
            Input::of(&Value::String("far".into())),
            Input::of(&Value::String("quick".into())),
        ]),
    );
    let refused = game.submit(&unknown.action, &inputs).unwrap();
    assert!(matches!(refused, Outcome::Rejected { .. }), "{refused:?}");
    // Its `when` no longer holds: it is not offered, and changes nothing
    let forgotten = charming_rpg_engine::world::Edit::Set {
        entity: hero,
        attribute: "TRICKS".into(),
        value: Value::List(vec![Value::String("quick".into())]),
    };
    game.edit(forgotten, None).unwrap();
    assert!(game.actions_changed(hero, &with(&["far"])).is_empty());
    let offered: Vec<String> = game
        .modifiers_for(hero)
        .into_iter()
        .map(|m| m.name)
        .collect();
    assert_eq!(offered, ["quick"]);
}

/// Actions which announce, each with settings, and what hears them start: one
/// with no input, one with one and one with two.
const STARTS: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {
  attribute "SEEN" {
    type    = string
    default = ""
  }
  attribute "OWN" {
    type    = number
    default = 0
  }
}
action "hum" {
  label     = "Hum"
  actor     = being
  announces = true
  settings {
    loud = false
  }
}
action "wave" {
  label     = "Wave at ${input.who.name}"
  actor     = being
  announces = true
  settings {
    loud = false
  }
  input "who" {
    options = [self]
  }
}
action "toss" {
  label     = "Toss ${input.count} at ${input.who.name}"
  actor     = being
  announces = true
  settings {
    loud = false
  }
  input "count" {
    options = [1, 2]
  }
  input "who" {
    options = [self]
  }
  effect "change" {
    attribute = self.OWN
    by        = input.count
  }
}
action_modifier "softly" {
  label = "Softly"
  actor = being
  fits  = setting.loud != null
}
rule "hear" {
  applies_to = being
  on         = engine.action_started
  effect "set" {
    attribute = self.SEEN
    value     = trigger.input.with == null ? "none" : first(trigger.input.with)
  }
}
scenario "t" {
  name   = "T"
  system = s
  player = hero
}
entity "field" {
  type = place
}
entity "hero" {
  type     = being
  name     = "Hero"
  location = field
}
"#;

#[test]
fn what_hears_a_start_is_told_the_modifiers_whatever_the_action_asks_for() {
    let mut game = world(STARTS, 1);
    let hero = id(&game, "hero");
    for action in ["hum", "wave", "toss"] {
        for (modifiers, heard) in [(&["softly"][..], "softly"), (&[], "none")] {
            let option = game
                .actions_changed(hero, &with(modifiers))
                .into_iter()
                .find(|o| o.action == action)
                .unwrap();
            let mut inputs = option.inputs;
            // What is left to choose after what the action is listed by
            if action == "toss" {
                inputs.insert("who".into(), Input::Entity(hero));
            }
            let outcome = game.submit(action, &inputs).unwrap();
            assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
            assert_eq!(
                game.attribute(hero, "SEEN").unwrap(),
                Value::String(heard.into()),
                "{action}, {modifiers:?}"
            );
        }
    }
}
