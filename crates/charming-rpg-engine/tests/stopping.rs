//! An action's start and stopping an act (see An action's start in
//! docs/engine/rolls.md), in a small game system which is no game of spells: a mage
//! casts, a warden may ward the cast off, and a failed save stops it. A
//! reaction may announce its start too, and be stopped, and a reaction may
//! answer an event the game declares (see Reactions in docs/dsl/rolls.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind};
use charming_rpg_engine::world::{Edit, Value};
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
event "warded" {
  param "act" {}
}
event "poked" {}
event "jabbed" {}
event "stung" {}
entity_type "place" {}
entity_type "trick" {
  ability {
    holder = being
    label  = "Tricks"
  }
}
definition "flare" {
  type = trick
  name = "Flare"
}
entity_type "being" {
  attribute "MANA" {
    type    = number
    default = 3
  }
  attribute "TURNS" {
    type    = number
    default = 2
  }
  attribute "CAST" {
    type    = number
    default = 0
  }
  attribute "CHARGES" {
    type    = number
    default = 1
  }
  attribute "RESISTS" {
    type    = bool
    default = false
  }
  attribute "SAID" {
    type    = string
    default = ""
  }
}
procedure "save" {
  roll "save" {
    dice     = "1d20"
    succeeds = self.RESISTS
  }
  result {
    held = roll.save.succeeded
  }
}
# Announces its start, and spends mana and a turn
action "blast" {
  label     = "Blast"
  actor     = being
  announces = true
  costs {
    MANA  = 1
    TURNS = 1
  }
  message = "${self.name} blasts."
  effect "change" {
    attribute = self.CAST
    by        = 1
  }
}
# Spends the same, and says nothing of its start
action "fizzle" {
  label = "Fizzle"
  actor = being
  costs {
    MANA = 1
  }
  effect "change" {
    attribute = self.CAST
    by        = 1
  }
}
reaction "ward" {
  actor = being
  on    = engine.action_started
  when  = trigger.target != self && trigger.origin.kind == "action"
  costs {
    CHARGES = 1
  }
  label   = "Ward off ${trigger.target.name}'s ${trigger.origin.action}?"
  message = "${self.name} wards."
  effect "emit" {
    event  = warded
    target = trigger.target
    args {
      act = trigger.origin
    }
  }
}
rule "ward_save" {
  applies_to = being
  on         = warded
  effect "save" "save" {}
  message = "${self.name} ${call.save.held ? "holds" : "fails"}."
  effect "stop_act" {
    when   = !call.save.held
    act    = trigger.act
    refund = [MANA]
  }
}
# A bad act: names an act which is not beginning
rule "bad_stop" {
  applies_to = being
  on         = poked
  effect "stop_act" {
    act = 1
  }
}
# The ogre flares as it is jabbed, which the rules take for it, as no seat
# plays it, and which announces, so the hero may quench it
reaction "flare_up" {
  actor     = being
  on        = jabbed
  when      = trigger.target == self
  unplayed  = true
  announces = true
  source    = first(abilities(self, entity_type.trick))
  costs {
    MANA = 1
  }
  input "power" {
    options = [2, 1]
  }
  label   = "Flare?"
  message = "${self.name} flares with ${source.name}."
  effect "change" {
    attribute = self.CAST
    by        = input.power * 10
  }
}
reaction "quench" {
  actor = being
  on    = engine.action_started
  when  = trigger.target != self && trigger.origin.kind == "reaction"
  label = "Quench ${trigger.target.name}'s ${trigger.origin.source.name} of ${trigger.input.power}?"
  effect "stop_act" {
    act    = trigger.origin
    refund = [MANA]
  }
}
# Stung by a sting: the rules on the event run before a reaction is offered
rule "smarts" {
  applies_to = being
  on         = stung
  effect "set" {
    attribute = self.SAID
    value     = "ouch"
  }
}
reaction "sting_back" {
  actor = being
  on    = stung
  when  = trigger.target == self && trigger.origin != null && trigger.origin.actor != null
  label = "${self.SAID}! Sting ${trigger.origin.actor.name} back?"
  effect "change" {
    attribute = trigger.origin.actor.CAST
    by        = 5
  }
}
action "sting" {
  label = "Sting"
  actor = being
  input "who" {
    options = filter([entity.hero, entity.ogre], each != self)
  }
  effect "emit" {
    event  = stung
    target = input.who
  }
}
command "jab" {
  label = "Jab"
  for   = being
  effect "emit" {
    event  = jabbed
    target = self
  }
}
command "poke" {
  label = "Poke"
  for   = being
  effect "emit" {
    event  = poked
    target = self
  }
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
  gm     = "auto"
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
  type      = being
  name      = "Ogre"
  location  = home
  abilities = [flare]
}
"#;

