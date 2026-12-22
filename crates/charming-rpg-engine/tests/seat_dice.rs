//! A seat's own dice (see Own dice in docs/engine/randomness.md): every roll the seat's
//! character makes stops for its faces, its action's, its reaction's, a
//! command's on it and its Initiative, and nothing else's, nor anything the
//! GM runs secretly.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind};
use charming_rpg_engine::world::{Edit, EntityId, Inputs, TickStart, Value};
use charming_rpg_engine::{Game, Outcome, Viewer};

mod support;
use support::{accepted, id, rejected, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1.0.0"
}
entity_type "place" {}
entity_type "being" {
  attribute "SWUNG" {
    type    = number
    default = 0
  }
  attribute "DODGED" {
    type    = number
    default = 0
  }
}

action "swing" {
  label = "Swing"
  actor = being
  roll "swing" {
    dice = "1d20"
  }
  effect "set" {
    attribute = self.SWUNG
    value     = roll.swing.total
  }
}

action "bite" {
  label = "Bite"
  actor = being
  roll "bite" {
    dice = "1d20"
  }
}

procedure "dodging" {
  param "who" {}
  roll "dodge" {
    dice = "1d6"
  }
  effect "set" {
    attribute = param.who.DODGED
    value     = roll.dodge.total
  }
}

reaction "dodge" {
  actor = being
  on    = engine.roll_resolved
  when  = trigger.roll.roller != self
  label = "Dodge?"
  effect "dodging" {
    who = self
  }
}

command "test" {
  label = "Test"
  for   = being
  roll "test" {
    dice = "1d8"
  }
}

scenario "yard" {
  name               = "Yard"
  version            = "1.0.0"
  system             = s
  min_system_version = "1.0.0"
  players            = [ann]
}
entity "yard" {
  type = place
  name = "Yard"
}
entity "ann" {
  type     = being
  name     = "Ann"
  location = yard
}
entity "goblin" {
  type     = being
  name     = "Goblin"
  location = yard
}
"#;

fn game() -> Game<MemoryStorage> {
    world(GAME, 1)
}

/// Ann's seat rolls its own dice, as her player says.
fn own_dice(game: &mut Game<MemoryStorage>, ann: EntityId) {
    accepted(
        game.set_own_dice(ann, true, Viewer::player(Some(ann)))
            .unwrap(),
    );
}

/// The dice the throw waiting wants, and its question.
fn throw(game: &Game<MemoryStorage>) -> Option<(Vec<u32>, String)> {
    let prompt = game.prompt().filter(|p| !p.dice.is_empty())?;
    let sides = prompt.dice.iter().map(|d| d.sides).collect();
    Some((sides, game.waiting()?))
}

fn enter(game: &mut Game<MemoryStorage>, faces: &[u32]) -> Outcome {
    let id = game.prompt_id().unwrap();
    game.enter_faces(id, faces, Answerer::Player).unwrap()
}

#[test]
fn an_action_of_a_seat_with_own_dice_stops_for_its_faces() {
    let mut game = game();
    let ann = id(&game, "ann");
    accepted(game.submit("swing", &Inputs::new()).unwrap());
    assert!(throw(&game).is_none(), "off to start with");

    own_dice(&mut game, ann);
    let rng = game.world().rng;
    let outcome = game.submit("swing", &Inputs::new()).unwrap();
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    let (dice, question) = throw(&game).unwrap();
    assert_eq!(dice, [20]);
    assert!(question.contains("Roll 1d20 for swing"), "{question}");
    accepted(enter(&mut game, &[17]));
    assert_eq!(game.attribute(ann, "SWUNG").unwrap(), Value::whole(17));
    // Nothing was drawn from the generator for it.
    assert_eq!(game.world().rng, rng);

    // Turned off, it is the generator's again.
    accepted(game.set_own_dice(ann, false, Viewer::gm(None)).unwrap());
    accepted(game.submit("swing", &Inputs::new()).unwrap());
    assert!(throw(&game).is_none());
}

