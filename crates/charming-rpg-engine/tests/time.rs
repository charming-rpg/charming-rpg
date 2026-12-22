//! Game Time, requests to the GM, and scheduled events (see Time in docs/engine/time.md), in a
//! small game system, so each feature is shown on its own.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::{EntryKind, TimeAnswer};
use charming_rpg_engine::world::Value;
use charming_rpg_engine::{Game, Outcome, TimeCheck};

mod support;
use support::{accepted, act, rejected, world};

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
  attribute "TIRED" {
    type    = number
    default = 0
  }
  attribute "ROUNDS_SEEN" {
    type    = number
    default = 0
  }
  attribute "STIR" {
    type    = number
    default = 0
  }
  attribute "ZERO" {
    type    = number
    default = 0
  }
}
entity_type "place" {}
event "round_passes" {}
event "wake" {
  param "by" {}
  message = "${trigger.target.name} wake (${trigger.by})"
}
event "loop" {}

action "rest" {
  label = "Rest"
  actor = being
  effect "request_time" {
    amount = 3
    reason = "${self.name} rest"
  }
}
action "long_rest" {
  label = "Long rest"
  actor = being
  effect "request_time" {
    amount = 500
    reason = "a long rest"
  }
}
action "endless_rest" {
  label = "Endless rest"
  actor = being
  effect "request_time" {
    amount = 20000
    reason = "an endless rest"
  }
}
# A rest asked for at length on purpose
action "sleep" {
  label = "Sleep"
  actor = being
  effect "request_time" {
    amount = 500
    reason = "a night's sleep"
    long   = true
  }
}
action "sleep_and_stir" {
  label = "Sleep and stir"
  actor = being
  effect "set" {
    attribute = self.STIR
    value     = 1
  }
  effect "request_time" {
    amount = 500
    reason = "a night's sleep"
    long   = true
  }
}
action "big_rest" {
  label = "Big rest"
  actor = being
  effect "request_time" {
    amount = 600
    reason = "a big rest"
  }
}
action "endless_sleep" {
  label = "Endless sleep"
  actor = being
  effect "request_time" {
    amount = 2000000
    reason = "an endless sleep"
    long   = true
  }
}
# A week's rest, more than can pass at once otherwise
action "week_of_sleep" {
  label = "A week of sleep"
  actor = being
  effect "request_time" {
    amount = 10080
    reason = "a week's sleep"
    long   = true
  }
}
action "endless_journey" {
  label = "Endless journey"
  actor = being
  takes  = 20000
}
action "look" {
  label = "Look"
  actor = being
  takes = 0
}
action "nap" {
  label = "Nap"
  actor = being
  effect "schedule" {
    event  = wake
    target = self
    after  = 2
    args {
      by = "alarm"
    }
  }
}
action "dawdle" {
  label = "Dawdle"
  actor = being
  effect "emit" {
    event  = loop
    target = self
  }
}
action "finish" {
  label = "Finish"
  actor = being
  effect "end_scenario" {
    message = "The end"
  }
}
action "break_later" {
  label = "Break later"
  actor = being
  effect "set" {
    attribute = self.ZERO
    value     = -1
  }
}

