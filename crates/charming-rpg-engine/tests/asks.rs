//! Asks: the GM asks for a roll, each player answers it in a tick of their
//! own while play goes on, the rules answer for whoever nobody plays, and
//! `together` follows the last answer (see Asks in docs/dsl/asks.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind};
use charming_rpg_engine::world::{Edit, EntityId, Input, Inputs, Value};
use charming_rpg_engine::{Game, Outcome, Viewer};

mod support;
use support::{accepted, id, rejected, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {
  attribute "SALT" {
    type    = number
    default = 0
  }
  attribute "HEART" {
    type    = number
    default = 100
  }
  attribute "AWAKE" {
    type    = bool
    default = true
  }
  attribute "TRIED" {
    type    = string
    default = ""
  }
  attribute "WET" {
    type    = number
    default = 0
  }
}

ask "weather" {
  label    = "Weather it"
  for      = being
  question = "${param.what} comes"

  param "what" {
    type    = string
    default = "The storm"
  }
  param "hurt" {
    type    = number
    default = 1
  }

  input "with" {
    label   = "With what?"
    options = ["Salt", "Heart"]
  }

  require {
    condition = self.AWAKE
    reason    = "${self.name} is asleep"
  }

  roll "weather" {
    dice     = "1d20"
    succeeds = this.total + (input.with == "Salt" ? self.SALT : self.HEART) >= 50
  }

  message = "${self.name} weathers it with ${input.with}: ${roll.weather.succeeded ? "held" : "soaked"}."

  effect "set" {
    attribute = self.TRIED
    value     = input.with
  }
  effect "change" {
    when      = !roll.weather.succeeded
    attribute = self.WET
    by        = param.hurt
  }

  result {
    held = roll.weather.succeeded
  }

  together {
    message = "Held: ${join([for a in answers : a.asked.name if a.held], ", ")}. Asked: ${join([for a in answers : a.asked.name], ", ")}."
  }
}

action "wait" {
  label = "Wait"
  actor = being
}

scenario "t" {
  name    = "T"
  system  = s
  players = [ann, bob]
}
entity "deck" {
  type = place
}
entity "ann" {
  type     = being
  name     = "Ann"
  location = deck
}
entity "bob" {
  type     = being
  name     = "Bob"
  location = deck
}
entity "goblin" {
  type     = being
  name     = "Goblin"
  location = deck
}
"#;

fn game() -> Game<MemoryStorage> {
    world(GAME, 1)
}

fn ask(game: &mut Game<MemoryStorage>, on: &[EntityId]) -> Outcome {
    game.ask("weather", on, BTreeMap::new()).unwrap()
}

/// The entry of the latest asking.
fn asked(game: &Game<MemoryStorage>) -> u64 {
    game.timeline()
        .unwrap()
        .iter()
        .rev()
        .find(|e| matches!(e.kind, EntryKind::Asked { .. }))
        .unwrap()
        .id
}

fn with(what: &str) -> Inputs {
    Inputs::from([(
        "with".to_string(),
        Input::Value {
            value: Value::String(what.into()),
        },
    )])
}

fn answer(game: &mut Game<MemoryStorage>, who: EntityId, what: &str) -> Outcome {
    let at = asked(game);
    game.answer_ask(at, who, &with(what), Answerer::Player)
        .unwrap()
}

fn read(game: &Game<MemoryStorage>, who: EntityId, attribute: &str) -> Value {
    game.attribute(who, attribute).unwrap()
}

#[test]
fn the_game_system_offers_its_asks() {
    let game = game();
    let offered = game.asks();
    assert_eq!(offered.len(), 1);
    assert_eq!(offered[0].ask, "weather");
    assert_eq!(offered[0].label, "Weather it");
    assert_eq!(offered[0].on, "being");
    assert!(!offered[0].secret);
    let names: Vec<&str> = offered[0].params.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["what", "hurt"]);
}

