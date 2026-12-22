//! The skill rule from Random numbers in docs/engine/randomness.md, its S-shaped curve, and that rolls are the
//! same whether a game is resumed or a tick is halted.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::Value;
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{act, world};

/// A practice action which uses the skill rule, but counts improvements in
/// IMPROVED instead of changing SKILL, so the chance stays the same; and a
/// train action which changes SKILL as the rule says.
const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "SKILL" {
    type = number
  }
  attribute "IMPROVED" {
    type    = number
    default = 0
  }
}
entity_type "place" {}
action "practice" {
  label = "Practice"
  actor = being
  roll "check" {
    dice = "1d100"
  }
  let {
    chance   = max(1, self.SKILL)
    hit      = roll.check.total <= let.chance
    improves = let.hit && roll.check.total <= 100 - self.SKILL
  }
  effect "change" {
    when      = let.improves
    attribute = self.IMPROVED
    by        = 1
  }
}
action "train" {
  label = "Train"
  actor = being
  roll "check" {
    dice = "1d100"
  }
  let {
    improves = roll.check.total <= self.SKILL && roll.check.total <= 100 - self.SKILL
  }
  effect "change" {
    when      = let.improves
    attribute = self.SKILL
    by        = 0.1
  }
}
action "fumble" {
  label = "Fumble"
  actor = being
  roll "check" {
    dice = "1d100"
  }
  effect "set" {
    attribute = self.SKILL
    value     = self.location.name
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
  SKILL    = SKILL_VALUE
}
"#;

fn game(skill: &str, seed: u64) -> Game<MemoryStorage> {
    let text = GAME.replace("SKILL_VALUE", skill);
    world(&text, seed)
}

fn number(game: &Game<MemoryStorage>, attr: &str) -> Decimal {
    match game.attribute(game.by_key("hero").unwrap(), attr).unwrap() {
        Value::Number(n) => n,
        other => panic!("{attr} is {other:?}"),
    }
}

/// The faces of every roll on the Timeline, in order.
fn faces(game: &Game<MemoryStorage>) -> Vec<Decimal> {
    game.timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Roll { record, .. } => Some(record.total),
            _ => None,
        })
        .collect()
}

#[test]
fn improvement_follows_the_s_shaped_curve() {
    // The chance of improving is min(skill, 100 - skill) / 100, so in 4000
    // attempts: about 40 at skill 1, 2000 at 50, and 200 at 95. Tolerances
    // are about 4 standard deviations.
    let attempts = 4000;
    for (skill, expected, tolerance) in [("1", 40, 25), ("50", 2000, 130), ("95", 200, 55)] {
        let mut game = game(skill, 7);
        for _ in 0..attempts {
            assert!(matches!(
                act(&mut game, "practice"),
                Outcome::Accepted { .. }
            ));
        }
        let improved = number(&game, "IMPROVED").to_int().unwrap();
        assert!(
            (improved - expected).abs() <= tolerance,
            "skill {skill}: improved {improved} times in {attempts}, expected about {expected}"
        );
    }
}

#[test]
fn a_skill_never_exceeds_100() {
    let mut game = game("99.5", 3);
    let hundred = Decimal::from_int(100).unwrap();
    for _ in 0..3000 {
        act(&mut game, "train");
        assert!(
            number(&game, "SKILL") <= hundred,
            "{}",
            number(&game, "SKILL")
        );
    }
}

#[test]
fn the_same_seed_gives_the_same_game() {
    let mut a = game("50", 11);
    let mut b = game("50", 11);
    for _ in 0..50 {
        act(&mut a, "train");
        act(&mut b, "train");
    }
    assert_eq!(faces(&a), faces(&b));
    assert_eq!(number(&a, "SKILL"), number(&b, "SKILL"));
    let mut c = game("50", 12);
    for _ in 0..50 {
        act(&mut c, "train");
    }
    assert_ne!(
        faces(&a),
        faces(&c),
        "a different seed gives different rolls"
    );
}

#[test]
fn resuming_continues_with_the_same_rolls() {
    let mut whole = game("50", 5);
    for _ in 0..20 {
        act(&mut whole, "train");
    }
    let mut first_half = game("50", 5);
    for _ in 0..10 {
        act(&mut first_half, "train");
    }
    let mut resumed = Game::resume(first_half.storage().clone(), Box::new(FixedClock(0))).unwrap();
    for _ in 0..10 {
        act(&mut resumed, "train");
    }
    assert_eq!(faces(&resumed), faces(&whole));
    assert_eq!(number(&resumed, "SKILL"), number(&whole, "SKILL"));
}

#[test]
fn a_halted_tick_does_not_use_up_rolls() {
    let mut plain = game("50", 9);
    act(&mut plain, "practice");
    let mut halted = game("50", 9);
    let state = halted.world().rng;
    assert!(matches!(act(&mut halted, "fumble"), Outcome::Halted { .. }));
    assert_eq!(
        halted.world().rng,
        state,
        "the generator was rolled back with the tick"
    );
    act(&mut halted, "practice");
    assert_eq!(
        faces(&halted).last(),
        faces(&plain).last(),
        "the next roll is the one the halted tick would have made"
    );
}

#[test]
fn restart_replays_the_same_rolls() {
    let mut game = game("50", 21);
    for _ in 0..5 {
        act(&mut game, "train");
    }
    let before = faces(&game);
    game.restart().unwrap();
    for _ in 0..5 {
        act(&mut game, "train");
    }
    let after = faces(&game);
    assert_eq!(
        &after[5..],
        before.as_slice(),
        "the same choices give the same rolls after a restart"
    );
}

#[test]
fn restart_without_a_chosen_seed_gives_new_luck() {
    let text = GAME.replace("SKILL_VALUE", "50");
    let defs = charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true).unwrap();
    let mut game = Game::create(defs, MemoryStorage::default(), Box::new(FixedClock(0))).unwrap();
    let first = game.world().seed;
    game.restart().unwrap();
    let second = game.world().seed;
    assert_ne!(first, second);
    let seeds: Vec<u64> = game
        .timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match e.kind {
            EntryKind::Seed { seed } => Some(seed),
            _ => None,
        })
        .collect();
    assert_eq!(
        seeds,
        [first, second],
        "each seed is recorded on the Timeline"
    );
}