#[test]
fn a_roll_made_against_the_seat_is_not_its_own() {
    let mut game = game();
    let (ann, goblin) = (id(&game, "ann"), id(&game, "goblin"));
    own_dice(&mut game, ann);
    // The goblin's bite is the goblin's roll; Ann's dodge, in answer, is hers.
    let outcome = game
        .submit_as(Some(goblin), "bite", &Inputs::new(), Answerer::Gm)
        .unwrap();
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    assert!(throw(&game).is_none(), "asked to dodge, not to throw");
    let outcome = game.answer(true, Answerer::Player).unwrap();
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    let (dice, question) = throw(&game).unwrap();
    assert_eq!(dice, [6]);
    assert!(question.contains("for dodge"), "{question}");
    accepted(enter(&mut game, &[4]));
    assert_eq!(game.attribute(ann, "DODGED").unwrap(), Value::whole(4));
    let timeline = game.timeline().unwrap();
    let bites = timeline
        .iter()
        .filter(|e| matches!(&e.kind, EntryKind::Answered { faces, .. } if !faces.is_empty()));
    assert_eq!(bites.count(), 1, "only the dodge was thrown by hand");
}

#[test]
fn a_command_on_the_seat_is_thrown_by_hand_but_not_one_run_secretly() {
    let mut game = game();
    let ann = id(&game, "ann");
    own_dice(&mut game, ann);
    let outcome = game.run_command("test", &[ann], BTreeMap::new()).unwrap();
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    assert_eq!(throw(&game).unwrap().0, [8]);
    accepted(enter(&mut game, &[5]));

    // Asking would say it happened.
    accepted(
        game.run_command_secretly("test", &[ann], BTreeMap::new())
            .unwrap(),
    );
    assert!(throw(&game).is_none());
}

#[test]
fn the_generator_instead_rolls_the_rest_of_the_tick_and_the_next_asks_again() {
    let mut game = game();
    let ann = id(&game, "ann");
    own_dice(&mut game, ann);
    let outcome = game.submit("swing", &Inputs::new()).unwrap();
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    let prompt = game.prompt_id().unwrap();
    accepted(game.roll_by_generator(prompt, Answerer::Player).unwrap());
    let outcome = game.submit("swing", &Inputs::new()).unwrap();
    assert!(matches!(outcome, Outcome::Waiting { .. }), "still on");
}

#[test]
fn only_a_seats_player_or_the_gm_says_how_it_rolls() {
    let mut game = game();
    let (ann, goblin) = (id(&game, "ann"), id(&game, "goblin"));
    let refused = rejected(
        game.set_own_dice(ann, true, Viewer::player(Some(goblin)))
            .unwrap(),
    );
    assert!(refused.contains("Only its player and the GM"), "{refused}");
    let refused = rejected(game.set_own_dice(goblin, true, Viewer::gm(None)).unwrap());
    assert!(refused.contains("not a seat"), "{refused}");
    accepted(game.set_own_dice(ann, true, Viewer::gm(None)).unwrap());
    let set = game
        .timeline()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            EntryKind::OwnDiceSet { on } => Some((*on, e.target)),
            _ => None,
        });
    assert_eq!(set, Some((true, Some(ann))));
}

/// Saying a seat rolls as it does already is done, and records nothing
/// (see Reading changes nothing in docs/API.md).
#[test]
fn own_dice_set_as_they_are_records_nothing() {
    let mut game = game();
    let ann = id(&game, "ann");
    let length = game.timeline().unwrap().len();
    accepted(game.set_own_dice(ann, false, Viewer::gm(None)).unwrap());
    assert_eq!(
        game.timeline().unwrap().len(),
        length,
        "{:?}",
        game.timeline().unwrap().last()
    );
    own_dice(&mut game, ann);
    let length = game.timeline().unwrap().len();
    own_dice(&mut game, ann);
    assert_eq!(
        game.timeline().unwrap().len(),
        length,
        "{:?}",
        game.timeline().unwrap().last()
    );
}

