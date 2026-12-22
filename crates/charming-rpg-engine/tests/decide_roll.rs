//! Deciding a roll: the GM turns the latest roll's outcome into a success, a
//! failure or a grade, its tick is undone, the decision is recorded as an
//! edit, and the action is taken again, so the same dice come and the rules
//! go on from the outcome decided (see Deciding a roll in docs/engine/gm.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Entry, EntryKind, RollRecord};
use charming_rpg_engine::world::{Edit, Value};
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{act, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "FORCE" {
    type    = number
    default = 0
  }
  attribute "HITS" {
    type    = number
    default = 0
  }
  attribute "GOOD" {
    type    = bool
    default = false
  }
}
entity_type "place" {}
roll_tag "forced" {}

outcome "check" {
  grade "failure" {}
  grade "success" {}
  grade "special" {}
  default       = failure
  succeeds_from = success
}

procedure "plain" {
  roll "plain" {
    dice     = "1d20"
    succeeds = this.total >= 15
  }
  result {
    success = roll.plain.succeeded
  }
}

procedure "graded" {
  roll "graded" {
    dice    = "1d20"
    tags    = [forced]
    outcome = check
    grades {
      success = this.total >= 10
      special = this.total >= 18
    }
  }
  result {
    grade = roll.graded.grade
  }
}

# The roll is the roller's FORCE for the test, as the dice should not decide
rule "force" {
  on    = engine.roll_made
  rolls = [forced]
  effect "replace_roll" {
    roll  = trigger.roll
    value = trigger.roll.roller.FORCE
  }
}

action "swing" {
  label = "Swing"
  actor = being
  effect "plain" "p" {}
  effect "set" {
    attribute = self.HITS
    value     = self.HITS + (call.p.success ? 1 : 0)
  }
}
action "strike" {
  label = "Strike"
  actor = being
  effect "graded" "g" {}
  effect "set" {
    attribute = self.GOOD
    value     = call.g.grade >= outcome.check.success
  }
}

ask "dare" {
  label    = "Dare"
  for      = being
  question = "Dare?"

  roll "dare" {
    dice     = "1d20"
    succeeds = this.total >= 15
  }

  effect "set" {
    attribute = self.HITS
    value     = self.HITS + (roll.dare.succeeded ? 1 : 0)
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
  name     = "Hero"
  location = home
}
"#;

fn hero(game: &Game<MemoryStorage>, attribute: &str) -> Value {
    game.attribute(game.by_key("hero").unwrap(), attribute)
        .unwrap()
}

fn last_roll(game: &Game<MemoryStorage>) -> (u64, RollRecord) {
    game.timeline()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            EntryKind::Roll { record, .. } => Some((e.id, *record.clone())),
            _ => None,
        })
        .unwrap()
}

fn accepted(outcome: Outcome) {
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
}

/// A world where the next swing rolls a 3, a miss, taken once.
fn missed() -> Game<MemoryStorage> {
    let mut game = world(GAME, 5);
    // Roll modifiers are not needed: FORCE is used by the `forced` tag, which
    // the plain roll lacks, so the dice decide. Seed 5's first d20 is read.
    accepted(act(&mut game, "swing"));
    game
}

#[test]
fn a_miss_decided_a_hit_goes_on_from_the_hit_with_the_same_dice() {
    let mut game = missed();
    let (entry, record) = last_roll(&game);
    let natural = record.natural;
    let was_hit = record.succeeded == Some(true);
    let wanted = !was_hit;

    accepted(game.decide_roll(entry, wanted, None).unwrap());

    let (_, again) = last_roll(&game);
    // The same dice, the outcome the GM chose, and the rules went on from it
    assert_eq!(again.natural, natural);
    assert_eq!(again.succeeded, Some(wanted));
    assert_eq!(again.decided, Some(wanted));
    let hits = if wanted { 1 } else { 0 };
    assert_eq!(hero(&game, "HITS"), Value::whole(hits));
    // The decision was used up
    assert!(game.world().decided_rolls.is_empty());
    // The GM is the source of the change
    assert!(
        again
            .steps
            .iter()
            .any(|s| s.source == "the GM" && s.detail == if wanted { "success" } else { "failure" }),
        "{:?}",
        again.steps
    );
    // The Timeline's words, which Explain reads, name the GM as the source
    let words: Vec<String> = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::RollChanged { .. }))
        .map(|e| game.entry_text(e, false))
        .collect();
    assert!(
        words
            .iter()
            .any(|w| w.contains("the GM") && w.contains("decided")),
        "{words:?}"
    );
    // The Timeline keeps what was undone, the decision, and the new roll
    let kinds: Vec<&'static str> = game
        .timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match e.kind {
            EntryKind::Undone { .. } => Some("undone"),
            EntryKind::RollDecided { .. } => Some("decided"),
            EntryKind::Roll { .. } => Some("roll"),
            _ => None,
        })
        .collect();
    assert_eq!(kinds, ["roll", "undone", "decided", "roll"]);
}

