//! Sessions: the GM starts one and ends it, counting it for each character
//! who played, the rules hear both, and between two only downtime is taken
//! (see Sessions in docs/engine/seats.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::{Attending, Cover, Edit, Here, Session, Value};

mod support;
use support::{accepted, act, id, number, read, rejected, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "hero" {
  attribute "KARMA" {
    type    = number
    default = 0
  }
  attribute "TRAINED" {
    type    = number
    default = 0
  }
  attribute "SWUNG" {
    type    = number
    default = 0
  }
  attribute "LAST" {
    type    = number
    default = 0
  }
  attribute "CAME" {
    type    = number
    default = 0
  }
}
entity "hall" {
  type = place
}
entity "ann" {
  type     = hero
  location = hall
}
entity "bob" {
  type     = hero
  location = hall
}
scenario "sc" {
  name    = "Sc"
  system  = s
  players = [ann, bob]
  gm      = "manual"
}
action "swing" {
  label = "Swing"
  actor = hero

  effect "change" {
    attribute = self.SWUNG
    by        = 1
  }
}
action "train" {
  label    = "Train"
  actor    = hero
  downtime = true

  effect "change" {
    attribute = self.TRAINED
    by        = 1
  }
}
# Karma is one more than the sessions played, back as each starts
rule "karma_back" {
  on = engine.session_started

  effect "set" {
    attribute = trigger.target.KARMA
    value     = sessions_played(trigger.target) + 1
  }
}
rule "noted" {
  on = engine.session_ended

  effect "set" {
    attribute = trigger.target.LAST
    value     = trigger.session
  }
  # Who came, as the GM said, which a share of experience would read
  effect "set" {
    attribute = trigger.target.CAME
    value     = length(present())
    when      = contains(present(), trigger.target)
  }
}
"#;

fn n(v: i64) -> Value {
    Value::Number(number(v))
}

fn offered(
    game: &charming_rpg_engine::Game<charming_rpg_engine::storage::MemoryStorage>,
) -> Vec<String> {
    game.actions().into_iter().map(|o| o.action).collect()
}

#[test]
fn a_world_in_no_session_plays_as_before() {
    let mut game = world(GAME, 1);
    assert_eq!(game.session(), None);
    assert_eq!(offered(&game), ["swing", "train"]);
    accepted(act(&mut game, "swing"));
    assert_eq!(read(&game, "ann", "SWUNG"), n(1));
    assert!(game.summary().session.is_none());
}

#[test]
fn a_session_is_started_and_ended_counting_those_the_gm_says_played() {
    let mut game = world(GAME, 1);
    let (ann, bob) = (id(&game, "ann"), id(&game, "bob"));

    // Started: every character in a seat hears it
    accepted(game.start_session().unwrap());
    assert_eq!(
        game.session(),
        Some(Session {
            number: 1,
            open: true
        })
    );
    assert_eq!(read(&game, "ann", "KARMA"), n(1));
    assert_eq!(read(&game, "bob", "KARMA"), n(1));
    let timeline = game.timeline().unwrap();
    let started = timeline
        .iter()
        .rev()
        .find(|e| matches!(e.kind, EntryKind::SessionStarted { session: 1, .. }))
        .unwrap();
    assert_eq!(started.actor, "GM");
    assert!(
        game.timeline()
            .unwrap()
            .iter()
            .any(|e| e.cause == Some(started.id) && e.target == Some(ann))
    );
    // Not again while it is played
    assert_eq!(
        rejected(game.start_session().unwrap()),
        "Session 1 is being played: end it first."
    );

    // Ann's player acted; Bob's did not, and the GM is offered them so
    accepted(act(&mut game, "swing"));
    let players = game.session_players();
    assert_eq!(
        players
            .iter()
            .map(|p| (p.character, p.acted))
            .collect::<Vec<_>>(),
        [(ann, true), (bob, false)]
    );

    // Ended for Ann and Bob both, as the GM says Bob was there
    accepted(game.end_session(&[bob, ann, ann]).unwrap());
    assert_eq!(
        game.session(),
        Some(Session {
            number: 1,
            open: false
        })
    );
    assert_eq!(
        game.session_players()
            .iter()
            .map(|p| p.sessions)
            .collect::<Vec<_>>(),
        [1, 1]
    );
    assert_eq!(read(&game, "ann", "LAST"), n(1));
    let timeline = game.timeline().unwrap();
    let ended = timeline
        .iter()
        .rev()
        .find(|e| matches!(e.kind, EntryKind::SessionEnded { .. }))
        .unwrap();
    assert_eq!(
        ended.kind,
        EntryKind::SessionEnded {
            session: 1,
            played: vec![ann, bob]
        }
    );
    assert_eq!(
        rejected(game.end_session(&[]).unwrap()),
        "No session is being played."
    );

    // The second counts only Ann, and her Karma reads her count
    accepted(game.start_session().unwrap());
    assert_eq!(read(&game, "ann", "KARMA"), n(2));
    accepted(game.end_session(&[ann]).unwrap());
    assert_eq!(
        game.session_players()
            .iter()
            .map(|p| p.sessions)
            .collect::<Vec<_>>(),
        [2, 1]
    );
    assert_eq!(read(&game, "ann", "LAST"), n(2));
    assert_eq!(read(&game, "bob", "LAST"), n(1));
    assert_eq!(
        game.summary().session,
        Some(Session {
            number: 2,
            open: false
        })
    );
}

#[test]
fn between_sessions_only_downtime_is_offered_or_taken() {
    let mut game = world(GAME, 1);
    accepted(game.start_session().unwrap());
    accepted(game.end_session(&[]).unwrap());

    assert_eq!(offered(&game), ["train"]);
    let refused = rejected(act(&mut game, "swing"));
    assert_eq!(refused, "Between sessions, only downtime.");
    assert_eq!(read(&game, "ann", "SWUNG"), n(0));
    accepted(act(&mut game, "train"));
    assert_eq!(read(&game, "ann", "TRAINED"), n(1));

    // Started again, everything is offered
    accepted(game.start_session().unwrap());
    assert_eq!(offered(&game), ["swing", "train"]);
}

#[test]
fn ending_a_session_is_undone_as_any_tick_is() {
    let mut game = world(GAME, 1);
    let ann = id(&game, "ann");
    accepted(game.start_session().unwrap());
    let tick = game.world().tick + 1;
    accepted(game.end_session(&[ann]).unwrap());
    assert_eq!(game.session_players()[0].sessions, 1);

    accepted(game.undo(tick).unwrap());
    assert_eq!(
        game.session(),
        Some(Session {
            number: 1,
            open: true
        })
    );
    assert_eq!(game.session_players()[0].sessions, 0);
    assert_eq!(read(&game, "ann", "LAST"), n(0));
}

#[test]
fn a_session_cannot_be_counted_for_what_is_not_in_the_world() {
    let mut game = world(GAME, 1);
    accepted(game.start_session().unwrap());
    let missing = charming_rpg_engine::world::EntityId(999);
    let reason = rejected(game.end_session(&[missing]).unwrap());
    assert_eq!(
        reason,
        "Session 1 cannot be counted for entity 999, which is not in the world."
    );
    assert_eq!(
        game.session(),
        Some(Session {
            number: 1,
            open: true
        })
    );
}

#[test]
fn a_sessions_start_and_end_are_lines_of_the_event_log_for_everyone() {
    let mut game = world(GAME, 1);
    accepted(game.start_session().unwrap());
    accepted(game.end_session(&[]).unwrap());
    // The Event Log is what a table's Discord channels are posted, and
    // what the players read: every viewer's has both
    assert_eq!(game.scenario_name(), "Sc");
    for lines in [
        game.event_log(),
        game.event_log_after_for(0, charming_rpg_engine::Viewer::player(None)),
    ] {
        let at = |said: &str| lines.iter().position(|l| l == said);
        let started = at("(Session 1 of Sc has started.)");
        let ended = at("(Session 1 of Sc has ended.)");
        assert!(started.is_some() && ended > started, "{lines:?}");
    }
}

/// What the game asks the GM as a session starts: whether the party drilled
/// since last time, from the second session on, its answer a command for the
/// party.
const ASKING: &str = r#"
command "drill" {
  label = "Drill"
  for   = hero
  party = true

  effect "change" {
    attribute = self.TRAINED
    by        = 1
  }
}
command "drill_hard" {
  label = "Drill hard"
  for   = hero
  party = true

  effect "change" {
    attribute = self.TRAINED
    by        = 3
  }
}
session_question "drilled" {
  question     = "Did the party drill since last time?"
  from_session = 2

  answer "some" {
    label   = "A little"
    command = drill
  }
  answer "lots" {
    label   = "A lot"
    command = drill_hard
  }
}
session_question "always" {
  question = "Anything to settle first?"

  answer "drill" {
    label   = "Drill"
    command = drill
  }
}
"#;

fn asking() -> charming_rpg_engine::Game<charming_rpg_engine::storage::MemoryStorage> {
    world(&format!("{GAME}{ASKING}"), 1)
}

#[test]
fn a_session_starting_asks_what_the_game_declares_from_the_session_it_says() {
    let mut game = asking();
    // The first session: the one asked from it
    let asked = game.session_questions();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0].question, "always");
    assert_eq!(asked[0].text, "Anything to settle first?");
    assert_eq!(asked[0].answers[0].command, "drill");
    assert_eq!(asked[0].answers[0].command_label, "Drill");

    // Nothing is run unasked: the GM starts it, and nothing changed
    accepted(game.start_session().unwrap());
    assert_eq!(read(&game, "ann", "TRAINED"), n(0));
    // While it is being played, none is starting
    assert!(game.session_questions().is_empty());

    // Between the first and second, both are asked, in the game's order
    accepted(game.end_session(&[]).unwrap());
    let asked: Vec<String> = game
        .session_questions()
        .into_iter()
        .map(|q| q.question)
        .collect();
    assert_eq!(asked, ["drilled", "always"]);
}

