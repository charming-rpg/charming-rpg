//! A roll's dice maximised: a modifier's `maximise = true` counts every die
//! at its highest face, the face thrown kept beside it (see A roll's dice
//! maximised in docs/dsl/rolls.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{EntryKind, RollRecord, RollStepKind};
use charming_rpg_engine::world::Edit;
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{act, id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {}
entity_type "place" {}
roll_tag "healing" {}

# Beacon of Hope: the most healing, for whoever it is given to
status "hopeful" {
  applies_to = being
  label      = "Hopeful"

  roll_modifier {
    holder   = "rolled_against"
    rolls    = [healing]
    maximise = true
  }
}

# A second say of it, which changes nothing more
status "hoping" {
  applies_to = being
  label      = "Hoping"

  roll_modifier {
    holder   = "rolled_against"
    rolls    = [healing]
    maximise = true
  }
}

# Whoever has it rolls its own dice at their highest
status "lucky" {
  applies_to = being
  label      = "Lucky"

  roll_modifier {
    rolls    = [healing]
    maximise = true
  }
}

action "mend_hero" {
  label = "Mend the hero"
  actor = being

  roll "heal" {
    dice    = "2d8"
    tags    = [healing]
    against = entity.hero
  }
}

action "mend_dummy" {
  label = "Mend the dummy"
  actor = being

  roll "heal" {
    dice    = "2d8"
    tags    = [healing]
    against = entity.dummy
  }
}

action "mend_nobody" {
  label = "Mend nobody"
  actor = being

  roll "heal" {
    dice = "2d8"
    tags = [healing]
  }
}

scenario "t" {
  name   = "T"
  system = s
  player = hero
}
entity "home" {
  type = place
  name = "Home"
}
entity "hero" {
  type     = being
  name     = "Hero"
  location = home
}
entity "dummy" {
  type     = being
  name     = "Dummy"
  location = home
}
"#;

fn game(seed: u64, statuses: &[(&str, &str)]) -> Game<MemoryStorage> {
    let mut game = world(GAME, seed);
    for (who, status) in statuses {
        let entity = id(&game, who);
        let start = Edit::StartStatus {
            until: None,
            entity,
            status: (*status).into(),
            lasts: None,
            anyway: false,
            source: None,
        };
        game.edit(start, None).unwrap();
    }
    game
}

fn last_roll(game: &Game<MemoryStorage>) -> RollRecord {
    game.timeline()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            EntryKind::Roll { record, .. } => Some(*record.clone()),
            _ => None,
        })
        .unwrap()
}

fn whole(n: i64) -> Decimal {
    Decimal::from_int(n).unwrap()
}

fn sums(roll: &RollRecord) {
    let sum = roll
        .parts
        .iter()
        .try_fold(Decimal::ZERO, |s, p| s.checked_add(p.total))
        .unwrap();
    assert_eq!(sum, roll.total, "{:?}", roll.parts);
}

#[test]
fn a_status_on_who_is_healed_counts_every_die_at_its_highest() {
    let mut changed = false;
    for seed in 1..=20 {
        let mut game = game(seed, &[("hero", "hopeful")]);
        assert!(matches!(
            act(&mut game, "mend_hero"),
            Outcome::Accepted { .. }
        ));
        let roll = last_roll(&game);
        assert_eq!(roll.total, whole(16), "{roll:?}");
        assert_eq!(roll.natural, whole(16));
        sums(&roll);
        assert!(roll.dice.iter().all(|d| d.face == 8));
        // The face thrown is kept, where it was less
        for d in &roll.dice {
            assert_eq!(
                d.maximised_from.is_some(),
                d.maximised_from.unwrap_or(8) < 8
            );
        }
        let step = roll
            .steps
            .iter()
            .find(|s| s.kind == RollStepKind::Maximised);
        let thrown: Vec<i64> = roll.dice.iter().filter_map(|d| d.maximised_from).collect();
        if thrown.is_empty() {
            // Both dice were already 8: still said, so Explain shows why
            assert!(step.unwrap().detail.contains("already"), "{step:?}");
        } else {
            changed = true;
            let step = step.unwrap();
            assert!(step.detail.starts_with("rolled "), "{}", step.detail);
            assert!(step.detail.contains("counted as 8"), "{}", step.detail);
            assert!(step.source.contains("hopeful"), "{}", step.source);
        }
    }
    assert!(changed, "no seed rolled under 8");
}

#[test]
fn it_is_for_the_one_healed_not_for_another() {
    let mut differs = false;
    for seed in 1..=20 {
        let mut game = game(seed, &[("hero", "hopeful")]);
        // Rolled against the dummy, who has no status, and against nobody
        for name in ["mend_dummy", "mend_nobody"] {
            assert!(matches!(act(&mut game, name), Outcome::Accepted { .. }));
            let roll = last_roll(&game);
            assert!(roll.dice.iter().all(|d| d.maximised_from.is_none()));
            assert!(roll.steps.iter().all(|s| s.kind != RollStepKind::Maximised));
            assert_eq!(roll.total, roll.natural);
            differs |= roll.total != whole(16);
        }
    }
    assert!(differs, "every roll was the most");
}

#[test]
fn two_of_them_maximise_once() {
    let mut game = game(5, &[("hero", "hopeful"), ("hero", "hoping")]);
    assert!(matches!(
        act(&mut game, "mend_hero"),
        Outcome::Accepted { .. }
    ));
    let roll = last_roll(&game);
    assert_eq!(roll.total, whole(16));
    let steps: Vec<_> = roll
        .steps
        .iter()
        .filter(|s| s.kind == RollStepKind::Maximised)
        .collect();
    assert_eq!(steps.len(), 1);
    assert!(steps[0].source.contains("hopeful") && steps[0].source.contains("hoping"));
}

#[test]
fn a_roller_may_have_its_own_dice_maximised() {
    let mut game = game(7, &[("hero", "lucky")]);
    assert!(matches!(
        act(&mut game, "mend_nobody"),
        Outcome::Accepted { .. }
    ));
    assert_eq!(last_roll(&game).total, whole(16));
}
