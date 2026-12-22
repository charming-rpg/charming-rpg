//! A token's height: how far above the ground it is, which `distance`,
//! `in_range` and `adjacent` count between two entities (see The `token`
//! block in docs/dsl/maps.md, and Distance in docs/engine/maps.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::world::Value;
use charming_rpg_engine::{Outcome, Viewer};

mod support;
use support::{act, id, world};

/// A square map of 5-foot cells, a measured one, and four beings: a goblin on
/// the ground, a bat 5 feet up beside it, a hawk 30 feet up above it, and an
/// ogre of size 2 beside them.
const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {
  is_map = true
}
entity_type "being" {
  attribute "HEIGHT" {
    type    = number
    default = 0
  }
  attribute "SIZE" {
    type    = number
    default = 1
  }
  attribute "SEEN" {
    type    = list(string)
    default = []
  }
  token {
    size   = self.SIZE
    height = self.HEIGHT
  }
}
action "read" {
  label = "Read"
  actor = being
  let {
    bat      = distance(self, entity.bat)
    hawk     = distance(self, entity.hawk)
    hawk_two = distance(entity.bat, entity.hawk)
    ogre     = distance(self, entity.ogre)
    up       = distance(entity.ogre, entity.hawk)
    point    = distance(entity.hawk, point(2, 0))
    centres  = distance(entity.hawk.position, self.position)
    near_bat = adjacent(self, entity.bat)
    near_hwk = adjacent(self, entity.hawk)
    in_30    = in_range(self, entity.hawk, 30)
    in_25    = in_range(self, entity.hawk, 25)
    floor    = [for e in contents(self.location) : e.name if e != self && in_range(self, e, 10)]
  }
  effect "set" {
    attribute = self.SEEN
    value = [
      "${let.bat}", "${let.hawk}", "${let.hawk_two}", "${let.ogre}", "${let.up}", "${let.point}",
      "${let.centres}", "${let.near_bat}", "${let.near_hwk}", "${let.in_30}", "${let.in_25}",
      join(let.floor, "+"),
    ]
  }
}
action "rise" {
  label = "Rise"
  actor = being
  effect "change" {
    attribute = entity.hawk.HEIGHT
    by        = 12.5
  }
}
map "yard" {
  type    = place
  name    = "Yard"
  grid    = "square"
  columns = 10
  rows    = 10
  scale   = 5
}
map "field" {
  type   = place
  name   = "Field"
  grid   = "measured"
  width  = 100
  height = 100
  step   = 5
}
entity "goblin" {
  type     = being
  name     = "Goblin"
  location = yard
  at       = point(1, 0)
}
entity "bat" {
  type     = being
  name     = "Bat"
  location = yard
  at       = point(2, 0)
  HEIGHT   = 5
}
entity "hawk" {
  type     = being
  name     = "Hawk"
  location = yard
  at       = point(1, 0)
  HEIGHT   = 30
}
entity "ogre" {
  type     = being
  name     = "Ogre"
  location = yard
  at       = point(3, 0)
  SIZE     = 2
}
scenario "t" {
  name   = "T"
  system = s
  player = goblin
}
"#;

fn seen(
    game: &charming_rpg_engine::Game<charming_rpg_engine::storage::MemoryStorage>,
) -> Vec<String> {
    let Value::List(seen) = game.attribute(id(game, "goblin"), "SEEN").unwrap() else {
        panic!()
    };
    seen.iter()
        .map(|v| match v {
            Value::String(s) => s.clone(),
            other => format!("{other:?}"),
        })
        .collect()
}

#[test]
fn distance_between_entities_counts_height() {
    let mut game = world(GAME, 1);
    let outcome = act(&mut game, "read");
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(
        seen(&game),
        [
            // Goblin to the bat: one cell across, 5 feet up: still 5
            "5",  // To the hawk: the same cell, 30 feet up
            "30", // The bat to the hawk: 5 across, and 25 up between them
            "25", // The ogre, size 2 at (3, 0), is a cell clear of the goblin
            "10",
            // The ogre is 2 cells tall, so the hawk at 30 is 25 above its top (and 10 across)
            "25", // A point has no height: across the map only
            "5",  // Centres of cells are positions, which have none
            "0", "true", "false", "true", "false",
            // On the ground, in 10 feet: the bat, the ogre; not the hawk
            "Bat+Ogre",
        ]
    );
}

#[test]
fn a_height_which_changes_changes_the_distance_and_is_on_the_timeline() {
    let mut game = world(GAME, 1);
    act(&mut game, "rise");
    act(&mut game, "read");
    // 42.5 feet up now: out of range of 30, and measured in the same units
    let seen = seen(&game);
    assert_eq!(seen[1], "42.5");
    assert_eq!(seen[9], "false");
    let changed = game
        .timeline()
        .unwrap()
        .iter()
        .any(|e| format!("{:?}", e.kind).contains("HEIGHT"));
    assert!(changed, "the rise is a change on the Timeline");
}

#[test]
fn the_map_sends_a_token_its_height_only_when_it_is_off_the_ground() {
    let game = world(GAME, 1);
    let map = game
        .map_for(id(&game, "yard"), Viewer::gm(None))
        .unwrap()
        .unwrap();
    let height = |key: &str| {
        let token = map.tokens.iter().find(|t| t.id == id(&game, key)).unwrap();
        serde_json::to_value(token).unwrap().get("height").cloned()
    };
    assert_eq!(height("hawk"), Some(serde_json::json!("30")));
    assert_eq!(height("goblin"), None);
}

#[test]
fn the_ruler_between_two_tokens_counts_height_as_the_modules_does() {
    use charming_rpg_dsl::decimal::Decimal;
    let game = world(GAME, 1);
    let map = game
        .map_for(id(&game, "yard"), Viewer::gm(None))
        .unwrap()
        .unwrap();
    let ruled = |a: &str, b: &str| {
        map.measure(&[
            charming_rpg_engine::Place::Entity(id(&game, a)),
            charming_rpg_engine::Place::Entity(id(&game, b)),
        ])
        .unwrap()
    };
    assert_eq!(ruled("goblin", "hawk").distance, Decimal::parse("30").ok());
    assert_eq!(ruled("goblin", "hawk").text, "30 units");
    assert_eq!(ruled("bat", "hawk").distance, Decimal::parse("25").ok());
}
