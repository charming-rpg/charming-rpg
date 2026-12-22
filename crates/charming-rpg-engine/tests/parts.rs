//! A roll's parts: its terms with their tags, a term which is a number, and
//! what modifiers and `add_to_roll` add, each with its tags and source (see
//! A roll's parts in docs/dsl/rolls.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{EntryKind, RollRecord};
use charming_rpg_engine::world::Value;
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{act, id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "SEEN" {
    type    = string
    default = ""
  }
  attribute "KIND" {
    type    = string
    default = "fire"
  }
}
entity_type "place" {}
roll_tag "damage" {}
roll_tag "fire" {}
roll_tag "piercing" {}
roll_tag "force" {}
roll_tag "fixed" {}
roll_tag "strong" {}

# Each part as "total tags name source"
function "parts_text" {
  param "parts" {}

  value = join([for p in param.parts : "${p.total} ${join(p.tags, "/")} ${p.name}${p.source == null ? "" : " by ${p.source.name}"}"], ", ")
}

# Joins the first term's tags, as it gives none
roll_modifier "strength" {
  applies_to = being
  rolls      = [strong]
  add        = 2
}

status "marked" {
  applies_to = being
  label      = "Marked"

  roll_modifier {
    holder = "rolled_against"
    rolls  = [damage]
    add    = "1d4"
    tags   = [force]
  }
}

# Finds a roll by its term's tag
rule "burn" {
  on    = engine.roll_made
  rolls = [fire]

  effect "add_to_roll" {
    roll   = trigger.roll
    add    = "1d6"
    tags   = [fire]
    source = trigger.roll.roller
  }
}

rule "fix" {
  on    = engine.roll_made
  rolls = [fixed]

  effect "replace_roll" {
    roll  = trigger.roll
    value = 5
  }
}

action "mark" {
  label = "Mark"
  actor = being

  effect "status" {
    status = marked
    target = entity.dummy
  }
}

action "stab" {
  label = "Stab"
  actor = being

  roll "hit" {
    tags    = [damage, strong]
    against = entity.dummy

    term "weapon" {
      dice = "1d8"
      tags = [piercing]
    }
    term "ability" {
      dice = -1
      tags = [piercing]
    }
  }

  effect "set" {
    attribute = self.SEEN
    value     = "${roll.hit.total}: ${parts_text(roll.hit.parts)}; weapon ${roll.hit.terms.weapon.total} ${join(roll.hit.terms.weapon.tags, "/")}"
  }
}

# No dice at all: a set amount is still a roll
action "torch" {
  label = "Torch"
  actor = being

  roll "heat" {
    term "flame" {
      dice = 3
      tags = [roll_tag_named(self.KIND)]
    }
  }

  effect "set" {
    attribute = self.SEEN
    value     = "${roll.heat.total} (${roll.heat.dice}): ${parts_text(roll.heat.parts)}; ${join(roll.heat.tags, "/")}"
  }
}

# The dummy's kind is not a declared tag
action "frost" {
  label = "Frost"
  actor = being

  roll "cold" {
    term "frost" {
      dice = 2
      tags = [roll_tag_named(entity.dummy.KIND)]
    }
  }
}

action "fixed" {
  label = "Fixed"
  actor = being

  roll "f" {
    tags = [fixed]

    term "a" {
      dice = "2d6"
    }
    term "b" {
      dice = "1d6"
    }
    term "c" {
      dice = 1
    }
  }

  effect "set" {
    attribute = self.SEEN
    value     = "${roll.f.total}: ${parts_text(roll.f.parts)}"
  }
}

action "plain" {
  label = "Plain"
  actor = being

  roll "p" {
    dice = "1d6"
  }

  effect "set" {
    attribute = self.SEEN
    value     = parts_text(roll.p.parts)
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
entity "dummy" {
  type     = being
  name     = "Dummy"
  location = home
  KIND     = "ice"
}
"#;

fn game() -> Game<MemoryStorage> {
    world(GAME, 7)
}

fn seen(game: &Game<MemoryStorage>) -> String {
    match game.attribute(id(game, "hero"), "SEEN").unwrap() {
        Value::String(s) => s,
        other => panic!("{other:?}"),
    }
}

/// The last roll on the Timeline.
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

#[test]
fn terms_are_parts_with_their_tags_and_a_number_is_a_term() {
    let mut game = game();
    assert!(matches!(act(&mut game, "stab"), Outcome::Accepted { .. }));
    let roll = last_roll(&game);
    let face = roll.dice[0].face;
    // The weapon's die, the ability's -1, and Strength's 2 with the
    // weapon's tags, as it gives none of its own.
    assert_eq!(
        seen(&game),
        format!(
            "{}: {face} piercing weapon, -1 piercing ability, 2 piercing strength by Hero; weapon {face} piercing",
            face + 1
        )
    );
    sums(&roll);
    // `natural` is the dice alone.
    assert_eq!(roll.natural, Decimal::from_int(face).unwrap());
    // The roll's tags include its terms'.
    assert_eq!(roll.tags, ["damage", "strong", "piercing"]);
    let steps: Vec<&str> = roll.steps.iter().map(|s| s.detail.as_str()).collect();
    assert_eq!(
        steps,
        [
            format!("weapon 1d8 [piercing]: {face}").as_str(),
            "ability -1 [piercing]",
            "2 [piercing]",
        ]
    );
}

#[test]
fn a_status_modifier_adds_a_part_of_its_own_tags_and_source() {
    let mut game = game();
    act(&mut game, "mark");
    act(&mut game, "stab");
    let roll = last_roll(&game);
    sums(&roll);
    let force = roll.parts.last().unwrap();
    assert_eq!(force.tags, ["force"]);
    assert_eq!(force.dice, "1d4");
    assert!(seen(&game).contains(&format!("{} force marked by Marked", force.total)));
    // Its die belongs to its part.
    assert_eq!(roll.dice.last().unwrap().part, roll.parts.len() - 1);
}

#[test]
fn a_roll_of_numbers_throws_no_dice_and_a_rule_finds_it_by_its_terms_tag() {
    let mut game = game();
    assert!(matches!(act(&mut game, "torch"), Outcome::Accepted { .. }));
    let roll = last_roll(&game);
    sums(&roll);
    // The flame's 3, as a tag named from text, then the burn's 1d6 of fire
    // by the rule, which found the roll by the flame's tag.
    let burn = &roll.parts[1];
    assert_eq!(roll.dice.len(), 1, "only the burn's die");
    assert_eq!(
        seen(&game),
        format!(
            "{} (): 3 fire flame, {} fire burn by Hero; fire",
            3 + burn.total.to_string().parse::<i64>().unwrap(),
            burn.total
        )
    );
}

#[test]
fn a_tag_named_from_text_must_be_declared() {
    let mut game = game();
    let Outcome::Rejected { reason } = act(&mut game, "frost") else {
        panic!("an undeclared tag was taken");
    };
    assert!(
        reason.contains("there is no roll tag called `ice`"),
        "{reason}"
    );
}

#[test]
fn a_replaced_roll_gives_its_number_to_the_first_term_with_dice() {
    let mut game = game();
    act(&mut game, "fixed");
    let roll = last_roll(&game);
    sums(&roll);
    assert_eq!(seen(&game), "6: 5  a, 0  b, 1  c");
}

#[test]
fn a_roll_with_dice_has_one_part() {
    let mut game = game();
    act(&mut game, "plain");
    let roll = last_roll(&game);
    assert_eq!(seen(&game), format!("{}  dice", roll.total));
}
