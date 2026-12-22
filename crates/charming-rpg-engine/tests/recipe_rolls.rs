//! A recipe which rolls its questions: the dice answer those the GM does not,
//! the same seed gives the same rolls, and an answer given is kept (see
//! Recipes in docs/dsl/recipes.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_dsl::recipe::{Answer, Taken, make};

mod support;
use support::world;

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {
  attribute "SIZE" {
    type    = number
    default = 0
  }
  attribute "RULER" {
    type    = string
    default = ""
  }
  attribute "FOLK" {
    type    = string
    default = ""
  }
}
table "rulers" {
  dice = "1d6"
  key  = "ROLL"
  rows = [
    { ROLL = "1-3", RULER = "A council" },
    { ROLL = "4-6", RULER = "A lord" },
  ]
  column "ROLL" {
    type = range
  }
  column "RULER" {
    type = string
  }
}
table "folk" {
  label = "Folk"
  dice  = "1d6"
  key   = "ROLL"
  said  = "${row.KIND}"
  rows = [
    { ROLL = "1-3", KIND = "Mice" },
    { ROLL = "4-6", KIND = "Voles" },
  ]
  column "ROLL" {
    type = range
  }
  column "KIND" {
    type = string
  }
}
recipe "settlement" {
  label = "A settlement"

  ask "name" {
    type  = string
    label = "Name"
  }
  ask "size" {
    type  = number
    label = "Size"
    dice  = "2d6kl1"
  }
  ask "ruler" {
    type   = string
    label  = "Ruler"
    table  = table.rulers
    column = "RULER"
    add    = ask.size
  }
  ask "folk" {
    type  = string
    label = "Folk"
    table = table.folk
  }

  make "entity" {
    type  = place
    name  = ask.name
    SIZE  = ask.size
    RULER = ask.ruler
    FOLK  = ask.folk
  }
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
}
entity "hero" {
  type = place
}
"#;

fn named() -> BTreeMap<String, Answer> {
    BTreeMap::from([("name".to_string(), Answer::Text("Barrowby".into()))])
}

#[test]
fn the_dice_answer_what_the_gm_does_not_and_the_same_seed_rolls_the_same() {
    let game = world(GAME, 1);
    let recipe = &game.definition().recipes[0];
    let mut seen_rulers = std::collections::BTreeSet::new();
    for seed in 0..40 {
        let mut a = named();
        let rolled = game.roll_recipe_asks(recipe, &mut a, seed).unwrap();
        // Each is said: the dice, what they showed, and what was added
        assert_eq!(
            rolled.iter().map(|r| r.ask.as_str()).collect::<Vec<_>>(),
            ["size", "ruler", "folk"]
        );
        let size = &rolled[0];
        assert_eq!(size.dice, "2d6kl1");
        assert!((1..=6).contains(&size.total.to_int().unwrap()), "{size:?}");
        assert!(
            size.faces.contains('(') && size.faces.contains(','),
            "{size:?}"
        );
        // `add` reads the answer before it: the ruler's roll has the size added
        let ruler = &rolled[1];
        assert_eq!(ruler.added, size.total);
        let total = ruler.total.to_int().unwrap();
        let want = if total <= 3 { "A council" } else { "A lord" };
        assert_eq!(ruler.said.as_deref(), Some(want), "{ruler:?}");
        assert_eq!(a["ruler"], Answer::Text(want.into()));
        assert_eq!(a["size"], Answer::Number(size.total.to_string()));
        // A table with no column answers with the row, as it says it
        let folk = &rolled[2];
        assert_eq!(folk.table.as_deref(), Some("Folk"));
        assert_eq!(a["folk"], Answer::Text(folk.said.clone().unwrap()));
        seen_rulers.insert(want);
        // The same seed, the same rolls
        let mut b = named();
        let again = game.roll_recipe_asks(recipe, &mut b, seed).unwrap();
        assert_eq!(rolled, again);
        assert_eq!(a, b);
    }
    assert_eq!(seen_rulers.len(), 2);
}

#[test]
fn an_answer_the_gm_gives_is_kept_and_not_rolled() {
    let game = world(GAME, 1);
    let recipe = &game.definition().recipes[0];
    let mut a = named();
    a.insert("size".into(), Answer::Number("9".into()));
    let rolled = game.roll_recipe_asks(recipe, &mut a, 3).unwrap();
    assert_eq!(a["size"], Answer::Number("9".into()));
    assert_eq!(
        rolled.iter().map(|r| r.ask.as_str()).collect::<Vec<_>>(),
        ["ruler", "folk"]
    );
    // What the rest add is the GM's 9
    assert_eq!(rolled[0].added.to_int(), Some(9));
    // And what is made is written with them
    let made = make(
        recipe,
        &a,
        &Taken::of(game.definition()),
        Some(game.definition()),
    )
    .unwrap();
    assert_eq!(made.len(), 1);
    assert!(made[0].text.contains("SIZE  = 9"), "{}", made[0].text);
    assert!(
        made[0].text.contains("RULER = \"A lord\""),
        "{}",
        made[0].text
    );
}

#[test]
fn the_recipe_is_offered_with_what_rolls() {
    let game = world(GAME, 1);
    let offer = &game.recipe_offers()[0];
    let rolled: Vec<_> = offer.asks.iter().map(|a| a.rolled.clone()).collect();
    assert_eq!(
        rolled,
        [
            None,
            Some("a roll of 2d6kl1".to_string()),
            Some("a roll on rulers".to_string()),
            Some("a roll on Folk".to_string()),
        ]
    );
}
