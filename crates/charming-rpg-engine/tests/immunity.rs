//! Immunity (see Immunity in docs/dsl/statuses.md): a status refused by its target's
//! type's `immune_to`, by another status's `refuses`, or by its own
//! `require`, said on the Timeline and in the Event Log, while the effect
//! goes on; and the GM starting one anyway.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::{Edit, EntityId, Inputs, Value};
use charming_rpg_engine::{Game, Outcome, Viewer};

mod support;
use support::{accepted, id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {
  attribute "IMMUNE" {
    type    = set(status)
    default = []
  }
  attribute "SIDE" {
    type    = string
    default = "hero"
  }
  attribute "HIT" {
    type    = number
    default = 0
  }
  immune_to = self.IMMUNE
}

status "poisoned" {
  applies_to = being
  label      = "Poisoned"
  repeat     = "stack"
}
status "petrified" {
  applies_to = being
  label      = "Petrified"
  refuses    = [poisoned]
}
status "incapacitated" {
  applies_to = being
  label      = "Incapacitated"
}
status "paralyzed" {
  applies_to = being
  label      = "Paralyzed"
  counts_as  = [incapacitated]
}
status "frightened" {
  applies_to = being
  label      = "Frightened"
  require {
    condition = source == null || source.SIDE != self.SIDE
    reason    = "${self.name} is not frightened of an ally."
  }
}

action "sting" {
  label = "Sting%{ if immune_to(entity.goblin, status.poisoned) } (immune)%{ endif }"
  actor = being
  effect "status" {
    status = poisoned
    target = entity.goblin
  }
  effect "set" {
    attribute = entity.goblin.HIT
    value     = 1
  }
}
action "freeze" {
  label = "Freeze"
  actor = being
  effect "status" {
    status = paralyzed
    target = entity.goblin
  }
}
action "scare" {
  label = "Scare"
  actor = being
  effect "status" {
    status = frightened
    target = entity.friend
    source = self
  }
}

scenario "yard" {
  name    = "Yard"
  system  = s
  players = [ann]
}
entity "yard" {
  type = place
}
entity "ann" {
  type     = being
  name     = "Ann"
  location = yard
}
entity "friend" {
  type     = being
  name     = "Friend"
  location = yard
}
entity "goblin" {
  type     = being
  name     = "Goblin"
  location = yard
  SIDE     = "goblin"
}
"#;

fn game() -> Game<MemoryStorage> {
    world(GAME, 1)
}

fn has(game: &Game<MemoryStorage>, who: EntityId, status: &str) -> usize {
    game.world()
        .instances
        .iter()
        .filter(|i| i.target == who && i.status == status)
        .count()
}

/// The reasons statuses were refused, in order.
fn refused(game: &Game<MemoryStorage>) -> Vec<String> {
    game.timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::StatusRefused { reason, .. } => Some(reason.clone()),
            _ => None,
        })
        .collect()
}

fn immune(game: &mut Game<MemoryStorage>, who: EntityId, statuses: &[&str]) {
    let value = Value::List(
        statuses
            .iter()
            .map(|s| Value::block(charming_rpg_dsl::model::BlockKind::Status, s))
            .collect(),
    );
    let edit = Edit::Set {
        entity: who,
        attribute: "IMMUNE".into(),
        value,
    };
    accepted(game.edit(edit, None).unwrap());
}

#[test]
fn a_creature_immune_by_its_type_is_not_given_the_status_and_the_action_goes_on() {
    let mut game = game();
    let goblin = id(&game, "goblin");
    accepted(game.submit("sting", &Inputs::new()).unwrap());
    assert_eq!(has(&game, goblin, "poisoned"), 1);

    // Immune now: no stack is added, and the rest of the action happens.
    immune(&mut game, goblin, &["poisoned"]);
    let label = game
        .actions()
        .into_iter()
        .find(|o| o.action == "sting")
        .unwrap()
        .label;
    assert_eq!(label, "Sting (immune)");
    accepted(game.submit("sting", &Inputs::new()).unwrap());
    let poison = game
        .world()
        .instances
        .iter()
        .find(|i| i.target == goblin)
        .unwrap()
        .id;
    let stacks = game
        .world()
        .entity(poison)
        .unwrap()
        .stored
        .get("stacks")
        .cloned();
    assert_eq!(stacks, Some(Value::whole(1)), "no stack added");
    assert_eq!(refused(&game), ["Goblin is immune to Poisoned."]);
    let log = game.event_log_after_for(0, Viewer::player(None));
    assert!(
        log.iter().any(|l| l == "Goblin is immune to Poisoned."),
        "{log:?}"
    );
    assert_eq!(game.attribute(goblin, "HIT").unwrap(), Value::whole(1));
}

#[test]
fn a_status_keeps_another_off_while_it_lasts() {
    let mut game = game();
    let goblin = id(&game, "goblin");
    let petrify = Edit::StartStatus {
        until: None,
        entity: goblin,
        status: "petrified".into(),
        lasts: None,
        anyway: false,
        source: None,
    };
    accepted(game.edit(petrify, None).unwrap());
    accepted(game.submit("sting", &Inputs::new()).unwrap());
    assert_eq!(has(&game, goblin, "poisoned"), 0);
    assert_eq!(
        refused(&game),
        ["Goblin is Petrified, which keeps off Poisoned."]
    );
}

#[test]
fn immunity_to_what_a_status_counts_as_refuses_it() {
    let mut game = game();
    let goblin = id(&game, "goblin");
    immune(&mut game, goblin, &["incapacitated"]);
    accepted(game.submit("freeze", &Inputs::new()).unwrap());
    assert_eq!(has(&game, goblin, "paralyzed"), 0);
    assert_eq!(refused(&game), ["Goblin is immune to Incapacitated."]);
}

#[test]
fn a_status_require_reads_who_starts_it() {
    let mut game = game();
    let friend = id(&game, "friend");
    accepted(game.submit("scare", &Inputs::new()).unwrap());
    assert_eq!(has(&game, friend, "frightened"), 0);
    assert_eq!(refused(&game), ["Friend is not frightened of an ally."]);
}

#[test]
fn the_gm_is_told_why_and_can_start_it_anyway() {
    let mut game = game();
    let goblin = id(&game, "goblin");
    immune(&mut game, goblin, &["poisoned"]);
    let start = |anyway| Edit::StartStatus {
        until: None,
        entity: goblin,
        status: "poisoned".into(),
        lasts: None,
        anyway,
        source: None,
    };
    let outcome = game.edit(start(false), None).unwrap();
    let Outcome::Halted { reason } = outcome else {
        panic!("{outcome:?}");
    };
    assert!(
        reason.contains("Goblin is immune to Poisoned. Start it anyway"),
        "{reason}"
    );
    assert_eq!(has(&game, goblin, "poisoned"), 0);
    accepted(game.edit(start(true), None).unwrap());
    assert_eq!(has(&game, goblin, "poisoned"), 1);
}
