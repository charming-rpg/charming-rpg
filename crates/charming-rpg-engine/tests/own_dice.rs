//! Real dice: a player answering an ask with their own dice, each throw of
//! their rolls stopping the tick for the faces they rolled, checked against
//! the dice, and the GM rolling by the generator instead (see Real dice in
//! docs/engine/randomness.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind, RollRecord};
use charming_rpg_engine::world::{EntityId, Inputs, Value};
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
  attribute "TOTAL" {
    type    = number
    default = 0
  }
  attribute "JEER" {
    type    = number
    default = 0
  }
}

roll_tag "lucky" {}
roll_tag "blessed" {}
roll_tag "boosted" {}
symbol "skull" {}

# A d6 with a skull on the 1
die "omen" {
  faces = [{ value = 1, symbols = [skull] }, 2, 3, 4, 5, 6]
}

event "prodded" {}

# A 1 is thrown again, once
rule "lucky" {
  on    = engine.roll_made
  rolls = [lucky]
  effect "reroll" {
    roll = trigger.roll
    dice = each.face == 1 && length(each.rerolls) == 0
    keep = "new"
  }
}

# Dice a modifier adds, before the roll's moment
roll_modifier "bless" {
  applies_to = being
  rolls      = [blessed]
  add        = "1d4"
}

# Dice a rule adds, in the roll's moment
rule "boost" {
  on    = engine.roll_made
  rolls = [boosted]
  effect "add_to_roll" {
    roll = trigger.roll
    add  = "1d6"
  }
}

ask "aid" {
  label    = "Aid"
  for      = being
  question = "Aid"

  roll "aid" {
    dice = "1d20"
    tags = [roll_tag.blessed, roll_tag.boosted]
  }

  effect "set" {
    attribute = self.TOTAL
    value     = roll.aid.total
  }
}

procedure "jeer" {
  roll "jeer" {
    dice = "1d20"
  }
  result {
    total = roll.jeer.total
  }
}

# Someone else's roll, in the same tick
rule "jeer" {
  applies_to = being
  on         = prodded
  effect "jeer" "it" {}
  effect "set" {
    attribute = self.JEER
    value     = call.it.total
  }
}

ask "try" {
  label    = "Try"
  for      = being
  question = "Try it"

  roll "try" {
    dice     = "2d20kh1"
    tags     = [roll_tag.lucky]
    succeeds = this.total >= 10
  }

  message = "${self.name} tries: ${roll.try.total}."

  effect "set" {
    attribute = self.TOTAL
    value     = roll.try.total
  }
}

ask "burst" {
  label    = "Burst"
  for      = being
  question = "Burst"

  roll "burst" {
    dice = "1d6!"
  }

  effect "set" {
    attribute = self.TOTAL
    value     = roll.burst.total
  }
}

ask "omen" {
  label    = "Omen"
  for      = being
  question = "Read the omen"

  roll "omen" {
    dice = "1d[omen]"
  }

  effect "set" {
    attribute = self.TOTAL
    value     = roll.omen.symbols.skull
  }
}

ask "prod" {
  label    = "Prod"
  for      = being
  question = "Prod the goblin"

  roll "poke" {
    dice = "1d20"
  }

  effect "set" {
    attribute = self.TOTAL
    value     = roll.poke.total
  }
  effect "emit" {
    event  = prodded
    target = entity.goblin
  }
}

scenario "t" {
  name    = "T"
  system  = s
  players = [ann]
}
entity "deck" {
  type = place
}
entity "ann" {
  type     = being
  name     = "Ann"
  location = deck
}
entity "goblin" {
  type     = being
  name     = "Goblin"
  location = deck
}
"#;

/// A game where Ann is asked `ask`, and answers it with her own dice.
fn answered_by_hand(ask: &str) -> (Game<MemoryStorage>, EntityId, Outcome) {
    let mut game = world(GAME, 1);
    let ann = id(&game, "ann");
    accepted(game.ask(ask, &[ann], BTreeMap::new()).unwrap());
    let asked = game.open_asks(Viewer::gm(None))[0].asked;
    let outcome = game
        .answer_ask_by_hand(asked, ann, &Inputs::new(), Answerer::Player)
        .unwrap();
    (game, ann, outcome)
}