# Every being sees every round
rule "count_rounds" {
  applies_to = being
  on         = round_passes

  effect "change" {
    attribute = self.ROUNDS_SEEN
    by        = 1
  }
}
rule "woken" {
  applies_to = being
  on         = wake

  effect "set" {
    attribute = self.TIRED
    value     = time.now
  }
}
# Dawdling asks for time every round, for ever
rule "keep_dawdling" {
  on = loop

  effect "schedule" {
    event  = loop
    target = trigger.target
    after  = 1
  }
  effect "request_time" {
    amount = 1
    reason = "dawdling"
  }
}
# A short request, made once while the night passes
rule "stir" {
  applies_to = being
  on         = round_passes
  when       = self.STIR == 1 && time.now == 1

  effect "set" {
    attribute = self.STIR
    value     = 0
  }
  effect "request_time" {
    amount = 90
    reason = "stirring"
  }
}
rule "break_on_round" {
  applies_to = being
  on         = round_passes
  when       = self.ZERO < 0 && time.now >= 2

  effect "set" {
    attribute = self.TIRED
    value     = 1 / self.ZERO * 0 + 1 / (self.ZERO + 1)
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
entity "friend" {
  type     = being
  name     = "Friend"
  location = home
}
"#;

fn game(gm: &str) -> Game<MemoryStorage> {
    let text = GAME.replace("GM_MODE", gm);
    world(&text, 0)
}

fn number(game: &Game<MemoryStorage>, key: &str, attr: &str) -> String {
    match game.attribute(game.by_key(key).unwrap(), attr).unwrap() {
        Value::Number(n) => n.to_string(),
        other => panic!("{attr} is {other:?}"),
    }
}

fn now(game: &Game<MemoryStorage>) -> u64 {
    *game.world().time.now
}

#[test]
fn each_action_takes_the_systems_time_and_each_round_is_its_own_tick() {
    let mut game = game("auto");
    let tick = game.world().tick;
    act(&mut game, "nap");
    assert_eq!(now(&game), 1);
    assert_eq!(game.world().tick, tick + 2, "the action, then the round");
    // The time event reaches every entity of the rule's type.
    assert_eq!(number(&game, "hero", "ROUNDS_SEEN"), "1");
    assert_eq!(number(&game, "friend", "ROUNDS_SEEN"), "1");
    assert!(game.time_request().is_none());

    act(&mut game, "look");
    assert_eq!(now(&game), 1, "Look takes 0, so asks for no time");
}

#[test]
fn the_timeline_traces_a_round_back_to_the_action() {
    let mut game = game("auto");
    act(&mut game, "look");
    act(&mut game, "nap");
    let t = game.timeline().unwrap();
    let find = |id: u64| t.iter().find(|e| e.id == id).unwrap();
    let change = t
        .iter()
        .rev()
        .find(|e| matches!(&e.kind, EntryKind::AttributeChanged { attribute, .. } if attribute == "ROUNDS_SEEN"))
        .unwrap();
    let rule = find(change.cause.unwrap());
    assert!(matches!(&rule.kind, EntryKind::RuleRun { rule, .. } if rule == "count_rounds"));
    let event = find(rule.cause.unwrap());
    assert!(matches!(&event.kind, EntryKind::Event { event, .. } if event == "round_passes"));
    let passed = find(event.cause.unwrap());
    assert!(matches!(passed.kind, EntryKind::TimePassed { now: 1 }));
    let answer = find(passed.cause.unwrap());
    assert!(matches!(
        answer.kind,
        EntryKind::TimeAnswered {
            answer: TimeAnswer::Approved,
            amount: 1
        }
    ));
    assert_eq!(answer.actor, "auto GM");
    let request = find(answer.cause.unwrap());
    assert!(matches!(
        &request.kind,
        EntryKind::TimeRequested { amount: 1, reason: Some(r) } if game.render(r) == "Nap"
    ));
    let action = find(request.cause.unwrap());
    assert!(matches!(&action.kind, EntryKind::Action { action, .. } if action == "nap"));
}

#[test]
fn a_request_says_who_asked_once_each() {
    let mut game = game("manual");
    assert!(game.summary().time_request.is_none());
    act(&mut game, "rest");
    act(&mut game, "rest");
    let request = game.summary().time_request.unwrap();
    assert_eq!(request.asked_by, ["Hero"], "{request:?}");
}

#[test]
fn a_held_request_waits_in_sight_and_is_approved_later() {
    let mut game = game("manual");
    act(&mut game, "rest");
    accepted(game.hold_time().unwrap());
    assert_eq!(now(&game), 0);
    let held = game.summary().time_request.unwrap();
    assert!(held.held && held.amount == 3, "{held:?}");
    // Held on the Timeline, by the GM, caused by the request
    let timeline = game.timeline().unwrap();
    let answer = timeline
        .iter()
        .rev()
        .find(|e| matches!(e.kind, EntryKind::TimeAnswered { .. }))
        .unwrap();
    assert_eq!(answer.actor, "GM");
    assert!(matches!(
        answer.kind,
        EntryKind::TimeAnswered {
            answer: TimeAnswer::Held,
            amount: 3
        }
    ));
    // It survives other actions, and the automatic GM leaves it alone
    act(&mut game, "look");
    assert!(game.time_request().unwrap().held);
    // The GM approves it later
    accepted(game.approve_time().unwrap());
    assert_eq!(now(&game), 3);
    assert!(game.time_request().is_none());
}

#[test]
fn time_waits_for_a_manual_gm() {
    let mut game = game("manual");
    act(&mut game, "nap");
    assert_eq!(now(&game), 0, "no time passes until the GM says so");
    // Requests combine to the largest, not added.
    act(&mut game, "rest");
    act(&mut game, "nap");
    let request = game.time_request().unwrap();
    assert_eq!(request.amount, 3);
    let reasons: Vec<String> = request.reasons.iter().map(|r| game.render(r)).collect();
    assert_eq!(reasons, ["Nap", "Hero rest", "Rest", "Nap"]);

    // Holding keeps it, held: no time passes, and it can be approved later.
    assert!(matches!(
        game.hold_time().unwrap(),
        Outcome::Accepted { .. }
    ));
    assert!(game.time_request().unwrap().held);
    assert!(game.summary().time_request.unwrap().held);
    assert_eq!(now(&game), 0);
    assert!(matches!(
        game.hold_time().unwrap(),
        Outcome::Rejected { .. }
    ));

    // Approving passes the time requested.
    act(&mut game, "rest");
    game.approve_time().unwrap();
    assert_eq!(now(&game), 3);
    assert_eq!(number(&game, "hero", "ROUNDS_SEEN"), "3");

    // The GM can skip ahead without a request.
    game.advance_time(5).unwrap();
    assert_eq!(now(&game), 8);
    let timeline = game.timeline().unwrap();
    let answer = timeline
        .iter()
        .rev()
        .find(|e| matches!(e.kind, EntryKind::TimeAnswered { .. }))
        .unwrap();
    assert_eq!(answer.actor, "GM");
    assert!(matches!(
        answer.kind,
        EntryKind::TimeAnswered {
            answer: TimeAnswer::Advanced,
            amount: 5
        }
    ));
}

#[test]
fn a_scheduled_event_fires_on_time_and_survives_resuming() {
    let mut game = game("manual");
    act(&mut game, "nap");
    game.approve_time().unwrap();
    assert_eq!(now(&game), 1);
    // Actions alone never move time on, however many there are.
    for _ in 0..3 {
        act(&mut game, "look");
    }
    assert_eq!(number(&game, "hero", "TIRED"), "0");
    assert_eq!(game.world().time.queue.len(), 1);

    let storage = game.storage().clone();
    let mut game = Game::resume(storage, Box::new(FixedClock(0))).unwrap();
    game.advance_time(1).unwrap();
    assert_eq!(number(&game, "hero", "TIRED"), "2", "woken at round 2");
    assert!(game.world().time.queue.is_empty());
    assert!(game.event_log().contains(&"Hero wake (alarm)".to_string()));

    // The wake event is traced to the nap which scheduled it.
    let t = game.timeline().unwrap();
    let find = |id: u64| t.iter().find(|e| e.id == id).unwrap();
    let wake = t
        .iter()
        .find(|e| matches!(&e.kind, EntryKind::Event { event, .. } if event == "wake"))
        .unwrap();
    let scheduled = find(wake.cause.unwrap());
    assert!(
        matches!(&scheduled.kind, EntryKind::Scheduled { event, due: 2, .. } if event == "wake")
    );
    let action = find(scheduled.cause.unwrap());
    assert!(matches!(&action.kind, EntryKind::Action { action, .. } if action == "nap"));
}

#[test]
fn ending_the_scenario_needs_no_more_time() {
    let mut game = game("manual");
    act(&mut game, "nap");
    act(&mut game, "finish");
    assert!(game.ended().is_some());
    assert!(
        game.time_request().is_none(),
        "neither the earlier request nor Finish's own round waits"
    );
}

#[test]
fn the_automatic_gm_stops_at_the_limit() {
    let mut game = game("auto");
    let Outcome::Halted { reason } = act(&mut game, "dawdle") else {
        panic!("the automatic GM did not stop");
    };
    assert!(reason.contains("stopped after 100 rounds"), "{reason}");
    assert!(reason.contains("dawdling"), "{reason}");
    assert_eq!(now(&game), 100);
    assert!(game.time_request().is_none());
}

#[test]
fn the_automatic_gm_passes_a_long_request_over_its_limit() {
    let mut game = game("auto");
    accepted(act(&mut game, "sleep"));
    assert_eq!(now(&game), 500);
    assert!(game.time_request().is_none());
    assert!(
        !game
            .timeline()
            .unwrap()
            .iter()
            .any(|e| matches!(e.kind, EntryKind::Halted { .. })),
        "nothing halted"
    );
    // The same amount, not asked for at length, still stops
    let Outcome::Halted { reason } = act(&mut game, "long_rest") else {
        panic!("the automatic GM passed 500 rounds not asked for at length");
    };
    assert!(reason.contains("stopped after 0 rounds"), "{reason}");
    assert_eq!(now(&game), 500);
}

#[test]
fn a_short_request_made_while_long_time_passes_is_judged_from_zero() {
    let mut game = game("auto");
    accepted(act(&mut game, "sleep_and_stir"));
    // 500 rounds of sleep, then the 90 asked for in the first of them
    assert_eq!(now(&game), 590);
    assert!(
        !game
            .timeline()
            .unwrap()
            .iter()
            .any(|e| matches!(e.kind, EntryKind::Halted { .. })),
        "nothing halted"
    );
}

#[test]
fn a_manual_gm_approves_a_long_request_without_being_sure() {
    let mut game = game("manual");
    act(&mut game, "sleep");
    let request = game.time_request().unwrap();
    assert!(request.long);
    assert_eq!(game.check_request(request), TimeCheck::Fine);
    assert!(game.summary().time_request.unwrap().long);
    accepted(game.approve_time().unwrap());
    assert_eq!(now(&game), 500);

    // Not asked for at length, it still asks
    act(&mut game, "long_rest");
    assert!(!game.time_request().unwrap().long);
    assert!(matches!(
        game.approve_time().unwrap(),
        Outcome::Rejected { .. }
    ));
    // And skipping ahead is as before
    assert!(matches!(
        game.advance_time(500).unwrap(),
        Outcome::Rejected { .. }
    ));
}

#[test]
fn requests_combine_into_the_largest_which_is_long_if_it_is() {
    let mut game = game("manual");
    act(&mut game, "sleep");
    act(&mut game, "rest");
    let request = game.time_request().unwrap();
    assert_eq!((request.amount, request.long), (500, true));

    let mut other = self::game("manual");
    act(&mut other, "sleep");
    act(&mut other, "big_rest");
    let request = other.time_request().unwrap();
    assert_eq!((request.amount, request.long), (600, false));
}

#[test]
fn a_long_request_over_the_most_a_long_request_may_be_for_is_refused() {
    for gm in ["auto", "manual"] {
        let mut game = game(gm);
        let Outcome::Halted { reason } = act(&mut game, "endless_sleep") else {
            panic!("the endless sleep was not halted");
        };
        assert!(
            reason.contains("`amount` must be at most 1000000"),
            "{reason}"
        );
        assert!(game.time_request().is_none());
        assert_eq!(now(&game), 0);
    }
}

#[test]
fn a_long_request_may_be_for_more_than_the_gm_passes_at_once() {
    // A week of rounds, over the 10,000 which pass at once
    let mut game = game("manual");
    act(&mut game, "week_of_sleep");
    let request = game.time_request().unwrap();
    assert_eq!((request.amount, request.long), (10_080, true));
    assert_eq!(game.check_request(request), TimeCheck::Fine);
    // The GM skipping ahead by as much is still refused
    assert!(matches!(
        game.advance_time_sure(10_080).unwrap(),
        Outcome::Rejected { .. }
    ));
    // It can be held, and approved once, without being sure
    game.hold_time().unwrap();
    assert_eq!(now(&game), 0);
    accepted(game.approve_time().unwrap());
    assert_eq!(now(&game), 10_080);
    // Each unit is on the Timeline
    let passed = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::TimePassed { .. }))
        .count();
    assert_eq!(passed, 10_080);

    // The automatic GM passes it too, and in parts it is the same
    let mut auto = self::game("auto");
    accepted(act(&mut auto, "week_of_sleep"));
    assert_eq!(now(&auto), 10_080);
    for size in [1000, 4000] {
        at_once_and_in_parts("manual", size, |g| {
            act(g, "week_of_sleep");
            g.approve_time().unwrap()
        });
    }
}

