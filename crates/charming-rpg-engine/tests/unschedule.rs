//! A scheduled event which can be cancelled, by its key, and the request for
//! time asked for with it (see `unschedule` in docs/dsl/effects.md), in a small game of
//! its own.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{EntryKind, TimeAnswer};
use charming_rpg_engine::world::Value;
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{accepted, act, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"

  time {
    unit   = "round"
    event  = round_passes
    action = 1
  }
}
entity_type "being" {
  attribute "RESTED" {
    type    = number
    default = 0
  }
}
entity_type "place" {}
event "round_passes" {}
event "rested" {}

# A rest: 100 rounds asked for at length, and its end scheduled for the last
action "rest" {
  label = "Rest"
  actor = being
  takes = 0
  effect "schedule" {
    event  = rested
    target = self
    after  = 100
    key    = ["rest", self]
  }
  effect "request_time" {
    amount = 100
    reason = "a rest"
    long   = true
    key    = ["rest", self]
  }
}
# Another rest, kept apart by its key
action "doze" {
  label = "Doze"
  actor = being
  takes = 0
  effect "schedule" {
    event  = rested
    target = self
    after  = 50
    key    = ["doze", self]
  }
  effect "request_time" {
    amount = 50
    reason = "a doze"
    key    = ["doze", self]
  }
}
action "wake_up" {
  label = "Wake up"
  actor = being
  takes = 0
  effect "unschedule" {
    key = ["rest", self]
  }
}
action "wake_from_doze" {
  label = "Wake from a doze"
  actor = being
  takes = 0
  effect "unschedule" {
    key = ["doze", self]
  }
}
# Asks for the rest and cancels it in one tick
action "rest_and_wake" {
  label = "Rest and wake"
  actor = being
  takes = 0
  effect "schedule" {
    event  = rested
    target = self
    after  = 100
    key    = "rest"
  }
  effect "request_time" {
    amount = 100
    reason = "a rest"
    long   = true
    key    = "rest"
  }
  effect "unschedule" {
    key = "rest"
  }
}
# A fight's round, which nothing cancels
action "fight_round" {
  label = "A round of a fight"
  actor = being
  takes = 0
  effect "request_time" {
    amount = 1
    reason = "a round"
  }
}

rule "rested" {
  applies_to = being
  on         = rested

  effect "change" {
    attribute = self.RESTED
    by        = 1
  }
}

scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
  gm     = "GM_MODE"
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

fn game(gm: &str) -> Game<MemoryStorage> {
    world(&GAME.replace("GM_MODE", gm), 0)
}

fn rested(game: &Game<MemoryStorage>, key: &str) -> String {
    match game.attribute(game.by_key(key).unwrap(), "RESTED").unwrap() {
        Value::Number(n) => n.to_string(),
        other => panic!("RESTED is {other:?}"),
    }
}

fn now(game: &Game<MemoryStorage>) -> u64 {
    *game.world().time.now
}

fn count(game: &Game<MemoryStorage>, f: impl Fn(&EntryKind) -> bool) -> usize {
    game.timeline()
        .unwrap()
        .iter()
        .filter(|e| f(&e.kind))
        .count()
}

#[test]
fn a_rest_cancelled_never_ends_and_its_request_for_time_goes() {
    let mut game = game("manual");
    act(&mut game, "rest");
    assert_eq!(game.world().time.queue.len(), 1);
    assert_eq!(game.time_request().unwrap().amount, 100);

    act(&mut game, "wake_up");
    assert!(game.world().time.queue.is_empty());
    assert!(
        game.time_request().is_none(),
        "a manual GM is no longer asked"
    );

    // The same hours passing some other way end in nothing
    accepted(game.advance_time(100).unwrap());
    assert_eq!(now(&game), 100);
    assert_eq!(rested(&game, "hero"), "0");
}

#[test]
fn what_is_cancelled_is_on_the_timeline_with_its_cause() {
    let mut game = game("manual");
    act(&mut game, "rest");
    act(&mut game, "wake_up");
    let t = game.timeline().unwrap();
    let find = |id: u64| t.iter().find(|e| e.id == id).unwrap();
    let gone = t
        .iter()
        .find(
            |e| matches!(&e.kind, EntryKind::Unscheduled { event, due: 100 } if event == "rested"),
        )
        .unwrap();
    assert!(matches!(
        &find(gone.cause.unwrap()).kind,
        EntryKind::Action { action, .. } if action == "wake_up"
    ));
    assert_eq!(gone.target, Some(game.by_key("hero").unwrap()));
    let withdrawn = t
        .iter()
        .find(|e| {
            matches!(
                e.kind,
                EntryKind::TimeAnswered {
                    answer: TimeAnswer::Withdrawn,
                    amount: 100
                }
            )
        })
        .unwrap();
    assert!(matches!(
        &find(withdrawn.cause.unwrap()).kind,
        EntryKind::Action { action, .. } if action == "wake_up"
    ));
}

