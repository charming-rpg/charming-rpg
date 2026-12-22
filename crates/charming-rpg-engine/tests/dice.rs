//! Dice: declared dice with numbers and symbols, several terms in one roll,
//! and exploding (see Dice in docs/dsl/dice.md). Most are played over many seeds, and what
//! must always hold is checked.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_engine::Game;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{DieRecord, EntryKind, RollRecord};
use charming_rpg_engine::world::Value;

mod support;
use support::{act, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "SEEN" {
    type    = number
    default = 0
  }
  attribute "WILD" {
    type    = number
    default = 0
  }
  attribute "NOTE" {
    type    = string
    default = ""
  }
}
entity_type "place" {}
roll_tag "again" {}
roll_tag "again_endless" {}
roll_tag "boosted" {}
roll_tag "skulls" {}

symbol "success" {}
symbol "failure" {}
symbol "advantage" {
  label = "Advantage"
}
symbol "threat" {}
symbol "skull" {}

die "fate" {
  faces = [-1, -1, 0, 0, 1, 1]
}
# Always two threat, so a test knows what it shows
die "menace" {
  faces = [[threat, threat], [threat, threat]]
}
# Always a failure
die "flop" {
  faces = [[failure], [failure]]
}
die "ability" {
  label = "Ability"
  faces = [[], [success], [success], [success, success], [advantage], [advantage], [success, advantage], [advantage, advantage]]
}
# A d6 with a skull on the 1
die "omen" {
  faces = [{ value = 1, symbols = [skull] }, 2, 3, 4, 5, 6]
}

outcome "check" {
  grade "failure" {}
  grade "success" {}
  extra "threat" {
    type = number
  }
  default       = failure
  succeeds_from = success
}

action "menace" {
  label = "Menace"
  actor = being
  roll "m" {
    dice    = "2d[menace] + 1d[flop]"
    outcome = check
    grades {
      success = this.symbols.success > this.symbols.failure
    }
    extras {
      threat = this.symbols.threat - this.symbols.advantage
    }
  }
  effect "set" {
    attribute = self.SEEN
    value     = roll.m.extra.threat
  }
}
action "fate" {
  label = "Fate"
  actor = being
  roll "f" {
    dice = "4d[fate]"
  }
  effect "set" {
    attribute = self.SEEN
    value     = roll.f.total
  }
}
action "pool" {
  label = "Pool"
  actor = being
  roll "p" {
    dice = "20d6!"
  }
}
action "aces" {
  label = "Aces"
  actor = being
  roll "a" {
    dice = "1d6!!"
  }
}
action "trait" {
  label = "Trait"
  actor = being
  roll "t" {
    term "trait" {
      dice = "1d8!!"
    }
    term "wild" {
      dice = "1d6!!"
    }
    succeeds = max(this.terms.trait.total, this.terms.wild.total) >= 4
  }
  effect "set" {
    attribute = self.SEEN
    value     = roll.t.terms.trait.total
  }
  effect "set" {
    attribute = self.WILD
    value     = roll.t.terms.wild.total
  }
}
action "endless" {
  label = "Endless"
  actor = being
  roll "e" {
    dice = "100d1000!>=2"
  }
}
action "endless_again" {
  label = "Endless again"
  actor = being
  roll "e" {
    dice = "100d1000!>=2"
    tags = [again_endless]
  }
}
action "again" {
  label = "Again"
  actor = being
  roll "g" {
    dice = "8d6!"
    tags = [again]
  }
}
action "boosted" {
  label = "Boosted"
  actor = being
  roll "b" {
    dice = "1d[ability]"
    tags = [boosted]
  }
  effect "set" {
    attribute = self.SEEN
    value     = roll.b.symbols.threat
  }
}
action "omens" {
  label = "Omens"
  actor = being
  roll "o" {
    dice = "6d[omen]"
    tags = [skulls]
  }
  effect "set" {
    attribute = self.SEEN
    value     = roll.o.symbols.skull
  }
}