fn game() -> Game<MemoryStorage> {
    world(GAME, 0)
}

fn number(game: &Game<MemoryStorage>, who: &str, attribute: &str) -> i64 {
    match game.attribute(id(game, who), attribute).unwrap() {
        Value::Number(n) => n.to_int().unwrap(),
        other => panic!("{other:?}"),
    }
}

fn resists(game: &mut Game<MemoryStorage>, yes: bool) {
    let set = Edit::Set {
        entity: id(game, "ogre"),
        attribute: "RESISTS".into(),
        value: Value::Bool(yes),
    };
    game.edit(set, None).unwrap();
}

/// The ogre takes an action, the GM acting for it.
fn take(game: &mut Game<MemoryStorage>, action: &str) -> Outcome {
    let ogre = id(game, "ogre");
    game.submit_as(Some(ogre), action, &BTreeMap::new(), Answerer::Gm)
        .unwrap()
}

#[test]
fn a_reaction_answers_an_action_which_announces_and_a_failed_save_stops_it() {
    let mut game = game();
    resists(&mut game, false);
    assert!(matches!(take(&mut game, "blast"), Outcome::Waiting { .. }));
    let prompt = game.summary().prompt.unwrap();
    assert_eq!(prompt.question, "Ward off Ogre's blast?");
    let outcome = game.answer(true, Answerer::Player).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    // It did nothing: no change, and no message of its own
    assert_eq!(number(&game, "ogre", "CAST"), 0);
    // What it paid on the refunded attribute is back, the rest is spent
    assert_eq!(number(&game, "ogre", "MANA"), 3);
    assert_eq!(number(&game, "ogre", "TURNS"), 1);
    // The reaction paid for its own
    assert_eq!(number(&game, "hero", "CHARGES"), 0);
}

#[test]
fn a_save_held_lets_the_act_go_on() {
    let mut game = game();
    resists(&mut game, true);
    assert!(matches!(take(&mut game, "blast"), Outcome::Waiting { .. }));
    game.answer(true, Answerer::Player).unwrap();
    assert_eq!(number(&game, "ogre", "CAST"), 1);
    assert_eq!(number(&game, "ogre", "MANA"), 2);
    assert_eq!(number(&game, "ogre", "TURNS"), 1);
}

#[test]
fn a_no_lets_it_go_on() {
    let mut game = game();
    resists(&mut game, false);
    assert!(matches!(take(&mut game, "blast"), Outcome::Waiting { .. }));
    game.answer(false, Answerer::Player).unwrap();
    assert_eq!(number(&game, "ogre", "CAST"), 1);
    assert_eq!(number(&game, "ogre", "MANA"), 2);
    assert_eq!(number(&game, "hero", "CHARGES"), 1);
}

#[test]
fn an_action_which_does_not_announce_is_not_answered() {
    let mut game = game();
    let outcome = take(&mut game, "fizzle");
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert!(game.prompt().is_none());
    assert_eq!(number(&game, "ogre", "CAST"), 1);
    // Nothing was recorded of a start
    let started = game.timeline().unwrap().iter().any(
        |e| matches!(&e.kind, EntryKind::Event { event, .. } if event == "engine.action_started"),
    );
    assert!(!started);
}

