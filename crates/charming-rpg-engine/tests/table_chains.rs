//! A random table's row which rolls another table, and a d66 (see Random
//! tables in docs/dsl/tables.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::Viewer;
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::Value;

mod support;
use support::{accepted, act, id, read, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}

# Two d6, the first the tens
die "d66" {
  faces = [11, 12, 13, 14, 15, 16, 21, 22, 23, 24, 25, 26, 31, 32, 33, 34, 35, 36, 41, 42, 43, 44, 45, 46, 51, 52, 53, 54, 55, 56, 61, 62, 63, 64, 65, 66]
}

entity_type "place" {}
entity_type "hero" {
  attribute "FOUND" {
    type    = string
    default = ""
  }
  attribute "PIPS" {
    type    = number
    default = 0
  }
  attribute "SEED" {
    type    = string
    default = ""
  }
}

table "treasure" {
  dice  = "1d6"
  key   = "ROLL"
  label = "Treasure"
  said  = "${row.WHAT}"
  rolls = "THEN"
  rows = [
    { ROLL = "1-2", WHAT = "Nothing", THEN = "" },
    { ROLL = "3-4", WHAT = "A trinket", THEN = "trinkets" },
    { ROLL = "5-6", WHAT = "A box of pips", THEN = "box_pips" },
  ]
  column "ROLL" {
    type = range
  }
  column "WHAT" {
    type = string
  }
  column "THEN" {
    type    = string
    default = ""
  }
}

table "trinkets" {
  dice = "1d4"
  key  = "ROLL"
  said = "${row.NAME}"
  rows = [
    { ROLL = "1-2", NAME = "Bat wing" },
    { ROLL = "3-4", NAME = "Bent key" },
  ]
  column "ROLL" {
    type = range
  }
  column "NAME" {
    type = string
  }
}

# d6 x 100 pips: a table of each, as a row cannot say dice
table "box_pips" {
  dice = "1d6"
  key  = "ROLL"
  said = "${row.PIPS} pips"
  rows = [
    { ROLL = "1", PIPS = 100 },
    { ROLL = "2", PIPS = 200 },
    { ROLL = "3", PIPS = 300 },
    { ROLL = "4", PIPS = 400 },
    { ROLL = "5", PIPS = 500 },
    { ROLL = "6", PIPS = 600 },
  ]
  column "ROLL" {
    type = range
  }
  column "PIPS" {
    type = number
  }
}

table "seeds" {
  dice  = "1d[d66]"
  key   = "ROLL"
  label = "Adventure seeds"
  said  = "seed ${row.key}"
  rows = [
    { ROLL = "11-26", SEED = "Low" },
    { ROLL = "31-46", SEED = "Mid" },
    { ROLL = "51-66", SEED = "High" },
  ]
  column "ROLL" {
    type = range
  }
  column "SEED" {
    type = string
  }
}

action "search" {
  label = "Search"
  actor = hero

  roll "found" {
    table = table.treasure
  }

  effect "set" {
    attribute = self.FOUND
    value     = roll.found.then == null ? roll.found.row.WHAT : roll.found.then.said
  }
  effect "set" {
    attribute = self.PIPS
    value     = roll.found.then == null || roll.found.then.table != "box_pips" ? 0 : roll.found.then.row.PIPS
  }
}

action "dream" {
  label = "Dream"
  actor = hero

  roll "seed" {
    table = table.seeds
  }

  effect "set" {
    attribute = self.SEED
    value     = roll.seed.row.SEED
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

fn rolls(
    game: &charming_rpg_engine::Game<charming_rpg_engine::storage::MemoryStorage>,
) -> Vec<(
    u64,
    Option<u64>,
    String,
    charming_rpg_engine::timeline::RollRecord,
)> {
    game.timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Roll { name, record, .. } => {
                Some((e.id, e.cause, name.clone(), (**record).clone()))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_row_rolls_another_table_as_a_roll_of_its_own_linked_to_the_first() {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 1..60 {
        let mut game = world(GAME, seed);
        accepted(act(&mut game, "search"));
        let all = rolls(&game);
        let (first_id, _, _, first) = &all[0];
        let table = first.table.as_ref().unwrap();
        assert_eq!(table.table, "treasure");
        let found = read(&game, "ann", "FOUND");
        match table.key.as_str() {
            "1-2" => {
                assert_eq!(all.len(), 1, "no second roll");
                assert!(table.then.is_none());
                assert_eq!(found, Value::String("Nothing".into()));
                seen.insert("nothing");
            }
            key => {
                assert_eq!(all.len(), 2, "{key}");
                let (_, cause, name, second) = &all[1];
                // Its own roll, caused by the first
                assert_eq!(*cause, Some(*first_id));
                let then = table.then.as_ref().unwrap();
                assert_eq!(name, &then.table);
                assert_eq!(second.table.as_ref().unwrap().said, then.said);
                assert_eq!(then.total, Some(second.total));
                assert_eq!(found, Value::String(then.said.clone()));
                if key == "5-6" {
                    assert_eq!(then.table, "box_pips");
                    let pips = second.total.to_int().unwrap() * 100;
                    assert_eq!(read(&game, "ann", "PIPS"), Value::whole(pips));
                    seen.insert("pips");
                } else {
                    assert_eq!(then.table, "trinkets");
                    seen.insert("trinket");
                }
                // The Timeline says it, and the Log
                let entry = game
                    .timeline()
                    .unwrap()
                    .iter()
                    .find(|e| e.id == all[1].0)
                    .unwrap()
                    .clone();
                assert!(game.entry_text(&entry, false).contains(&then.said));
            }
        }
    }
    assert_eq!(seen.len(), 3, "{seen:?}");
}

#[test]
fn the_gm_rolling_a_table_is_told_each_row_it_chose() {
    for seed in 1..60 {
        let mut game = world(GAME, seed);
        let outcome = game.roll_table("treasure", false).unwrap();
        let charming_rpg_engine::Outcome::Accepted { tick } = outcome else {
            panic!("{outcome:?}");
        };
        let roll = game.table_rolled(tick).unwrap().unwrap();
        let first = roll.table.unwrap();
        assert_eq!(first.table, "treasure", "the first roll, not the second");
        if let Some(then) = &first.then {
            let ann = id(&game, "ann");
            let log = game.event_log_after_for(0, Viewer::player(Some(ann)));
            assert!(
                log.iter().any(|l| l.contains(&format!(
                    "Then on {}: {}.",
                    game.table_label(&then.table),
                    then.total.unwrap()
                ))),
                "{log:?}"
            );
            return;
        }
    }
    panic!("no seed rolled on another table");
}

#[test]
fn a_d66_chooses_a_row_by_its_two_digits() {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 1..40 {
        let mut game = world(GAME, seed);
        accepted(act(&mut game, "dream"));
        let (_, _, _, roll) = rolls(&game).remove(0);
        let total = roll.total.to_int().unwrap();
        assert!(
            (1..=6).contains(&(total / 10)) && (1..=6).contains(&(total % 10)),
            "{total}"
        );
        let want = match total / 10 {
            1..=2 => "Low",
            3..=4 => "Mid",
            _ => "High",
        };
        assert_eq!(read(&game, "ann", "SEED"), Value::String(want.into()));
        let key = match want {
            "Low" => "11-26",
            "Mid" => "31-46",
            _ => "51-66",
        };
        assert_eq!(roll.table.unwrap().key, key);
        seen.insert(want);
    }
    assert_eq!(seen.len(), 3, "{seen:?}");
}
