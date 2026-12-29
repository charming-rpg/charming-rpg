//! A roll's dice, each with its place, offered to choose from and thrown
//! again (see Changing a roll in docs/dsl/rolls.md), in a small game system.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, DieRecord, EntryKind, RollRecord, RollStepKind};
use charming_rpg_engine::world::{Input, Inputs, Value};
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{act, id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "HITS" {
    type    = number
    default = 500
  }
  attribute "SEEN" {
    type    = string
    default = ""
  }
}
entity_type "place" {}
roll_tag "fire" {}
roll_tag "cold" {}

procedure "attempt" {
  result {
    total = roll.damage.total
  }
  roll "damage" {
    term "heat" {
      dice = "8d6"
      tags = [roll_tag.fire]
    }
    term "frost" {
      dice = "2d8"
      tags = [roll_tag.cold]
    }
  }
}

action "blast" {
  label = "Blast"
  actor = being
  effect "attempt" "blast" {}
  effect "change" {
    attribute = self.HITS
    by        = -call.blast.total
  }
}

reaction "again" {
  actor = being
  on    = engine.roll_made
  when  = trigger.roll.roller == self

  input "dice" {
    label        = "Throw which again?"
    options      = [for d in trigger.roll.rolled_dice : d.place if length(d.rerolls) == 0]
    option_label = "${trigger.roll.rolled_dice[each].face} on a d${trigger.roll.rolled_dice[each].sides}"
    max          = 3
  }

  label = "Throw dice again?"

  effect "reroll" {
    roll = trigger.roll
    dice = contains(input.dice, each.place)
    keep = "new"
  }
}

scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
  gm     = "auto"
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

fn places(of: &[usize]) -> Input {
    Input::List(
        of.iter()
            .map(|p| Input::of(&Value::whole(i64::try_from(*p).unwrap())))
            .collect(),
    )
}

/// The places of a heat die and a frost die which show the same face as a
/// third die, if the dice thrown have them.
fn pair(faces: &[i64]) -> Option<[usize; 2]> {
    (8..10).find_map(|frost| {
        let same: Vec<usize> = (0..8).filter(|i| faces[*i] == faces[frost]).collect();
        (same.len() >= 2).then(|| [same[0], frost])
    })
}

/// The faces offered, read back from the labels, "3 on a d6".
fn offered(game: &Game<MemoryStorage>) -> Vec<String> {
    game.summary().prompt.unwrap().inputs[0]
        .options
        .iter()
        .map(|o| o.label.clone())
        .collect()
}

#[test]
fn the_dice_chosen_are_thrown_again_each_in_its_own_part() {
    // A seed whose dice have the pair wanted
    let (mut game, chosen, labels) = (0..200)
        .find_map(|seed| {
            let mut game = world(GAME, seed);
            assert!(matches!(act(&mut game, "blast"), Outcome::Waiting { .. }));
            let labels = offered(&game);
            let faces: Vec<i64> = labels
                .iter()
                .map(|l| l.split(' ').next().unwrap().parse().unwrap())
                .collect();
            pair(&faces).map(|chosen| (game, chosen, labels))
        })
        .unwrap();
    assert_eq!(labels.len(), 10);
    assert!(labels[..8].iter().all(|l| l.ends_with(" on a d6")));
    assert!(labels[8..].iter().all(|l| l.ends_with(" on a d8")));

    // More than three is refused
    let four = game
        .answer_with(
            true,
            &Inputs::from([("dice".to_string(), places(&[0, 1, 2, 3]))]),
            Answerer::Player,
        )
        .unwrap();
    assert!(matches!(four, Outcome::Rejected { .. }), "{four:?}");

    let outcome = game
        .answer_with(
            true,
            &Inputs::from([("dice".to_string(), places(&chosen))]),
            Answerer::Player,
        )
        .unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");

    let roll = last_roll(&game);
    assert_eq!(roll.dice.len(), 10);
    let was: Vec<i64> = labels
        .iter()
        .map(|l| l.split(' ').next().unwrap().parse().unwrap())
        .collect();
    for (i, die) in roll.dice.iter().enumerate() {
        if chosen.contains(&i) {
            assert_eq!(die.rerolls, [was[i]], "die {i}");
        } else {
            assert!(die.rerolls.is_empty(), "die {i}");
            assert_eq!(die.face, was[i], "die {i}");
        }
    }
    // Each in its own part, which sums it
    let sum = |dice: &[DieRecord]| dice.iter().map(|d| d.face).sum::<i64>();
    assert_eq!(roll.parts.len(), 2);
    assert_eq!(roll.parts[0].total.to_int(), Some(sum(&roll.dice[..8])));
    assert_eq!(roll.parts[1].total.to_int(), Some(sum(&roll.dice[8..])));

    // The Timeline says it as any reroll
    let said = format!(
        "{} -> {}, {} -> {} (keep new)",
        was[chosen[0]], roll.dice[chosen[0]].face, was[chosen[1]], roll.dice[chosen[1]].face
    );
    let changed: Vec<String> = game
        .timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::RollChanged { step, .. } if step.kind == RollStepKind::Rerolled => {
                Some(step.detail.clone())
            }
            _ => None,
        })
        .collect();
    assert_eq!(changed, [said]);
}

