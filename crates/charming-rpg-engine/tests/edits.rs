//! The GM changing the world directly (see GM edits in docs/engine/gm.md), in a small game
//! system.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::{Edit, EntityId, Value};
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
  time {
    unit   = "round"
    event  = round_passes
    action = 1
  }
}
event "round_passes" {}
entity_type "place" {}
entity_type "abstract_thing" {
  abstract = true
}
entity_type "being" {
  attribute "LIF" {
    type    = number
    default = 5
  }
  attribute "DOWN" {
    type    = bool
    default = false
  }
  attribute "SECRET" {
    type    = number
    default = 1
    hidden  = true
  }
  attribute "FRIEND" {
    type    = being
    default = null
  }
  derived "HALF" {
    value = self.LIF / 2
  }
  slot "hand" {
    holds = item
  }
}
entity_type "item" {
  attribute "WEIGHT" {
    type = number
  }
}
definition "stone" {
  type   = item
  name   = "Stone"
  WEIGHT = 2
}
rule "falls_down" {
  when    = true
  becomes = self.LIF <= 0
  applies_to = being
  effect "set" {
    attribute = self.DOWN
    value     = true
  }
}
rule "hears_time" {
  on         = round_passes
  applies_to = being
  effect "change" {
    attribute = self.SECRET
    by        = 1
  }
}
action "wait" {
  label = "Wait"
  actor = being
}
action "faint" {
  label = "Faint"
  actor = being
  effect "set" {
    attribute = self.LIF
    value     = 0
  }
}
action "finish" {
  label = "Finish"
  actor = being
  effect "end_scenario" {
    message = "The end."
  }
}
scenario "t" {
  name   = "T"
  system = s
  player = hero
}
entity "room" {
  type = place
}
entity "yard" {
  type = place
}
entity "hero" {
  type     = being
  location = room
}
entity "pal" {
  type     = being
  location = room
  FRIEND   = hero
}
entity "rock" {
  definition = stone
  location   = room
}
"#;

fn game() -> Game<MemoryStorage> {
    world(GAME, 1)
}

fn set(entity: EntityId, attribute: &str, value: Value) -> Edit {
    Edit::Set {
        entity,
        attribute: attribute.into(),
        value,
    }
}

fn refused(outcome: &Outcome) -> &str {
    match outcome {
        Outcome::Halted { reason } | Outcome::Rejected { reason } => reason,
        other => panic!("it was not refused: {other:?}"),
    }
}

fn wait(game: &mut Game<MemoryStorage>) {
    game.submit("wait", &BTreeMap::new()).unwrap();
}

#[test]
fn an_edit_is_on_the_timeline_with_its_reason_and_what_it_changed() {
    let mut game = game();
    let hero = id(&game, "hero");
    let edit = set(hero, "LIF", Value::whole(3));
    let outcome = game.edit(edit, Some("The healer came".into())).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(game.attribute(hero, "LIF").unwrap(), Value::whole(3));

    let timeline = game.timeline().unwrap();
    let root = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::Edited { .. }))
        .unwrap();
    assert_eq!(root.actor, "GM");
    assert!(matches!(
        &root.kind,
        EntryKind::Edited { reason: Some(r), .. } if r == "The healer came"
    ));
    let timeline = game.timeline().unwrap();
    let change = timeline.last().unwrap();
    assert!(matches!(change.kind, EntryKind::AttributeChanged { .. }));
    assert_eq!(change.cause, Some(root.id));
}

#[test]
fn an_edit_sets_nothing_off_then_or_later() {
    let mut game = game();
    let hero = id(&game, "hero");
    game.edit(set(hero, "LIF", Value::whole(0)), None).unwrap();
    assert_eq!(game.attribute(hero, "DOWN").unwrap(), Value::Bool(false));
    wait(&mut game);
    assert_eq!(
        game.attribute(hero, "DOWN").unwrap(),
        Value::Bool(false),
        "the condition is taken to be true already"
    );

    // It is the same rule as ever once it turns false and true again.
    game.edit(set(hero, "LIF", Value::whole(4)), None).unwrap();
    assert_eq!(game.attribute(hero, "DOWN").unwrap(), Value::Bool(false));
    game.submit("faint", &BTreeMap::new()).unwrap();
    assert_eq!(game.attribute(hero, "DOWN").unwrap(), Value::Bool(true));
}

#[test]
fn the_same_change_through_the_game_does_set_it_off() {
    let mut game = game();
    let hero = id(&game, "hero");
    game.submit("faint", &BTreeMap::new()).unwrap();
    assert_eq!(game.attribute(hero, "DOWN").unwrap(), Value::Bool(true));
}

#[test]
fn an_edit_can_follow_the_end_of_a_scenario() {
    let mut game = game();
    let hero = id(&game, "hero");
    game.submit("finish", &BTreeMap::new()).unwrap();
    assert!(game.ended().is_some());
    let outcome = game.edit(set(hero, "LIF", Value::whole(1)), None).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(game.attribute(hero, "LIF").unwrap(), Value::whole(1));
}

