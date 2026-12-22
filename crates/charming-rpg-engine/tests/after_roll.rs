//! Changing a roll after it is made, reactions and Prompts (see Rolls in docs/engine/rolls.md), in a
//! small game system, so each feature is shown on its own.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::{Answerer, Entry, EntryKind, RollRecord};
use charming_rpg_engine::world::Value;
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{act, number, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"

  time {
    unit   = "round"
    event  = round_passes
    action = 0
  }
}
entity_type "being" {
  attribute "REACTIONS" {
    type    = number
    default = 1
  }
  attribute "GUARD" {
    type    = number
    default = 0
  }
}
entity_type "place" {}
event "round_passes" {}
roll_tag "skill" {}
roll_tag "fixed" {}
roll_tag "late" {}
roll_tag "lucky" {}
roll_tag "plus" {}
roll_tag "deep" {}
roll_tag "guarded" {}
roll_tag "watched" {}

procedure "attempt" {
  param "tags" {}
  roll "check" {
    dice     = "1d100"
    tags     = param.tags
    succeeds = this.total <= 50
  }
  result {
    success = roll.check.succeeded
  }
}

# A roll which reads what may change in its moment
procedure "guarded_attempt" {
  param "tags" {}
  roll "check" {
    dice     = "1d100"
    tags     = param.tags
    succeeds = this.total <= 50 - self.GUARD
  }
}
action "guarded" {
  label = "Guarded"
  actor = being
  effect "guarded_attempt" "t" {
    tags = [roll_tag.guarded]
  }
}
action "watched" {
  label = "Watched"
  actor = being
  effect "guarded_attempt" "t" {
    tags = [roll_tag.watched]
  }
}

action "try" {
  label = "Try"
  actor = being
  effect "attempt" "t" {
    tags = [roll_tag.skill]
  }
}
action "fixed" {
  label = "Fixed"
  actor = being
  effect "attempt" "t" {
    tags = [roll_tag.fixed, roll_tag.late]
  }
}
action "lucky" {
  label = "Lucky"
  actor = being
  effect "attempt" "t" {
    tags = [roll_tag.lucky, roll_tag.plus]
  }
}
action "deep" {
  label = "Deep"
  actor = being
  effect "attempt" "t" {
    tags = [roll_tag.deep]
  }
}
action "rest" {
  label = "Rest"
  actor = being
  effect "request_time" {
    amount = 2
  }
}

# Automatic changes
rule "fix" {
  on   = engine.roll_made
  rolls = [fixed]
  effect "replace_roll" {
    roll  = trigger.roll
    value = 99
  }
}
rule "late" {
  on   = engine.roll_resolved
  rolls = [late]
  effect "replace_roll" {
    roll  = trigger.roll
    value = 1
  }
}
rule "lucky" {
  on   = engine.roll_made
  rolls = [lucky]
  effect "reroll" {
    roll = trigger.roll
    dice = length(each.rerolls) == 0
    keep = "lower"
  }
}
rule "plus" {
  on   = engine.roll_made
  rolls = [plus]
  effect "add_to_roll" {
    roll = trigger.roll
    add  = "1d6"
  }
}
# What the roll reads changes after its outcome: by enough to turn it, and
# by too little
rule "guard" {
  applies_to = being
  on         = engine.roll_resolved
  rolls      = [guarded]
  effect "set" {
    attribute = self.GUARD
    value     = 20
  }
}
rule "watch" {
  applies_to = being
  on         = engine.roll_resolved
  rolls      = [watched]
  effect "set" {
    attribute = self.GUARD
    value     = 10
  }
}
# A roll in the moment of a roll, for ever
rule "dig" {
  applies_to = being
  on         = engine.roll_made
  rolls      = [deep]
  effect "attempt" {
    tags = [roll_tag.deep]
  }
}
# Each round, a roll
rule "round_roll" {
  applies_to = being
  on         = round_passes
  effect "attempt" {
    tags = [roll_tag.skill]
  }
}

reaction "boost" {
  actor = being
  on    = engine.roll_made
  rolls = [skill]
  when  = trigger.roll.roller == self

  costs {
    REACTIONS = 1
  }

  label   = "Boost? Rolled ${trigger.roll.total}."
  message = "${self.name} boost!"

  effect "add_to_roll" {
    roll   = trigger.roll
    add    = -30
    source = self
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
"#;

fn game() -> Game<MemoryStorage> {
    world(GAME, 0)
}

/// The last roll on the Timeline.
fn last_roll(game: &Game<MemoryStorage>) -> RollRecord {
    game.timeline()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            EntryKind::Roll { record, .. } => Some(*record.clone()),
            _ => None,
        })
        .unwrap()
}

