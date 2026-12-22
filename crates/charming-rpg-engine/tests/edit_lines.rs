//! What the GM's edit gives to a character or takes from one, or puts on or
//! off it, is a line of the Event Log of its own, as an edit sets nothing off
//! and no game message says it (see GM edits in docs/engine/gm.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::world::{Edit, Value};
use charming_rpg_engine::{Game, Viewer};

mod support;
use support::{id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {
  attribute "HP" {
    type    = number
    label   = "HP"
    default = 5
    logged  = true
  }
  attribute "SECRET" {
    type    = number
    default = 1
    logged  = true
    visible = false
  }
  slot "hand" {
    holds = item
  }
  slot "belt" {
    holds = item
  }
}
entity_type "item" {}
definition "stone" {
  type = item
  name = "Stone"
}
status "dazed" {
  applies_to = being
  label      = "Dazed"
}
status "marked" {
  applies_to = being
  label      = "Marked"
  visible    = false
}
scenario "t" {
  name   = "T"
  system = s
  player = hero
}
entity "room" {
  type = place
}
entity "hero" {
  type     = being
  name     = "Hero"
  location = room
}
entity "pal" {
  type     = being
  name     = "Pal"
  location = room
}
entity "rock" {
  definition = stone
  location   = room
}
"#;

fn game() -> Game<MemoryStorage> {
    world(GAME, 1)
}

fn told(game: &Game<MemoryStorage>, after: u64, viewer: Viewer) -> Vec<String> {
    game.event_log_after_for(after, viewer)
}

fn last(game: &Game<MemoryStorage>) -> u64 {
    game.summary().last_entry
}

fn player(game: &Game<MemoryStorage>) -> Viewer {
    Viewer::player(Some(id(game, "pal")))
}

#[test]
fn an_item_given_by_hand_and_taken_back_is_said_to_those_who_see_it() {
    let mut game = game();
    let (hero, rock) = (id(&game, "hero"), id(&game, "rock"));
    let before = last(&game);
    game.edit(
        Edit::Move {
            entity: rock,
            to: hero,
            holder: Some("hand".into()),
        },
        None,
    )
    .unwrap();
    assert_eq!(
        told(&game, before, player(&game)),
        ["The GM gave Hero Stone."]
    );
    // Made in a slot, it is given as well
    let before = last(&game);
    game.edit(
        Edit::Create {
            description: None,
            key: Some("pebble".into()),
            name: "Pebble".into(),
            entity_type: None,
            definition: Some("stone".into()),
            location: Some(hero),
            holder: Some("belt".into()),
            values: BTreeMap::new(),
        },
        None,
    )
    .unwrap();
    assert_eq!(
        told(&game, before, player(&game)),
        ["The GM gave Hero Pebble."]
    );
    // Moved from one slot to another of the same, it is no news; moved out, it is taken
    let before = last(&game);
    let room = id(&game, "room");
    game.edit(
        Edit::Move {
            entity: rock,
            to: room,
            holder: None,
        },
        None,
    )
    .unwrap();
    assert_eq!(
        told(&game, before, player(&game)),
        ["The GM took Stone from Hero."]
    );
}

#[test]
fn a_status_put_on_and_taken_off_by_hand_is_said_by_its_label() {
    let mut game = game();
    let hero = id(&game, "hero");
    let before = last(&game);
    game.edit(
        Edit::StartStatus {
            entity: hero,
            status: "dazed".into(),
            lasts: None,
            anyway: false,
            until: None,
            source: None,
        },
        None,
    )
    .unwrap();
    assert_eq!(
        told(&game, before, player(&game)),
        ["The GM put Dazed on Hero."]
    );
    let before = last(&game);
    game.edit(
        Edit::EndStatus {
            entity: hero,
            status: "dazed".into(),
        },
        None,
    )
    .unwrap();
    assert_eq!(
        told(&game, before, player(&game)),
        ["The GM took Dazed off Hero."]
    );
}

#[test]
fn what_a_viewer_may_not_see_says_nothing_to_them() {
    let mut game = game();
    let hero = id(&game, "hero");
    let before = last(&game);
    game.edit(
        Edit::StartStatus {
            entity: hero,
            status: "marked".into(),
            lasts: None,
            anyway: false,
            until: None,
            source: None,
        },
        None,
    )
    .unwrap();
    assert!(told(&game, before, player(&game)).is_empty());
    assert_eq!(
        told(&game, before, Viewer::gm(None)),
        ["The GM put Marked on Hero."]
    );
}

#[test]
fn a_value_the_game_logs_is_set_by_the_gm_when_the_gms_edit_changed_it() {
    let mut game = game();
    let hero = id(&game, "hero");
    let before = last(&game);
    game.edit(
        Edit::Set {
            entity: hero,
            attribute: "HP".into(),
            value: Value::whole(0),
        },
        None,
    )
    .unwrap();
    // To those who may see the value, in the same terms whatever the game
    assert_eq!(
        told(&game, before, player(&game)),
        ["The GM set Hero's HP from 5 to 0."]
    );
    assert_eq!(
        told(&game, before, Viewer::gm(None)),
        ["The GM set Hero's HP from 5 to 0."]
    );
    // One the viewer may not see says nothing to them
    let before = last(&game);
    game.edit(
        Edit::Set {
            entity: hero,
            attribute: "SECRET".into(),
            value: Value::whole(2),
        },
        None,
    )
    .unwrap();
    assert!(told(&game, before, player(&game)).is_empty());
}
