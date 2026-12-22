//! Several player characters in one world (see Players and seats in docs/engine/seats.md), with the "Two Bonk"
//! scenario.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::{Answerer, EntryKind};
use charming_rpg_engine::world::{Edit, EntityId, Inputs, SeatChange};
use charming_rpg_engine::{Game, Outcome, PanelModel, Viewer};

mod support;
use support::content;

fn game(scenario: &str, seed: u64) -> Game<MemoryStorage> {
    let defs = charming_rpg_dsl::load_game(
        &content("systems/uugh"),
        &content(&format!("scenarios/{scenario}")),
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    Game::create_seeded(
        defs,
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        seed,
    )
    .unwrap()
}

fn seat(game: &Game<MemoryStorage>, key: &str) -> EntityId {
    game.by_key(key).unwrap()
}

/// Takes the action with this label, or this label followed by a chance.
fn take(game: &mut Game<MemoryStorage>, who: EntityId, label: &str) -> Outcome {
    let options = game.actions_for(who);
    let option = options
        .iter()
        .find(|o| o.label == label || o.label.starts_with(&format!("{label} (")))
        .unwrap_or_else(|| {
            let labels: Vec<&str> = options.iter().map(|o| o.label.as_str()).collect();
            panic!("no `{label}` in {labels:?}")
        })
        .clone();
    game.submit_as(Some(who), &option.action, &option.inputs, Answerer::Player)
        .unwrap()
}

fn last_action(game: &Game<MemoryStorage>) -> (String, Option<EntityId>) {
    let timeline = game.timeline().unwrap();
    let entry = timeline
        .iter()
        .rev()
        .find(|e| matches!(e.kind, EntryKind::Action { .. }))
        .unwrap();
    (entry.actor.clone(), entry.target)
}

#[test]
fn each_seat_acts_for_itself_and_the_timeline_says_which() {
    let mut game = game("two_bonk", 1);
    let (uugh, ugga) = (seat(&game, "uugh"), seat(&game, "ugga"));
    assert_eq!(game.seats(), [uugh, ugga]);
    assert_eq!(game.player(), Some(uugh));

    assert!(matches!(
        take(&mut game, ugga, "Wake up"),
        Outcome::Accepted { .. }
    ));
    assert_eq!(last_action(&game), ("ugga".to_string(), Some(ugga)));

    // Ugga being awake does nothing for Uugh, who wakes for himself.
    assert!(game.actions_for(uugh).iter().any(|o| o.label == "Wake up"));
    assert!(!game.actions_for(ugga).iter().any(|o| o.label == "Wake up"));
    take(&mut game, uugh, "Wake up");
    assert_eq!(last_action(&game), ("uugh".to_string(), Some(uugh)));
}

#[test]
fn the_gm_acting_for_a_seat_is_recorded_as_the_gm() {
    let mut game = game("two_bonk", 1);
    let ugga = seat(&game, "ugga");
    game.submit_as(Some(ugga), "wake_up", &BTreeMap::new(), Answerer::Gm)
        .unwrap();
    assert_eq!(last_action(&game), ("GM".to_string(), Some(ugga)));
}

#[test]
fn a_refused_action_says_whose_it_was() {
    let mut game = game("two_bonk", 1);
    let ugga = seat(&game, "ugga");
    let outcome = game
        .submit_as(
            Some(ugga),
            "no_such_action",
            &BTreeMap::new(),
            Answerer::Player,
        )
        .unwrap();
    assert!(matches!(outcome, Outcome::Rejected { .. }));
    let timeline = game.timeline().unwrap();
    let last = timeline.last().unwrap();
    assert!(matches!(last.kind, EntryKind::RejectedAction { .. }));
    assert_eq!((last.actor.as_str(), last.target), ("ugga", Some(ugga)));
}

#[test]
fn a_view_is_of_the_seat_looking_at_it() {
    let game = game("two_bonk", 1);
    let (uugh, ugga) = (seat(&game, "uugh"), seat(&game, "ugga"));
    let sheet = game
        .view_for("character_sheet", None, Viewer::player(Some(ugga)))
        .unwrap();
    assert!(
        matches!(
            &sheet.panels[0],
            PanelModel::Attributes { title, .. } if title == "Ugga"
        ),
        "{sheet:?}"
    );

    // Each sees only their own actions, however a view reaches them.
    let actions_in = |viewer| {
        let play = game
            .view_for("play", None, Viewer::player(Some(viewer)))
            .unwrap();
        play.panels
            .iter()
            .any(|c| matches!(c, PanelModel::Actions { actions } if !actions.is_empty()))
    };
    assert!(actions_in(uugh));
    assert!(actions_in(ugga));
    assert_eq!(game.summary_for(Some(ugga)).player, Some(ugga));
}

#[test]
fn a_seat_is_near_what_is_near_it() {
    let mut game = game("two_bonk", 1);
    let (uugh, ugga) = (seat(&game, "uugh"), seat(&game, "ugga"));
    let rabbit = seat(&game, "rabbit");
    take(&mut game, ugga, "Wake up");
    take(&mut game, ugga, "Go to Outside");
    assert!(game.nearby_for(ugga).contains(&rabbit));
    assert!(!game.nearby_for(uugh).contains(&rabbit));
}

#[test]
fn a_prompt_goes_to_the_seat_it_is_about_and_reruns_for_it() {
    // Several seeds, as the bite may miss before it is worth ducking.
    for seed in 0..40 {
        let mut game = game("two_bonk", seed);
        let (uugh, ugga) = (seat(&game, "uugh"), seat(&game, "ugga"));
        take(&mut game, ugga, "Wake up");
        take(&mut game, ugga, "Pick up Tree branch");
        take(&mut game, ugga, "Go to Outside");
        for _ in 0..3 {
            if game
                .actions_for(ugga)
                .iter()
                .any(|o| o.label.starts_with("Hit Vorpal Bunny"))
                && matches!(
                    take(&mut game, ugga, "Hit Vorpal Bunny"),
                    Outcome::Waiting { .. }
                )
            {
                assert_eq!(game.prompt().unwrap().key.actor, ugga);
                // The world waits, for Uugh too.
                let outcome = game
                    .submit_as(Some(uugh), "wake_up", &BTreeMap::new(), Answerer::Player)
                    .unwrap();
                assert!(matches!(outcome, Outcome::Rejected { .. }));

                game.answer(true, Answerer::Player).unwrap();
                let timeline = game.timeline().unwrap();
                let answered = timeline
                    .iter()
                    .rev()
                    .find(|e| matches!(e.kind, EntryKind::Answered { .. }))
                    .unwrap();
                assert_eq!(answered.actor, "ugga");
                // The tick ran again as Ugga's, not as the first seat's.
                assert_eq!(last_action(&game), ("ugga".to_string(), Some(ugga)));
                return;
            }
        }
    }
    panic!("no bite in 40 seeds");
}

#[test]
fn one_seat_plays_as_it_always_did_and_is_named() {
    let mut game = game("morning_bonk", 1);
    let uugh = seat(&game, "uugh");
    assert_eq!(game.seats(), [uugh]);
    game.submit("wake_up", &BTreeMap::new()).unwrap();
    assert_eq!(last_action(&game), ("uugh".to_string(), Some(uugh)));
}

#[test]
fn a_restart_is_the_gms() {
    let mut game = game("morning_bonk", 1);
    game.restart().unwrap();
    let timeline = game.timeline().unwrap();
    let restarted = timeline.iter().rev().find(|e| e.actor == "GM");
    assert!(restarted.is_some());
}

/// Campus Crowd: four runners on one map, whose turns start with the first
/// action.
fn crowd() -> Game<MemoryStorage> {
    let defs = charming_rpg_dsl::load_game(
        &content("systems/Kinetic Campus"),
        &content("scenarios/campus_crowd"),
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    Game::create_seeded(defs, MemoryStorage::default(), Box::new(FixedClock(0)), 1).unwrap()
}

fn seat_edit(entity: EntityId, change: SeatChange) -> Edit {
    Edit::Seat { entity, change }
}

fn accepted(outcome: &Outcome) {
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
}

/// A world keeps its own seats, the scenario's as it begins, and every
/// reader of the seats in play reads them (see Seats in docs/engine/seats.md).
#[test]
fn a_world_keeps_its_own_seats_from_the_scenarios() {
    let game = crowd();
    let keys = ["ren", "sam", "kit", "jo"].map(|k| seat(&game, k));
    assert_eq!(game.seats(), keys);
    assert_eq!(game.all_seats(), keys);
    let kept: Vec<EntityId> = game.world().seats.iter().map(|s| s.entity).collect();
    assert_eq!(kept, keys);
}

/// A seat set aside leaves the map and the turns, keeps everything, and
/// is no seat in play, but its player keeps it; brought back, it stands
/// beside the party (see A seat set aside in docs/engine/seats.md).
#[test]
fn a_seat_set_aside_leaves_the_map_and_turns_and_comes_back_beside_the_party() {
    let mut game = crowd();
    let (ren, kit) = (seat(&game, "ren"), seat(&game, "kit"));
    let campus = game.by_key("campus").unwrap();
    accepted(&game.set_encounter(true, None).unwrap());
    let taking_part = |g: &Game<MemoryStorage>, id| {
        g.world()
            .time
            .turns
            .as_ref()
            .is_some_and(|t| t.participants.iter().any(|(p, _)| *p == id))
    };
    assert!(taking_part(&game, kit));
    let chain = game.attribute(kit, "CHAIN").unwrap();

    accepted(&game.edit(seat_edit(kit, SeatChange::Aside), None).unwrap());
    assert!(!taking_part(&game, kit), "it leaves the turns");
    assert!(
        game.world().entity(kit).unwrap().location.is_none(),
        "and the map"
    );
    assert!(!game.seats().contains(&kit) && !game.played().contains(&kit));
    assert!(game.all_seats().contains(&kit), "its player keeps the seat");
    assert_eq!(
        game.attribute(kit, "CHAIN").unwrap(),
        chain,
        "it keeps what it has"
    );
    assert_eq!(game.summary_for(None).aside, [kit]);
    // It takes nothing while it is set aside, and is told why
    assert!(game.actions_for(kit).is_empty());
    let refused = game
        .submit_as(Some(kit), "end_turn", &Inputs::new(), Answerer::Player)
        .unwrap();
    let Outcome::Rejected { reason } = refused else {
        panic!("{refused:?}")
    };
    assert_eq!(reason, "Kit is set aside for now.");
    // On the Timeline as a GM edit, the cause of what it did
    let timeline = game.timeline().unwrap();
    let set = timeline
        .iter()
        .rev()
        .find(|e| matches!(e.kind, EntryKind::SeatChanged { .. }))
        .unwrap();
    assert_eq!(set.target, Some(kit));
    let cause = timeline.iter().find(|e| Some(e.id) == set.cause).unwrap();
    assert!(matches!(cause.kind, EntryKind::Edited { .. }));
    // Set aside again, or brought back when it is not, is refused
    let again = game.edit(seat_edit(kit, SeatChange::Aside), None).unwrap();
    assert!(matches!(again, Outcome::Halted { .. }), "{again:?}");

    accepted(&game.edit(seat_edit(kit, SeatChange::Back), None).unwrap());
    assert!(game.seats().contains(&kit));
    assert_eq!(game.world().map_of(game.definition(), kit), Some(campus));
    let (at, by) = (
        game.world().position(kit).unwrap(),
        game.world().position(ren).unwrap(),
    );
    assert_ne!(at, by, "beside Ren, not on him");
    assert!(game.summary_for(None).aside.is_empty());
}

/// The seats are part of the world: an undo puts a seat set aside back in
/// play, a restart puts the scenario's back, and both are on the Timeline.
#[test]
fn an_undo_and_a_restart_put_the_seats_back() {
    let mut game = crowd();
    let kit = seat(&game, "kit");
    accepted(&game.edit(seat_edit(kit, SeatChange::Aside), None).unwrap());
    assert!(!game.seats().contains(&kit));
    let undoable = game.undoable().unwrap();
    game.undo(undoable[0].tick).unwrap();
    assert!(game.seats().contains(&kit));
    assert!(game.world().entity(kit).unwrap().location.is_some());

    accepted(&game.edit(seat_edit(kit, SeatChange::Aside), None).unwrap());
    game.restart().unwrap();
    assert_eq!(game.seats(), game.all_seats());
    assert!(game.seats().contains(&kit));
}

/// A seat added in play is a seat of the world from then on: in the turns
/// and the party, standing beside it; one of another type, with no key, or
/// a seat already, is refused (see A seat added in play in docs/engine/seats.md).
#[test]
fn a_seat_added_in_play_joins_the_party() {
    let mut game = crowd();
    let ren = seat(&game, "ren");
    let campus = game.by_key("campus").unwrap();
    let made = Edit::Create {
        key: Some("lee".into()),
        name: "Lee".into(),
        description: None,
        entity_type: Some("runner".into()),
        definition: None,
        location: None,
        holder: None,
        values: std::collections::BTreeMap::new(),
    };
    accepted(&game.edit(made, None).unwrap());
    let lee = seat(&game, "lee");
    accepted(&game.edit(seat_edit(lee, SeatChange::Add), None).unwrap());
    assert_eq!(game.seats().last(), Some(&lee), "after the others");
    assert_eq!(game.world().map_of(game.definition(), lee), Some(campus));
    assert_ne!(game.world().position(lee), game.world().position(ren));
    let again = game.edit(seat_edit(lee, SeatChange::Add), None).unwrap();
    assert!(matches!(again, Outcome::Halted { .. }), "{again:?}");
    let ground = game.by_key("campus").unwrap();
    let other = game.edit(seat_edit(ground, SeatChange::Add), None).unwrap();
    let Outcome::Halted { reason } = other else {
        panic!("{other:?}")
    };
    assert!(reason.contains("a seat is a `runner`"), "{reason}");
    // A seat of the world cannot be removed, as one of the scenario's cannot
    let gone = game.edit(Edit::Remove { entity: lee }, None).unwrap();
    assert!(matches!(gone, Outcome::Halted { .. }), "{gone:?}");
}