#[test]
fn an_edit_asks_for_no_time_and_moves_no_dice() {
    let mut game = game();
    let hero = id(&game, "hero");
    let (rng, now) = (game.world().rng, game.world().time.now);
    game.edit(set(hero, "LIF", Value::whole(2)), None).unwrap();
    assert_eq!((game.world().rng, game.world().time.now), (rng, now));
    assert!(game.time_request().is_none());
}

#[test]
fn only_a_good_value_for_a_stored_attribute_can_be_set() {
    let mut game = game();
    let hero = id(&game, "hero");
    let before = game.attribute(hero, "LIF").unwrap();
    let outcome = game
        .edit(set(hero, "LIF", Value::String("lots".into())), None)
        .unwrap();
    assert!(refused(&outcome).contains("`LIF`"), "{outcome:?}");
    assert_eq!(
        game.attribute(hero, "LIF").unwrap(),
        before,
        "nothing changed"
    );
    assert!(matches!(
        game.timeline().unwrap().last().unwrap().kind,
        EntryKind::Halted { .. }
    ));

    let outcome = game.edit(set(hero, "NOPE", Value::whole(1)), None).unwrap();
    assert!(refused(&outcome).contains("NOPE"), "{outcome:?}");
    let outcome = game.edit(set(hero, "HALF", Value::whole(1)), None).unwrap();
    assert!(refused(&outcome).contains("derived"), "{outcome:?}");

    let hidden = game
        .edit(set(hero, "SECRET", Value::whole(9)), None)
        .unwrap();
    assert!(matches!(hidden, Outcome::Accepted { .. }), "{hidden:?}");
}

#[test]
fn an_entity_moves_with_the_same_checks_as_the_move_effect() {
    let mut game = game();
    let (hero, rock, yard) = (id(&game, "hero"), id(&game, "rock"), id(&game, "yard"));
    let move_to = |entity, to, holder: Option<&str>| Edit::Move {
        entity,
        to,
        holder: holder.map(String::from),
    };
    game.edit(move_to(hero, yard, None), None).unwrap();
    assert_eq!(
        game.world()
            .entity(hero)
            .unwrap()
            .location
            .as_ref()
            .unwrap()
            .parent(),
        yard
    );
    game.edit(move_to(rock, hero, Some("hand")), None).unwrap();
    assert_eq!(game.attribute(hero, "hand").unwrap(), Value::Entity(rock));

    let outcome = game.edit(move_to(hero, rock, None), None).unwrap();
    assert!(refused(&outcome).contains("into itself"), "{outcome:?}");
    let outcome = game
        .edit(move_to(hero, hero, Some("nowhere")), None)
        .unwrap();
    refused(&outcome);
}

fn create(key: Option<&str>, entity_type: Option<&str>, definition: Option<&str>) -> Edit {
    Edit::Create {
        description: None,
        key: key.map(String::from),
        name: "Old Gnarl".into(),
        entity_type: entity_type.map(String::from),
        definition: definition.map(String::from),
        location: None,
        holder: None,
        values: BTreeMap::new(),
    }
}

#[test]
fn an_entity_is_created_with_a_description_which_the_timeline_keeps() {
    let mut game = game();
    let edit = Edit::Create {
        description: Some("A damp cellar, with a low door.".into()),
        key: Some("cellar".into()),
        name: "The Cellar".into(),
        entity_type: Some("place".into()),
        definition: None,
        location: None,
        holder: None,
        values: BTreeMap::new(),
    };
    let outcome = game.edit(edit, None).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    let cellar = id(&game, "cellar");
    let said = game.world().entity(cellar).unwrap().description.clone();
    assert!(
        matches!(said, Some(d) if matches!(&d.kind, charming_rpg_dsl::expr::ExprKind::String(t) if t == "A damp cellar, with a low door.")),
        "the entity has the description it was given"
    );
    // It is in the edit the Timeline keeps, so a replay makes the same
    assert!(game.timeline().unwrap().iter().any(|e| matches!(
        &e.kind,
        EntryKind::Edited { edit: Some(edit), .. }
            if matches!(&**edit, Edit::Create { description: Some(d), .. } if d.starts_with("A damp cellar"))
    )));
    // One with none has none
    let outcome = game
        .edit(create(Some("shed"), Some("place"), None), None)
        .unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert!(
        game.world()
            .entity(id(&game, "shed"))
            .unwrap()
            .description
            .is_none()
    );
}