/// A value the decided roll feeds is explained as the GM's doing, as the
/// Timeline says it of the roll: its history names the GM, not the rules alone.
#[test]
fn what_a_decided_roll_fed_names_the_gm_in_explain() {
    let mut game = missed();
    let (entry, record) = last_roll(&game);
    let wanted = record.succeeded != Some(true);
    accepted(game.decide_roll(entry, wanted, None).unwrap());
    let hero_id = game.by_key("hero").unwrap();
    let history = game
        .history(hero_id, "HITS", charming_rpg_engine::Viewer::gm(None), None)
        .unwrap();
    let cause = &history.changes[0].cause;
    assert_eq!(cause, "Swing, by Hero, the roll decided by the GM");
}

/// The roll of a secret ask is decided as any is: the ask, asked secretly, is
/// asked again after the undo, with the same dice, and the outcome the GM chose.
#[test]
fn the_roll_of_a_secret_ask_can_be_decided() {
    let mut game = world(GAME, 5);
    let hero_id = game.by_key("hero").unwrap();
    accepted(
        game.ask_secretly(
            "dare",
            &[hero_id],
            std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
        )
        .unwrap(),
    );
    let (entry, record) = last_roll(&game);
    let wanted = record.succeeded != Some(true);
    let before = hero(&game, "HITS");
    accepted(game.decide_roll(entry, wanted, None).unwrap());
    let (_, again) = last_roll(&game);
    assert_eq!(again.natural, record.natural);
    assert_eq!(again.succeeded, Some(wanted));
    assert_eq!(again.decided, Some(wanted));
    assert_ne!(hero(&game, "HITS"), before);
    // Asked secretly again: nobody is asked
    assert!(
        game.open_asks(charming_rpg_engine::Viewer::player(Some(hero_id)))
            .is_empty()
    );
}

#[test]
fn only_the_latest_roll_can_be_decided() {
    let mut game = missed();
    let (first, _) = last_roll(&game);
    accepted(act(&mut game, "swing"));
    let Outcome::Rejected { reason } = game.decide_roll(first, true, None).unwrap() else {
        panic!("an earlier roll was decided");
    };
    assert!(reason.contains("later roll"), "{reason}");
    // Nothing was undone
    assert!(
        !game
            .timeline()
            .unwrap()
            .iter()
            .any(|e| matches!(e.kind, EntryKind::Undone { .. }))
    );
}

#[test]
fn a_graded_roll_takes_a_grade() {
    let mut game = world(GAME, 5);
    let hero_id = game.by_key("hero").unwrap();
    game.edit(
        Edit::Set {
            entity: hero_id,
            attribute: "FORCE".into(),
            value: Value::whole(5),
        },
        None,
    )
    .unwrap();
    accepted(act(&mut game, "strike"));
    let (entry, record) = last_roll(&game);
    let grade = record.grade.unwrap().grade;
    // Asked with no grade, it says which there are
    let Outcome::Rejected { reason } = game.decide_roll(entry, true, None).unwrap() else {
        panic!("a graded roll was decided with no grade");
    };
    assert!(reason.contains("failure, success, special"), "{reason}");
    // Special is a success, whatever the dice
    accepted(
        game.decide_roll(entry, false, Some("special".into()))
            .unwrap(),
    );
    let (_, again) = last_roll(&game);
    assert_eq!(again.grade.unwrap().grade, "special");
    assert_eq!(again.succeeded, Some(true));
    assert_eq!(hero(&game, "GOOD"), Value::Bool(true));
    let _ = grade;
}

/// A world made again from the inputs of a Timeline which has a decided
/// roll is the same world.
#[test]
fn the_same_timeline_rebuilds_the_same_world() {
    let mut game = missed();
    let (entry, record) = last_roll(&game);
    accepted(
        game.decide_roll(entry, record.succeeded != Some(true), None)
            .unwrap(),
    );
    let played: Vec<Entry> = game.timeline().unwrap().to_vec();
    let mut again = world(GAME, 5);
    for e in &played {
        let outcome = match &e.kind {
            EntryKind::Action { action, inputs } if e.cause.is_none() => again.submit_as(
                e.target,
                action,
                inputs,
                charming_rpg_engine::timeline::Answerer::Player,
            ),
            EntryKind::Undone { from, .. } => again.undo(*from),
            EntryKind::Edited {
                edit: Some(edit),
                reason,
                by: None,
                ..
            } => again.edit((**edit).clone(), reason.clone()),
            _ => continue,
        };
        accepted(outcome.unwrap());
    }
    let strip = |game: &Game<MemoryStorage>| -> Vec<serde_json::Value> {
        game.timeline()
            .unwrap()
            .iter()
            .map(|e| {
                let mut v = serde_json::to_value(e).unwrap();
                v.as_object_mut().unwrap().remove("time");
                v
            })
            .collect()
    };
    assert_eq!(strip(&game), strip(&again));
    assert_eq!(hero(&game, "HITS"), hero(&again, "HITS"));
    assert_eq!(game.world().decided_rolls, again.world().decided_rolls);
}
