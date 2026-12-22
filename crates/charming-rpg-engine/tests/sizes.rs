//! Sizes, overfilling and slots filled together (see Sizes and Filling
//! several slots in docs/dsl/containers.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::{Edit, EntityId, Value};
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{accepted, act, id, read, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "thing" {
  attribute "SLOTS" {
    type    = number
    default = 1
  }
  attribute "TWO_HANDED" {
    type    = bool
    default = false
  }
}
entity_type "porter" {
  container "pack" {
    label     = "Pack"
    holds     = thing
    capacity  = 4
    size      = each.SLOTS
    overfill  = true
  }
  container "box" {
    holds    = thing
    capacity = 3
    size     = each.SLOTS
  }
  container "deck" {
    holds   = thing
    ordered = true
  }
  container "bag" {
    holds    = thing
    capacity = 2
  }
  slot "main_paw" {
    label = "Main paw"
    holds = thing
    spans = each.TWO_HANDED ? ["off_paw"] : []
  }
  slot "off_paw" {
    label = "Off paw"
    holds = thing
  }
  derived "LOAD" {
    value = used(self, "pack")
  }
  derived "ENCUMBERED" {
    value = over(self, "pack")
  }
}
entity_type "room" {
}
action "wield_axe" {
  label = "Wield the axe"
  actor = porter
  effect "move" {
    entity = entity.axe
    to     = self.main_paw
  }
}
action "raise_shield" {
  label = "Raise the shield"
  actor = porter
  effect "move" {
    entity = entity.shield
    to     = self.off_paw
  }
}
action "draw_to_box" {
  label = "Draw"
  actor = porter
  effect "draw" {
    from  = self.deck
    to    = self.box
    count = 3
  }
}
action "pack_the_chest" {
  label = "Pack the chest"
  actor = porter
  effect "move" {
    entity = entity.chest
    to     = self.pack
  }
}
entity "hall" {
  type = room
  name = "Hall"
}
entity "pip" {
  type     = porter
  name     = "Pip"
  location = hall
}
entity "axe" {
  type       = thing
  name       = "Axe"
  location   = hall
  TWO_HANDED = true
}
entity "shield" {
  type     = thing
  name     = "Shield"
  location = hall
}
entity "chest" {
  type     = thing
  name     = "Chest"
  location = hall
  SLOTS    = 3
}
entity "coin" {
  type     = thing
  name     = "Coin"
  location = hall
}
entity "ingot" {
  type     = thing
  name     = "Ingot"
  location = hall
  SLOTS    = 2
}
entity "rope" {
  type     = thing
  name     = "Rope"
  location = hall
  SLOTS    = 2
}
scenario "porters" {
  name   = "Porters"
  system = s
  player = pip
}
"#;

/// Why an action or an edit was not done.
fn refused(outcome: Outcome) -> String {
    match outcome {
        Outcome::Rejected { reason } | Outcome::Halted { reason } => reason,
        other => panic!("{other:?}"),
    }
}

fn game() -> Game<MemoryStorage> {
    world(GAME, 1)
}

fn put(game: &mut Game<MemoryStorage>, item: &str, holder: &str) -> Outcome {
    let (entity, to) = (id(game, item), id(game, "pip"));
    let holder = Some(holder.to_string());
    game.edit(Edit::Move { entity, to, holder }, None).unwrap()
}

fn number(game: &Game<MemoryStorage>, attribute: &str) -> i64 {
    match read(game, "pip", attribute) {
        Value::Number(n) => n.to_int().unwrap(),
        other => panic!("{other:?}"),
    }
}

fn encumbered(game: &Game<MemoryStorage>) -> bool {
    read(game, "pip", "ENCUMBERED") == Value::Bool(true)
}

#[test]
fn a_container_counts_what_it_holds_by_size() {
    let mut game = game();
    accepted(put(&mut game, "ingot", "box"));
    // 2 held, and the chest takes 3
    let why = refused(put(&mut game, "chest", "box"));
    assert!(why.contains("holds at most 3"), "{why}");
    assert!(why.contains("it holds 2"), "{why}");
    assert!(why.contains("Chest takes 3"), "{why}");
    accepted(put(&mut game, "coin", "box"));
    // Full, by size, though only 2 things are in it
    let why = refused(put(&mut game, "rope", "box"));
    assert!(why.contains("holds at most 3"), "{why}");
    // A container with no `size` counts each thing as 1
    accepted(put(&mut game, "chest", "bag"));
    accepted(put(&mut game, "rope", "bag"));
    let why = refused(put(&mut game, "coin", "bag"));
    assert!(why.ends_with("holds at most 2, and is full"), "{why}");
}

#[test]
fn a_container_which_may_be_overfilled_is_over_and_not_refused() {
    let mut game = game();
    assert!(!encumbered(&game));
    accepted(put(&mut game, "chest", "pack"));
    assert_eq!(number(&game, "LOAD"), 3);
    assert!(!encumbered(&game));
    accepted(put(&mut game, "rope", "pack"));
    assert_eq!(number(&game, "LOAD"), 5);
    assert!(encumbered(&game), "5 of 4 is over");
    // Moving something out, or changing its size, recalculates it
    accepted(put(&mut game, "rope", "box"));
    assert!(!encumbered(&game));
    let chest = id(&game, "chest");
    let grow = Edit::Set {
        entity: chest,
        attribute: "SLOTS".into(),
        value: Value::whole(5),
    };
    accepted(game.edit(grow, None).unwrap());
    assert_eq!(number(&game, "LOAD"), 5);
    assert!(encumbered(&game), "a bigger chest is over");
}

#[test]
fn the_functions_read_how_full_a_container_is() {
    let mut game = game();
    accepted(put(&mut game, "chest", "pack"));
    accepted(put(&mut game, "ingot", "pack"));
    assert_eq!(number(&game, "LOAD"), 5);
}

#[test]
fn a_two_handed_item_fills_both_paws_and_leaves_with_both() {
    let mut game = game();
    let (axe, pip) = (id(&game, "axe"), id(&game, "pip"));
    accepted(act(&mut game, "wield_axe"));
    // One location, read in both slots
    let at = game.world().entity(axe).unwrap().location.clone().unwrap();
    assert_eq!((at.parent(), at.holder()), (pip, Some("main_paw")));
    assert_eq!(game.attribute(pip, "main_paw").unwrap(), Value::Entity(axe));
    assert_eq!(game.attribute(pip, "off_paw").unwrap(), Value::Entity(axe));
    // The off paw is taken, and the Timeline says by whom
    let why = refused(act(&mut game, "raise_shield"));
    assert!(why.contains("`off_paw` is filled by Axe"), "{why}");
    assert!(why.contains("in `main_paw`"), "{why}");
    let timeline = game.timeline().unwrap();
    assert!(
        timeline.iter().any(|e| {
            matches!(e.kind, EntryKind::Halted { .. })
                && format!("{:?}", e.kind).contains("filled by Axe")
        }),
        "the refusal is on the Timeline"
    );
    // The GM's drag is refused the same
    let why = refused(put(&mut game, "shield", "off_paw"));
    assert!(why.contains("filled by Axe"), "{why}");
    // Putting it away frees both
    accepted(put(&mut game, "axe", "pack"));
    assert_eq!(game.attribute(pip, "off_paw").unwrap(), Value::Null);
    accepted(act(&mut game, "raise_shield"));
}

#[test]
fn a_two_handed_item_is_refused_while_the_other_slot_holds_something() {
    let mut game = game();
    accepted(act(&mut game, "raise_shield"));
    let why = refused(act(&mut game, "wield_axe"));
    assert!(
        why.contains("fills `off_paw` as well as `main_paw`")
            && why.contains("already holds Shield"),
        "{why}"
    );
    // An item which fills one slot only goes in beside it
    accepted(put(&mut game, "coin", "main_paw"));
}

#[test]
fn moving_a_filling_item_to_its_other_slot_does_not_refuse_itself() {
    let mut game = game();
    accepted(act(&mut game, "wield_axe"));
    accepted(put(&mut game, "axe", "main_paw"));
    let pip = id(&game, "pip");
    let axe: EntityId = id(&game, "axe");
    assert_eq!(game.attribute(pip, "off_paw").unwrap(), Value::Entity(axe));
}

#[test]
fn what_starts_in_a_slot_fills_the_others_too() {
    let text = GAME.replace(
        "entity \"axe\" {\n  type       = thing\n  name       = \"Axe\"\n  location   = hall",
        "entity \"axe\" {\n  type       = thing\n  name       = \"Axe\"\n  location   = pip\n  holder     = \"main_paw\"",
    );
    let mut game = world(&text, 1);
    let (axe, pip) = (id(&game, "axe"), id(&game, "pip"));
    assert_eq!(game.attribute(pip, "off_paw").unwrap(), Value::Entity(axe));
    let why = refused(act(&mut game, "raise_shield"));
    assert!(why.contains("filled by Axe"), "{why}");
}

#[test]
fn a_draw_stops_when_the_next_card_would_not_fit() {
    let stacked = |key: &str, size: u8| {
        format!(
            "entity \"{key}\" {{\n  type = thing\n  location = pip\n  holder = \"deck\"\n  SLOTS = {size}\n}}\n"
        )
    };
    let text = format!(
        "{GAME}{}{}{}",
        stacked("d1", 2),
        stacked("d2", 2),
        stacked("d3", 1)
    );
    let mut game = world(&text, 1);
    accepted(act(&mut game, "draw_to_box"));
    // The box holds 3: the first takes 2, and the second would take 2 more
    let pip = id(&game, "pip");
    let Value::List(boxed) = game.attribute(pip, "box").unwrap() else {
        panic!("not a list")
    };
    assert_eq!(boxed, vec![Value::Entity(id(&game, "d1"))]);
}

const HANDS: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "weapon" {
}
entity_type "buckler" {
}
entity_type "knight" {
  slot "hand" {
    holds = weapon
  }
  slot "arm" {
    holds = buckler
    spans = ["hand"]
  }
}
entity_type "room" {
}
entity "hall" {
  type = room
  name = "Hall"
}
entity "pip" {
  type     = knight
  name     = "Pip"
  location = hall
}
entity "sword" {
  type     = weapon
  name     = "Sword"
  location = hall
}
entity "round" {
  type     = buckler
  name     = "Round"
  location = hall
}
scenario "knights" {
  name   = "Knights"
  system = s
  player = pip
}
"#;

/// Only the slot a thing is put in must hold its type: a slot it fills as
/// well is only taken. A buckler on the arm fills the hand, which holds
/// weapons, but a buckler put in the hand itself is refused by `holds`.
#[test]
fn a_slot_a_thing_only_fills_need_not_hold_its_type() {
    let mut game = world(HANDS, 1);
    let (pip, round) = (id(&game, "pip"), id(&game, "round"));
    let into = |entity, holder: &str| Edit::Move {
        entity,
        to: pip,
        holder: Some(holder.into()),
    };
    let why = refused(game.edit(into(round, "hand"), None).unwrap());
    assert!(why.contains("holds weapon entities"), "{why}");
    accepted(game.edit(into(round, "arm"), None).unwrap());
    assert_eq!(game.attribute(pip, "hand").unwrap(), Value::Entity(round));
    let sword = id(&game, "sword");
    let why = refused(game.edit(into(sword, "hand"), None).unwrap());
    assert!(why.contains("filled by Round"), "{why}");
}