# Every 6 is thrown again, with its explosions
rule "again" {
  on    = engine.roll_made
  rolls = [again]
  effect "reroll" {
    roll = trigger.roll
    dice = each.face == 6 && length(each.rerolls) == 0
    keep = "new"
  }
}
rule "boost" {
  on    = engine.roll_made
  rolls = [boosted]
  effect "add_to_roll" {
    roll = trigger.roll
    add  = "-1d[menace]"
  }
}
# Every die is thrown again, once, after the roll has stopped exploding
rule "again_endless" {
  on    = engine.roll_made
  rolls = [again_endless]
  effect "reroll" {
    roll = trigger.roll
    dice = length(each.rerolls) == 0
    keep = "new"
  }
}
# A skull is thrown again, once
rule "skulls" {
  on    = engine.roll_made
  rolls = [skulls]
  effect "reroll" {
    roll = trigger.roll
    dice = contains(each.symbols, "skull") && length(each.rerolls) == 0
    keep = "new"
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

const SEEDS: u64 = 60;

fn played(action: &str, seed: u64) -> Game<MemoryStorage> {
    let mut game = world(GAME, seed);
    let outcome = act(&mut game, action);
    assert!(
        matches!(outcome, charming_rpg_engine::Outcome::Accepted { .. }),
        "{outcome:?}"
    );
    game
}

fn last_roll(game: &Game<MemoryStorage>) -> (RollRecord, String) {
    game.timeline()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            EntryKind::Roll { record, .. } => Some((*record.clone(), game.entry_text(e, false))),
            _ => None,
        })
        .unwrap()
}

fn hero(game: &Game<MemoryStorage>, attribute: &str) -> Value {
    game.attribute(game.by_key("hero").unwrap(), attribute)
        .unwrap()
}

fn whole(n: i64) -> Value {
    Value::whole(n)
}

/// What must hold of every roll: its natural is the sum of its kept own
/// dice, which are those still part of it.
fn sound(record: &RollRecord) {
    let natural: i64 = record
        .dice
        .iter()
        .filter(|d| d.own() && d.kept)
        .map(|d| d.face)
        .sum();
    assert_eq!(record.natural, Decimal::from_int(natural).unwrap());
    assert!(record.dice.iter().all(|d| !(d.dropped && d.kept)));
}

#[test]
fn symbols_are_counted_on_each_face() {
    let game = played("menace", 1);
    let (record, text) = last_roll(&game);
    // Two dice of two threat, and one failure
    assert_eq!(record.symbols.get("threat"), Some(&4));
    assert_eq!(record.symbols.get("failure"), Some(&1));
    assert_eq!(record.symbols.get("success"), Some(&0));
    assert_eq!(record.total, Decimal::ZERO);
    assert_eq!(record.grade.as_ref().unwrap().grade, "failure");
    assert_eq!(hero(&game, "SEEN"), whole(4));
    assert!(
        text.contains("2d[menace] + 1d[flop]: threat threat, threat threat, failure; symbols failure 1, threat 4"),
        "{text}"
    );
    assert_eq!(record.dice[0].die.as_deref(), Some("menace"));
    assert!(record.dice[0].no_number);
}

#[test]
fn a_declared_die_of_numbers() {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..SEEDS {
        let game = played("fate", seed);
        let (record, text) = last_roll(&game);
        assert_eq!(record.dice.len(), 4);
        assert!(record.dice.iter().all(|d| (-1..=1).contains(&d.face)));
        sound(&record);
        let Value::Number(total) = hero(&game, "SEEN") else {
            panic!()
        };
        assert_eq!(total, record.total);
        seen.insert(total.to_int().unwrap());
        assert!(text.contains(" roll f 4d[fate] = "), "{text}");
    }
    // Over many seeds, both ends are reached, and below zero
    assert!(seen.iter().any(|t| *t < 0), "{seen:?}");
    assert!(seen.iter().any(|t| *t > 0), "{seen:?}");
}