#[test]
fn an_entity_is_created_with_what_it_is_given_and_its_defaults() {
    let mut game = game();
    let room = id(&game, "room");
    let edit = Edit::Create {
        description: None,
        key: Some("gnarl".into()),
        name: "Old Gnarl".into(),
        entity_type: Some("being".into()),
        definition: None,
        location: Some(room),
        holder: None,
        values: BTreeMap::from([("LIF".to_string(), Value::whole(9))]),
    };
    let outcome = game.edit(edit, None).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    let gnarl = id(&game, "gnarl");
    assert_eq!(game.name(gnarl), "Old Gnarl");
    assert_eq!(game.attribute(gnarl, "LIF").unwrap(), Value::whole(9));
    assert_eq!(game.attribute(gnarl, "SECRET").unwrap(), Value::whole(1));
    assert!(game.nearby().contains(&gnarl));
    assert!(game.timeline().unwrap().iter().any(|e| matches!(
        &e.kind,
        EntryKind::EntityCreated { name, .. } if name == "Old Gnarl"
    )));

    // A definition gives what the type does not.
    let outcome = game
        .edit(create(Some("pebble"), None, Some("stone")), None)
        .unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(
        game.attribute(id(&game, "pebble"), "WEIGHT").unwrap(),
        Value::whole(2)
    );
}

#[test]
fn an_entity_is_created_in_a_slot_as_one_moved_there_is() {
    let mut game = game();
    let hero = id(&game, "hero");
    let into = |key: &str, location: Option<EntityId>, holder: &str| Edit::Create {
        description: None,
        key: Some(key.into()),
        name: "Pebble".into(),
        entity_type: None,
        definition: Some("stone".into()),
        location,
        holder: Some(holder.into()),
        values: BTreeMap::new(),
    };
    let outcome = game.edit(into("pebble", Some(hero), "hand"), None).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    let pebble = id(&game, "pebble");
    assert_eq!(game.attribute(hero, "hand").unwrap(), Value::Entity(pebble));

    // What the slot cannot take is refused, and nothing is made
    let cases = [
        (into("second", Some(hero), "hand"), "hand"),
        (into("third", Some(hero), "nowhere"), "nowhere"),
        (into("fourth", None, "hand"), "needs `location`"),
    ];
    for (edit, said) in cases {
        let outcome = game.edit(edit, None).unwrap();
        assert!(refused(&outcome).contains(said), "{said}: {outcome:?}");
    }
    for key in ["second", "third", "fourth"] {
        assert!(game.world().by_key(key).is_none(), "{key} was made");
    }
}

#[test]
fn what_cannot_be_created_says_why() {
    let mut game = game();
    let cases = [
        (create(Some("hero"), Some("being"), None), "already"),
        (
            create(Some("no spaces"), Some("being"), None),
            "cannot be a key",
        ),
        (create(None, None, None), "either a type or a definition"),
        (
            create(None, Some("being"), Some("stone")),
            "either a type or a definition",
        ),
        (create(None, Some("nothing"), None), "no entity type"),
        (create(None, None, Some("nothing")), "no definition"),
        (create(None, Some("abstract_thing"), None), "abstract"),
        (create(None, Some("item"), None), "`WEIGHT` needs a value"),
    ];
    for (edit, said) in cases {
        let outcome = game.edit(edit, None).unwrap();
        assert!(refused(&outcome).contains(said), "{said}: {outcome:?}");
    }
}

#[test]
fn removing_leaves_nothing_broken() {
    let mut game = game();
    let (hero, pal, rock, room) = (
        id(&game, "hero"),
        id(&game, "pal"),
        id(&game, "rock"),
        id(&game, "room"),
    );
    let remove = |entity| Edit::Remove { entity };
    let said = game.edit(remove(hero), None).unwrap();
    assert!(refused(&said).contains("seat"), "{said:?}");
    let said = game.edit(remove(room), None).unwrap();
    assert!(refused(&said).contains("first"), "{said:?}");

    // Pal's FRIEND is the hero, so it is the other way round for a referred-to
    // entity which is no seat.
    let Outcome::Accepted { .. } = game
        .edit(create(Some("kin"), Some("being"), None), None)
        .unwrap()
    else {
        panic!("not created");
    };
    let kin = id(&game, "kin");
    game.edit(set(pal, "FRIEND", Value::Entity(kin)), None)
        .unwrap();
    let said = game.edit(remove(kin), None).unwrap();
    assert!(refused(&said).contains("refers to"), "{said:?}");
    game.edit(set(pal, "FRIEND", Value::Null), None).unwrap();
    let outcome = game.edit(remove(kin), None).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert!(game.world().entity(kin).is_none());

    let outcome = game.edit(remove(rock), Some("Crumbled".into())).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert!(game.timeline().unwrap().iter().any(|e| matches!(
        &e.kind,
        EntryKind::EntityRemoved { name, .. } if name == "Stone"
    )));
}

#[test]
fn an_id_is_never_used_twice() {
    let mut game = game();
    game.edit(create(Some("a"), Some("being"), None), None)
        .unwrap();
    let first = id(&game, "a");
    game.edit(Edit::Remove { entity: first }, None).unwrap();
    game.edit(create(Some("b"), Some("being"), None), None)
        .unwrap();
    assert_ne!(id(&game, "b"), first);
    // And the Timeline can still be read where it names what has gone.
    for entry in game.timeline().unwrap().iter() {
        game.entry_text(entry, false);
    }
}