fn reactions(game: &Game<MemoryStorage>) -> Value {
    game.attribute(game.by_key("hero").unwrap(), "REACTIONS")
        .unwrap()
}

#[test]
fn a_change_after_the_outcome_works_it_out_again() {
    let mut game = game();
    assert!(matches!(act(&mut game, "fixed"), Outcome::Accepted { .. }));
    let roll = last_roll(&game);
    // Replaced with 99 before the outcome (a failure), then with 1 after it.
    let steps: Vec<(String, &str)> = roll
        .steps
        .iter()
        .map(|s| (s.kind.to_string(), s.detail.as_str()))
        .collect();
    assert_eq!(
        steps,
        [
            ("rolled".to_string(), "1d100: 36"),
            ("replaced".to_string(), "36 -> 99"),
            ("outcome".to_string(), "failure"),
            ("replaced".to_string(), "99 -> 1"),
        ]
    );
    assert_eq!(roll.total, number(1));
    assert_eq!(roll.succeeded, Some(true));
    let timeline = game.timeline().unwrap();
    let changes: Vec<&str> = timeline
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::RollChanged { step, .. } => Some(step.source.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(changes, ["rule fix", "rule late"]);
}

/// A rule after the outcome changing what the roll reads, such as the AC
/// it is against, decides it again, and records the first outcome only if
/// the new one differs.
#[test]
fn a_change_to_what_a_roll_reads_after_its_outcome_decides_it_again() {
    let steps = |roll: &RollRecord| -> Vec<(String, String)> {
        roll.steps
            .iter()
            .map(|s| (s.kind.to_string(), s.detail.clone()))
            .collect()
    };
    // 36 against 50 succeeds; against 30, once the guard is up, it fails.
    let mut game = game();
    act(&mut game, "guarded");
    let roll = last_roll(&game);
    assert_eq!(roll.succeeded, Some(false));
    assert_eq!(
        steps(&roll),
        [
            ("rolled".to_string(), "1d100: 36".to_string()),
            ("outcome".to_string(), "success".to_string()),
        ]
    );
    // Against 40 it still succeeds, so nothing more is recorded.
    let mut watched = self::game();
    act(&mut watched, "watched");
    let roll = last_roll(&watched);
    assert_eq!(roll.succeeded, Some(true));
    assert_eq!(
        steps(&roll),
        [("rolled".to_string(), "1d100: 36".to_string())]
    );
}

#[test]
fn a_reroll_keeps_the_lower_and_added_dice_are_recorded() {
    let mut game = game();
    act(&mut game, "lucky");
    let roll = last_roll(&game);
    let own = &roll.dice[0];
    assert_eq!(own.rerolls, [36], "the first face is kept in its history");
    assert!(own.face <= 36, "keep lower");
    let added = &roll.dice[1];
    assert_eq!(added.sides, 6);
    assert_eq!(added.source.as_deref(), Some("rule plus"));
    assert_eq!(roll.total, number(own.face + added.face));
    assert_eq!(roll.natural, number(own.face));
}

#[test]
fn a_reaction_stops_the_tick_until_the_player_answers() {
    let mut game = game();
    let Outcome::Waiting { question } = act(&mut game, "try") else {
        panic!("no Prompt");
    };
    assert_eq!(question, "Waiting for Hero: Boost? Rolled 36.");
    // Nothing was committed, and nothing else is accepted.
    assert_eq!(game.world().tick, 0);
    let Outcome::Rejected { reason } = act(&mut game, "try") else {
        panic!("an action was accepted while waiting");
    };
    assert!(reason.starts_with("Waiting for Hero: Boost?"), "{reason}");

    assert!(matches!(
        game.answer(true, Answerer::Player).unwrap(),
        Outcome::Accepted { .. }
    ));
    assert!(game.prompt().is_none());
    assert_eq!(reactions(&game), Value::whole(0), "the cost was paid");
    let roll = last_roll(&game);
    assert_eq!(roll.total, number(6), "36 - 30");
    assert_eq!(roll.succeeded, Some(true));
    assert!(game.event_log().contains(&"Hero boost!".to_string()));
    let timeline = game.timeline().unwrap();
    let reaction = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::Reaction { .. }))
        .unwrap();
    assert!(matches!(
        reaction.kind,
        EntryKind::Reaction {
            yes: true,
            by: Answerer::Player,
            ..
        }
    ));

    // With no reaction left, it cannot be paid for, so it is not offered.
    assert!(matches!(act(&mut game, "try"), Outcome::Accepted { .. }));
}