#[test]
fn the_timeline_says_what_was_stopped_and_what_was_given_back() {
    let mut game = game();
    resists(&mut game, false);
    take(&mut game, "blast");
    game.answer(true, Answerer::Player).unwrap();
    let entries = game.timeline().unwrap();
    let stopped = entries
        .iter()
        .find(|e| matches!(e.kind, EntryKind::ActStopped { .. }))
        .expect("an act stopped entry");
    let EntryKind::ActStopped { act, refunded } = &stopped.kind else {
        unreachable!()
    };
    assert_eq!(refunded, &vec!["MANA".to_string()]);
    // The act is the ogre's blast, and the stop is caused by what the
    // warden's reaction set off
    let blast = entries.iter().find(|e| e.id == *act).unwrap();
    assert!(matches!(&blast.kind, EntryKind::Action { action, .. } if action == "blast"));
    let said = game.entry_text(stopped, false);
    assert!(
        said.contains(&format!("act #{act} stopped, giving back MANA")),
        "{said}"
    );
    // Its own message was never said
    assert!(
        !entries
            .iter()
            .any(|e| matches!(&e.kind, EntryKind::Message { .. })
                && game.entry_text(e, false).contains("blasts"))
    );
    // The mana given back is its own change, caused by the stop
    let given = entries
        .iter()
        .find(|e| {
            e.cause == Some(stopped.id)
                && matches!(&e.kind, EntryKind::AttributeChanged { attribute, .. } if attribute == "MANA")
        })
        .expect("the refund is a change");
    assert_eq!(given.target, Some(id(&game, "ogre")));
}

#[test]
fn only_an_act_which_is_beginning_can_be_stopped() {
    let mut game = game();
    let hero = id(&game, "hero");
    let outcome = game.run_command("poke", &[hero], BTreeMap::new()).unwrap();
    let Outcome::Halted { reason, .. } = outcome else {
        panic!("{outcome:?}");
    };
    assert!(
        reason.contains("only stop an act which is beginning"),
        "{reason}"
    );
}

/// A reaction which announces its start is answered as an action's is, with
/// its `source` and the inputs it chose, and stopped: its message and
/// effects do not run, and what it paid on `refund` is given back.
#[test]
fn a_reaction_which_announces_can_be_stopped() {
    let mut game = game();
    let ogre = id(&game, "ogre");
    let outcome = game.run_command("jab", &[ogre], BTreeMap::new()).unwrap();
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    let prompt = game.summary().prompt.unwrap();
    // The rules chose its first option, 2, and its source is the ogre's trick
    assert_eq!(prompt.question, "Quench Ogre's Flare of 2?");
    let outcome = game.answer(true, Answerer::Player).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(number(&game, "ogre", "CAST"), 0);
    assert_eq!(number(&game, "ogre", "MANA"), 3);
    assert!(!game.event_log().iter().any(|l| l.contains("flares")));
    // A no lets it go on, with its source in its message
    let mut game = self::game();
    game.run_command("jab", &[ogre], BTreeMap::new()).unwrap();
    game.answer(false, Answerer::Player).unwrap();
    assert_eq!(number(&game, "ogre", "CAST"), 20);
    assert_eq!(number(&game, "ogre", "MANA"), 2);
    assert!(
        game.event_log()
            .iter()
            .any(|l| l.contains("Ogre flares with Flare."))
    );
}

/// A reaction on an event the game declares is offered once the rules on
/// it have run, with `trigger.origin` the act which sent it.
#[test]
fn a_reaction_answers_an_event_the_game_declares() {
    let mut game = game();
    let ogre = id(&game, "ogre");
    let hero = id(&game, "hero");
    let given = BTreeMap::from([(
        "who".to_string(),
        charming_rpg_engine::world::Input::Entity(hero),
    )]);
    let outcome = game
        .submit_as(Some(ogre), "sting", &given, Answerer::Gm)
        .unwrap();
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    let prompt = game.summary().prompt.unwrap();
    assert_eq!(prompt.question, "ouch! Sting Ogre back?");
    game.answer(true, Answerer::Player).unwrap();
    assert_eq!(number(&game, "ogre", "CAST"), 5);
}
