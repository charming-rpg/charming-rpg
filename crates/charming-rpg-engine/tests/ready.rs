//! Readied actions, group Initiative, and how hard a fight is (see
//! Turns and Encounters in docs/engine/turns.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind, TurnEntry};
use charming_rpg_engine::world::{EntityId, Input, Inputs, Value};
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{accepted, id, night, rejected};

/// Moves the turns on, the GM ending turns and moving time on, until it is
/// `who`'s turn.
fn turn_of(game: &mut Game<MemoryStorage>, who: EntityId) {
    for _ in 0..20 {
        if game.turn_of().contains(&who) {
            return;
        }
        if game.prompt().is_some() {
            game.answer(false, Answerer::Gm).unwrap();
        } else if game.time_request().is_some() {
            game.approve_time().unwrap();
        } else {
            game.end_turn(None, Answerer::Gm).unwrap();
        }
    }
    panic!("never {who:?}'s turn");
}

fn at(target: EntityId) -> Inputs {
    BTreeMap::from([("target".to_string(), Input::Entity(target))])
}

fn turn_entries(game: &Game<MemoryStorage>) -> Vec<TurnEntry> {
    game.timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Turn { what } => Some(what.clone()),
            _ => None,
        })
        .collect()
}

/// Bryn holds a strike at the ghoul, for when one of the watch is hurt.
/// The ghoul's turn may come next, and hurt Ash: Bryn says no to that, so
/// the hold waits on.
fn bryn_holds(game: &mut Game<MemoryStorage>) -> (EntityId, EntityId, EntityId) {
    let [ash, bryn, ghoul] = ["ash", "bryn", "ghoul"].map(|k| id(game, k));
    accepted(game.set_encounter(true, None).unwrap());
    turn_of(game, bryn);
    let outcome = game
        .ready_action(
            Some(bryn),
            Answerer::Player,
            "strike",
            &at(ghoul),
            "ally_hurt",
        )
        .unwrap();
    if matches!(outcome, Outcome::Waiting { .. }) {
        accepted(game.answer(false, Answerer::Player).unwrap());
    } else {
        accepted(outcome);
    }
    (ash, bryn, ghoul)
}

fn hurt(game: &mut Game<MemoryStorage>, who: EntityId) -> Outcome {
    let values = BTreeMap::from([("amount".to_string(), Value::whole(1))]);
    game.run_command("deal_damage", &[who], values).unwrap()
}

#[test]
fn a_held_action_is_asked_about_when_its_trigger_happens_and_taken_on_yes() {
    let mut game = night();
    let (ash, bryn, _) = bryn_holds(&mut game);
    // Holding used the turn's one action.
    assert!(!game.turn_of().contains(&bryn));
    let held = game.held();
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].who, bryn);
    assert_eq!(held[0].waits_for, "When one of the watch is hurt");
    assert!(
        held[0].label.starts_with("Strike Ghoul"),
        "{}",
        held[0].label
    );
    assert!(turn_entries(&game).contains(&TurnEntry::Readied {
        who: bryn,
        action: "strike".into(),
        ready: "ally_hurt".into(),
    }));

    let Outcome::Waiting { question } = hurt(&mut game, ash) else {
        panic!("Bryn was not asked");
    };
    assert!(
        question.ends_with("now? (When one of the watch is hurt)"),
        "{question}"
    );
    assert_eq!(game.prompt().unwrap().key.actor, bryn);
    accepted(game.answer(true, Answerer::Player).unwrap());
    assert!(game.held().is_empty());
    // The strike was taken, as Bryn, caused by the hold firing.
    let timeline = game.timeline().unwrap();
    let strike = timeline
        .iter()
        .rev()
        .find(|e| matches!(&e.kind, EntryKind::Action { action, .. } if action == "strike"))
        .unwrap();
    assert_eq!(strike.actor, "bryn");
    let timeline = game.timeline().unwrap();
    let fired = timeline
        .iter()
        .find(|e| Some(e.id) == strike.cause)
        .unwrap();
    assert!(matches!(
        &fired.kind,
        EntryKind::Turn {
            what: TurnEntry::Fired { .. }
        }
    ));
    let log = game.event_log();
    assert!(
        log.iter().any(|l| l.starts_with("Bryn strikes Ghoul")),
        "{log:?}"
    );
}