#[test]
fn a_week_of_sleep_passes_in_parts_which_can_be_stopped() {
    let mut game = game("manual");
    game.set_parts(true);
    act(&mut game, "week_of_sleep");
    assert!(matches!(
        game.approve_time().unwrap(),
        Outcome::Passing { amount: 10_080, .. }
    ));
    // Nothing else changes the world while it passes
    assert!(matches!(
        game.hold_time().unwrap(),
        Outcome::Rejected { .. }
    ));
    accepted(pass_in_parts(&mut game, 10));
    assert_eq!(now(&game), 10_080);
}

#[test]
fn a_halted_round_stops_time_and_rolls_back_only_that_round() {
    let mut game = game("manual");
    act(&mut game, "break_later");
    game.hold_time().unwrap();
    let Outcome::Halted { reason } = game.advance_time(5).unwrap() else {
        panic!("round 2 was not halted");
    };
    assert!(reason.contains("divides by 0"), "{reason}");
    assert!(reason.contains("(1 round of 5 rounds passed)"), "{reason}");
    assert_eq!(now(&game), 1, "round 1 passed; round 2 was rolled back");
    assert_eq!(number(&game, "hero", "ROUNDS_SEEN"), "1");
}

#[test]
fn the_summary_shows_game_time_and_the_request_waiting_for_the_gm() {
    let mut game = game("manual");
    let summary = game.summary();
    assert_eq!(summary.gm, "manual");
    assert_eq!(summary.time.unwrap().text, "0 rounds");
    assert_eq!(summary.time_request, None);

    act(&mut game, "nap");
    act(&mut game, "rest");
    let request = game.summary().time_request.unwrap();
    assert_eq!(request.amount, 3);
    assert_eq!(request.text, "3 rounds");
    assert_eq!(request.reasons, ["Nap", "Hero rest", "Rest"]);

    game.approve_time().unwrap();
    let summary = game.summary();
    assert_eq!(summary.time.unwrap().now, 3);
    assert_eq!(summary.time_request, None);
    assert_eq!(summary.tick, game.world().tick);
    assert_eq!(
        summary.last_entry,
        game.timeline().unwrap().last().unwrap().id
    );
}

