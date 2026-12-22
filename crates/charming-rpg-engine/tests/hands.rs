//! The GM's hands free: the rules play a character, and the GM switches
//! their mode (see The GM's hands free in docs/engine/gm.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::model::GmMode;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind};
use charming_rpg_engine::world::{Edit, EntityId};
use charming_rpg_engine::{Game, Outcome, Viewer};

mod support;
use support::{accepted, id, night, rejected};

fn mode(game: &mut Game<MemoryStorage>, mode: GmMode) -> Outcome {
    game.edit(Edit::Gm { mode }, None).unwrap()
}

fn rules_play(game: &mut Game<MemoryStorage>, entity: EntityId, on: bool) -> Outcome {
    game.edit(Edit::RulesPlay { entity, on }, None).unwrap()
}

/// A manual GM in Vigil, in turns, at the ghoul's slot, which waits.
fn waiting_for_the_ghoul() -> (Game<MemoryStorage>, EntityId) {
    let mut game = night();
    let ghoul = id(&game, "ghoul");
    accepted(mode(&mut game, GmMode::Manual));
    accepted(game.set_encounter(true, None).unwrap());
    for _ in 0..6 {
        if game.turn_of() == [ghoul] {
            return (game, ghoul);
        }
        if game.time_request().is_some() {
            game.approve_time().unwrap();
        } else {
            game.end_turn(None, Answerer::Gm).unwrap();
        }
    }
    panic!("never the ghoul's turn");
}

fn lunges(game: &Game<MemoryStorage>, who: &str) -> usize {
    let said = format!("{who} lunges");
    game.event_log()
        .iter()
        .filter(|l| l.starts_with(&said))
        .count()
}

#[test]
fn a_manual_gm_waits_on_a_creature_until_the_rules_play_it() {
    let (mut game, ghoul) = waiting_for_the_ghoul();
    assert_eq!(game.summary_as(Viewer::gm(None)).gm, "manual");
    assert_eq!(lunges(&game, "Ghoul"), 0);
    // Handing the creature whose turn it is to the rules takes it at once.
    accepted(rules_play(&mut game, ghoul, true));
    assert_eq!(lunges(&game, "Ghoul"), 1);
    assert_ne!(game.turn_of(), [ghoul]);
    assert_eq!(game.summary_as(Viewer::gm(None)).rules_play, [ghoul]);
    let timeline = game.timeline().unwrap();
    let set = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::RulesPlaySet { on: true }))
        .unwrap();
    assert_eq!(set.target, Some(ghoul));
}

#[test]
fn the_rules_play_a_seat_for_a_player_who_is_away() {
    let mut game = night();
    let bryn = id(&game, "bryn");
    accepted(mode(&mut game, GmMode::Manual));
    accepted(rules_play(&mut game, bryn, true));
    accepted(game.set_encounter(true, None).unwrap());
    for _ in 0..8 {
        if lunges(&game, "Bryn") > 0 {
            break;
        }
        if game.time_request().is_some() {
            game.approve_time().unwrap();
        } else {
            game.end_turn(None, Answerer::Gm).unwrap();
        }
    }
    // Vigil's own rule on the turn event, for any fighter.
    assert_eq!(lunges(&game, "Bryn"), 1, "{:?}", game.event_log());
    assert!(!game.turn_of().contains(&bryn));
}

#[test]
fn switching_to_automatic_takes_what_waits_for_the_gm() {
    let (mut game, ghoul) = waiting_for_the_ghoul();
    accepted(mode(&mut game, GmMode::Auto));
    assert_eq!(lunges(&game, "Ghoul"), 1);
    assert_ne!(game.turn_of(), [ghoul]);
    assert_eq!(game.summary_as(Viewer::gm(None)).gm, "auto");
}

#[test]
fn switching_to_automatic_approves_the_time_waiting() {
    let mut game = night();
    accepted(mode(&mut game, GmMode::Manual));
    accepted(game.set_encounter(true, None).unwrap());
    for _ in 0..6 {
        if game.time_request().is_some() {
            break;
        }
        game.end_turn(None, Answerer::Gm).unwrap();
    }
    assert!(game.time_request().is_some());
    let now = game.world().time.now;
    accepted(mode(&mut game, GmMode::Auto));
    assert!(game.time_request().is_none());
    assert_eq!(game.world().time.now, now + 1);
}

#[test]
fn switching_to_the_mode_it_is_in_is_refused() {
    let mut game = night();
    let ghoul = id(&game, "ghoul");
    let reason = rejected(mode(&mut game, GmMode::Auto));
    assert!(reason.contains("The GM is already automatic."), "{reason}");
    let reason = rejected(rules_play(&mut game, ghoul, false));
    assert!(reason.contains("The rules do not play Ghoul."), "{reason}");
}

#[test]
fn a_restart_keeps_who_is_at_the_table_and_undo_puts_it_back() {
    let mut game = night();
    let ghoul = id(&game, "ghoul");
    accepted(mode(&mut game, GmMode::Manual));
    accepted(rules_play(&mut game, ghoul, true));
    game.restart().unwrap();
    assert_eq!(game.summary_as(Viewer::gm(None)).gm, "manual");
    assert_eq!(game.world().rules_play, [ghoul]);

    let mut game = night();
    let tick = game.world().tick + 1;
    accepted(mode(&mut game, GmMode::Manual));
    accepted(rules_play(&mut game, ghoul, true));
    accepted(game.undo(tick).unwrap());
    assert!(game.world().rules_play.is_empty());
    assert_eq!(game.summary_as(Viewer::gm(None)).gm, "auto");
}

