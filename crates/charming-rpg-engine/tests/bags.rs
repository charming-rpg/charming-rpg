//! Items inside items go back to a library with the item, and come into
//! another world still inside it (see Leaving a world in docs/engine/statuses.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::Game;
use charming_rpg_engine::draft::HeldItem;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::world::{EntityId, Location, Value};

mod support;
use support::{id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "item" {
  attribute "USES" {
    type    = number
    default = 0
  }
}
entity_type "bag" {
  extends = item
  container "inside" {
    holds = item
  }
}
entity_type "being" {
  container "pack" {
    holds = item
  }
}
definition "rope" {
  type = item
  name = "Rope"
}
definition "torch" {
  type = item
  name = "Torch"
}
definition "coin" {
  type = item
  name = "Coin"
}
definition "pouch" {
  type = bag
  name = "Pouch"
}
definition "backpack" {
  type = bag
  name = "Backpack"
}
definition "satchel" {
  type = bag
  name = "Satchel"
  holds {
    inside = rope
  }
}
scenario "t" {
  name   = "T"
  system = s
  player = hero
}
entity "cave" {
  type = place
  name = "Cave"
}
entity "hero" {
  type     = being
  name     = "Hero"
  location = cave
}
entity "backpack" {
  definition = backpack
  location   = hero
  holder     = "pack"
}
entity "rope" {
  definition = rope
  location   = backpack
  holder     = "inside"
}
entity "torch" {
  definition = torch
  location   = backpack
  holder     = "inside"
  USES       = 3
}
entity "pouch" {
  definition = pouch
  location   = backpack
  holder     = "inside"
}
entity "coin" {
  definition = coin
  location   = pouch
  holder     = "inside"
}
entity "satchel" {
  definition = satchel
  location   = hero
  holder     = "pack"
}
"#;

/// A world with nobody's things in it: the hero's own are in `GAME`, so the
/// next world is made as it is, and its hero's pack emptied by the seat.
fn next_world() -> Game<MemoryStorage> {
    world(GAME, 2)
}

/// What an entity holds, by definition, in a container, with what it holds.
fn inside(game: &Game<MemoryStorage>, parent: EntityId, holder: &str) -> Vec<String> {
    game.world()
        .entities
        .iter()
        .filter(|e| {
            matches!(&e.location, Some(Location::Held { parent: p, holder: Some(h) }) if *p == parent && h == holder)
        })
        .map(|e| game.name(e.id))
        .collect()
}

fn of<'a>(items: &'a [HeldItem], definition: &str) -> &'a HeldItem {
    items.iter().find(|i| i.definition == definition).unwrap()
}

#[test]
fn what_is_in_a_bag_goes_back_with_it_and_comes_in_still_inside() {
    let game = world(GAME, 1);
    let hero = id(&game, "hero");
    let back = game.returned_character(hero);
    assert_eq!(back.left_behind, Vec::<String>::new());

    let pack = of(&back.items, "backpack");
    let kept = &pack.inside;
    let names: Vec<&str> = kept.iter().map(|i| i.definition.as_str()).collect();
    assert_eq!(names, ["rope", "torch", "pouch"]);
    assert!(kept.iter().all(|i| i.holder == "inside"));
    // Its own values, and what is in what is inside it
    assert_eq!(
        of(kept, "torch").values,
        BTreeMap::from([("USES".to_string(), Value::whole(3))])
    );
    let coins = &of(kept, "pouch").inside;
    assert_eq!(coins.len(), 1);
    assert_eq!(coins[0].definition, "coin");
    assert!(of(kept, "rope").inside.is_empty());

    // As a library keeps it, into another world's seat
    let stored: Vec<HeldItem> =
        serde_json::from_str(&serde_json::to_string(&back.items).unwrap()).unwrap();
    let mut game = next_world();
    let hero = id(&game, "hero");
    let fit = game.fit_character(hero, &BTreeMap::new(), &stored);
    assert_eq!(fit.left_out, Vec::<String>::new());
    game.seat_character(hero, "Grok", &BTreeMap::new(), &stored, None, &[])
        .unwrap();

    let packs: Vec<EntityId> = game
        .world()
        .held(hero, "pack")
        .filter(|e| e.definition.as_deref() == Some("backpack"))
        .map(|e| e.id)
        .collect();
    assert_eq!(packs.len(), 1, "one backpack, made again");
    assert_eq!(
        inside(&game, packs[0], "inside"),
        ["Rope", "Torch", "Pouch"]
    );
    let find = |parent, name: &str| {
        game.world()
            .held(parent, "inside")
            .find(|e| e.definition.as_deref() == Some(name))
            .unwrap()
    };
    assert_eq!(find(packs[0], "torch").stored["USES"], Value::whole(3));
    let pouch = find(packs[0], "pouch").id;
    assert_eq!(inside(&game, pouch, "inside"), ["Coin"]);
}

