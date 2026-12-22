//! What a definition gives: a status or an ability, while a condition
//! holds, to the first holder up the chain who can have it (see What a
//! definition gives in docs/dsl/abilities.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{EntryKind, StatusEnd};
use charming_rpg_engine::world::{Edit, EntityId, Value};
use charming_rpg_engine::{Game, Outcome, Viewer};

mod support;
use support::{act, id, read, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}

entity_type "place" {}

entity_type "ring" {
  attribute "ATTUNED" {
    type    = bool
    default = false
  }
}

entity_type "being" {
  attribute "LEVEL" {
    type    = number
    default = 1
  }
  attribute "WIS" {
    type    = number
    default = 12
  }
  attribute "BASE" {
    type    = number
    default = 15
  }
  derived "AC" {
    label = "Armour class"
    value = self.BASE
  }
  slot "finger" {
    holds = ring
  }
  slot "other_finger" {
    holds = ring
  }
  container "pack" {
    holds = ring
  }
}

entity_type "knack" {
  ability {
    holder = being
    label  = "Knacks"
  }
}

definition "radiance" {
  type = knack
  name = "Radiance"
}

status "everbright_ward" {
  applies_to = being
  label      = "Everbright ward"

  bonus {
    AC = 2
  }
  final {
    WIS = max(under.WIS, 20)
  }
}

definition "everbright_ring" {
  type = ring
  name = "Ring of the Everbright Warder"

  grant "ward" {
    status = everbright_ward
    label  = "While attuned: Wisdom 20, +2 AC"
    when   = self.ATTUNED
  }

  grant "radiance" {
    ability = radiance
    label   = "From 12th level, attuned: Radiance"
    when    = self.ATTUNED && bearer.LEVEL >= 12
    hidden  = true
  }
}

action "shake_off" {
  label = "Shake off"
  actor = being

  effect "end_status" {
    status = status.everbright_ward
    target = self
  }
}

scenario "t" {
  name   = "T"
  system = s
  player = hero
}

entity "cave" {
  type = place
  name = "Cave"
}

entity "hero" {
  type     = being
  name     = "Hero"
  location = cave
}

entity "ring" {
  definition = everbright_ring
  location   = hero
  holder     = "pack"
}

entity "second_ring" {
  definition = everbright_ring
  location   = cave
}
"#;

fn gm() -> Viewer {
    Viewer::gm(None)
}

fn edit(game: &mut Game<MemoryStorage>, edit: Edit) -> Outcome {
    game.edit(edit, None).unwrap()
}

fn put_on(game: &mut Game<MemoryStorage>, ring: &str, slot: &str) {
    let (entity, to) = (id(game, ring), id(game, "hero"));
    edit(
        game,
        Edit::Move {
            entity,
            to,
            holder: Some(slot.into()),
        },
    );
}

fn set(game: &mut Game<MemoryStorage>, key: &str, attribute: &str, value: Value) {
    let entity = id(game, key);
    edit(
        game,
        Edit::Set {
            entity,
            attribute: attribute.into(),
            value,
        },
    );
}

fn wards(game: &Game<MemoryStorage>) -> Vec<EntityId> {
    let hero = id(game, "hero");
    game.world()
        .instances
        .iter()
        .filter(|i| i.target == hero && i.status == "everbright_ward")
        .map(|i| i.id)
        .collect()
}

fn knacks(game: &Game<MemoryStorage>) -> Vec<String> {
    let hero = id(game, "hero");
    game.abilities_of(hero, gm())
        .into_iter()
        .map(|a| a.name)
        .collect()
}

#[test]
fn a_status_is_given_while_its_grant_holds_and_ends_as_it_stops() {
    let mut game = world(GAME, 1);
    // In a pack, which does not grant, it gives nothing; worn, nothing until
    // attuned
    set(&mut game, "ring", "ATTUNED", Value::Bool(true));
    assert!(wards(&game).is_empty());
    put_on(&mut game, "ring", "finger");
    assert_eq!(wards(&game).len(), 1);
    assert_eq!(read(&game, "hero", "AC"), Value::whole(17));
    assert_eq!(read(&game, "hero", "WIS"), Value::whole(20));
    // Its source is the ring
    let ring = id(&game, "ring");
    let instance = game
        .world()
        .instances
        .iter()
        .find(|i| i.status == "everbright_ward")
        .unwrap();
    assert_eq!(instance.source, Some(ring));
    // No longer attuned, it ends, and says why
    set(&mut game, "ring", "ATTUNED", Value::Bool(false));
    assert!(wards(&game).is_empty());
    assert_eq!(read(&game, "hero", "AC"), Value::whole(15));
    assert!(game.timeline().unwrap().iter().any(|e| matches!(
        &e.kind,
        EntryKind::StatusEnded { how: StatusEnd::Ungiven, status, .. } if status == "everbright_ward"
    )));
    // Attuned again and taken off, the same
    set(&mut game, "ring", "ATTUNED", Value::Bool(true));
    assert_eq!(wards(&game).len(), 1);
    put_on(&mut game, "ring", "pack");
    assert!(wards(&game).is_empty());
}

