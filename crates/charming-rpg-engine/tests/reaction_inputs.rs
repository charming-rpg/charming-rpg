//! A choice in a reaction: inputs on a reaction, offered by its Prompt and
//! chosen with a yes (see A choice in a reaction in docs/engine/rolls.md), in a small game system.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind};
use charming_rpg_engine::world::{Input, Inputs, Value};
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{act, id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "HOW" {
    type    = string
    default = ""
  }
  attribute "MANA" {
    type    = number
    default = 1
  }
}
entity_type "place" {}
roll_tag "one" {}
roll_tag "two" {}
roll_tag "none" {}
roll_tag "theirs" {}

procedure "attempt" {
  param "tags" {}
  roll "check" {
    dice     = "1d100"
    tags     = param.tags
    succeeds = this.total <= 50
  }
}

action "one" {
  label = "One"
  actor = being
  effect "attempt" {
    tags = [roll_tag.one]
  }
}
action "two" {
  label = "Two"
  actor = being
  effect "attempt" {
    tags = [roll_tag.two]
  }
}
action "none" {
  label = "None"
  actor = being
  effect "attempt" {
    tags = [roll_tag.none]
  }
}
action "theirs" {
  label = "Theirs"
  actor = being
  effect "attempt" {
    tags = [roll_tag.theirs]
  }
}

# One of two, each named
reaction "brand" {
  actor = being
  on    = engine.roll_resolved
  rolls = [one]
  when  = trigger.roll.roller == self

  input "kind" {
    label        = "Which brand?"
    options      = ["fire", "cold"]
    option_label = "A ${each} brand"
  }

  label   = "Brand it?"
  message = "${self.name} brands it with ${input.kind}."

  effect "set" {
    attribute = self.HOW
    value     = input.kind
  }
}

# Two of three
reaction "marks" {
  actor = being
  on    = engine.roll_resolved
  rolls = [two]
  when  = trigger.roll.roller == self

  input "marks" {
    options = ["a", "b", "c"]
    count   = 2
  }

  label = "Mark it?"

  effect "set" {
    attribute = self.HOW
    value     = join(input.marks, "+")
  }
}

# Nothing to choose, so not offered
reaction "starved" {
  actor = being
  on    = engine.roll_resolved
  rolls = [none]
  when  = trigger.roll.roller == self

  input "what" {
    options = [for x in ["z"] : x if self.MANA > 5]
  }

  label = "Starved?"

  effect "set" {
    attribute = self.HOW
    value     = input.what
  }
}

# Taken by the rules for a being nobody plays, who choose the first
reaction "watch" {
  actor    = being
  on       = engine.roll_resolved
  rolls    = [theirs]
  when     = trigger.roll.roller != self
  unplayed = true

  input "how" {
    options = ["first", "second"]
  }

  label = "Watch?"

  effect "set" {
    attribute = self.HOW
    value     = input.how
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
  type     = being
  name     = "Hero"
  location = home
}
entity "ogre" {
  type     = being
  name     = "Ogre"
  location = home
}
"#;

fn game() -> Game<MemoryStorage> {
    world(GAME, 0)
}

fn how(game: &Game<MemoryStorage>, key: &str) -> Value {
    game.attribute(id(game, key), "HOW").unwrap()
}

fn text(v: &str) -> Input {
    Input::of(&Value::String(v.into()))
}

fn chose(pairs: &[(&str, Input)]) -> Inputs {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), v.clone()))
        .collect()
}

#[test]
fn a_prompt_offers_a_reactions_input_and_a_yes_chooses() {
    let mut game = game();
    assert!(matches!(act(&mut game, "one"), Outcome::Waiting { .. }));
    let prompt = game.summary().prompt.unwrap();
    assert_eq!(prompt.inputs.len(), 1);
    let kind = &prompt.inputs[0];
    assert_eq!(
        (kind.name.as_str(), kind.label.as_str()),
        ("kind", "Which brand?")
    );
    let offered: Vec<(&str, &Input)> = kind
        .options
        .iter()
        .map(|o| (o.label.as_str(), &o.input))
        .collect();
    assert_eq!(
        offered,
        [
            ("A fire brand", &text("fire")),
            ("A cold brand", &text("cold"))
        ]
    );

    let outcome = game
        .answer_with(true, &chose(&[("kind", text("cold"))]), Answerer::Player)
        .unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(how(&game, "hero"), Value::String("cold".into()));
    // The choice is on the Timeline, with the answer and with the reaction
    let timeline = game.timeline().unwrap();
    let recorded: Vec<&Inputs> = timeline
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Answered { inputs, .. } | EntryKind::Reaction { inputs, .. } => Some(inputs),
            _ => None,
        })
        .collect();
    assert_eq!(recorded.len(), 2);
    assert!(
        recorded
            .iter()
            .all(|i| i.get("kind") == Some(&text("cold")))
    );
    let said: Vec<String> = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::Answered { .. }))
        .map(|e| game.entry_text(e, false))
        .collect();
    assert!(said[0].contains("brand: yes kind=\"cold\""), "{said:?}");
}