#[test]
fn seats_wait_for_their_players_and_the_rules_answer_for_the_rest() {
    let mut game = game();
    let [ann, bob, goblin] = ["ann", "bob", "goblin"].map(|k| id(&game, k));
    let tick = game.world().tick + 1;
    accepted(ask(&mut game, &[goblin, bob, ann]));
    assert_eq!(game.world().tick, tick, "asking is one tick");

    // The goblin, which nobody plays, was answered at once, with the first
    // option.
    assert_eq!(read(&game, goblin, "TRIED"), Value::String("Salt".into()));
    let timeline = game.timeline().unwrap();
    let by_rules = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::AskAnswered { .. }))
        .unwrap();
    assert_eq!(by_rules.target, Some(goblin));
    assert!(matches!(
        by_rules.kind,
        EntryKind::AskAnswered {
            by: Answerer::Rules,
            ..
        }
    ));

    // The seats wait, in entity order, and each player sees only their own.
    let gm = game.open_asks(Viewer::gm(None));
    let waiting: Vec<EntityId> = gm.iter().map(|o| o.entity).collect();
    assert_eq!(waiting, [ann, bob]);
    assert_eq!(gm[0].question, "The storm comes");
    let next = gm[0].next.as_ref().unwrap();
    assert_eq!(next.name, "with");
    assert_eq!(next.label, "With what?");
    let options: Vec<&str> = next.options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(options, ["Salt", "Heart"]);
    let anns = game.open_asks(Viewer::player(Some(ann)));
    assert_eq!(anns.len(), 1);
    assert_eq!(anns[0].entity, ann);
    assert!(game.may_answer(Viewer::player(Some(ann)), ann));
    assert!(!game.may_answer(Viewer::player(Some(ann)), bob));

    // Everyone who can see them reads what was asked.
    let log = game.event_log_after_for(0, Viewer::player(Some(bob)));
    assert!(
        log.iter().any(|l| l == "The GM asks Ann: The storm comes"),
        "{log:?}"
    );
    assert!(
        log.iter().any(|l| l == "The GM asks Bob: The storm comes"),
        "{log:?}"
    );
}

#[test]
fn an_answer_runs_the_ask_with_what_the_player_chose() {
    let mut game = game();
    let ann = id(&game, "ann");
    accepted(ask(&mut game, &[ann]));
    let tick = game.world().tick + 1;
    accepted(answer(&mut game, ann, "Heart"));
    assert_eq!(game.world().tick, tick, "an answer is a tick of its own");
    assert_eq!(read(&game, ann, "TRIED"), Value::String("Heart".into()));
    assert!(game.open_asks(Viewer::gm(None)).is_empty());

    // The answer is the cause of its roll and of what it changed.
    let timeline = game.timeline().unwrap();
    let answered = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::AskAnswered { .. }))
        .unwrap();
    assert_eq!(answered.actor, "ann");
    assert_eq!(answered.cause, Some(asked(&game)));
    let timeline = game.timeline().unwrap();
    let roll = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::Roll { .. }))
        .unwrap();
    assert_eq!(roll.cause, Some(answered.id));
    let log = game.event_log();
    assert!(
        log.iter().any(|l| l == "Ann weathers it with Heart: held."),
        "{log:?}"
    );
    // Explain says whose answer it was.
    let changes = game
        .history(ann, "TRIED", Viewer::gm(None), None)
        .unwrap()
        .changes;
    assert_eq!(changes[0].cause, "Weather it, by Ann");

    // It is gone, so it cannot be answered twice.
    let again = rejected(answer(&mut game, ann, "Salt"));
    assert_eq!(again, "Nothing is asked of that now.");
}

#[test]
fn an_answer_is_checked_and_a_refused_one_stays_open() {
    let mut game = game();
    let ann = id(&game, "ann");
    accepted(ask(&mut game, &[ann]));
    let why = rejected(answer(&mut game, ann, "Rum"));
    assert_eq!(why, "That cannot be chosen for with.");
    let at = asked(&game);
    let why = rejected(
        game.answer_ask(at, ann, &Inputs::new(), Answerer::Player)
            .unwrap(),
    );
    assert_eq!(why, "Choose with first.");

    // Its requirement is asked again as it is answered.
    let asleep = Edit::Set {
        entity: ann,
        attribute: "AWAKE".into(),
        value: Value::Bool(false),
    };
    accepted(game.edit(asleep, None).unwrap());
    let why = rejected(answer(&mut game, ann, "Salt"));
    assert_eq!(why, "Ann is asleep");
    assert_eq!(game.open_asks(Viewer::gm(None)).len(), 1);
}

