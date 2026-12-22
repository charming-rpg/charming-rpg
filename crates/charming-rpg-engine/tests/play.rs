//! A seat playing something other than itself (see Swap and possession in docs/engine/seats.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::eval::Eval;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind, StatusEnd};
use charming_rpg_engine::world::{Edit, EntityId, Value};
use charming_rpg_engine::{Game, Outcome, PanelModel, Viewer};

mod support;
use support::{id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
  time {
    unit  = "round"
    event = round_passed
  }
}
event "round_passed" {}
entity_type "being" {
  attribute "TOLD" {
    type    = number
    default = 0
  }
}
action "wait" {
  label = "Wait"
  actor = being
}
action "exchange" {
  label = "Exchange"
  actor = being
  effect "play" {
    seat  = entity.ann
    as    = entity.bob
    lasts = 3
  }
  effect "play" {
    seat  = entity.bob
    as    = entity.ann
    lasts = 3
  }
}
action "uneven" {
  label = "Uneven"
  actor = being
  effect "play" {
    seat  = entity.ann
    as    = entity.bob
    lasts = 1
  }
  effect "play" {
    seat  = entity.bob
    as    = entity.ann
    lasts = 3
  }
}
action "haunt" {
  label = "Haunt"
  actor = being
  effect "play" {
    seat = self
    as   = entity.guard
  }
}
action "leave" {
  label = "Leave"
  actor = being
  effect "end_play" {
    seat = self
  }
}
action "stand_aside" {
  label = "Stand aside"
  actor = being
  effect "play" {
    seat = self
    as   = null
  }
}
action "steal" {
  label = "Steal"
  actor = being
  effect "play" {
    seat = entity.ann
    as   = entity.bob
  }
}
action "both" {
  label = "Both"
  actor = being
  effect "play" {
    seat = entity.ann
    as   = entity.guard
  }
  effect "play" {
    seat = entity.bob
    as   = entity.guard
  }
}
action "no_seat" {
  label = "No seat"
  actor = being
  effect "play" {
    seat = entity.rock
    as   = entity.guard
  }
}
action "dismiss" {
  label = "Dismiss"
  actor = being
  effect "remove" {
    entity = entity.guard
  }
}
rule "told" {
  applies_to = being
  on         = engine.control_changed
  effect "change" {
    attribute = self.TOLD
    by        = 1
  }
}
scenario "sc" {
  name    = "Sc"
  system  = s
  players = [ann, bob]
}
entity "ann" {
  type = being
  name = "Ann"
}
entity "bob" {
  type = being
  name = "Bob"
}
entity "guard" {
  type = being
  name = "Guard"
}
entity "rock" {
  type = being
  name = "Rock"
}
"#;

fn game() -> Game<MemoryStorage> {
    world(GAME, 1)
}

fn does(game: &mut Game<MemoryStorage>, who: EntityId, action: &str) -> Outcome {
    let inputs = Default::default();
    game.submit_as(Some(who), action, &inputs, Answerer::Player)
        .unwrap()
}

fn told(game: &Game<MemoryStorage>, key: &str) -> i64 {
    match read(game, id(game, key), "TOLD") {
        Value::Number(n) => n.to_int().unwrap(),
        other => panic!("{other:?}"),
    }
}

fn read(game: &Game<MemoryStorage>, who: EntityId, attr: &str) -> Value {
    let world = game.world();
    Eval::new(game.definition(), world)
        .attribute(None, who, attr)
        .unwrap()
}

#[test]
fn a_seat_plays_itself_until_something_says_otherwise() {
    let game = game();
    let (ann, bob) = (id(&game, "ann"), id(&game, "bob"));
    assert_eq!(game.seats(), [ann, bob]);
    assert_eq!(game.played(), [ann, bob]);
    assert_eq!(game.playing(ann), Some(ann));
}

#[test]
fn two_characters_exchange_and_neither_finds_the_other_taken() {
    let mut game = game();
    let (ann, bob) = (id(&game, "ann"), id(&game, "bob"));
    assert!(matches!(
        does(&mut game, ann, "exchange"),
        Outcome::Accepted { .. }
    ));
    assert_eq!(game.playing(ann), Some(bob));
    assert_eq!(game.playing(bob), Some(ann));
    // The seats stay as they were.
    assert_eq!(game.seats(), [ann, bob]);
    let timeline = game.timeline().unwrap();
    let started = timeline.iter();
    let started = started.filter(|e| matches!(e.kind, EntryKind::PlayStarted { .. }));
    assert_eq!(started.count(), 2);
}