#[test]
fn exploding_adds_a_die_after_each_at_the_threshold() {
    let mut exploded = 0;
    for seed in 0..SEEDS {
        let game = played("pool", seed);
        let (record, text) = last_roll(&game);
        sound(&record);
        let sixes = record.dice.iter().filter(|d| d.face == 6).count();
        // Each 6 adds one die, which may itself be a 6
        assert_eq!(record.dice.len(), 20 + sixes);
        for (i, d) in record.dice.iter().enumerate() {
            if d.face == 6 {
                assert_eq!(record.dice[i + 1].exploded_from, Some(i));
            }
        }
        let added = record
            .dice
            .iter()
            .filter(|d| d.exploded_from.is_some())
            .count();
        assert_eq!(added, sixes);
        if added > 0 {
            exploded += 1;
            assert!(text.contains(", !"), "{text}");
        }
    }
    assert!(exploded > 0);
}

#[test]
fn compounding_adds_to_the_same_die() {
    let mut aces = 0;
    for seed in 0..SEEDS {
        let game = played("aces", seed);
        let (record, text) = last_roll(&game);
        sound(&record);
        assert_eq!(record.dice.len(), 1);
        let die = &record.dice[0];
        if die.parts.is_empty() {
            assert!(die.face < 6);
            continue;
        }
        aces += 1;
        let (last, before) = die.parts.split_last().unwrap();
        assert!(before.iter().all(|p| *p == 6));
        assert!(*last < 6);
        assert_eq!(die.face, die.parts.iter().sum::<i64>());
        let parts: Vec<String> = die.parts.iter().map(i64::to_string).collect();
        assert!(
            text.contains(&format!("{}={}", parts.join("+"), die.face)),
            "{text}"
        );
    }
    assert!(aces > 0);
}

#[test]
fn terms_are_read_apart() {
    for seed in 0..SEEDS {
        let game = played("trait", seed);
        let (record, text) = last_roll(&game);
        sound(&record);
        assert_eq!(
            record.terms,
            [
                ("trait".to_string(), "1d8!!".to_string()),
                ("wild".to_string(), "1d6!!".to_string())
            ]
        );
        assert_eq!(record.notation, "1d8!! + 1d6!!");
        let trait_die = record.dice[0].face;
        let wild_die = record.dice[1].face;
        assert_eq!(record.dice[0].term.as_deref(), Some("trait"));
        assert_eq!(record.dice[1].term.as_deref(), Some("wild"));
        assert_eq!(hero(&game, "SEEN"), whole(trait_die));
        assert_eq!(hero(&game, "WILD"), whole(wild_die));
        assert_eq!(record.succeeded, Some(trait_die.max(wild_die) >= 4));
        assert!(text.contains("(trait 1d8!!: "), "{text}");
        assert!(text.contains("; wild 1d6!!: "), "{text}");
    }
}

#[test]
fn a_roll_stops_exploding_at_1000_dice() {
    let game = played("endless", 3);
    let (record, text) = last_roll(&game);
    sound(&record);
    assert_eq!(record.dice.len(), 1000);
    assert!(text.contains("stopped exploding at 1000 dice"), "{text}");
}

#[test]
fn a_reroll_at_1000_dice_says_it_stopped_exploding() {
    let game = played("endless_again", 3);
    let changed: Vec<String> = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::RollChanged { .. }))
        .map(|e| game.entry_text(e, false))
        .collect();
    assert_eq!(changed.len(), 1, "{changed:?}");
    assert!(
        changed[0].contains("stopped exploding at 1000 dice"),
        "{changed:?}"
    );
}

