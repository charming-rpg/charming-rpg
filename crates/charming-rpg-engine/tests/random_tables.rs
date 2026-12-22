//! Random tables: a roll on one chooses its row by its total, which content
//! reads and the Timeline records, and the GM rolls on any with a label, in
//! the open or secretly (see Random tables in docs/dsl/tables.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{EntryKind, RollRecord};
use charming_rpg_engine::world::Value;
use charming_rpg_engine::{Game, Viewer};

mod support;
use support::{accepted, act, id, read, rejected, world};

const GAME: &str = r#"
system "s" {
  name      = "S"
  version   = "1"
  log_rolls = [gem]
}
roll_tag "gem" {}
entity_type "place" {}
entity_type "hero" {
  attribute "RESISTS" {
    type    = string
    default = ""
  }
  attribute "LUCK" {
    type    = number
    default = 0
  }
}
table "resistance" {
  dice  = "1d10"
  key   = "ROLL"
  label = "Damage type for Resistance"
  said  = "${row.TYPE} (${row.GEMSTONE})"
  rows = [
    { ROLL = "1-4", TYPE = "Acid", GEMSTONE = "Pearl" },
    { ROLL = "5-9", TYPE = "Cold", GEMSTONE = "Tourmaline" },
    { ROLL = "10", TYPE = "Fire", GEMSTONE = "Garnet" },
  ]
  column "ROLL" {
    type = range
  }
  column "TYPE" {
    type = string
  }
  column "GEMSTONE" {
    type = string
  }
}
# The content's alone: no label, so not offered to the GM
table "moods" {
  dice = "1d4"
  key  = "ROLL"
  rows = [
    { ROLL = "1-2", MOOD = "Grumpy" },
    { ROLL = "3-4", MOOD = "Cheery" },
  ]
  column "ROLL" {
    type = range
  }
  column "MOOD" {
    type = string
  }
}
# Luck is added to a roll tagged gem
roll_modifier "lucky" {
  applies_to = hero
  rolls      = [gem]
  add        = self.LUCK
}
action "resist" {
  label = "Resist"
  actor = hero

  roll "type" {
    table = table.resistance
    tags  = [gem]
  }

  message = "${self.name} resists ${roll.type.row.TYPE}, from ${roll.type.row.key}."

  effect "set" {
    attribute = self.RESISTS
    value     = roll.type.row.TYPE
  }
}
action "lucky" {
  label = "Get lucky"
  actor = hero

  effect "set" {
    attribute = self.LUCK
    value     = 20
  }
}
entity "hall" {
  type = place
}
entity "ann" {
  type     = hero
  location = hall
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = ann
  gm     = "manual"
}
"#;

fn last_roll(game: &Game<MemoryStorage>) -> RollRecord {
    game.timeline()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            EntryKind::Roll { record, .. } => Some((**record).clone()),
            _ => None,
        })
        .unwrap()
}

/// The row a total of 1d10 chooses on the resistance table.
fn type_of(total: Decimal) -> &'static str {
    match total.to_int().unwrap() {
        1..=4 => "Acid",
        5..=9 => "Cold",
        _ => "Fire",
    }
}

#[test]
fn a_roll_on_a_table_chooses_its_row_by_the_total() {
    // Several seeds, so each row is chosen at least once
    let mut seen = std::collections::BTreeSet::new();
    for seed in 1..40 {
        let mut game = world(GAME, seed);
        accepted(act(&mut game, "resist"));
        let roll = last_roll(&game);
        let table = roll.table.as_ref().unwrap();
        let ty = type_of(roll.total);
        assert_eq!(table.table, "resistance");
        assert_eq!(read(&game, "ann", "RESISTS"), Value::String(ty.into()));
        let Value::Object(row) = &table.row else {
            panic!("{:?}", table.row);
        };
        assert_eq!(row["TYPE"], Value::String(ty.into()));
        assert!(table.said.starts_with(&format!("{ty} (")), "{}", table.said);
        let log = game.event_log_after_for(0, Viewer::gm(None));
        assert!(
            log.iter()
                .any(|l| l.contains(&format!("resists {ty}, from {}.", table.key))),
            "{log:?}"
        );
        // The Log says the roll, the table and the row it chose
        assert!(
            log.iter().any(|l| l.starts_with(&format!(
                "ann rolls 1d10 on Damage type for Resistance: {}: {}",
                table.said, roll.total
            ))),
            "{log:?}"
        );
        seen.insert(ty);
    }
    assert_eq!(seen.len(), 3, "{seen:?}");
}