#[test]
fn the_gm_passes_more_than_a_hundred_rounds_only_when_sure() {
    let mut game = game("manual");
    act(&mut game, "long_rest");

    // Approving 500 rounds asks first: nothing passes and nothing is answered.
    assert_eq!(
        game.check_time(500),
        TimeCheck::NotSure(
            "500 rounds would pass, which is more than the 100 rounds which pass at once without saying you are sure".into()
        )
    );
    let Outcome::Rejected { reason } = game.approve_time().unwrap() else {
        panic!("500 rounds passed unasked");
    };
    assert!(reason.contains("500 rounds"), "{reason}");
    assert!(reason.contains("100 rounds"), "{reason}");
    assert_eq!(now(&game), 0);
    assert_eq!(game.time_request().unwrap().amount, 500, "still waiting");
    assert!(
        !game
            .timeline()
            .unwrap()
            .iter()
            .any(|e| matches!(e.kind, EntryKind::TimeAnswered { .. })),
        "nothing was answered"
    );

    // Sure, it passes.
    accepted(game.approve_time_sure().unwrap());
    assert_eq!(now(&game), 500);

    // The same for skipping ahead; a hundred is not too many.
    assert!(matches!(
        game.advance_time(101).unwrap(),
        Outcome::Rejected { .. }
    ));
    assert_eq!(now(&game), 500);
    accepted(game.advance_time(100).unwrap());
    assert_eq!(now(&game), 600);
    accepted(game.advance_time_sure(101).unwrap());
    assert_eq!(now(&game), 701);
}