/// Every kind of die a roll may have, and the two readings of them.
const KINDS: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
die "omen" {
  faces = [[star], { value = 1, symbols = [star] }, 2, 3]
}
symbol "star" {}
entity_type "being" {
  attribute "SEEN" {
    type    = string
    default = ""
  }
}
entity_type "place" {}
roll_tag "any" {}
roll_modifier "extra" {
  applies_to = being
  rolls      = [any]
  add        = "-1d4"
}
action "roll" {
  label = "Roll"
  actor = being
  effect "kinds" {}
}
procedure "kinds" {
  roll "r" {
    dice = "2d20kh1 + 6d4! + 3d4!! + 1d[omen]"
    tags = [roll_tag.any]
  }
}
# Adds a die, then throws again each of the first two dice not yet thrown
# again, twice: the second rule finds neither. Each 4 thrown on a d4, which
# exploded, is thrown again too
rule "change" {
  applies_to = being
  on         = engine.roll_made
  effect "add_to_roll" {
    roll = trigger.roll
    add  = "1d8"
  }
  effect "reroll" {
    roll = trigger.roll
    dice = (each.place < 2 || each.sides == 4 && each.face == 4) && length(each.rerolls) == 0
    keep = "new"
  }
}
rule "change_again" {
  applies_to = being
  on         = engine.roll_made
  priority   = "last"
  effect "reroll" {
    roll = trigger.roll
    dice = each.place < 2 && length(each.rerolls) == 0
  }

}
rule "see" {
  applies_to = being
  on         = engine.roll_resolved
  effect "set" {
    attribute = self.SEEN
    value     = join([for d in trigger.roll.rolled_dice : "${d.place} d${d.sides} ${d.face}${d.face == trigger.roll.rolled[d.place] ? "" : " WRONG"}"], ", ")
  }
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
  gm     = "auto"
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

#[test]
fn a_place_is_where_the_die_is_in_rolled() {
    // Over many seeds, so dice explode and compound
    let mut exploded = false;
    let mut compounded = false;
    let mut dropped = false;
    for seed in 0..40 {
        let mut game = world(KINDS, seed);
        assert!(matches!(act(&mut game, "roll"), Outcome::Accepted { .. }));
        let roll = last_roll(&game);
        let own: Vec<&DieRecord> = roll.dice.iter().filter(|d| d.own()).collect();
        exploded |= own.iter().any(|d| d.exploded_from.is_some());
        compounded |= own.iter().any(|d| !d.parts.is_empty());
        // Those a modifier or `add_to_roll` added have no place
        assert!(roll.dice.len() >= own.len() + 2);
        // Dice dropped and of symbols each have one
        let seen: Vec<String> = own
            .iter()
            .enumerate()
            .map(|(i, d)| format!("{i} d{} {}", d.sides, d.face))
            .collect();
        assert_eq!(
            game.attribute(id(&game, "hero"), "SEEN").unwrap(),
            Value::String(seen.join(", ")),
            "seed {seed}"
        );
        // Each of the first two thrown again once, however it came out
        assert!(own[..2].iter().all(|d| d.rerolls.len() == 1), "seed {seed}");
        // A die taken off with what it exploded from has no place
        dropped |= roll.dice.iter().any(|d| d.dropped);
    }
    assert!(exploded && compounded && dropped);
}

#[test]
fn check_refuses_a_field_no_die_has() {
    for (wrong, field) in [
        ("dice = each.plac < 2 && length(each.rerolls) == 0", "plac"),
        ("value     = trigger.roll.rolled_dice[0].fcae", "fcae"),
    ] {
        let at = if field == "plac" {
            "dice = each.place < 2 && length(each.rerolls) == 0"
        } else {
            "value     = join([for d in"
        };
        let line = KINDS.lines().find(|l| l.contains(at)).unwrap();
        let text = KINDS.replacen(line, &format!("    {wrong}"), 1);
        let failed = charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true)
            .err()
            .unwrap()
            .render();
        assert!(failed.contains(field), "{failed}");
    }
    let text = KINDS.replace("${d.sides}", "${d.side}");
    let failed = charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true)
        .err()
        .unwrap()
        .render();
    assert!(failed.contains("side"), "{failed}");
}