#[test]
fn explain_names_the_item_which_gives_a_bonus() {
    let mut game = world(GAME, 1);
    set(&mut game, "ring", "ATTUNED", Value::Bool(true));
    put_on(&mut game, "ring", "finger");
    let e = game.explain(id(&game, "hero"), "AC", gm()).unwrap();
    assert_eq!(e.value, "17");
    let part = &e.parts[0];
    assert_eq!(part.label, "Everbright ward");
    assert_eq!(part.by, "2");
    assert_eq!(
        part.given_by.as_deref(),
        Some("Ring of the Everbright Warder")
    );
    assert_eq!(
        part.given_as.as_deref(),
        Some("While attuned: Wisdom 20, +2 AC")
    );
}

#[test]
fn what_a_grant_gives_is_ended_only_by_what_gives_it() {
    let mut game = world(GAME, 1);
    set(&mut game, "ring", "ATTUNED", Value::Bool(true));
    put_on(&mut game, "ring", "finger");
    // The GM's End is refused, saying why
    let hero = id(&game, "hero");
    let refused = game.edit(
        Edit::EndStatus {
            entity: hero,
            status: "everbright_ward".into(),
        },
        None,
    );
    let message = format!("{refused:?}");
    assert!(
        message.contains(
            "Everbright ward is given by Ring of the Everbright Warder, so it lasts while that gives it."
        ),
        "{message}"
    );
    assert_eq!(wards(&game).len(), 1);
    // An effect passes over it, and says so on the Timeline
    support::accepted(act(&mut game, "shake_off"));
    assert_eq!(wards(&game).len(), 1);
    assert!(game.timeline().unwrap().iter().any(|e| matches!(
        &e.kind,
        EntryKind::StatusRefused { reason, .. } if reason.contains("is given by Ring of the Everbright Warder")
    )));
}

#[test]
fn two_items_giving_one_status_sit_as_its_repeat_says() {
    // By default a status started again replaces the one there, so two
    // rings give one ward, and it stays while either gives it
    let mut game = world(GAME, 1);
    set(&mut game, "ring", "ATTUNED", Value::Bool(true));
    set(&mut game, "second_ring", "ATTUNED", Value::Bool(true));
    put_on(&mut game, "ring", "finger");
    put_on(&mut game, "second_ring", "other_finger");
    assert_eq!(wards(&game).len(), 1);
    assert_eq!(read(&game, "hero", "AC"), Value::whole(17));
    put_on(&mut game, "second_ring", "pack");
    assert_eq!(wards(&game).len(), 1);
    assert_eq!(read(&game, "hero", "AC"), Value::whole(17));
    put_on(&mut game, "ring", "pack");
    assert!(wards(&game).is_empty());

    // Separate, each ring gives its own, a bonus each
    let separate = GAME.replace(
        "label      = \"Everbright ward\"\n",
        "label      = \"Everbright ward\"\n  repeat     = \"separate\"\n  max        = 2\n",
    );
    let mut game = world(&separate, 1);
    set(&mut game, "ring", "ATTUNED", Value::Bool(true));
    set(&mut game, "second_ring", "ATTUNED", Value::Bool(true));
    put_on(&mut game, "ring", "finger");
    put_on(&mut game, "second_ring", "other_finger");
    assert_eq!(wards(&game).len(), 2);
    assert_eq!(read(&game, "hero", "AC"), Value::whole(19));
    assert_eq!(read(&game, "hero", "WIS"), Value::whole(20));
    put_on(&mut game, "second_ring", "pack");
    assert_eq!(wards(&game).len(), 1);
}