/// The same game in turns, which roll Initiative as they start.
#[test]
fn initiative_is_thrown_by_hand() {
    let text = GAME.replace(
        "  version = \"1.0.0\"\n}\nentity_type \"place\" {}",
        "  version = \"1.0.0\"\n  turns {\n    mode  = \"always\"\n    from  = being\n    event = take_turn\n    roll \"initiative\" {\n      dice = \"1d20\"\n    }\n  }\n}\nevent \"take_turn\" {}\nentity_type \"place\" {}",
    );
    let mut game = world(&text, 1);
    let ann = id(&game, "ann");
    own_dice(&mut game, ann);
    let outcome = game.submit("swing", &Inputs::new()).unwrap();
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    let (_, question) = throw(&game).unwrap();
    assert!(question.contains("for initiative"), "{question}");
}

#[test]
fn the_gm_accepts_each_throw_entered_or_has_it_thrown_again() {
    let mut game = game();
    let ann = id(&game, "ann");
    own_dice(&mut game, ann);
    accepted(game.edit(Edit::AcceptDice { on: true }, None).unwrap());
    let outcome = game.submit("swing", &Inputs::new()).unwrap();
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    let outcome = enter(&mut game, &[17]);
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    assert_eq!(
        game.waiting().as_deref(),
        Some("Waiting for the GM: Accept Ann's 1d20 for swing: 17?")
    );
    assert!(game.prompt().unwrap().gm);
    // It is the GM's to answer, whoever's throw it was (see Who answers in ENGINE.md)
    let prompt = game.summary_as(Viewer::gm(None)).prompt.unwrap();
    assert_eq!(prompt.answers, "gm");
    assert_eq!(prompt.seat, Some(ann));
    let refused = rejected(game.answer(true, Answerer::Player).unwrap());
    assert_eq!(refused, "Only the GM can answer this.");

    // No: thrown again, and accepted.
    let outcome = game.answer(false, Answerer::Gm).unwrap();
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    let (_, question) = throw(&game).unwrap();
    assert!(question.contains("as the GM asked"), "{question}");
    let outcome = enter(&mut game, &[12]);
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    accepted(game.answer(true, Answerer::Gm).unwrap());
    assert_eq!(game.attribute(ann, "SWUNG").unwrap(), Value::whole(12));

    // What the GM enters for a player needs no accepting.
    let outcome = game.submit("swing", &Inputs::new()).unwrap();
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    let id = game.prompt_id().unwrap();
    accepted(game.enter_faces(id, &[3], Answerer::Gm).unwrap());
    assert_eq!(game.attribute(ann, "SWUNG").unwrap(), Value::whole(3));
}

/// A restart or an undo abandons a tick waiting at a Prompt, and the
/// Timeline says what started it, as the action is recorded only as its
/// tick completes (see How a stopped tick is kept: replay in docs/engine/rolls.md).
#[test]
fn a_tick_abandoned_while_it_waits_is_on_the_timeline() {
    let mut game = game();
    let ann = id(&game, "ann");
    accepted(game.submit("swing", &Inputs::new()).unwrap());
    own_dice(&mut game, ann);
    let outcome = game.submit("swing", &Inputs::new()).unwrap();
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    let prompt = game.prompt_id().unwrap();
    let tick = game.world().tick;
    accepted(game.undo(*tick).unwrap());
    let abandoned = |game: &Game<MemoryStorage>| -> Vec<(Option<u64>, String)> {
        game.timeline()
            .unwrap()
            .iter()
            .filter_map(|e| match &e.kind {
                EntryKind::Abandoned { start, .. } => match &**start {
                    TickStart::Action { action, .. } => Some((e.cause, action.clone())),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    };
    assert_eq!(abandoned(&game), [(Some(prompt), "swing".to_string())]);
    assert!(game.prompt().is_none());

    // The undo took own dice back with it.
    own_dice(&mut game, ann);
    let outcome = game.submit("swing", &Inputs::new()).unwrap();
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    let again = game.prompt_id().unwrap();
    game.restart().unwrap();
    assert_eq!(abandoned(&game)[1], (Some(again), "swing".to_string()));
    let next = game
        .timeline()
        .unwrap()
        .iter()
        .position(|e| e.cause == Some(again));
    let restarted = &game.timeline().unwrap()[next.unwrap() + 1];
    assert!(
        matches!(restarted.kind, EntryKind::Lifecycle { .. }),
        "{restarted:?}"
    );
}