#[test]
fn the_gm_never_passes_more_than_ten_thousand_rounds_at_once() {
    let mut game = game("manual");
    let reason = rejected(game.advance_time_sure(10_001).unwrap());
    assert!(reason.contains("10001 rounds"), "{reason}");
    assert!(reason.contains("at most 10000 rounds"), "{reason}");
    assert_eq!(now(&game), 0);
    assert_eq!(game.check_time(10_001).refusal(true), Some(reason));
    assert_eq!(game.check_time(10_000).refusal(true), None);
}

#[test]
fn a_request_for_more_than_can_pass_at_once_is_an_error_where_it_is_made() {
    for (action, what) in [("endless_rest", "`amount`"), ("endless_journey", "`takes`")] {
        let mut game = game("manual");
        let Outcome::Halted { reason } = act(&mut game, action) else {
            panic!("{action} was not halted");
        };
        assert!(
            reason.contains(&format!("{what} must be at most 10000")),
            "{reason}"
        );
        assert!(game.time_request().is_none());
    }
}

#[test]
fn time_is_said_in_the_units_the_game_declares() {
    let text = GAME.replace("GM_MODE", "auto").replacen(
        "action = 1\n  }",
        "action = 1\n    larger \"minute\" { of = 10 }\n    larger \"hour\" { of = 60 }\n    larger \"day\" { of = 24 }\n  }",
        1,
    );
    let game = world(&text, 0);
    let said = |n| game.time_amount(n);
    assert_eq!(said(0), "0 rounds");
    assert_eq!(said(1), "1 round");
    assert_eq!(said(9), "9 rounds");
    assert_eq!(said(10), "1 minute");
    assert_eq!(said(4800), "8 hours");
    assert_eq!(said(4803), "8 hours and 3 rounds");
    assert_eq!(said(14_400 + 600 + 5), "1 day and 1 hour");
    // A world's header says its age by the largest unit and the one below
    let age = |n| game.time_elapsed(n);
    assert_eq!(age(4803), "8 hours");
    assert_eq!(age(4800 + 15), "8 hours and 1 minute");
    assert_eq!(age(14_400 + 600 + 5), "1 day and 1 hour");
    assert_eq!(age(14_400 + 5), "1 day");
    assert_eq!(age(15), "1 minute and 5 rounds");
    assert_eq!(age(3), "3 rounds");
    assert_eq!(age(0), "0 rounds");
    // The exact age, for a tooltip, says every unit which is not nought
    let exact = |n| game.time_exact(n);
    assert_eq!(exact(4803), "8 hours and 3 rounds");
    assert_eq!(exact(600 + 40 + 5), "1 hour, 4 minutes and 5 rounds");
    assert_eq!(exact(4800), "8 hours");
    assert_eq!(exact(0), "0 rounds");
    // A game declaring none says it all in its one unit, as before
    assert_eq!(self::game("auto").time_amount(4800), "4800 rounds");
}