#[test]
fn an_ability_is_given_from_a_level_while_attuned() {
    let mut game = world(GAME, 1);
    set(&mut game, "ring", "ATTUNED", Value::Bool(true));
    put_on(&mut game, "ring", "finger");
    assert!(!knacks(&game).contains(&"Radiance".to_string()));
    set(&mut game, "hero", "LEVEL", Value::whole(12));
    assert!(knacks(&game).contains(&"Radiance".to_string()));
    set(&mut game, "hero", "LEVEL", Value::whole(11));
    assert!(!knacks(&game).contains(&"Radiance".to_string()));
}

fn player(game: &Game<MemoryStorage>) -> Viewer {
    Viewer::player(Some(id(game, "hero")))
}

fn listed(game: &Game<MemoryStorage>, viewer: Viewer) -> Vec<(String, bool)> {
    game.grants_of(id(game, "ring"), viewer)
        .into_iter()
        .map(|g| (g.label, g.holds))
        .collect()
}

#[test]
fn a_hidden_grant_is_kept_from_the_player_until_it_is_given() {
    let mut game = world(GAME, 1);
    set(&mut game, "ring", "ATTUNED", Value::Bool(true));
    put_on(&mut game, "ring", "finger");
    let ward = ("While attuned: Wisdom 20, +2 AC".to_string(), true);
    let radiance = "From 12th level, attuned: Radiance".to_string();
    // The GM sees both, the hidden one marked; the player, only the ward
    let gm_sees = game.grants_of(id(&game, "ring"), gm());
    assert_eq!(gm_sees.len(), 2);
    assert!(gm_sees[1].hidden && !gm_sees[1].shown && !gm_sees[1].holds);
    assert_eq!(gm_sees[1].gives_label, "Radiance");
    assert_eq!(listed(&game, player(&game)), std::slice::from_ref(&ward));
    // Given, it is told, and stays told once it stops
    set(&mut game, "hero", "LEVEL", Value::whole(12));
    assert_eq!(
        listed(&game, player(&game)),
        [ward.clone(), (radiance.clone(), true)]
    );
    set(&mut game, "hero", "LEVEL", Value::whole(1));
    assert_eq!(listed(&game, player(&game)), [ward, (radiance, false)]);
    assert!(game.grants_of(id(&game, "ring"), gm())[1].shown);
}

#[test]
fn the_gm_reveals_a_hidden_grant_sooner() {
    let mut game = world(GAME, 1);
    let ring = id(&game, "ring");
    assert_eq!(listed(&game, player(&game)).len(), 1);
    edit(
        &mut game,
        Edit::Reveal {
            entity: ring,
            grant: "radiance".into(),
        },
    );
    assert_eq!(listed(&game, player(&game)).len(), 2);
    assert!(game.timeline().unwrap().iter().any(|e| matches!(
        &e.kind,
        EntryKind::GrantRevealed { grant } if grant == "radiance"
    ) && e.target == Some(ring)));
    // One which is not hidden, or not there, is refused
    let refused = game.edit(
        Edit::Reveal {
            entity: ring,
            grant: "ward".into(),
        },
        None,
    );
    assert!(format!("{refused:?}").contains("not hidden"), "{refused:?}");
}

#[test]
fn what_is_worn_as_the_world_starts_gives_at_once() {
    let worn = GAME.replace(
        "entity \"ring\" {\n  definition = everbright_ring\n  location   = hero\n  holder     = \"pack\"\n}",
        "entity \"ring\" {\n  definition = everbright_ring\n  location   = hero\n  holder     = \"finger\"\n  ATTUNED    = true\n}",
    );
    assert_ne!(worn, GAME);
    let game = world(&worn, 1);
    assert_eq!(wards(&game).len(), 1);
    assert_eq!(read(&game, "hero", "AC"), Value::whole(17));
    // Its start is on the Timeline, caused by the world's making
    let timeline = game.timeline().unwrap();
    let started = timeline
        .iter()
        .find(|e| matches!(&e.kind, EntryKind::StatusStarted { status, .. } if status == "everbright_ward"))
        .unwrap();
    assert!(started.cause.is_some());
    // A world none of whose grants give anything runs no tick for them
    let plain = world(GAME, 1);
    assert!(
        plain
            .timeline()
            .unwrap()
            .iter()
            .all(|e| !matches!(e.kind, EntryKind::StatusStarted { .. }))
    );
}