#[test]
fn the_ghouls_own_turn_sets_it_off() {
    let mut game = night();
    let [bryn, ghoul] = ["bryn", "ghoul"].map(|k| id(&game, k));
    accepted(game.set_encounter(true, None).unwrap());
    turn_of(&mut game, bryn);
    // With seed 1 the ghoul comes next, and its lunge hurts Ash.
    let outcome = game
        .ready_action(
            Some(bryn),
            Answerer::Player,
            "strike",
            &at(ghoul),
            "ally_hurt",
        )
        .unwrap();
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    accepted(game.answer(true, Answerer::Player).unwrap());
    let log = game.event_log();
    let lunge = log
        .iter()
        .position(|l| l.starts_with("Ghoul lunges"))
        .unwrap();
    let strike = log
        .iter()
        .position(|l| l.starts_with("Bryn strikes Ghoul"))
        .unwrap();
    assert!(lunge < strike, "{log:?}");
}

#[test]
fn no_and_it_waits_on_for_the_next_time() {
    let mut game = night();
    let (ash, ..) = bryn_holds(&mut game);
    assert!(matches!(hurt(&mut game, ash), Outcome::Waiting { .. }));
    accepted(game.answer(false, Answerer::Player).unwrap());
    assert_eq!(game.held().len(), 1);
    assert!(matches!(hurt(&mut game, ash), Outcome::Waiting { .. }));
}

#[test]
fn it_is_not_asked_when_its_condition_is_false() {
    let mut game = night();
    let (_, bryn, ghoul) = bryn_holds(&mut game);
    // The ghoul is no one of the watch, and Bryn being hurt is not another.
    accepted(hurt(&mut game, ghoul));
    accepted(hurt(&mut game, bryn));
    assert_eq!(game.held().len(), 1);
}

#[test]
fn a_hold_ends_unused_as_its_holders_next_turn_starts() {
    let mut game = night();
    let (_, bryn, _) = bryn_holds(&mut game);
    turn_of(&mut game, bryn);
    assert!(game.held().is_empty());
    assert!(turn_entries(&game).contains(&TurnEntry::HoldEnded {
        who: bryn,
        action: "strike".into(),
    }));
}

#[test]
fn the_gm_fires_a_hold_at_any_time() {
    let mut game = night();
    let (_, bryn, _) = bryn_holds(&mut game);
    accepted(game.fire_held(bryn).unwrap());
    assert!(game.held().is_empty());
    assert!(game.prompt().is_none());
    assert!(
        game.event_log()
            .iter()
            .any(|l| l.starts_with("Bryn strikes Ghoul"))
    );
    assert_eq!(
        rejected(game.fire_held(bryn).unwrap()),
        "Bryn holds no action."
    );
}

#[test]
fn holding_is_refused_out_of_turn_and_for_what_cannot_be_held() {
    let mut game = night();
    let [ash, bryn, ghoul] = ["ash", "bryn", "ghoul"].map(|k| id(&game, k));
    accepted(game.set_encounter(true, None).unwrap());
    turn_of(&mut game, bryn);
    let reason = rejected(
        game.ready_action(
            Some(ash),
            Answerer::Player,
            "strike",
            &at(ghoul),
            "ally_hurt",
        )
        .unwrap(),
    );
    assert!(reason.starts_with("It is not your turn."), "{reason}");
    let reason = rejected(
        game.ready_action(Some(bryn), Answerer::Player, "strike", &at(ghoul), "nope")
            .unwrap(),
    );
    assert_eq!(reason, "This game system has no ready block `nope`.");
    let reason = rejected(
        game.ready_action(
            Some(bryn),
            Answerer::Player,
            "strike",
            &at(ash),
            "ally_hurt",
        )
        .unwrap(),
    );
    assert_eq!(reason, "That action is not available.");
}

