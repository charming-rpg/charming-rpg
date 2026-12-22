//! References to blocks are values of their own kind, equal only to a
//! reference to the same block, and never to their name as text (see
//! References to blocks in docs/dsl/language-rules.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see Worlds in docs/engine/worlds.md, Engine Behaviour)

use charming_rpg_dsl::model::BlockKind;
use charming_rpg_engine::Outcome;
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::Value;

mod support;
use support::{act, id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {
  attribute "KIND" {
    type    = definition
    default = null
  }
  derived "SAME_TYPE" {
    value = self.type == entity_type.being
  }
  derived "OTHER_TYPE" {
    value = self.type == entity_type.place
  }
  derived "SAME_DEFINITION" {
    value = self.definition == definition.knight
  }
  derived "SAYS" {
    value = "${self.type} ${status.sheep}"
  }
}
definition "knight" {
  type = being
}
status "sheep" {
  applies_to = being
  label      = "Sheep"
}
action "look" {
  label = "Look"
  actor = being
  let {
    which = status.sheep
  }
  message = "A ${let.which}."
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
  definition = knight
  location   = home
  KIND       = knight
}
"#;

#[test]
fn a_reference_is_equal_only_to_the_same_block() {
    let game = world(GAME, 0);
    let hero = id(&game, "hero");
    let read = |attr: &str| game.attribute(hero, attr).unwrap();
    assert_eq!(read("SAME_TYPE"), Value::Bool(true));
    assert_eq!(read("OTHER_TYPE"), Value::Bool(false));
    assert_eq!(read("SAME_DEFINITION"), Value::Bool(true));
    assert_eq!(read("KIND"), Value::block(BlockKind::Definition, "knight"));
    assert_eq!(read("type"), Value::block(BlockKind::EntityType, "being"));
}

#[test]
fn a_reference_is_written_as_its_name_and_recorded_in_full() {
    let mut game = world(GAME, 0);
    let hero = id(&game, "hero");
    assert_eq!(
        game.attribute(hero, "SAYS").unwrap(),
        Value::String("being sheep".into())
    );
    let outcome = act(&mut game, "look");
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    let said: Vec<String> = game
        .timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Message { message } => Some(game.render(message)),
            _ => None,
        })
        .collect();
    assert_eq!(said, ["A sheep."]);
    // The Timeline says what kind of block it is.
    let value = game
        .timeline()
        .unwrap()
        .iter()
        .find_map(|e| match &e.kind {
            EntryKind::Value { value, .. } => Some(value.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(game.read_text(&value), "status.sheep");
}

#[test]
fn the_checker_refuses_a_reference_compared_with_anything_else() {
    let errors = |value: &str| {
        let text = GAME.replace(
            "    value = self.type == entity_type.place",
            &format!("    value = {value}"),
        );
        assert_ne!(text, GAME, "test setup");
        match charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true) {
            Ok(_) => String::new(),
            Err(f) => f.render(),
        }
    };
    let out = errors("definition.knight == \"knight\"");
    assert!(
        out.contains("this compares a definition of a being with text, which are never equal"),
        "{out}"
    );
    assert!(out.contains("`definition.<name>`"), "{out}");
    let out = errors("self.type != \"being\"");
    assert!(
        out.contains("this compares an entity type with text"),
        "{out}"
    );
    let out = errors("status.sheep == action.look");
    assert!(
        out.contains("this compares a status with an action"),
        "{out}"
    );
    // The same kind, or what is known only in play, is fine.
    assert_eq!(errors("status.sheep == status.sheep"), "");
    assert_eq!(errors("self.KIND == null"), "");
}
