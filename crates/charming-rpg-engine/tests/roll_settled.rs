//! A roll's final outcome (see The roll's moment in docs/engine/rolls.md):
//! `engine.roll_settled`, heard once every change to a roll is made; and
//! `recover` with `ability`, which gives one use back. Together they make a
//! push which is given back when the roll still fails.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::{Game, Viewer};

mod support;
use charming_rpg_engine::world::Value;
use support::{act, id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "HEARD" {
    type    = number
    default = 0
  }
}
entity_type "knack" {
  ability {
    holder = being
    label  = "Knacks"
    uses   = 2
  }
}
definition "push" {
  type = knack
  name = "Push"
}
roll_tag "skill" {}

action "try" {
  label = "Try"
  actor = being
  roll "check" {
    dice     = "1d100"
    tags     = [roll_tag.skill]
    succeeds = this.total <= 50
  }
}

# A failed check is pushed: a use of Push, and 10 off
rule "push" {
  applies_to = being
  on         = engine.roll_resolved
  rolls      = [skill]
  when       = trigger.roll.succeeded == false && uses_left(first(abilities(self))) > 0

  effect "use" {
    ability = first(abilities(self))
  }
  effect "add_to_roll" {
    roll   = trigger.roll
    add    = -10
    source = first(abilities(self))
  }
}

# Heard once for each roll, with its final outcome
rule "heard" {
  applies_to = being
  on         = engine.roll_settled
  rolls      = [skill]

  effect "change" {
    attribute = self.HEARD
    by        = 1
  }
}

# The push given back when the check still fails
rule "kept" {
  applies_to = being
  on         = engine.roll_settled
  rolls      = [skill]
  when       = trigger.roll.succeeded == false && any([for p in trigger.roll.parts : p.source == first(abilities(self))])

  effect "recover" {
    ability = first(abilities(self))
  }
}

scenario "t" {
  name   = "T"
  system = s
  player = hero
}
entity "hero" {
  type      = being
  name      = "Hero"
  abilities = [push]
}
"#;

fn heard(game: &Game<MemoryStorage>) -> Value {
    game.attribute(id(game, "hero"), "HEARD").unwrap()
}

fn uses_left(game: &Game<MemoryStorage>) -> Option<u64> {
    let hero = id(game, "hero");
    game.abilities_of(hero, Viewer::gm(None))[0].uses_left
}

/// The check's first total, and its final one.
fn totals(game: &Game<MemoryStorage>) -> (i64, i64) {
    let record = game
        .timeline()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            EntryKind::Roll { record, .. } => Some(record.clone()),
            _ => None,
        })
        .unwrap();
    let total: i64 = record.total.to_string().parse().unwrap();
    let pushed = record.parts.iter().any(|p| p.name != "dice");
    (if pushed { total + 10 } else { total }, total)
}

#[test]
fn a_push_is_given_back_when_the_roll_still_fails() {
    let (mut kept, mut spent) = (false, false);
    for seed in 1..=40 {
        let mut game = world(GAME, seed);
        act(&mut game, "try");
        let (first, last) = totals(&game);
        assert_eq!(heard(&game), Value::whole(1), "heard once, seed {seed}");
        match (first <= 50, last <= 50) {
            (true, _) => assert_eq!(uses_left(&game), Some(2)),
            // Pushed into a success: the use is spent
            (false, true) => {
                assert_eq!(uses_left(&game), Some(1));
                spent = true;
            }
            // Pushed and still failing: the use is back
            (false, false) => {
                assert_eq!(uses_left(&game), Some(2));
                let back = game
                    .timeline()
                    .unwrap()
                    .iter()
                    .any(|e| matches!(&e.kind, EntryKind::UseRecovered { left: 2, .. }));
                assert!(back, "seed {seed}");
                kept = true;
            }
        }
        if kept && spent {
            return;
        }
    }
    panic!("40 seeds gave kept {kept}, spent {spent}");
}

#[test]
fn a_game_with_no_rule_on_it_sends_nothing_new() {
    let quiet = GAME.split("# Heard once").next().unwrap().to_string()
        + GAME
            .split("scenario \"t\"")
            .nth(1)
            .map(|s| format!("scenario \"t\"{s}"))
            .unwrap()
            .as_str();
    let mut game = world(&quiet, 1);
    act(&mut game, "try");
    let settled = game.timeline().unwrap().iter().any(
        |e| matches!(&e.kind, EntryKind::Event { event, .. } if event == "engine.roll_settled"),
    );
    assert!(!settled);
}

#[test]
fn a_use_given_back_to_one_with_every_use_left_gives_nothing() {
    let text = GAME.replace(
        "action \"try\" {",
        r#"action "rest" {
  label = "Rest"
  actor = being
  effect "recover" {
    ability = first(abilities(self))
  }
}
action "try" {"#,
    );
    let mut game = world(&text, 1);
    act(&mut game, "rest");
    assert_eq!(uses_left(&game), Some(2));
    assert!(
        !game
            .timeline()
            .unwrap()
            .iter()
            .any(|e| matches!(e.kind, EntryKind::UseRecovered { .. }))
    );
}