#[test]
fn the_rerun_matches_the_run_which_stopped() {
    let mut game = game();
    act(&mut game, "try");
    let stopped: Vec<Entry> = game.stopped_run().to_vec();
    assert!(!stopped.is_empty());
    game.answer(false, Answerer::Player).unwrap();
    // The committed tick starts with the same entries as the stopped run,
    // up to the Prompt, apart from their ids.
    let first = game
        .timeline()
        .unwrap()
        .iter()
        .position(|e| matches!(e.kind, EntryKind::Action { .. }))
        .unwrap();
    let tick = &game.timeline().unwrap()[first..first + stopped.len()];
    // An entry's origin, which is an entry number as its cause is, taken
    // out of its kind to be compared apart.
    let origin = |e: &Entry| {
        let mut kind = e.kind.clone();
        let origin = match &mut kind {
            EntryKind::Event { origin, .. }
            | EntryKind::RuleRun { origin, .. }
            | EntryKind::Roll { origin, .. } => origin.take(),
            _ => None,
        };
        (kind, origin)
    };
    let shape = |e: &Entry| {
        (
            e.tick,
            e.pass,
            e.sequence,
            e.actor.clone(),
            e.target,
            origin(e).0,
        )
    };
    let offset = tick[0].id - stopped[0].id;
    for (a, b) in stopped.iter().zip(tick) {
        assert_eq!(shape(a), shape(b));
        assert_eq!(a.cause.map(|c| c + offset), b.cause);
        assert_eq!(origin(a).1.map(|o| o + offset), origin(b).1);
    }
    assert!(matches!(
        game.timeline().unwrap()[first + stopped.len()].kind,
        EntryKind::Reaction { yes: false, .. }
    ));
    assert_eq!(last_roll(&game).total, number(36), "a no changes nothing");
}

#[test]
fn the_gm_can_answer_for_the_player() {
    let mut by_player = game();
    act(&mut by_player, "try");
    by_player.answer(true, Answerer::Player).unwrap();

    let mut by_gm = game();
    act(&mut by_gm, "try");
    by_gm.answer(true, Answerer::Gm).unwrap();
    assert_eq!(last_roll(&by_gm), last_roll(&by_player), "the same result");
    assert_eq!(reactions(&by_gm), Value::whole(0), "the character paid");
    assert!(
        by_gm
            .event_log()
            .contains(&"(GM answered yes for Hero: boost)".to_string()),
        "{:?}",
        by_gm.event_log()
    );
    let timeline = by_gm.timeline().unwrap();
    let answered = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::Answered { .. }))
        .unwrap();
    assert_eq!(answered.actor, "GM");
    assert_eq!(answered.target, by_gm.by_key("hero"));

    let mut cancelled = game();
    act(&mut cancelled, "try");
    cancelled.cancel_prompt().unwrap();
    assert_eq!(reactions(&cancelled), Value::whole(1));
    assert!(
        cancelled
            .event_log()
            .contains(&"(GM answered no for Hero: boost)".to_string())
    );
}

/// The Event Log says a reaction in words, as a player reads it, not as the
/// game keys it.
#[test]
fn the_log_says_a_reaction_in_words() {
    let mut game = world(&GAME.replace("boost", "big_boost"), 0);
    act(&mut game, "try");
    game.answer(true, Answerer::Gm).unwrap();
    assert!(
        game.event_log()
            .contains(&"(GM answered yes for Hero: big boost)".to_string()),
        "{:?}",
        game.event_log()
    );
}

#[test]
fn a_stopped_tick_survives_quitting_and_resuming() {
    let mut game = game();
    act(&mut game, "try");
    let storage = game.storage().clone();
    let mut resumed = Game::resume(storage, Box::new(FixedClock(0))).unwrap();
    assert!(resumed.prompt().is_some());
    assert!(matches!(
        resumed.answer(true, Answerer::Player).unwrap(),
        Outcome::Accepted { .. }
    ));
    game.answer(true, Answerer::Player).unwrap();
    assert_eq!(last_roll(&resumed), last_roll(&game));
}