/// A game's words say a span in its units with `time_text`, as the page says
/// a status's time left: "Mage Armor, 8 hours", not 4800 rounds.
#[test]
fn a_game_says_a_span_of_time_in_its_units() {
    let text = GAME.replace("GM_MODE", "auto").replacen(
        "action = 1\n  }",
        "action = 1\n    larger \"minute\" { of = 10 }\n    larger \"hour\" { of = 60 }\n  }",
        1,
    ) + r#"
action "ward" {
  label   = "Ward"
  actor   = being
  message = "Ward ${time_text(4800)}, ${time_text(4803)}, ${time_text(7)}, ${time_text(0)}."
}
"#;
    let mut game = world(&text, 0);
    accepted(act(&mut game, "ward"));
    assert!(
        game.event_log()
            .iter()
            .any(|l| l == "Ward 8 hours, 8 hours and 3 rounds, 7 rounds, 0 rounds."),
        "{:?}",
        game.event_log()
    );
}

/// Passes the stretch passing in parts a part at a time, each of `size`
/// units or as many as are passed in one step, and says, between parts, that
/// the world in memory is the one stored, at the end of a unit, and that a
/// world opened again from what is stored, as after a crash, is that world.
fn pass_in_parts(game: &mut Game<MemoryStorage>, size: u64) -> Outcome {
    let mut parts = 0;
    loop {
        let mut units = 0;
        let mut more = || {
            units += 1;
            units < size
        };
        let outcome = game.pass_part(&mut more).unwrap();
        let Some(passing) = game.passing() else {
            return outcome;
        };
        parts += 1;
        assert!(parts < 10_000, "the stretch never ends");
        assert!(matches!(outcome, Outcome::Passing { .. }), "{outcome:?}");
        assert!(passing.passed < passing.amount, "{passing:?}");
        let stored = game.storage().clone();
        assert_eq!(
            stored.world.as_ref(),
            Some(game.world()),
            "the world stored"
        );
        assert_eq!(
            stored.entries,
            &*game.timeline().unwrap(),
            "the Timeline stored"
        );
        let crashed = Game::resume(stored, Box::new(FixedClock(0))).unwrap();
        assert_eq!(crashed.world(), game.world(), "the world opened again");
        assert!(crashed.passing().is_none(), "time passing after a crash");
    }
}