#[test]
fn a_rerolled_die_drops_what_it_exploded_into() {
    let mut rerolled = 0;
    for seed in 0..SEEDS {
        let game = played("again", seed);
        let (record, _) = last_roll(&game);
        sound(&record);
        let first_sixes = record
            .dice
            .iter()
            .filter(|d| d.rerolls.first() == Some(&6))
            .count();
        if first_sixes == 0 {
            continue;
        }
        rerolled += 1;
        // Each die added by a dropped die is dropped too, and each die still
        // part of the roll came from one still part of it
        for d in &record.dice {
            if let Some(p) = d.exploded_from {
                let parent = &record.dice[p];
                if parent.dropped {
                    assert!(d.dropped);
                }
                if !d.dropped {
                    assert!(!parent.dropped);
                }
            }
        }
        // `rolled` is the dice still part of the roll
        let own: Vec<&DieRecord> = record.dice.iter().filter(|d| d.own()).collect();
        assert!(own.iter().all(|d| d.kept));
        // A die thrown again which is a 6 again explodes again
        for (i, d) in record.dice.iter().enumerate() {
            if d.own() && d.face == 6 && d.exploded_from.is_none() {
                assert!(
                    record
                        .dice
                        .iter()
                        .any(|c| c.exploded_from == Some(i) && !c.dropped)
                );
            }
        }
    }
    assert!(rerolled > 0);
}

#[test]
fn dice_added_to_a_roll_add_their_symbols() {
    let game = played("boosted", 2);
    let (record, text) = last_roll(&game);
    // A `-` subtracts numbers, not symbols
    assert_eq!(record.symbols.get("threat"), Some(&2));
    assert_eq!(hero(&game, "SEEN"), whole(2));
    assert!(text.contains("-1d[menace]: threat threat = 0"), "{text}");
}

#[test]
fn a_reroll_can_read_symbols() {
    let mut skulls = 0;
    for seed in 0..SEEDS {
        let game = played("omens", seed);
        let (record, text) = last_roll(&game);
        sound(&record);
        let thrown_again = record
            .dice
            .iter()
            .filter(|d| d.rerolls.first() == Some(&1))
            .count();
        skulls += thrown_again;
        // A die which showed a skull was thrown again, and is a skull now
        // only if it came up 1 again
        for d in &record.dice {
            assert_eq!(d.symbols.contains(&"skull".to_string()), d.face == 1);
        }
        let shown = record.dice.iter().filter(|d| d.face == 1).count();
        assert_eq!(hero(&game, "SEEN"), whole(i64::try_from(shown).unwrap()));
        if shown > 0 {
            assert!(text.contains("1 skull"), "{text}");
        }
    }
    assert!(skulls > 0);
}

#[test]
fn dicey_chances_it_with_a_wits_die_and_a_wild_die() {
    let mut aced = false;
    for seed in 0..SEEDS {
        let defs = charming_rpg_dsl::load_game(
            &support::content("systems/dicey"),
            &support::content("scenarios/dicey_start"),
        )
        .unwrap_or_else(|f| panic!("{}", f.render()));
        let mut game = Game::create_seeded(
            defs,
            MemoryStorage::default(),
            Box::new(charming_rpg_engine::storage::FixedClock(0)),
            seed,
        )
        .unwrap();
        let hero = game.by_key("first_hero").unwrap();
        game.edit(
            charming_rpg_engine::world::Edit::Set {
                entity: hero,
                attribute: "WITS".into(),
                value: whole(2),
            },
            None,
        )
        .unwrap();
        game.submit_as(
            Some(hero),
            "chance",
            &Default::default(),
            charming_rpg_engine::timeline::Answerer::Player,
        )
        .unwrap();
        let (record, text) = last_roll(&game);
        sound(&record);
        // Wits 2 is a d8
        assert_eq!(record.notation, "1d8!! + 1d6!!");
        let wits = record.dice[0].face;
        let wild = record.dice[1].face;
        assert_eq!(record.succeeded, Some(wits.max(wild) >= 8));
        aced |= !record.dice[0].parts.is_empty() || !record.dice[1].parts.is_empty();
        assert!(text.contains("(wits 1d8!!: "), "{text}");
        let said = game
            .timeline()
            .unwrap()
            .iter()
            .rev()
            .find_map(|e| match &e.kind {
                EntryKind::Message { .. } => Some(game.entry_text(e, false)),
                _ => None,
            })
            .unwrap();
        assert!(
            said.contains(&format!("{wits} on the Wits die, {wild} on the wild die")),
            "{said}"
        );
    }
    assert!(aced);
}