#[test]
fn a_rerun_which_reaches_a_different_question_is_abandoned() {
    let mut game = game();
    act(&mut game, "try");
    let mut storage = game.storage().clone();
    // As if the engine had changed while the tick was stopped.
    let stopped = storage.world.as_mut().unwrap().stopped.as_mut().unwrap();
    stopped.prompt.key.roll = "check: 99".into();
    let mut game = Game::resume(storage, Box::new(FixedClock(0))).unwrap();
    let Outcome::Halted { reason } = game.answer(true, Answerer::Player).unwrap() else {
        panic!("the rerun was not halted");
    };
    assert!(reason.contains("reached a different question"), "{reason}");
    assert!(game.prompt().is_none(), "nothing is left waiting");
    assert_eq!(game.world().tick, 0);
    assert!(matches!(act(&mut game, "fixed"), Outcome::Accepted { .. }));
}

#[test]
fn a_round_can_stop_at_a_prompt_and_the_rest_of_the_time_passes_after() {
    let mut game = game();
    // Rest asks for 2 rounds, and each round makes a roll.
    let Outcome::Waiting { .. } = act(&mut game, "rest") else {
        panic!("round 1's roll did not ask");
    };
    assert_eq!(game.world().time.now, 0);
    // Yes spends the reaction, so round 2's roll does not ask.
    assert!(matches!(
        game.answer(true, Answerer::Player).unwrap(),
        Outcome::Accepted { .. }
    ));
    assert_eq!(game.world().time.now, 2);
    assert!(game.time_request().is_none());
}

#[test]
fn rolls_inside_rolls_stop_at_the_limit() {
    let mut game = game();
    let Outcome::Halted { reason } = act(&mut game, "deep") else {
        panic!("no halt");
    };
    assert!(reason.contains("more than 10 deep"), "{reason}");
}

#[test]
fn an_answer_names_the_prompt_it_answers() {
    let mut game = game();
    assert!(matches!(
        game.answer_prompt(1, true, &Default::default(), Answerer::Player).unwrap(),
        Outcome::Rejected { reason } if reason == "Nothing is waiting for an answer."
    ));
    act(&mut game, "try");
    let first = game.prompt_id().unwrap();
    assert!(matches!(
        game.timeline()
            .unwrap()
            .iter()
            .find(|e| e.id == first)
            .unwrap()
            .kind,
        EntryKind::Prompted { .. }
    ));
    game.answer_prompt(first, false, &Default::default(), Answerer::Player)
        .unwrap();
    assert_eq!(game.prompt_id(), None);

    // A second Prompt, then an answer meant for the first, e.g. sent late
    // over a network. It is refused, and the second still waits.
    act(&mut game, "try");
    let second = game.prompt_id().unwrap();
    assert_ne!(first, second);
    let Outcome::Rejected { reason } = game
        .answer_prompt(first, true, &Default::default(), Answerer::Gm)
        .unwrap()
    else {
        panic!("a late answer was accepted");
    };
    assert_eq!(
        reason,
        "That question has been answered already. Waiting for Hero: Boost? Rolled 1."
    );
    assert_eq!(game.prompt_id(), Some(second));
    assert_eq!(reactions(&game), Value::whole(1), "nothing was paid");

    assert!(matches!(
        game.answer_prompt(second, true, &Default::default(), Answerer::Player)
            .unwrap(),
        Outcome::Accepted { .. }
    ));
    assert_eq!(reactions(&game), Value::whole(0));
}

#[test]
fn a_prompt_keeps_its_id_after_resuming() {
    let mut game = game();
    act(&mut game, "try");
    let id = game.prompt_id().unwrap();
    let mut resumed = Game::resume(game.storage().clone(), Box::new(FixedClock(0))).unwrap();
    assert_eq!(resumed.prompt_id(), Some(id));
    assert!(matches!(
        resumed
            .answer_prompt(id, true, &Default::default(), Answerer::Player)
            .unwrap(),
        Outcome::Accepted { .. }
    ));
}

#[test]
fn the_summary_shows_the_waiting_prompt() {
    let mut game = game();
    assert_eq!(game.summary().prompt, None);
    act(&mut game, "try");
    let summary = game.summary();
    let prompt = summary.prompt.unwrap();
    assert_eq!(prompt.id, game.prompt_id().unwrap());
    assert_eq!(prompt.actor, game.by_key("hero"));
    assert_eq!(prompt.reaction, "boost");
    assert_eq!(prompt.question, "Boost? Rolled 36.");
    assert_eq!(prompt.waiting, "Waiting for Hero: Boost? Rolled 36.");
    assert_eq!(
        summary.last_entry, prompt.id,
        "the Prompt is the last entry"
    );
    assert_eq!(summary.tick, 0, "the stopped tick is not committed");
}