/// Plays `play` twice, once passing time at once and once in parts of
/// `size`, and says the same world, Timeline and ticks to undo to came of
/// both, as did undoing. Gives how it ended, and the time then.
fn at_once_and_in_parts(
    gm: &str,
    size: u64,
    play: impl Fn(&mut Game<MemoryStorage>) -> Outcome,
) -> (Outcome, u64) {
    let mut once = game(gm);
    let at_once = play(&mut once);
    let mut parts = game(gm);
    parts.set_parts(true);
    let began = play(&mut parts);
    let Outcome::Passing { amount, .. } = began else {
        panic!("time did not pass in parts: {began:?}");
    };
    assert!(amount > charming_rpg_engine::SURE_TIME_LIMIT, "{amount}");
    assert!(parts.passing().is_some());
    let in_parts = pass_in_parts(&mut parts, size);
    assert_eq!(at_once, in_parts, "how it ended");
    assert_eq!(once.world(), parts.world(), "the world");
    assert_eq!(
        once.timeline().unwrap(),
        parts.timeline().unwrap(),
        "the Timeline"
    );
    assert!(parts.passing().is_none());
    let ended = now(&parts);
    assert_eq!(
        once.storage().kept,
        parts.storage().kept,
        "the worlds kept for undo"
    );
    let (undo_once, undo_parts) = (once.undoable().unwrap(), parts.undoable().unwrap());
    assert_eq!(undo_once, undo_parts, "the ticks to undo to");
    let tick = undo_once[undo_once.len() / 2].tick;
    accepted(once.undo(tick).unwrap());
    accepted(parts.undo(tick).unwrap());
    assert_eq!(once.world(), parts.world(), "the world undone to {tick}");
    assert_eq!(
        once.timeline().unwrap(),
        parts.timeline().unwrap(),
        "the Timeline after undoing"
    );
    (in_parts, ended)
}

#[test]
fn a_long_stretch_passes_in_parts_as_it_would_at_once() {
    // Each round a rule runs, so each unit is run; parts of one unit, a
    // few, and more than the stretch
    for size in [1, 7, 1000] {
        // The automatic GM, which answers what was asked while it passed
        let (_, ended) = at_once_and_in_parts("auto", size, |g| act(g, "sleep_and_stir"));
        assert_eq!(ended, 590, "parts of {size}");
        // The GM approving, and passing time asked for or not
        at_once_and_in_parts("manual", size, |g| {
            act(g, "big_rest");
            g.approve_time_sure().unwrap()
        });
        at_once_and_in_parts("manual", size, |g| g.advance_time_sure(250).unwrap());
    }
}