#[test]
fn one_whose_requirement_fails_is_not_asked() {
    let mut game = game();
    let [ann, bob] = ["ann", "bob"].map(|k| id(&game, k));
    let asleep = Edit::Set {
        entity: bob,
        attribute: "AWAKE".into(),
        value: Value::Bool(false),
    };
    accepted(game.edit(asleep, None).unwrap());
    accepted(ask(&mut game, &[ann, bob]));
    let waiting: Vec<EntityId> = game
        .open_asks(Viewer::gm(None))
        .iter()
        .map(|o| o.entity)
        .collect();
    assert_eq!(waiting, [ann]);
    let log = game.event_log();
    assert!(
        log.iter().any(|l| l == "(Bob is not asked: Bob is asleep)"),
        "{log:?}"
    );
}

#[test]
fn the_gms_values_are_checked_before_anything_runs() {
    let mut game = game();
    let ann = id(&game, "ann");
    let deck = id(&game, "deck");
    let before = game.world().tick;
    let why = rejected(
        game.ask(
            "weather",
            &[ann],
            BTreeMap::from([("hurt".to_string(), Value::String("lots".into()))]),
        )
        .unwrap(),
    );
    assert!(why.starts_with("hurt is a number"), "{why}");
    let why = rejected(ask(&mut game, &[deck]));
    assert_eq!(why, "Weather it is only for a being, and none is chosen.");
    let why = rejected(game.ask("sing", &[ann], BTreeMap::new()).unwrap());
    assert_eq!(why, "This game system has no ask `sing`.");
    assert_eq!(game.world().tick, before);
}

#[test]
fn together_follows_the_last_answer_with_everyone_in_entity_order() {
    let mut game = game();
    let [ann, bob, goblin] = ["ann", "bob", "goblin"].map(|k| id(&game, k));
    accepted(ask(&mut game, &[ann, bob, goblin]));
    let together = |g: &Game<MemoryStorage>| {
        g.timeline()
            .unwrap()
            .iter()
            .filter(|e| matches!(e.kind, EntryKind::Together { .. }))
            .count()
    };
    // Bob answers first, but Ann still comes first.
    accepted(answer(&mut game, bob, "Salt"));
    assert_eq!(together(&game), 0, "Ann has still to answer");
    accepted(answer(&mut game, ann, "Heart"));
    assert_eq!(together(&game), 1);
    let log = game.event_log();
    let said = log.iter().find(|l| l.starts_with("Held:")).unwrap();
    assert!(said.ends_with("Asked: Ann, Bob, Goblin."), "{said}");
    assert!(game.world().asks.is_empty());
}

#[test]
fn a_withdrawn_ask_leaves_together_to_those_who_answered() {
    let mut game = game();
    let [ann, bob] = ["ann", "bob"].map(|k| id(&game, k));
    accepted(ask(&mut game, &[ann, bob]));
    accepted(answer(&mut game, ann, "Heart"));
    let at = asked(&game);
    accepted(game.withdraw_ask(at, bob).unwrap());
    let log = game.event_log();
    assert!(
        log.iter().any(|l| l == "(The GM no longer asks Bob.)"),
        "{log:?}"
    );
    let said = log.iter().find(|l| l.starts_with("Held:")).unwrap();
    assert!(said.ends_with("Asked: Ann."), "{said}");
    let why = rejected(answer(&mut game, bob, "Salt"));
    assert_eq!(why, "Nothing is asked of that now.");
}

#[test]
fn the_gm_is_told_how_many_have_answered_until_together_follows() {
    let mut withdrawn = game();
    let mut game = game();
    let [ann, bob, goblin] = ["ann", "bob", "goblin"].map(|k| id(&game, k));
    accepted(ask(&mut game, &[ann, bob, goblin]));
    let counts = |g: &Game<MemoryStorage>, viewer| {
        g.open_asks(viewer)
            .iter()
            .map(|o| o.together.map(|t| (t.answered, t.of)))
            .collect::<Vec<_>>()
    };
    // The goblin was answered by the rules as it was asked.
    assert_eq!(
        counts(&game, Viewer::gm(None)),
        [Some((1, 3)), Some((1, 3))]
    );
    // A player is not told how many others were asked.
    assert_eq!(counts(&game, Viewer::player(Some(ann))), [None]);
    accepted(answer(&mut game, ann, "Heart"));
    assert_eq!(counts(&game, Viewer::gm(None)), [Some((2, 3))]);
    // One withdrawn is no longer part of it.
    accepted(ask(&mut withdrawn, &[ann, bob]));
    let at = asked(&withdrawn);
    accepted(withdrawn.withdraw_ask(at, ann).unwrap());
    assert_eq!(counts(&withdrawn, Viewer::gm(None)), [Some((0, 1))]);
}