fn enter(game: &mut Game<MemoryStorage>, faces: &[u32]) -> Outcome {
    let prompt = game.prompt_id().unwrap();
    game.enter_faces(prompt, faces, Answerer::Player).unwrap()
}

fn read(game: &Game<MemoryStorage>, who: EntityId, attribute: &str) -> Value {
    game.attribute(who, attribute).unwrap()
}

/// The last roll named `name`, and the generator before and after it.
fn roll(game: &Game<MemoryStorage>, name: &str) -> (RollRecord, u64, u64) {
    game.timeline()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            EntryKind::Roll {
                name: n,
                record,
                rng_before,
                rng_after,
                ..
            } if n == name => Some(((**record).clone(), *rng_before, *rng_after)),
            _ => None,
        })
        .unwrap()
}

#[test]
fn each_throw_stops_for_the_faces_the_player_rolled() {
    let (mut game, ann, outcome) = answered_by_hand("try");
    // The dice are the roll's as it is made: two d20s, for advantage.
    assert_eq!(
        outcome,
        Outcome::Waiting {
            question: "Waiting for Ann: Roll 2d20 for try".into()
        }
    );
    let summary = game.summary_as(Viewer::player(Some(ann)));
    let prompt = summary.prompt.unwrap();
    let dice: Vec<&str> = prompt.dice.iter().map(|d| d.die.as_str()).collect();
    assert_eq!(dice, ["d20", "d20"]);

    accepted(enter(&mut game, &[14, 3]));
    assert_eq!(read(&game, ann, "TOTAL"), Value::whole(14));
    let (record, before, after) = roll(&game, "try");
    let faces: Vec<i64> = record.dice.iter().map(|d| d.face).collect();
    assert_eq!(faces, [14, 3]);
    assert!(
        record
            .dice
            .iter()
            .all(|d| d.entered == Some(Answerer::Player))
    );
    assert_eq!(before, after, "the generator is not drawn for them");
    assert!(
        record.steps.iter().any(|s| s.detail.ends_with("by hand")),
        "{:?}",
        record.steps
    );
}

#[test]
fn faces_which_do_not_fit_the_dice_are_refused_and_asked_for_again() {
    let (mut game, _, _) = answered_by_hand("try");
    let prompt = game.prompt_id().unwrap();
    let too_high = rejected(enter(&mut game, &[21, 3]));
    assert!(too_high.contains("no face 21"), "{too_high}");
    let too_few = rejected(enter(&mut game, &[14]));
    assert!(too_few.contains("wants 2 faces"), "{too_few}");
    let yes = rejected(game.answer(true, Answerer::Player).unwrap());
    assert!(yes.contains("not yes or no"), "{yes}");
    assert_eq!(game.prompt_id(), Some(prompt), "it still waits");
    let wrong = rejected(
        game.enter_faces(prompt + 1, &[14, 3], Answerer::Player)
            .unwrap(),
    );
    assert!(wrong.contains("answered already"), "{wrong}");
}

#[test]
fn a_reroll_asks_for_the_new_die() {
    let (mut game, ann, _) = answered_by_hand("try");
    let again = enter(&mut game, &[1, 5]);
    assert_eq!(
        again,
        Outcome::Waiting {
            question: "Waiting for Ann: Roll 1d20 for try, again".into()
        }
    );
    accepted(enter(&mut game, &[17]));
    assert_eq!(read(&game, ann, "TOTAL"), Value::whole(17));
    let (record, before, after) = roll(&game, "try");
    assert_eq!(record.dice[0].rerolls, [1]);
    assert_eq!(before, after);
}

#[test]
fn an_explosion_asks_for_the_die_it_adds() {
    let (mut game, ann, outcome) = answered_by_hand("burst");
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    let more = enter(&mut game, &[6]);
    assert_eq!(
        more,
        Outcome::Waiting {
            question: "Waiting for Ann: Roll 1d6 for burst, as a die exploded".into()
        }
    );
    accepted(enter(&mut game, &[2]));
    assert_eq!(read(&game, ann, "TOTAL"), Value::whole(8));
    let (record, _, _) = roll(&game, "burst");
    assert_eq!(record.dice[1].exploded_from, Some(0));
}