#[test]
fn an_answers_command_runs_for_those_ticked_and_for_no_one_else() {
    let mut game = asking();
    let ann = id(&game, "ann");
    accepted(game.start_session().unwrap());
    accepted(game.end_session(&[]).unwrap());
    let asked = game.session_questions();
    let lots = &asked[0].answers[1];
    assert_eq!(
        (lots.answer.as_str(), lots.command.as_str()),
        ("lots", "drill_hard")
    );
    accepted(game.start_session().unwrap());

    // The GM ticks Ann alone and answers "A lot": the answer names the
    // command, which runs as the GM's own would
    accepted(
        game.run_command("drill_hard", &[ann], Default::default())
            .unwrap(),
    );
    assert_eq!(read(&game, "ann", "TRAINED"), n(3));
    assert_eq!(read(&game, "bob", "TRAINED"), n(0));

    // On the Timeline as any command is
    let timeline = game.timeline().unwrap();
    assert!(
        timeline.iter().any(
            |e| matches!(&e.kind, EntryKind::Command { command, .. } if command == "drill_hard")
        )
    );
}

fn came(member: &str, here: Here, seat: charming_rpg_engine::world::EntityId) -> Attending {
    Attending {
        member: member.into(),
        here,
        seat: Some(seat),
        covered: None,
    }
}

