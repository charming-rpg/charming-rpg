//! A token which is down, e.g. dead: its `token` block's `down` says so,
//! and the map tells everyone who sees it (see The `token` block in docs/dsl/maps.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::decimal::Decimal;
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

entity_type "place" {
  is_map = true
}

entity_type "creature" {
  attribute "LIF" {
    type    = number
    default = 3
  }
  token {
    down = self.LIF <= 0
  }
}

scenario "t" {
  name   = "T"
  system = s
  player = hero
}

map "cave" {
  type    = place
  name    = "Cave"
  grid    = "square"
  columns = 8
  rows    = 3
  scale   = 5
}

entity "hero" {
  type     = creature
  name     = "Hero"
  location = cave
  at       = point(0, 0)
}

entity "goblin" {
  type     = creature
  name     = "Goblin"
  location = cave
  at       = point(1, 0)
}

entity "ogre" {
  type     = creature
  name     = "Ogre"
  location = cave
  at       = point(2, 0)
  LIF      = 0
}
"#;

/// The keys of the tokens which are down, as `viewer` is shown the map.
fn down(game: &Game<MemoryStorage>, viewer: Viewer) -> Vec<String> {
    let map = game.map_for(id(game, "cave"), viewer).unwrap().unwrap();
    let mut keys: Vec<String> = map
        .tokens
        .iter()
        .filter(|t| t.down)
        .map(|t| game.world().entity(t.id).unwrap().key.clone().unwrap())
        .collect();
    keys.sort();
    keys
}

#[test]
fn a_token_is_down_as_its_token_says_for_everyone_who_sees_it() {
    let mut game = world(GAME, 1);
    let hero = id(&game, "hero");
    assert_eq!(down(&game, Viewer::gm(None)), ["ogre"]);
    assert_eq!(down(&game, Viewer::player(Some(hero))), ["ogre"]);

    let goblin = id(&game, "goblin");
    let set = Edit::Set {
        entity: goblin,
        attribute: "LIF".into(),
        value: Value::Number(Decimal::ZERO),
    };
    game.edit(set, None).unwrap();
    assert_eq!(down(&game, Viewer::player(Some(hero))), ["goblin", "ogre"]);
}

#[test]
fn down_must_be_a_condition() {
    let text = GAME.replace("down = self.LIF <= 0", "down = self.LIF");
    let failed = charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true).unwrap_err();
    let said = failed.render();
    assert!(said.contains("`down`"), "{said}");
}
