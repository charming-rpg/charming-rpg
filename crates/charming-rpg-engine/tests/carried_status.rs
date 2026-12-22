//! A status carried as an item: started by hand or by an effect, it makes the
//! item which gives it, and ending it takes the item away (see Carried as an
//! item in docs/dsl/statuses.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::Game;
use charming_rpg_engine::Outcome;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::world::{Edit, EntityId};

mod support;
use support::{act, id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "card" {}
entity_type "creature" {}
entity_type "mouse" {
  extends = creature
  container "conditions" {
    holds  = card
    grants = true
  }
  container "pack" {
    holds = card
  }
}
definition "frightened_card" {
  type = card
  name = "Frightened"

  grant "frightened" {
    status = frightened
  }
}
status "frightened" {
  applies_to = creature
  label      = "Frightened"
  carried_by = definition.frightened_card
  carried_in = conditions
}
action "scare" {
  label = "Scare"
  actor = mouse
  effect "status" {
    status = status.frightened
    target = self
  }
}
action "scare_rat" {
  label = "Scare the rat"
  actor = mouse
  effect "status" {
    status = status.frightened
    target = entity.rat
  }
}
action "calm" {
  label = "Calm"
  actor = mouse
  effect "end_status" {
    status = status.frightened
    target = self
  }
}
scenario "t" {
  name   = "T"
  system = s
  player = pip
}
entity "den" {
  type = place
  name = "Den"
}
entity "pip" {
  type     = mouse
  name     = "Pip"
  location = den
}
entity "rat" {
  type     = creature
  name     = "Rat"
  location = den
}
"#;

fn game() -> Game<MemoryStorage> {
    world(GAME, 1)
}

fn cards(game: &Game<MemoryStorage>, holder: &str) -> Vec<EntityId> {
    game.world()
        .held(id(game, "pip"), holder)
        .map(|e| e.id)
        .collect()
}

fn frightened(game: &Game<MemoryStorage>, key: &str) -> Vec<EntityId> {
    let target = id(game, key);
    game.world()
        .instances
        .iter()
        .filter(|i| i.target == target && i.status == "frightened")
        .map(|i| i.id)
        .collect()
}

#[test]
fn an_effect_starting_it_makes_the_item_which_gives_it() {
    let mut game = game();
    assert!(matches!(act(&mut game, "scare"), Outcome::Accepted { .. }));
    let held = cards(&game, "conditions");
    assert_eq!(held.len(), 1);
    assert_eq!(
        game.world().entity(held[0]).unwrap().definition.as_deref(),
        Some("frightened_card")
    );
    // The status is on at once, given by the card
    let on = frightened(&game, "pip");
    assert_eq!(on.len(), 1);
    assert_eq!(game.world().instance(on[0]).unwrap().source, Some(held[0]));
    // Again: nothing more is made
    act(&mut game, "scare");
    assert_eq!(cards(&game, "conditions").len(), 1);
    assert_eq!(frightened(&game, "pip").len(), 1);
}

#[test]
fn the_gms_start_makes_the_item_too() {
    let mut game = game();
    let edit = Edit::StartStatus {
        entity: id(&game, "pip"),
        status: "frightened".into(),
        lasts: None,
        anyway: false,
        until: None,
        source: None,
    };
    let out = game.edit(edit, None).unwrap();
    assert!(matches!(out, Outcome::Accepted { .. }), "{out:?}");
    assert_eq!(cards(&game, "conditions").len(), 1);
    assert_eq!(frightened(&game, "pip").len(), 1);
}

#[test]
fn ending_it_takes_the_item_away() {
    let mut game = game();
    act(&mut game, "scare");
    assert!(matches!(act(&mut game, "calm"), Outcome::Accepted { .. }));
    assert!(frightened(&game, "pip").is_empty());
    assert!(cards(&game, "conditions").is_empty());
    // The GM's End does the same, and is not refused as a grant's is
    act(&mut game, "scare");
    let edit = Edit::EndStatus {
        entity: id(&game, "pip"),
        status: "frightened".into(),
    };
    let out = game.edit(edit, None).unwrap();
    assert!(matches!(out, Outcome::Accepted { .. }), "{out:?}");
    assert!(frightened(&game, "pip").is_empty());
    assert!(cards(&game, "conditions").is_empty());
}

#[test]
fn putting_the_item_down_ends_the_status_and_keeps_the_item() {
    let mut game = game();
    act(&mut game, "scare");
    let card = cards(&game, "conditions")[0];
    let edit = Edit::Move {
        entity: card,
        to: id(&game, "pip"),
        holder: Some("pack".into()),
    };
    game.edit(edit, None).unwrap();
    assert!(frightened(&game, "pip").is_empty());
    assert_eq!(cards(&game, "pack"), [card]);
}

#[test]
fn a_target_with_no_such_container_takes_the_bare_status() {
    let mut game = game();
    assert!(matches!(
        act(&mut game, "scare_rat"),
        Outcome::Accepted { .. }
    ));
    let on = frightened(&game, "rat");
    assert_eq!(on.len(), 1);
    // Started by Pip, not given by an item
    assert_eq!(
        game.world().instance(on[0]).unwrap().source,
        Some(id(&game, "pip"))
    );
    assert!(cards(&game, "conditions").is_empty());
}

fn errors(replace: &str, with: &str) -> String {
    let text = GAME.replace(replace, with);
    assert_ne!(text, GAME, "{replace} is not in the game");
    match charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

#[test]
fn carrying_is_checked() {
    let e = errors("  carried_in = conditions\n", "");
    assert!(
        e.contains("has `carried_by`, so it needs `carried_in`"),
        "{e}"
    );
    let e = errors("  carried_by = definition.frightened_card\n", "");
    assert!(
        e.contains("has `carried_in`, so it needs `carried_by`"),
        "{e}"
    );
    let e = errors("carried_in = conditions", "carried_in = nowhere");
    assert!(
        e.contains("not a slot or container of any `creature`"),
        "{e}"
    );
    let e = errors(
        "    holds  = card\n    grants = true\n",
        "    holds  = card\n",
    );
    assert!(e.contains("does not grant"), "{e}");
    let e = errors(
        "  grant \"frightened\" {\n    status = frightened\n  }\n",
        "",
    );
    assert!(e.contains("no `grant` giving status `frightened`"), "{e}");
}