#[test]
fn the_gm_chooses_inputs_for_a_secret_ask_before_asking() {
    let game = game();
    let [ann, deck] = ["ann", "deck"].map(|k| id(&game, k));
    let none = BTreeMap::new();
    let next = game
        .choosing_secretly("weather", ann, &none, &Inputs::new())
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(next.name, "with");
    let options: Vec<&str> = next.options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(options, ["Salt", "Heart"]);
    let chosen = game
        .choosing_secretly("weather", ann, &none, &with("Heart"))
        .unwrap()
        .unwrap();
    assert_eq!(chosen, None, "all chosen");
    // What does not fit is refused, as asking would refuse it.
    fn refused(
        g: &Game<MemoryStorage>,
        who: EntityId,
        values: &BTreeMap<String, Value>,
        inputs: &Inputs,
    ) -> String {
        g.choosing_secretly("weather", who, values, inputs)
            .unwrap()
            .unwrap_err()
    }
    let why = refused(&game, ann, &none, &with("Rum"));
    assert_eq!(why, "That cannot be chosen for with.");
    let why = refused(&game, deck, &none, &Inputs::new());
    assert_eq!(why, "Weather it is only for a being, and deck is not one.");
    let text = BTreeMap::from([("hurt".to_string(), Value::String("lots".into()))]);
    let why = refused(&game, ann, &text, &Inputs::new());
    assert!(why.contains("is a number"), "{why}");
    // Nothing changed.
    assert!(game.world().asks.is_empty());
}

#[test]
fn play_goes_on_while_an_ask_waits() {
    let mut game = game();
    let [ann, bob] = ["ann", "bob"].map(|k| id(&game, k));
    accepted(ask(&mut game, &[ann]));
    accepted(
        game.submit_as(Some(bob), "wait", &BTreeMap::new(), Answerer::Player)
            .unwrap(),
    );
    assert_eq!(game.open_asks(Viewer::gm(None)).len(), 1);
    accepted(answer(&mut game, ann, "Salt"));
}

#[test]
fn the_gm_can_answer_for_a_player() {
    let mut game = game();
    let ann = id(&game, "ann");
    accepted(ask(&mut game, &[ann]));
    let at = asked(&game);
    accepted(
        game.answer_ask(at, ann, &with("Heart"), Answerer::Gm)
            .unwrap(),
    );
    let timeline = game.timeline().unwrap();
    let answered = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::AskAnswered { .. }))
        .unwrap();
    assert_eq!(answered.actor, "GM");
    let changes = game
        .history(ann, "TRIED", Viewer::gm(None), None)
        .unwrap()
        .changes;
    assert_eq!(changes[0].cause, "Weather it, by the GM for Ann");
}

#[test]
fn a_character_the_rules_play_is_answered_by_them() {
    let mut game = game();
    let [ann, bob] = ["ann", "bob"].map(|k| id(&game, k));
    let hand = Edit::RulesPlay {
        entity: bob,
        on: true,
    };
    accepted(game.edit(hand, None).unwrap());
    accepted(ask(&mut game, &[ann, bob]));
    assert_eq!(read(&game, bob, "TRIED"), Value::String("Salt".into()));
    let waiting: Vec<EntityId> = game
        .open_asks(Viewer::gm(None))
        .iter()
        .map(|o| o.entity)
        .collect();
    assert_eq!(waiting, [ann]);
}

#[test]
fn undo_opens_an_answered_ask_again_and_takes_back_an_asking() {
    let mut game = game();
    let ann = id(&game, "ann");
    let asking = game.world().tick + 1;
    accepted(ask(&mut game, &[ann]));
    let answering = game.world().tick + 1;
    accepted(answer(&mut game, ann, "Heart"));
    assert!(game.open_asks(Viewer::gm(None)).is_empty());

    accepted(game.undo(answering).unwrap());
    assert_eq!(read(&game, ann, "TRIED"), Value::String("".into()));
    assert_eq!(game.open_asks(Viewer::gm(None)).len(), 1);
    let names: Vec<String> = game
        .undoable()
        .unwrap()
        .into_iter()
        .map(|u| u.what)
        .collect();
    assert!(
        names.iter().any(|n| n == "asking for Weather it"),
        "{names:?}"
    );

    accepted(game.undo(asking).unwrap());
    assert!(game.open_asks(Viewer::gm(None)).is_empty());
}