#[test]
fn a_choice_which_does_not_fit_is_refused_and_the_prompt_waits() {
    let mut game = game();
    act(&mut game, "one");
    for (given, why) in [
        (chose(&[]), "Choose kind first."),
        (
            chose(&[("kind", text("acid"))]),
            "That cannot be chosen for kind.",
        ),
        (
            chose(&[("colour", text("fire"))]),
            "That question has no input `colour`.",
        ),
    ] {
        match game.answer_with(true, &given, Answerer::Player).unwrap() {
            Outcome::Rejected { reason } => assert_eq!(reason, why),
            other => panic!("{other:?}"),
        }
        assert!(game.prompt().is_some());
    }
    // A no needs nothing
    let outcome = game.answer(false, Answerer::Player).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(how(&game, "hero"), Value::String(String::new()));
}

#[test]
fn an_input_choosing_several_takes_a_list_in_the_order_of_its_options() {
    let mut game = game();
    act(&mut game, "two");
    let marks = &game.summary().prompt.unwrap().inputs[0];
    assert_eq!(marks.count, Some(2));
    let two = Input::List(vec![text("c"), text("a")]);
    let outcome = game
        .answer_with(true, &chose(&[("marks", two)]), Answerer::Player)
        .unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(how(&game, "hero"), Value::String("a+c".into()));
}

#[test]
fn a_reaction_with_too_few_options_is_not_offered() {
    let mut game = game();
    let outcome = act(&mut game, "none");
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert!(game.prompt().is_none());
}

#[test]
fn the_rules_choose_the_first_option_for_a_being_nobody_plays() {
    let mut game = game();
    let outcome = act(&mut game, "theirs");
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(how(&game, "ogre"), Value::String("first".into()));
}

#[test]
fn the_rules_choose_the_first_option_again_where_it_may_repeat() {
    // As for an ask the rules answer (see Asks in docs/dsl/asks.md): as many as it needs,
    // the first option again where there are too few.
    let text = GAME.replace(
        "  input \"how\" {\n    options = [\"first\", \"second\"]\n  }",
        "  input \"how\" {\n    options = [\"first\"]\n    count   = 3\n    repeat  = true\n  }",
    )
    .replace(
        "    attribute = self.HOW\n    value     = input.how\n",
        "    attribute = self.HOW\n    value     = join(input.how, \"+\")\n",
    );
    assert_ne!(text, GAME);
    let mut game = world(&text, 0);
    let outcome = act(&mut game, "theirs");
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(
        how(&game, "ogre"),
        Value::String("first+first+first".into())
    );
}

#[test]
fn a_reactions_input_cannot_read_another_or_ask_for_a_place() {
    let reads = GAME.replace(r#"options = ["a", "b", "c"]"#, r#"options = [input.kind]"#);
    let failure =
        charming_rpg_dsl::load_sources(&[("game.charmrpg", reads.as_str())], true).unwrap_err();
    assert!(
        failure
            .render()
            .contains("input `marks` of reaction `marks` reads `input`"),
        "{}",
        failure.render()
    );
    let place = GAME.replace(
        "  input \"how\" {\n    options = [\"first\", \"second\"]\n  }",
        "  input \"how\" {\n    point {}\n  }",
    );
    let failure =
        charming_rpg_dsl::load_sources(&[("game.charmrpg", place.as_str())], true).unwrap_err();
    assert!(
        failure
            .render()
            .contains("asks for a place on a map, which a reaction cannot ask for"),
        "{}",
        failure.render()
    );
}