#[test]
fn a_change_is_told_once_to_each_seat_and_time_ends_it() {
    let mut game = game();
    let (ann, bob) = (id(&game, "ann"), id(&game, "bob"));
    does(&mut game, ann, "exchange");
    assert_eq!(told(&game, "ann"), 1);
    assert_eq!(told(&game, "bob"), 1);
    game.advance_time(3).unwrap();
    assert_eq!(game.playing(ann), Some(ann));
    assert_eq!(game.playing(bob), Some(bob));
    assert_eq!(told(&game, "ann"), 2);
    let timeline = game.timeline().unwrap();
    let ended = timeline.iter().filter_map(|e| match e.kind {
        EntryKind::PlayEnded { how, .. } => Some(how),
        _ => None,
    });
    assert_eq!(ended.collect::<Vec<_>>(), [StatusEnd::Lasts; 2]);
}

#[test]
fn a_seat_going_home_to_a_taken_body_waits_for_it() {
    let mut game = game();
    let (ann, bob) = (id(&game, "ann"), id(&game, "bob"));
    does(&mut game, ann, "uneven");
    game.advance_time(1).unwrap();
    // Bob's seat is still in Ann, so Ann's seat has nowhere to go.
    assert_eq!(game.playing(ann), None);
    assert_eq!(game.playing(bob), Some(ann));
    assert_eq!(game.played(), [ann]);
    game.advance_time(2).unwrap();
    assert_eq!(game.playing(ann), Some(ann));
    assert_eq!(game.playing(bob), Some(bob));
}

#[test]
fn a_seat_plays_something_with_no_seat_and_leaves_itself_standing() {
    let mut game = game();
    let (ann, bob, guard) = (id(&game, "ann"), id(&game, "bob"), id(&game, "guard"));
    does(&mut game, ann, "haunt");
    assert_eq!(game.played(), [guard, bob]);
    assert_eq!(game.world().seat_playing(ann), None);
    // `self` is the guard now, and it is their seat which is meant.
    does(&mut game, guard, "leave");
    assert_eq!(game.played(), [ann, bob]);
}

#[test]
fn a_seat_can_play_nothing() {
    let mut game = game();
    let (ann, bob) = (id(&game, "ann"), id(&game, "bob"));
    does(&mut game, ann, "stand_aside");
    assert_eq!(game.playing(ann), None);
    assert_eq!(game.played(), [bob]);
}

#[test]
fn nobody_takes_what_another_seat_is_playing() {
    let mut game = game();
    let (ann, bob) = (id(&game, "ann"), id(&game, "bob"));
    let Outcome::Halted { reason } = does(&mut game, ann, "steal") else {
        panic!("this should have halted")
    };
    assert!(
        reason.contains("Bob's seat is playing Bob already"),
        "{reason}"
    );
    assert_eq!(game.playing(ann), Some(ann));
    assert_eq!(game.playing(bob), Some(bob));
    assert!(game.world().plays.is_empty());
}

#[test]
fn two_seats_cannot_take_one_thing_together() {
    let mut game = game();
    let ann = id(&game, "ann");
    let Outcome::Halted { reason } = does(&mut game, ann, "both") else {
        panic!("this should have halted")
    };
    assert!(reason.contains("cannot both play Guard"), "{reason}");
}

#[test]
fn only_a_seat_can_play() {
    let mut game = game();
    let ann = id(&game, "ann");
    let Outcome::Halted { reason } = does(&mut game, ann, "no_seat") else {
        panic!("this should have halted")
    };
    assert!(reason.contains("Rock is not a seat"), "{reason}");
}

#[test]
fn an_entity_going_ends_what_was_playing_it() {
    let mut game = game();
    let (ann, bob) = (id(&game, "ann"), id(&game, "bob"));
    does(&mut game, ann, "haunt");
    does(&mut game, bob, "dismiss");
    assert!(game.world().plays.is_empty());
    assert_eq!(game.played(), [ann, bob]);
    assert_eq!(told(&game, "ann"), 2);
}

