//! A seat's character the GM sets down on a map is told to those who see it,
//! as the map moves it with no word (see GM edits in docs/engine/gm.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::geometry::Point;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::world::Edit;
use charming_rpg_engine::{Game, Viewer};

mod support;
use support::{id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {
  is_map = true
}
entity_type "being" {}
scenario "t" {
  name   = "T"
  system = s
  players = [hero, pal]
}
map "cellar" {
  type    = place
  name    = "The cellar"
  grid    = "square"
  columns = 10
  rows    = 10
  scale   = 5
  region "sack_store" {
    label = "the sack store"
    cells = [point(1, 1), point(2, 1)]
  }
  region "den" {
    label   = "the den"
    cells   = [point(5, 5)]
    visible = false
  }
}
entity "hero" {
  type     = being
  name     = "Hero"
  location = cellar
  at       = point(8, 8)
}
entity "pal" {
  type     = being
  name     = "Pal"
  location = cellar
  at       = point(7, 8)
}
entity "rat" {
  type     = being
  name     = "Rat"
  location = cellar
  at       = point(9, 9)
}
"#;

fn game() -> Game<MemoryStorage> {
    world(GAME, 1)
}

fn put(game: &mut Game<MemoryStorage>, who: &str, x: i64, y: i64) -> Vec<String> {
    let before = game.summary().last_entry;
    let entity = id(game, who);
    let edit = Edit::Place {
        entity,
        map: None,
        at: Point::whole(x, y).unwrap(),
        facing: None,
    };
    game.edit(edit, None).unwrap();
    let pal = Viewer::player(Some(id(game, "pal")));
    game.event_log_after_for(before, pal)
}

#[test]
fn a_character_the_gm_places_is_told_in_the_region_it_is_put() {
    let mut game = game();
    assert_eq!(
        put(&mut game, "hero", 1, 1),
        ["The GM placed Hero in the sack store."]
    );
    // Where no region is, the map by its name
    assert_eq!(
        put(&mut game, "hero", 3, 3),
        ["The GM placed Hero on The cellar."]
    );
    // A region only the GM knows is not said to a player
    assert_eq!(
        put(&mut game, "hero", 5, 5),
        ["The GM placed Hero on The cellar."]
    );
}

#[test]
fn what_is_placed_is_not_a_seats_character_is_not_told() {
    let mut game = game();
    assert!(put(&mut game, "rat", 1, 1).is_empty());
}
