//! A roll scaled, and held to a floor: a modifier's `scale`, with its
//! `round`, and `at_least`, after every addition, each a part of the roll
//! and a step of its record (see A roll scaled in docs/dsl/rolls.md).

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
roll_tag "damage" {}
roll_tag "healing" {}
roll_tag "fixed" {}

# Paladin's Battle Vestments: 2 less from every hit taken, never below 0,
# and half the healing the wearer gives, rounded down
status "vestments" {
  applies_to = being
  label      = "Vestments"

  roll_modifier {
    holder   = "rolled_against"
    rolls    = [damage]
    add      = -2
    at_least = 0
  }

  roll_modifier {
    rolls = [healing]
    scale = 0.5
    round = "down"
  }
}

rule "fix" {
  on    = engine.roll_made
  rolls = [fixed]

  effect "replace_roll" {
    roll  = trigger.roll
    value = 9
  }
}

action "stab" {
  label = "Stab"
  actor = being

  roll "hit" {
    dice    = "1d4"
    tags    = [damage]
    against = entity.hero
  }
}

action "mend" {
  label = "Mend"
  actor = being

  roll "heal" {
    dice = "2d6"
    tags = [healing]
  }
}

action "mend_nine" {
  label = "Mend for nine"
  actor = being

  roll "heal" {
    dice = "2d6"
    tags = [healing, fixed]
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

fn game(seed: u64) -> Game<MemoryStorage> {
    let mut game = world(GAME, seed);
    let hero = id(&game, "hero");
    let start = Edit::StartStatus {
        until: None,
        entity: hero,
        status: "vestments".into(),
        lasts: None,
        anyway: false,
        source: None,
    };
    game.edit(start, None).unwrap();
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

/// The parts of a roll sum to its total.
fn sums(roll: &RollRecord) {
    let sum = roll
        .parts
        .iter()
        .try_fold(Decimal::ZERO, |s, p| s.checked_add(p.total))
        .unwrap();
    assert_eq!(sum, roll.total, "{:?}", roll.parts);
}

fn whole(n: i64) -> Decimal {
    Decimal::from_int(n).unwrap()
}

#[test]
fn a_floor_keeps_a_total_from_going_below_it() {
    let mut floored = false;
    for seed in 1..=20 {
        let mut game = game(seed);
        let dummy = id(&game, "dummy");
        let given = game
            .actions_for(dummy)
            .into_iter()
            .find(|o| o.action == "stab")
            .unwrap()
            .inputs;
        let done = game
            .submit_as(
                Some(dummy),
                "stab",
                &given,
                charming_rpg_engine::timeline::Answerer::Gm,
            )
            .unwrap();
        assert!(matches!(done, Outcome::Accepted { .. }), "{done:?}");
        let roll = last_roll(&game);
        let face = roll.natural;
        let less = face.checked_sub(whole(2)).unwrap();
        assert_eq!(roll.total, std::cmp::max(less, Decimal::ZERO), "{roll:?}");
        sums(&roll);
        if less < Decimal::ZERO {
            floored = true;
            let step = roll.steps.last().unwrap();
            assert_eq!(step.kind, RollStepKind::Floored);
            assert_eq!(step.detail, format!("{less}, at least 0: 0"));
            let part = roll.parts.iter().find(|p| p.name == "at_least").unwrap();
            assert_eq!(part.dice, "at least 0");
        }
    }
    assert!(floored, "no seed rolled under 2");
}

#[test]
fn a_scale_halves_a_total_rounded_as_it_says() {
    for seed in 1..=10 {
        let mut game = game(seed);
        assert!(matches!(act(&mut game, "mend"), Outcome::Accepted { .. }));
        let roll = last_roll(&game);
        let halved = roll
            .natural
            .div_whole(whole(2), charming_rpg_dsl::decimal::Rounding::Floor)
            .unwrap();
        assert_eq!(roll.total, halved, "{roll:?}");
        sums(&roll);
        let step = roll
            .steps
            .iter()
            .find(|s| s.kind == RollStepKind::Scaled)
            .unwrap();
        assert_eq!(
            step.detail,
            format!("{} x 0.5, rounded down: {halved}", roll.natural)
        );
        assert!(step.source.contains("vestments"), "{}", step.source);
        // Its part says what it is
        let part = roll.parts.iter().find(|p| p.name == "scale").unwrap();
        assert_eq!(part.dice, "x 0.5, rounded down");
    }
}

#[test]
fn a_scale_is_worked_out_again_when_the_roll_changes() {
    let mut game = game(3);
    assert!(matches!(
        act(&mut game, "mend_nine"),
        Outcome::Accepted { .. }
    ));
    // Replaced by 9 after it was made, and still halved: 4, not 9 less the
    // difference halving the first roll made
    let total = game
        .timeline()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            EntryKind::RollChanged { total, .. } => Some(*total),
            _ => None,
        })
        .unwrap();
    assert_eq!(total, whole(4));
}
