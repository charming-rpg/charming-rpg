//! A status which holds its target where it is, as a curse holds an item: no
//! action, rule or GM's move takes it away, unless the GM forces it (see Held
//! in place in docs/dsl/statuses.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::Game;
use charming_rpg_engine::Outcome;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::Edit;

mod support;
use support::{act, id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "gear" {}
entity_type "mouse" {
  slot "paw" {
    holds = gear
  }
  container "pack" {
    holds = gear
  }
}
definition "nail_sword" {
  type = gear
  name = "Rusty nail sword"
}
status "cursed" {
  applies_to = gear
  label      = "Cursed"
  pins       = "${self.name} is cursed, and will not leave ${self.location.name}'s paw."
}
action "stow" {
  label = "Stow the sword"
  actor = mouse
  effect "move" {
    entity = entity.sword
    to     = self.pack
  }
}
action "curse_it" {
  label = "Curse the sword"
  actor = mouse
  effect "status" {
    status = status.cursed
    target = entity.sword
  }
}
action "lift_it" {
  label = "Lift the curse"
  actor = mouse
  effect "end_status" {
    status = status.cursed
    target = entity.sword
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
entity "sword" {
  definition = nail_sword
  location   = pip
  holder     = "paw"
}
"#;

fn game() -> Game<MemoryStorage> {
    world(GAME, 1)
}

fn holder_of(game: &Game<MemoryStorage>, key: &str) -> String {
    let e = game.world().entity(id(game, key)).unwrap();
    e.location.as_ref().unwrap().holder().unwrap().to_string()
}

fn move_edit(game: &Game<MemoryStorage>, anyway: bool) -> Edit {
    let (entity, to, holder) = (id(game, "sword"), id(game, "pip"), Some("pack".to_string()));
    if anyway {
        Edit::MoveAnyway { entity, to, holder }
    } else {
        Edit::Move { entity, to, holder }
    }
}

#[test]
fn a_status_which_pins_refuses_every_move_with_its_reason() {
    let mut game = game();
    // Free until it is cursed
    assert!(matches!(act(&mut game, "stow"), Outcome::Accepted { .. }));
    assert_eq!(holder_of(&game, "sword"), "pack");
    let edit = Edit::Move {
        entity: id(&game, "sword"),
        to: id(&game, "pip"),
        holder: Some("paw".into()),
    };
    game.edit(edit, None).unwrap();
    assert!(matches!(
        act(&mut game, "curse_it"),
        Outcome::Accepted { .. }
    ));
    // An action's move is halted, with the reason in game terms
    let Outcome::Halted { reason } = act(&mut game, "stow") else {
        panic!("the move was not halted");
    };
    assert!(
        reason.contains("Rusty nail sword is cursed, and will not leave Pip's paw."),
        "{reason}"
    );
    assert_eq!(holder_of(&game, "sword"), "paw");
    // So is the GM's edit, which says how to go on
    let edit = move_edit(&game, false);
    let (Outcome::Halted { reason } | Outcome::Rejected { reason }) =
        game.edit(edit, None).unwrap()
    else {
        panic!("the edit was not refused");
    };
    assert!(reason.contains("will not leave Pip's paw"), "{reason}");
    assert_eq!(holder_of(&game, "sword"), "paw");
}

#[test]
fn the_gm_can_force_it_and_the_timeline_says_so() {
    let mut game = game();
    act(&mut game, "curse_it");
    let edit = move_edit(&game, true);
    let out = game.edit(edit, None).unwrap();
    assert!(matches!(out, Outcome::Accepted { .. }), "{out:?}");
    assert_eq!(holder_of(&game, "sword"), "pack");
    let timeline = game.timeline().unwrap();
    let forced = timeline
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Moved { forced, .. } => forced.clone(),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(forced.len(), 1, "{forced:?}");
    assert!(forced[0].contains("is cursed"), "{forced:?}");
}

#[test]
fn ending_the_status_frees_the_item() {
    let mut game = game();
    act(&mut game, "curse_it");
    assert!(matches!(act(&mut game, "stow"), Outcome::Halted { .. }));
    act(&mut game, "lift_it");
    assert!(matches!(act(&mut game, "stow"), Outcome::Accepted { .. }));
    assert_eq!(holder_of(&game, "sword"), "pack");
}