/// Who came is said as a session starts, kept with the world and on the
/// Timeline, changed by the GM later, and read by the rules as `present()`,
/// which counts a seat the GM or another player plays
/// (see Attendance in docs/engine/seats.md).
#[test]
fn who_came_is_kept_changed_by_the_gm_and_read_by_the_rules() {
    let mut game = world(GAME, 1);
    let (ann, bob) = (id(&game, "ann"), id(&game, "bob"));
    let mut away = came("u2", Here::Away, bob);
    away.covered = Some(Cover::SatOut);
    let said = vec![came("u1", Here::Present, ann), away];
    accepted(game.start_session_with(said.clone()).unwrap());
    assert_eq!(game.attendance().len(), 1);
    assert_eq!(game.attendance()[0].session, 1);
    assert_eq!(game.attendance()[0].people, said);
    let timeline = game.timeline().unwrap();
    let started = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::SessionStarted { .. }))
        .unwrap();
    let EntryKind::SessionStarted { attendance, .. } = &started.kind else {
        unreachable!()
    };
    assert_eq!(attendance, &said, "on the Timeline");
    // Bob's player was away: Ann alone is present
    accepted(game.end_session(&[ann, bob]).unwrap());
    assert_eq!(read(&game, "ann", "CAME"), n(1));
    assert_eq!(read(&game, "bob", "CAME"), n(0));

    // The GM says Bob's player came late, after all, as an edit
    let late = vec![came("u1", Here::Present, ann), came("u2", Here::Late, bob)];
    let edit = Edit::Attendance {
        session: 1,
        people: late.clone(),
        ran: None,
    };
    accepted(game.edit(edit, None).unwrap());
    assert_eq!(game.attendance()[0].people, late);
    let no_such = Edit::Attendance {
        session: 9,
        people: late,
        ran: None,
    };
    let halted = game.edit(no_such, None).unwrap();
    assert!(
        matches!(halted, charming_rpg_engine::Outcome::Halted { .. }),
        "{halted:?}"
    );
    // A member twice, or one played for by someone away, is refused
    let twice = vec![came("u1", Here::Present, ann), came("u1", Here::Away, bob)];
    rejected(game.start_session_with(twice).unwrap());
    let mut covered = came("u2", Here::Away, bob);
    covered.covered = Some(Cover::Member {
        member: "u1".into(),
    });
    let by_away = vec![came("u1", Here::Away, ann), covered];
    rejected(game.start_session_with(by_away).unwrap());

    // A seat the GM plays for its player is at the table
    let mut played = came("u2", Here::Away, bob);
    played.covered = Some(Cover::Gm);
    accepted(
        game.start_session_with(vec![came("u1", Here::Present, ann), played])
            .unwrap(),
    );
    accepted(game.end_session(&[ann, bob]).unwrap());
    assert_eq!(read(&game, "bob", "CAME"), n(2));

    // With nobody said, everyone in a seat is present, as before
    accepted(game.start_session().unwrap());
    accepted(game.end_session(&[ann, bob]).unwrap());
    assert_eq!(read(&game, "bob", "CAME"), n(2));
    assert_eq!(game.attendance().len(), 3);
}