/// A roll whose `when` is false is not made: nothing is thrown, the
/// world's generator is untouched, `roll.<name>` reads a total of 0 and
/// `made` false, and the Timeline says why, as for an effect. A blowgun's
/// damage is a number, with no dice (see Dice in docs/dsl/dice.md).
#[test]
fn a_roll_whose_when_is_false_is_not_made() {
    let text = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "DICE" {
    type    = number
    default = 0
  }
  attribute "HURT" {
    type    = number
    default = 0
  }
  attribute "MADE" {
    type    = bool
    default = true
  }
}
action "strike" {
  label = "Strike"
  actor = being
  roll "damage" {
    when = self.DICE > 0
    dice = "${self.DICE}d6"
  }
  effect "set" {
    attribute = self.HURT
    value     = roll.damage.total + 1
  }
  effect "set" {
    attribute = self.MADE
    value     = roll.damage.made
  }
}
scenario "t" {
  name   = "T"
  system = s
  player = hero
}
entity "hero" {
  type = being
  name = "Hero"
}
"#;
    let mut game = world(text, 1);
    let rng = game.world().rng;
    act(&mut game, "strike");
    let hero = support::id(&game, "hero");
    assert_eq!(game.attribute(hero, "HURT").unwrap(), whole(1));
    assert_eq!(game.attribute(hero, "MADE").unwrap(), Value::Bool(false));
    assert_eq!(game.world().rng, rng, "nothing was thrown");
    let timeline = game.timeline().unwrap();
    assert!(
        !timeline
            .iter()
            .any(|e| matches!(e.kind, EntryKind::Roll { .. }))
    );
    assert!(timeline.iter().any(|e| matches!(
        &e.kind,
        EntryKind::Condition { effect, value: false } if effect == "roll damage"
    )));
    // With dice, it is made
    let mut game = world(
        &text.replace(
            "default = 0\n  }\n  attribute \"HURT\"",
            "default = 2\n  }\n  attribute \"HURT\"",
        ),
        1,
    );
    act(&mut game, "strike");
    assert_eq!(game.attribute(hero, "MADE").unwrap(), Value::Bool(true));
    let hurt = game.attribute(hero, "HURT").unwrap();
    assert!(hurt != whole(1), "{hurt:?}");
}

#[test]
fn the_pool_a_roll_threw_is_counted() {
    use charming_rpg_engine::chances::{Chances, DiceTable, Report, pool_of};
    // A rule adds -1d[menace] to the ability die: it subtracts numbers,
    // and shows its threats.
    let game = played("boosted", 2);
    let (record, _) = last_roll(&game);
    let pool = pool_of(&record).unwrap();
    assert_eq!(pool.parts.len(), 2);
    assert_eq!(pool.parts[0].dice.to_string(), "1d[ability]");
    assert!(!pool.parts[0].negative);
    assert_eq!(pool.parts[1].dice.to_string(), "1d[menace]");
    assert!(pool.parts[1].negative);
    assert_eq!(pool.fixed, Decimal::ZERO);
    let table = DiceTable::of(Some(game.definition()));
    let c = Chances::of_table(&pool.parts, &table).unwrap();
    assert_eq!(c.notation, "1d[ability] - 1d[menace]");
    // Two threats every time.
    let threats = c.symbol("threat").unwrap();
    assert_eq!(threats[&2].ways, c.ways);
    let report = Report::of(&c, pool.fixed, None);
    assert!(report.bars.is_empty(), "no numbers, so no totals");
    assert_eq!(report.symbols.len(), 3);
}
