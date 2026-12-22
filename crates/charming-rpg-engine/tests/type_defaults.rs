//! Defaults of a type's own: a type gives an attribute it inherits a
//! default of its own with `defaults`, the nearest on its chain applying,
//! wherever an entity of it takes a default (see Defaults of a type's own
//! in docs/dsl/entity-types.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::world::{Edit, Value};

mod support;
use support::{accepted, act, id, read, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {
  attribute "SIDE" {
    type    = string
    default = "party"
  }
  attribute "BRAVE" {
    type    = bool
    default = true
  }
}
# Its own side, where a being's is the party's
entity_type "monster" {
  extends  = being
  defaults = { SIDE = "monsters", BRAVE = false }
}
# Takes a monster's
entity_type "troll" {
  extends = monster
}
# The nearest on the chain applies
entity_type "villager" {
  extends  = monster
  defaults = { SIDE = "neutral" }
}
definition "goblin" {
  type = monster
}
definition "turncoat" {
  type = monster
  SIDE = "party"
}
action "turn" {
  label = "Turn"
  actor = being
  effect "set" {
    attribute = entity.grok.SIDE
    value     = "party"
  }
  effect "reset" {
    entity     = entity.grok
    attributes = [SIDE]
  }
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
}
entity "home" {
  type = place
}
entity "hero" {
  type     = being
  location = home
}
entity "grok" {
  type     = troll
  location = home
}
entity "gob" {
  definition = goblin
  location   = home
}
entity "jan" {
  definition = turncoat
  location   = home
}
entity "ada" {
  type     = villager
  location = home
}
"#;

fn side(
    game: &charming_rpg_engine::Game<charming_rpg_engine::storage::MemoryStorage>,
    key: &str,
) -> Value {
    read(game, key, "SIDE")
}

#[test]
fn an_entity_takes_the_nearest_default_on_its_types_chain() {
    let game = world(GAME, 1);
    assert_eq!(side(&game, "hero"), Value::String("party".into()));
    assert_eq!(side(&game, "grok"), Value::String("monsters".into()));
    assert_eq!(side(&game, "gob"), Value::String("monsters".into()));
    assert_eq!(side(&game, "ada"), Value::String("neutral".into()));
    // What a definition says comes before its type's default
    assert_eq!(side(&game, "jan"), Value::String("party".into()));
    // Each of several, and one a nearer type does not give
    assert_eq!(read(&game, "grok", "BRAVE"), Value::Bool(false));
    assert_eq!(read(&game, "ada", "BRAVE"), Value::Bool(false));
    assert_eq!(read(&game, "hero", "BRAVE"), Value::Bool(true));
}

#[test]
fn one_the_gm_makes_takes_its_types_default() {
    let mut game = world(GAME, 1);
    let home = id(&game, "home");
    let made = Edit::Create {
        description: None,
        key: Some("bog".into()),
        name: "Bog".into(),
        entity_type: None,
        definition: Some("goblin".into()),
        location: Some(home),
        holder: None,
        values: BTreeMap::new(),
    };
    game.edit(made, None).unwrap();
    assert_eq!(side(&game, "bog"), Value::String("monsters".into()));
}

#[test]
fn reset_puts_back_the_types_default() {
    let mut game = world(GAME, 1);
    accepted(act(&mut game, "turn"));
    assert_eq!(side(&game, "grok"), Value::String("monsters".into()));
}