#[test]
fn the_gms_edit_sets_nothing_off() {
    let mut game = game();
    let (ann, guard) = (id(&game, "ann"), id(&game, "guard"));
    let edit = Edit::Play {
        seat: ann,
        entity: Some(guard),
        lasts: None,
    };
    assert!(matches!(
        game.edit(edit, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    assert_eq!(game.playing(ann), Some(guard));
    assert_eq!(told(&game, "ann"), 0);
    let refused = game.edit(Edit::EndPlay { seat: guard }, None).unwrap();
    assert!(matches!(refused, Outcome::Halted { .. }), "{refused:?}");
    game.edit(Edit::EndPlay { seat: ann }, None).unwrap();
    assert_eq!(game.playing(ann), Some(ann));
}

#[test]
fn a_library_gets_the_seat_back_first() {
    let mut game = game();
    let (ann, bob) = (id(&game, "ann"), id(&game, "bob"));
    does(&mut game, ann, "exchange");
    game.end_statuses_of(bob).unwrap();
    assert!(game.world().plays.is_empty());
    assert_eq!(game.played(), [ann, bob]);
}

#[test]
fn a_world_from_before_has_no_plays() {
    let game = game();
    let mut stored = serde_json::to_value(game.world()).unwrap();
    stored.as_object_mut().unwrap().remove("plays");
    let world: charming_rpg_engine::world::World = serde_json::from_value(stored).unwrap();
    assert!(world.plays.is_empty());
}

#[test]
fn the_rules_can_ask_who_plays_what() {
    let text = GAME.replace(
        "attribute \"TOLD\" {",
        "derived \"IN\" {\n    value = played_by(self)\n  }\n  derived \"BY\" {\n    value = seat_playing(self)\n  }\n  attribute \"TOLD\" {",
    );
    let mut game = world(&text, 1);
    let (ann, bob) = (id(&game, "ann"), id(&game, "bob"));
    does(&mut game, ann, "exchange");
    assert_eq!(read(&game, ann, "IN"), Value::Entity(bob));
    assert_eq!(read(&game, ann, "BY"), Value::Entity(bob));
    assert_eq!(read(&game, id(&game, "guard"), "IN"), Value::Null);
}

mod swap_bonk {
    use charming_rpg_engine::storage::FixedClock;

    use super::*;
    use support::content;

    fn game() -> Game<MemoryStorage> {
        let defs =
            charming_rpg_dsl::load_game(&content("systems/uugh"), &content("scenarios/swap_bonk"))
                .unwrap_or_else(|f| panic!("{}", f.render()));
        Game::create_seeded(defs, MemoryStorage::default(), Box::new(FixedClock(0)), 1).unwrap()
    }

    fn offered(game: &Game<MemoryStorage>, who: EntityId) -> Vec<String> {
        let options = game.actions_for(who).into_iter();
        options.map(|o| o.action).collect()
    }

    #[test]
    fn a_mushroom_swaps_them_and_time_swaps_them_back() {
        let mut game = game();
        let (uugh, ugga) = (id(&game, "uugh"), id(&game, "ugga"));
        does(&mut game, uugh, "eat_mushroom");
        assert_eq!(game.played(), [ugga, uugh]);
        assert!(!offered(&game, ugga).contains(&"eat_mushroom".to_string()));
        game.advance_time(3).unwrap();
        assert_eq!(game.played(), [uugh, ugga]);
    }

    #[test]
    fn someone_watching_is_offered_nothing() {
        let game = game();
        let uugh = id(&game, "uugh");
        let offers = |viewer| {
            let view = game.view_for("play", None, viewer).unwrap();
            let actions = view.panels.iter().filter_map(|c| match c {
                PanelModel::Actions { actions } => Some(actions.len()),
                _ => None,
            });
            actions.sum::<usize>()
        };
        assert!(offers(Viewer::player(Some(uugh))) > 0);
        assert_eq!(offers(Viewer::watching(Some(uugh))), 0);
    }

    #[test]
    fn being_the_moth_leaves_ugga_standing_and_ends_by_their_own_choice() {
        let mut game = game();
        let (uugh, ugga, moth) = (id(&game, "uugh"), id(&game, "ugga"), id(&game, "moth"));
        does(&mut game, ugga, "ride_moth");
        assert_eq!(game.played(), [uugh, moth]);
        assert!(!offered(&game, uugh).contains(&"ride_moth".to_string()));
        does(&mut game, moth, "stop_being_moth");
        assert_eq!(game.played(), [uugh, ugga]);
    }
}