#[test]
fn a_total_above_the_rows_takes_the_highest() {
    let mut game = world(GAME, 3);
    accepted(act(&mut game, "lucky"));
    accepted(act(&mut game, "resist"));
    let roll = last_roll(&game);
    assert!(roll.total > Decimal::from_int(20).unwrap(), "{roll:?}");
    assert_eq!(roll.table.unwrap().key, "10");
    assert_eq!(read(&game, "ann", "RESISTS"), Value::String("Fire".into()));
}

#[test]
fn explain_says_the_row_a_roll_chose() {
    let mut game = world(GAME, 5);
    accepted(act(&mut game, "resist"));
    let timeline = game.timeline().unwrap().into_owned();
    let entry = timeline
        .iter()
        .rev()
        .find(|e| matches!(e.kind, EntryKind::Roll { .. }))
        .unwrap();
    let roll = last_roll(&game);
    let text = game.entry_text(entry, false);
    assert!(
        text.contains(&format!(
            "on Damage type for Resistance: {}",
            roll.table.unwrap().said
        )),
        "{text}"
    );
}

#[test]
fn the_gm_rolls_on_a_labelled_table() {
    let mut game = world(GAME, 7);
    let tables = game.random_tables();
    assert_eq!(tables.len(), 1, "{tables:?}");
    assert_eq!(tables[0].name, "resistance");
    assert_eq!(tables[0].label, "Damage type for Resistance");
    assert_eq!(tables[0].dice, "1d10");
    // Only a labelled random table is the GM's to roll
    let reason = rejected(game.roll_table("moods", false).unwrap());
    assert!(reason.contains("no random table `moods`"), "{reason}");
    let before = game.world().clone();
    let outcome = game.roll_table("resistance", false).unwrap();
    let charming_rpg_engine::Outcome::Accepted { tick } = outcome else {
        panic!("{outcome:?}");
    };
    let roll = game.table_rolled(tick).unwrap().unwrap();
    let ty = type_of(roll.total);
    let said = roll.table.as_ref().unwrap().said.clone();
    assert!(said.starts_with(ty), "{said}");
    // Nothing but the Timeline changes: no one's values, nor time
    assert_eq!(game.world().entities, before.entities);
    let line = format!(
        "The GM rolls on Damage type for Resistance: {}. {said}.",
        roll.total
    );
    let ann = id(&game, "ann");
    for viewer in [Viewer::gm(None), Viewer::player(Some(ann))] {
        let log = game.event_log_after_for(0, viewer);
        assert!(log.contains(&line), "{log:?}");
    }
}

#[test]
fn a_secret_roll_on_a_table_is_the_gms_alone() {
    let mut game = world(GAME, 7);
    accepted(game.roll_table("resistance", true).unwrap());
    let ann = id(&game, "ann");
    let gm = game.event_log_after_for(0, Viewer::gm(None));
    assert!(
        gm.iter()
            .any(|l| l.starts_with("The GM rolls on Damage type")),
        "{gm:?}"
    );
    let anns = game.event_log_after_for(0, Viewer::player(Some(ann)));
    assert!(!anns.iter().any(|l| l.contains("Damage type")), "{anns:?}");
}

#[test]
fn no_table_is_rolled_once_the_scenario_has_ended() {
    let mut game = world(GAME, 7);
    accepted(game.end_scenario(None).unwrap());
    let reason = rejected(game.roll_table("resistance", false).unwrap());
    assert_eq!(reason, "The scenario has ended.");
}

/// A roll on a table in the open is a roll as any other, which a reaction
/// hears; a secret one offers nobody a reaction, as being asked would say
/// it happened.
#[test]
fn a_reaction_hears_an_open_roll_on_a_table_and_not_a_secret_one() {
    let jinx = GAME.replace(
        "entity \"hall\" {",
        "reaction \"jinx\" {\n  actor = hero\n  on    = engine.roll_made\n\n  label   = \"Jinx the roll of ${trigger.roll.total}?\"\n  message = \"${self.name} jinxes it.\"\n}\nentity \"hall\" {",
    );
    let mut game = world(&jinx, 7);
    accepted(game.roll_table("resistance", true).unwrap());
    let outcome = game.roll_table("resistance", false).unwrap();
    assert!(
        matches!(outcome, charming_rpg_engine::Outcome::Waiting { .. }),
        "{outcome:?}"
    );
    let reason = rejected(game.roll_table("resistance", false).unwrap());
    assert!(reason.contains("Jinx the roll of "), "{reason}");
}
