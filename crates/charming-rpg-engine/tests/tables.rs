//! Tables in play: rows looked up by key or by range, and definitions made
//! from rows (see Tables in docs/dsl/tables.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::Outcome;
use charming_rpg_engine::world::Value;

mod support;
use support::{act, read, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "STR" {
    type    = number
    default = 1
  }
  attribute "SIZE" {
    type    = string
    default = "small"
  }
  attribute "SEEN" {
    type    = number
    default = 0
  }
  derived "DAMAGE" {
    value = lookup(table.damage, self.STR).DICE
  }
  derived "PRICE" {
    value = table.sizes[self.SIZE].PRICE
  }
  derived "ODD_PRICE" {
    value = try(table.sizes["${self.SIZE}s"].PRICE, 0)
  }
}
entity_type "item" {
  attribute "BONK" {
    type    = number
    default = 0
  }
}
entity_type "place" {}
table "damage" {
  key = "STR"
  rows = [
    { STR = "1-3", DICE = "1d4" },
    { STR = "4-5", DICE = "1d6" },
    { STR = "6+", DICE = "1d8" },
  ]
  column "STR" {
    type = range
  }
  column "DICE" {
    type = string
  }
}
table "sizes" {
  key = "SIZE"
  rows = [
    { SIZE = "small", PRICE = 5 },
    { SIZE = "big", PRICE = 12 },
  ]
  column "SIZE" {
    type = string
  }
  column "PRICE" {
    type = number
  }
}
table "items" {
  key = "id"
  rows = [
    { id = "stone", name = "Stone", description = "Bonk ${self.BONK}.", BONK = 1 },
    { id = "bone", name = "Bone", description = "Bonk ${self.BONK}!", BONK = 3 },
  ]
  column "id" {
    type = string
  }
  column "name" {
    type = string
  }
  column "description" {
    type     = string
    template = true
  }
  column "BONK" {
    type = number
  }
}
definition "item" {
  for_each   = table.items
  type       = item
  attributes = row
}
action "grow" {
  label = "Grow"
  actor = being
  effect "change" {
    attribute = self.STR
    by        = 3
  }
  effect "set" {
    attribute = self.SIZE
    value     = "big"
  }
  effect "set" {
    attribute = self.SEEN
    value     = length(table.items)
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
}
entity "rock" {
  definition = stone
  location   = home
}
"#;

#[test]
fn rows_are_looked_up_by_key_and_by_range() {
    let mut game = world(GAME, 1);
    assert_eq!(read(&game, "hero", "DAMAGE"), Value::String("1d4".into()));
    assert_eq!(read(&game, "hero", "PRICE"), Value::whole(5));
    assert_eq!(read(&game, "hero", "ODD_PRICE"), Value::whole(0));
    let outcome = act(&mut game, "grow");
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(read(&game, "hero", "DAMAGE"), Value::String("1d6".into()));
    assert_eq!(read(&game, "hero", "PRICE"), Value::whole(12));
    // `table.items` is every row.
    assert_eq!(read(&game, "hero", "SEEN"), Value::whole(2));
}

#[test]
fn a_definition_made_from_a_row_works_out_its_template() {
    let game = world(GAME, 1);
    assert_eq!(read(&game, "rock", "BONK"), Value::whole(1));
    assert_eq!(read(&game, "rock", "name"), Value::String("Stone".into()));
    assert_eq!(
        read(&game, "rock", "description"),
        Value::String("Bonk 1.".into())
    );
}