#[test]
fn a_held_request_is_withdrawn_too() {
    let mut game = game("manual");
    act(&mut game, "rest");
    accepted(game.hold_time().unwrap());
    act(&mut game, "wake_up");
    assert!(game.time_request().is_none());
    assert!(game.world().time.queue.is_empty());
}

#[test]
fn the_automatic_gm_does_not_pass_a_request_cancelled_in_the_same_tick() {
    let mut game = game("auto");
    accepted(act(&mut game, "rest_and_wake"));
    assert_eq!(now(&game), 0, "no time passed");
    assert!(game.time_request().is_none());
    assert_eq!(rested(&game, "hero"), "0");
}

#[test]
fn a_fights_round_merged_into_a_rest_stays_when_the_rest_is_cancelled() {
    let mut game = game("manual");
    act(&mut game, "rest");
    act(&mut game, "fight_round");
    let merged = game.time_request().unwrap();
    assert_eq!(merged.amount, 100);

    act(&mut game, "wake_up");
    let left = game.time_request().unwrap();
    assert_eq!(left.amount, 1, "the round still asks");
    assert!(!left.long);
    assert_eq!(left.reasons.len(), 1);
    accepted(game.approve_time().unwrap());
    assert_eq!(now(&game), 1);
    assert_eq!(rested(&game, "hero"), "0");
}

#[test]
fn a_key_cancels_only_what_it_names() {
    let mut game = game("manual");
    act(&mut game, "rest");
    act(&mut game, "doze");
    assert_eq!(game.world().time.queue.len(), 2);

    // The rest goes, and not the doze
    act(&mut game, "wake_up");
    assert_eq!(game.world().time.queue.len(), 1);
    let request = game.time_request().unwrap();
    assert_eq!(request.amount, 50, "the doze still asks");
    assert!(!request.long);

    accepted(game.approve_time().unwrap());
    assert_eq!(rested(&game, "hero"), "1", "the doze ended");
}

#[test]
fn an_event_already_fired_or_cancelled_before_is_left_alone() {
    let mut game = game("manual");
    act(&mut game, "doze");
    accepted(game.approve_time().unwrap());
    assert_eq!(rested(&game, "hero"), "1");

    let before = count(&game, |k| {
        matches!(
            k,
            EntryKind::Unscheduled { .. }
                | EntryKind::TimeAnswered {
                    answer: TimeAnswer::Withdrawn,
                    ..
                }
        )
    });
    // Fired already: nothing waits, and nothing is said to be cancelled
    accepted(act(&mut game, "wake_from_doze"));
    assert_eq!(rested(&game, "hero"), "1");
    act(&mut game, "rest");
    act(&mut game, "wake_up");
    // Cancelled before: the second finds nothing
    let once = count(&game, |k| {
        matches!(
            k,
            EntryKind::Unscheduled { .. }
                | EntryKind::TimeAnswered {
                    answer: TimeAnswer::Withdrawn,
                    ..
                }
        )
    });
    accepted(act(&mut game, "wake_up"));
    let twice = count(&game, |k| {
        matches!(
            k,
            EntryKind::Unscheduled { .. }
                | EntryKind::TimeAnswered {
                    answer: TimeAnswer::Withdrawn,
                    ..
                }
        )
    });
    assert_eq!(before + 2, once);
    assert_eq!(once, twice);
}

#[test]
fn scheduled_again_while_one_waits_both_wait_and_both_are_cancelled() {
    let mut game = game("manual");
    act(&mut game, "rest");
    act(&mut game, "rest");
    assert_eq!(game.world().time.queue.len(), 2);
    act(&mut game, "wake_up");
    assert!(game.world().time.queue.is_empty());
    assert!(game.time_request().is_none());
    assert_eq!(
        count(&game, |k| matches!(k, EntryKind::Unscheduled { .. })),
        2
    );
}

#[test]
fn undoing_a_cancellation_gives_the_rest_back() {
    let mut game = game("manual");
    act(&mut game, "rest");
    let Outcome::Accepted { tick } = act(&mut game, "wake_up") else {
        panic!("wake_up was not accepted");
    };
    assert!(game.world().time.queue.is_empty());
    accepted(game.undo(tick).unwrap());
    assert_eq!(game.world().time.queue.len(), 1);
    assert_eq!(game.time_request().unwrap().amount, 100);
    accepted(game.approve_time().unwrap());
    assert_eq!(rested(&game, "hero"), "1");
}

#[test]
fn a_cancellation_is_kept_by_a_resumed_world() {
    let mut game = game("manual");
    act(&mut game, "rest");
    act(&mut game, "fight_round");
    act(&mut game, "wake_up");
    let storage = game.storage().clone();
    let game = Game::resume(
        storage,
        Box::new(charming_rpg_engine::storage::FixedClock(0)),
    )
    .unwrap();
    assert!(game.world().time.queue.is_empty());
    assert_eq!(game.time_request().unwrap().amount, 1);
}