#[test]
fn a_hold_whose_action_cannot_be_taken_now_is_not_asked_about() {
    let mut game = night();
    let (ash, bryn, _) = bryn_holds(&mut game);
    let down = charming_rpg_engine::world::Edit::Set {
        entity: bryn,
        attribute: "LIF".into(),
        value: Value::whole(0),
    };
    accepted(game.edit(down, None).unwrap());
    accepted(hurt(&mut game, ash));
    assert_eq!(game.held().len(), 1);
}

#[test]
fn undo_puts_a_hold_back() {
    let mut game = night();
    let (ash, bryn, _) = bryn_holds(&mut game);
    let tick = game.world().tick + 1;
    assert!(matches!(hurt(&mut game, ash), Outcome::Waiting { .. }));
    accepted(game.answer(true, Answerer::Player).unwrap());
    assert!(game.held().is_empty());
    accepted(game.undo(tick).unwrap());
    assert_eq!(game.held()[0].who, bryn);
}

const PACK: &str = r#"
system "s" {
  name    = "S"
  version = "1"
  turns {
    mode  = "encounter"
    from  = being
    group = self.definition
    roll "i" {
      dice = "1d1000"
    }
  }
}
entity_type "being" {}
definition "rat" {
  type = being
}
action "wait" {
  label = "Wait"
  actor = being
}
scenario "t" {
  name   = "T"
  system = s
  player = hero
}
entity "rat_a" {
  definition = rat
}
entity "hero" {
  type = being
}
entity "rat_b" {
  definition = rat
}
entity "loner" {
  type = being
}
entity "rat_c" {
  definition = rat
}
"#;

#[test]
fn a_group_rolls_once_and_its_slots_are_together() {
    let mut game = support::world(PACK, 3);
    let [rat_a, hero, rat_b, loner, rat_c] =
        ["rat_a", "hero", "rat_b", "loner", "rat_c"].map(|k| id(&game, k));
    accepted(
        game.set_encounter(true, Some(vec![rat_a, hero, rat_b, loner]))
            .unwrap(),
    );
    let rolls = |g: &Game<MemoryStorage>| {
        g.timeline()
            .unwrap()
            .iter()
            .filter(|e| matches!(e.kind, EntryKind::Roll { .. }))
            .count()
    };
    assert_eq!(rolls(&game), 3, "the rats roll once");
    let order = |g: &Game<MemoryStorage>| {
        g.summary_as(charming_rpg_engine::Viewer::gm(None))
            .turns
            .unwrap()
            .slots
    };
    let slots = order(&game);
    let a = slots.iter().position(|s| *s == Some(rat_a)).unwrap();
    assert_eq!(slots[a + 1], Some(rat_b), "{slots:?}");

    // Another rat joins after the last of them, with no roll.
    accepted(game.join_encounter(rat_c).unwrap());
    assert_eq!(rolls(&game), 3);
    let slots = order(&game);
    assert_eq!(slots[a + 2], Some(rat_c), "{slots:?}");
}

#[test]
fn the_game_says_how_hard_a_fight_is() {
    let game = night();
    let [ash, bryn, ghoul] = ["ash", "bryn", "ghoul"].map(|k| id(&game, k));
    // The ghoul's 14 Life against the watch's 20, then 10.
    assert_eq!(
        game.difficulty(&[ash, bryn, ghoul]).as_deref(),
        Some("Fair")
    );
    assert_eq!(game.difficulty(&[ash, ghoul]).as_deref(), Some("Hard"));
    let none = support::world(PACK, 1);
    assert_eq!(none.difficulty(&[]), None);
}