#[test]
fn a_stretch_in_parts_stops_where_a_round_halts() {
    let (outcome, ended) = at_once_and_in_parts("manual", 1, |g| {
        act(g, "break_later");
        g.advance_time_sure(300).unwrap()
    });
    let Outcome::Halted { reason } = outcome else {
        panic!("{outcome:?}");
    };
    assert!(
        reason.contains("(1 round of 300 rounds passed)"),
        "{reason}"
    );
    assert_eq!(ended, 1);
}

#[test]
fn only_a_long_stretch_out_of_a_fight_passes_in_parts() {
    let mut game = game("manual");
    game.set_parts(true);
    accepted(game.advance_time_sure(100).unwrap());
    assert!(game.passing().is_none());
    assert!(matches!(
        game.advance_time_sure(101).unwrap(),
        Outcome::Passing { amount: 101, .. }
    ));
    let passing = game.passing().unwrap();
    assert_eq!((passing.amount, passing.passed), (101, 0));
    assert_eq!(passing.text, "0 rounds of 101 rounds");
    // Each part of it can be told from another stretch's by its cause
    let cause = game.passing_cause().expect("a cause");
    assert!(game.timeline().unwrap().iter().any(|e| e.id == cause));
    // The summary says how far it has got
    assert_eq!(game.summary().passing, Some(passing));
    accepted(pass_in_parts(&mut game, 10));
    assert_eq!(now(&game), 201);
    assert_eq!(game.passing_cause(), None);
    assert!(game.summary().passing.is_none());
}

#[test]
fn a_stretch_in_parts_stopped_says_how_far_it_got_and_the_rest_can_pass() {
    let mut game = game("manual");
    game.set_parts(true);
    let before = now(&game);
    game.advance_time_sure(400).unwrap();
    let mut units = 0;
    let mut more = || {
        units += 1;
        units < 150
    };
    game.pass_part(&mut more).unwrap();
    assert_eq!(game.passing().unwrap().passed, 150);
    game.stop_passing("the server stopped").unwrap();
    assert!(game.passing().is_none());
    assert_eq!(now(&game), before + 150);
    let timeline = game.timeline().unwrap();
    let last = timeline.last().unwrap();
    let EntryKind::Halted { reason } = &last.kind else {
        panic!("{:?}", last.kind);
    };
    assert_eq!(
        reason,
        "time stopped passing after 150 rounds of 400 rounds, as the server stopped; the GM can pass the rest"
    );
    // Stored, the world and its Timeline as they are in memory
    assert_eq!(game.storage().world.as_ref(), Some(game.world()));
    assert_eq!(game.storage().entries, &*game.timeline().unwrap());
    // The rest passes as any time does
    game.set_parts(false);
    accepted(game.advance_time_sure(250).unwrap());
    assert_eq!(now(&game), before + 400);
}

#[test]
fn nothing_else_is_done_while_time_passes_in_parts() {
    let mut game = game("manual");
    game.set_parts(true);
    game.advance_time_sure(300).unwrap();
    let (tick, entries) = (game.world().tick, game.timeline().unwrap().len());
    let refused = [
        act(&mut game, "nap"),
        game.advance_time_sure(3).unwrap(),
        game.approve_time_sure().unwrap(),
        game.hold_time().unwrap(),
    ];
    for outcome in refused {
        let Outcome::Rejected { reason } = outcome else {
            panic!("{outcome:?}");
        };
        assert_eq!(
            reason,
            "Time is passing: 0 rounds of 300 rounds. Try again once it has passed."
        );
    }
    // Nothing was recorded, so nothing is stored twice with the next part
    assert_eq!(
        (game.world().tick, game.timeline().unwrap().len()),
        (tick, entries)
    );
    accepted(pass_in_parts(&mut game, 1000));
    accepted(act(&mut game, "nap"));
}