#[test]
fn a_thing_of_the_worlds_own_in_a_bag_is_left_behind_in_words() {
    let mut game = world(GAME, 1);
    let hero = id(&game, "hero");
    let pack = id(&game, "backpack");
    let made = charming_rpg_engine::world::Edit::Create {
        description: None,
        key: Some("tooth".into()),
        name: "Lucky tooth".into(),
        entity_type: Some("item".into()),
        definition: None,
        location: Some(pack),
        holder: Some("inside".into()),
        values: BTreeMap::new(),
    };
    game.edit(made, None).unwrap();

    let back = game.returned_character(hero);
    assert_eq!(back.left_behind, ["Lucky tooth, in Backpack"]);
    let kept = &of(&back.items, "backpack").inside;
    assert_eq!(kept.len(), 3, "the rest goes");
}

#[test]
fn what_a_seat_cannot_hold_inside_a_bag_is_said_and_goes_with_it() {
    let game = world(GAME, 1);
    let hero = id(&game, "hero");
    let back = game.returned_character(hero);
    let game = next_world();
    let hero = id(&game, "hero");

    // Nowhere in the bag to hold the rope: it is said, the rest comes in
    let mut odd = back.items.clone();
    let pack = odd.iter_mut().find(|i| i.definition == "backpack").unwrap();
    pack.inside[0].holder = "nowhere".into();
    let fit = game.fit_character(hero, &BTreeMap::new(), &odd);
    assert_eq!(
        fit.left_out,
        ["rope needs a `nowhere`, which this seat has not, in backpack"]
    );
    let kept = &of(&fit.items, "backpack").inside;
    assert_eq!(kept.len(), 2);

    // A bag left out takes what was in it
    let mut odd = back.items;
    odd.iter_mut()
        .find(|i| i.definition == "backpack")
        .unwrap()
        .holder = "nowhere".into();
    let fit = game.fit_character(hero, &BTreeMap::new(), &odd);
    assert!(
        fit.left_out
            .contains(&"rope was in backpack, which is left out".to_string()),
        "{:?}",
        fit.left_out
    );
    assert!(
        fit.left_out
            .contains(&"coin was in pouch, which is left out".to_string()),
        "{:?}",
        fit.left_out
    );
    assert!(fit.items.iter().all(|i| i.definition != "backpack"));
}

#[test]
fn a_bag_which_held_nothing_comes_in_empty_whatever_its_definition_holds() {
    // A GM's edit makes things from a definition without what it `holds`,
    // as a seat's items always are
    let game = world(GAME, 1);
    let hero = id(&game, "hero");
    let back = game.returned_character(hero);
    let mut satchel = of(&back.items, "satchel").clone();
    assert_eq!(satchel.inside.len(), 1, "its rope");

    let come_in = |item: HeldItem| {
        let mut game = next_world();
        let hero = id(&game, "hero");
        game.seat_character(hero, "Grok", &BTreeMap::new(), &[item], None, &[])
            .unwrap();
        let made = game
            .world()
            .held(hero, "pack")
            .find(|e| e.definition.as_deref() == Some("satchel"))
            .unwrap()
            .id;
        inside(&game, made, "inside")
    };
    assert_eq!(come_in(satchel.clone()), ["Rope"]);
    satchel.inside.clear();
    assert_eq!(come_in(satchel), Vec::<String>::new());
}