#[test]
fn a_tag_worked_out_in_play_must_be_a_roll_tag() {
    // A tag given as text, through a procedure's parameter, is found only in
    // play, as the action is worked out, and refused there rather than match
    // no modifier and say nothing (see References to blocks in docs/dsl/language-rules.md).
    let text = GAME.replace(
        "    tags = [roll_tag.deep]\n  }\n}\naction \"rest\"",
        "    tags = [\"deap\"]\n  }\n}\naction \"rest\"",
    );
    assert_ne!(text, GAME, "test setup");
    let mut game = world(&text, 0);
    match act(&mut game, "deep") {
        Outcome::Rejected { reason } => assert!(
            reason.contains("`tags` must be a list of roll tags, but it has text"),
            "{reason}"
        ),
        other => panic!("expected the action to be refused, got {other:?}"),
    }
}

/// `set_outcome` decides a roll's outcome whatever its dice, as a monster's
/// Legendary Resistance turns a failed save into a success: 99 is a
/// failure, and set after the outcome, it is a success, which working the
/// outcome out again keeps (see Changing a roll in docs/dsl/rolls.md).
#[test]
fn set_outcome_decides_a_roll_whatever_its_dice() {
    let text = GAME.replace(
        "rule \"late\" {",
        r#"roll_tag "legend" {}
action "legend" {
  label = "Legend"
  actor = being
  effect "attempt" "t" {
    tags = [roll_tag.legend]
  }
}
rule "resists" {
  on    = engine.roll_resolved
  rolls = [legend]
  when  = !trigger.roll.succeeded
  effect "replace_roll" {
    roll  = trigger.roll
    value = 99
  }
  effect "set_outcome" {
    roll      = trigger.roll
    succeeded = true
  }
}
rule "late" {"#,
    );
    for seed in 0..8 {
        let mut game = world(&text, seed);
        assert!(matches!(act(&mut game, "legend"), Outcome::Accepted { .. }));
        let roll = last_roll(&game);
        assert_eq!(roll.succeeded, Some(true), "seed {seed}");
        if roll.total == number(99) {
            assert_eq!(roll.decided, Some(true));
            let decided = roll.steps.iter().any(|s| s.kind.to_string() == "decided");
            assert!(decided, "{:?}", roll.steps);
        }
    }
}

/// A reaction whose label needs the act it answers (Counterspell's names the
/// spell) is named by the question it asked, not by its key: "Cast Shield on
/// the roll", not "boost".
#[test]
fn the_log_names_a_reaction_whose_label_needs_its_trigger_by_its_question() {
    let mut game = world(
        &GAME.replace(
            "\"Boost? Rolled ${trigger.roll.total}.\"",
            "\"Cast Shield on ${trigger.roll.roller.name}'s roll?\"",
        ),
        0,
    );
    act(&mut game, "try");
    game.answer(true, Answerer::Gm).unwrap();
    assert!(
        game.event_log()
            .contains(&"(GM answered yes for Hero: Cast Shield on Hero's roll)".to_string()),
        "{:?}",
        game.event_log()
    );
}

/// A reaction named as a thing, not asked, is its label without the
/// question mark: "Cast Shield" for "Cast Shield?", in the Event Log and on
/// the Timeline. The prompt itself stays the question.
#[test]
fn a_reaction_is_named_by_its_label_without_the_question() {
    let mut game = world(
        &GAME.replace(
            "\"Boost? Rolled ${trigger.roll.total}.\"",
            "\"Cast Shield?\"",
        ),
        0,
    );
    act(&mut game, "try");
    let waiting = format!("{:?}", game.prompt().unwrap().question);
    assert!(waiting.contains("Cast Shield?"), "{waiting}");
    game.answer(true, Answerer::Gm).unwrap();
    assert!(
        game.event_log()
            .contains(&"(GM answered yes for Hero: Cast Shield)".to_string()),
        "{:?}",
        game.event_log()
    );
    let timeline = game.timeline().unwrap();
    let said: Vec<String> = timeline
        .iter()
        .filter(|e| e.kind.name() == "reaction")
        .filter_map(|e| game.entry_words(e))
        .collect();
    assert!(said.iter().any(|l| l.contains("Cast Shield")), "{said:?}");
    assert!(!said.iter().any(|l| l.contains("boost")), "{said:?}");
}