/// Who ran each session is kept as who came is, on the Timeline too, and
/// the GM may say it again (see Attendance in docs/engine/seats.md).
#[test]
fn who_ran_a_session_is_kept_and_may_be_said_again() {
    let mut game = world(GAME, 1);
    let ann = id(&game, "ann");
    accepted(
        game.start_session_run_by(vec![came("u1", Here::Present, ann)], vec!["gm1".into()])
            .unwrap(),
    );
    assert_eq!(game.attendance()[0].ran, ["gm1"]);
    let timeline = game.timeline().unwrap();
    let started = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::SessionStarted { .. }))
        .unwrap();
    assert!(matches!(&started.kind, EntryKind::SessionStarted { ran, .. } if ran == &["gm1"]));
    // Said again, with another GM; left alone where none is said
    let said = |ran| Edit::Attendance {
        session: 1,
        people: vec![came("u1", Here::Present, ann)],
        ran,
    };
    accepted(
        game.edit(said(Some(vec!["gm1".into(), "gm2".into()])), None)
            .unwrap(),
    );
    assert_eq!(game.attendance()[0].ran, ["gm1", "gm2"]);
    accepted(game.edit(said(None), None).unwrap());
    assert_eq!(game.attendance()[0].ran, ["gm1", "gm2"]);
}

/// A session played away from Charming is the next, ended, with its date and
/// who came, counted as one ended is, and runs no rule; it waits for none
/// being played (see Attendance in docs/engine/seats.md).
#[test]
fn a_session_played_away_is_recorded_counted_and_sets_nothing_off() {
    let mut game = world(GAME, 1);
    let (ann, bob) = (id(&game, "ann"), id(&game, "bob"));
    let away = |started, played| Edit::AwaySession {
        started,
        people: vec![came("u1", Here::Present, ann)],
        ran: vec!["gm1".into()],
        played,
    };
    // The first, before any is played here
    accepted(game.edit(away(1_700_000_000_000, vec![ann]), None).unwrap());
    assert_eq!(
        game.session(),
        Some(Session {
            number: 1,
            open: false
        })
    );
    assert_eq!(game.attendance()[0].started, 1_700_000_000_000);
    assert_eq!(game.attendance()[0].ran, ["gm1"]);
    assert_eq!(game.attendance()[0].people[0].member, "u1");
    assert_eq!(game.world().entity(ann).unwrap().sessions, 1);
    assert_eq!(game.world().entity(bob).unwrap().sessions, 0);
    // No rule heard of it: `karma_back` and `noted` set nothing
    assert_eq!(read(&game, "ann", "LAST"), n(0));
    assert_eq!(read(&game, "ann", "KARMA"), read(&game, "bob", "KARMA"));

    // The next played here is the second, and sees it counted
    accepted(game.start_session().unwrap());
    assert_eq!(game.session().unwrap().number, 2);
    assert_eq!(read(&game, "ann", "KARMA"), n(2), "sessions_played + 1");
    // Not while one is being played
    let halted = game.edit(away(1_700_100_000_000, vec![]), None).unwrap();
    assert!(
        matches!(halted, charming_rpg_engine::Outcome::Halted { .. }),
        "{halted:?}"
    );
    accepted(game.end_session(&[ann]).unwrap());
    // A member twice is refused, as it is as a session starts
    let twice = Edit::AwaySession {
        started: 1,
        people: vec![came("u1", Here::Present, ann), came("u1", Here::Away, bob)],
        ran: vec![],
        played: vec![],
    };
    rejected_edit(game.edit(twice, None).unwrap());
    // An undo takes it back as any edit
    let before = game.world().tick;
    accepted(game.edit(away(1_700_200_000_000, vec![bob]), None).unwrap());
    assert_eq!(game.session().unwrap().number, 3);
    accepted(game.undo(*before + 1).unwrap());
    assert_eq!(game.session().unwrap().number, 2);
    assert_eq!(game.world().entity(bob).unwrap().sessions, 0);
}

fn rejected_edit(outcome: charming_rpg_engine::Outcome) {
    assert!(
        matches!(outcome, charming_rpg_engine::Outcome::Rejected { .. }),
        "{outcome:?}"
    );
}