#[test]
fn a_declared_die_is_given_by_its_face() {
    let (mut game, ann, _) = answered_by_hand("omen");
    let prompt = game.summary_as(Viewer::player(Some(ann))).prompt.unwrap();
    assert_eq!(prompt.dice[0].die, "d[omen]");
    assert_eq!(prompt.dice[0].faces, ["1 skull", "2", "3", "4", "5", "6"]);
    accepted(enter(&mut game, &[1]));
    assert_eq!(read(&game, ann, "TOTAL"), Value::whole(1));
}

#[test]
fn the_gm_can_roll_by_the_generator_instead() {
    let (mut game, ann, _) = answered_by_hand("try");
    let prompt = game.prompt_id().unwrap();
    accepted(game.roll_by_generator(prompt, Answerer::Gm).unwrap());
    let (record, before, after) = roll(&game, "try");
    assert!(record.dice.iter().all(|d| d.entered.is_none()));
    assert_ne!(before, after);
    let log = game.event_log_after_for(0, Viewer::player(Some(ann)));
    assert!(
        log.iter().any(|l| l == "(The GM rolled for Ann.)"),
        "{log:?}"
    );

    // Cancelling the wait does the same.
    let (mut game, _, _) = answered_by_hand("try");
    accepted(game.cancel_prompt().unwrap());
    let (record, _, _) = roll(&game, "try");
    assert!(record.dice.iter().all(|d| d.entered.is_none()));
}

#[test]
fn only_the_asked_entitys_rolls_are_thrown_by_hand() {
    let (mut game, ann, outcome) = answered_by_hand("prod");
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    // The goblin's roll in the same tick is the generator's, so nothing
    // more is asked.
    accepted(enter(&mut game, &[12]));
    assert_eq!(read(&game, ann, "TOTAL"), Value::whole(12));
    let goblin = id(&game, "goblin");
    let (jeer, before, after) = roll(&game, "jeer");
    assert!(jeer.dice[0].entered.is_none());
    assert_ne!(before, after);
    assert_eq!(read(&game, goblin, "JEER"), Value::whole(jeer.dice[0].face));
}

#[test]
fn undo_takes_back_an_answer_by_hand_and_the_ask_waits_again() {
    let (mut game, ann, _) = answered_by_hand("try");
    let tick = game.world().tick + 1;
    accepted(enter(&mut game, &[14, 3]));
    accepted(game.undo(tick).unwrap());
    assert_eq!(read(&game, ann, "TOTAL"), Value::whole(0));
    assert_eq!(game.open_asks(Viewer::gm(None)).len(), 1);
}

#[test]
fn dice_added_to_the_roll_are_thrown_by_hand_too() {
    let (mut game, ann, outcome) = answered_by_hand("aid");
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    let bless = enter(&mut game, &[10]);
    assert_eq!(
        bless,
        Outcome::Waiting {
            question: "Waiting for Ann: Roll 1d4 for aid".into()
        }
    );
    let boost = enter(&mut game, &[3]);
    assert_eq!(
        boost,
        Outcome::Waiting {
            question: "Waiting for Ann: Roll 1d6 for aid".into()
        }
    );
    accepted(enter(&mut game, &[5]));
    assert_eq!(read(&game, ann, "TOTAL"), Value::whole(18));
    let (record, before, after) = roll(&game, "aid");
    assert!(record.dice.iter().all(|d| d.entered.is_some()));
    assert_eq!(before, after);
}

/// Only one roll waits at a time, so a second ask is refused in the game's
/// words, saying whose roll waits and for what, not with the program's
/// "Prompt".
#[test]
fn a_second_ask_is_refused_saying_whose_roll_waits() {
    let (mut game, ann, _) = answered_by_hand("try");
    let again = rejected(game.ask("try", &[ann], BTreeMap::new()).unwrap());
    assert_eq!(
        again,
        "Ann's question waits: Roll 2d20 for try. Answer it first, as only one question waits at a time."
    );
    assert!(!again.contains("Prompt"), "{again}");
}

/// The summary's Prompt says which seat plays the one it waits on, so the page says who answers
/// (see Who answers in ENGINE.md). Whether a seat has a holder is the
/// server's to say.
#[test]
fn a_waiting_roll_says_who_answers() {
    let (game, ann, _) = answered_by_hand("try");
    let prompt = game.summary_as(Viewer::gm(None)).prompt.unwrap();
    assert_eq!(prompt.seat, Some(ann));
    assert_eq!(prompt.answers, "", "a seat's holder is the server's to say");
}