#[test]
fn what_the_rules_did_is_told_with_its_lines_until_someone_else_ends_a_turn() {
    let (mut game, ghoul) = waiting_for_the_ghoul();
    let gm = Viewer::gm(None);
    assert!(game.rules_did(gm).unwrap().is_empty());
    accepted(rules_play(&mut game, ghoul, true));
    let did = game.rules_did(gm).unwrap();
    assert_eq!(did.len(), 1, "{did:?}");
    assert_eq!(did[0].who, ghoul);
    assert!(
        did[0].lines.iter().any(|l| l.starts_with("Ghoul lunges")),
        "{:?}",
        did[0].lines
    );
    // Its own turn's lines, not the turn's heading.
    assert!(!did[0].lines.iter().any(|l| l == "Ghoul's turn."));
    // The tick it was in can be undone, and what that tick was is said:
    // a tick of its own after the edit.
    assert_eq!(did[0].undo.as_deref(), Some("the rules taking a turn"));
    let tick = did[0].tick;
    // Ended by the rules, as the Timeline says.
    assert!(game.timeline().unwrap().iter().any(|e| matches!(
        &e.kind,
        EntryKind::Turn {
            what: charming_rpg_engine::timeline::TurnEntry::Ended {
                who: Some(w),
                by_rules: true
            }
        } if *w == ghoul
    )));

    // Undoing it, it is no longer told.
    accepted(game.undo(tick).unwrap());
    assert!(game.rules_did(gm).unwrap().is_empty());

    // Taken again, and then a turn ended by the GM: what the rules did
    // before it is no longer news.
    assert_eq!(game.turn_of(), [ghoul]);
    accepted(game.rules_take_turn().unwrap());
    assert_eq!(game.rules_did(gm).unwrap().len(), 1);
    for _ in 0..6 {
        if game.time_request().is_some() {
            game.approve_time().unwrap();
        } else if !game.turn_of().is_empty() && !game.turn_of().contains(&ghoul) {
            game.end_turn(None, Answerer::Gm).unwrap();
            break;
        }
    }
    let did = game.rules_did(gm).unwrap();
    assert!(did.iter().all(|t| t.tick > tick), "{did:?}");
}

/// A manual GM in Vigil, with the game's definitions changed by `tweak`, at
/// the ghoul's slot.
fn waiting_with(
    tweak: impl FnOnce(&mut charming_rpg_dsl::model::GameDefinition),
) -> (Game<MemoryStorage>, EntityId) {
    let mut defs = charming_rpg_dsl::load_game(
        &support::content("systems/vigil"),
        &support::content("scenarios/vigil_night"),
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    tweak(&mut defs);
    let mut game = Game::create_seeded(
        defs,
        MemoryStorage::default(),
        Box::new(charming_rpg_engine::storage::FixedClock(0)),
        1,
    )
    .unwrap();
    let ghoul = id(&game, "ghoul");
    accepted(mode(&mut game, GmMode::Manual));
    accepted(game.set_encounter(true, None).unwrap());
    for _ in 0..6 {
        if game.turn_of() == [ghoul] {
            return (game, ghoul);
        }
        if game.time_request().is_some() {
            game.approve_time().unwrap();
        } else {
            game.end_turn(None, Answerer::Gm).unwrap();
        }
    }
    panic!("never the ghoul's turn");
}

fn nothing_said(game: &mut Game<MemoryStorage>, ghoul: EntityId) -> String {
    accepted(game.rules_take_turn().unwrap());
    let did = game.rules_did(Viewer::gm(None)).unwrap();
    assert_eq!(did.len(), 1, "{did:?}");
    assert_eq!(did[0].who, ghoul);
    assert!(did[0].lines.is_empty(), "{:?}", did[0].lines);
    did[0].nothing.clone().expect("a reason")
}

#[test]
fn what_the_rules_did_says_why_when_it_was_nothing() {
    // A game which names no event for a turn
    let (mut game, ghoul) = waiting_with(|d| {
        if let Some(t) = d.system.turns.as_mut() {
            t.event = None;
        }
    });
    let why = nothing_said(&mut game, ghoul);
    assert!(
        why.contains("Ghoul") && why.contains("names no event"),
        "{why}"
    );

    // No rule on the event
    let (mut game, ghoul) = waiting_with(|d| d.rules.retain(|r| r.name != "the_dark_attacks"));
    let why = nothing_said(&mut game, ghoul);
    assert!(why.contains("no rule is on take_turn"), "{why}");

    // Rules on it, for another kind
    let (mut game, ghoul) = waiting_with(|d| {
        for r in &mut d.rules {
            if r.name == "the_dark_attacks" {
                r.applies_to = Some("place".into());
            }
        }
    });
    let why = nothing_said(&mut game, ghoul);
    assert!(why.contains("not for a fighter"), "{why}");

    // Rules which fit, and found nothing to do: no foe left
    let (mut game, ghoul) = waiting_with(|_| {});
    for foe in ["ash", "bryn"] {
        let entity = id(&game, foe);
        accepted(
            game.edit(
                Edit::Set {
                    entity,
                    attribute: "LIF".into(),
                    value: charming_rpg_engine::world::Value::whole(0),
                },
                None,
            )
            .unwrap(),
        );
    }
    let why = nothing_said(&mut game, ghoul);
    assert!(why.contains("found anything it could do"), "{why}");
}

#[test]
fn what_the_rules_did_says_nothing_of_why_when_it_did_something() {
    let (mut game, ghoul) = waiting_for_the_ghoul();
    accepted(rules_play(&mut game, ghoul, true));
    let did = game.rules_did(Viewer::gm(None)).unwrap();
    assert!(did[0].nothing.is_none(), "{:?}", did[0]);
}
