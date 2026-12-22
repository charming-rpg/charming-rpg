//! A character's portrait: asked for by a `picture` step, kept by the
//! draft as its answer, and carried into a world's seat and back (see A
//! character's portrait in docs/engine/characters.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::draft::{self, Choice, Request, StepViewKind};
use charming_rpg_engine::edit;

mod support;
use support::{id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}

entity_type "hero" {}

choice_process "creation" {
  label   = "Make a hero"
  creates = hero
  sheet   = hero

  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.name
  }

  step "portrait" {
    kind  = "picture"
    label = "Portrait"
    short = "What does your hero look like?"
  }
}

view "hero" {
  subject = viewer
  panels  = []
}

scenario "hall" {
  name    = "Hall"
  version = "1"
  system  = s
  players = [ann]
  gm      = "manual"
}

entity "ann" {
  type = hero
  name = "Ann"
}
"#;

fn picture(asset: Option<&str>) -> Request {
    Request::Picture {
        asset: asset.map(String::from),
    }
}

fn named(game: &charming_rpg_dsl::model::GameDefinition, name: &str) -> draft::Draft {
    let mut made = draft::new_draft(game, 1).unwrap();
    draft::choose(
        game,
        &mut made,
        "name",
        &Request::Text { text: name.into() },
    )
    .unwrap();
    made
}

#[test]
fn a_picture_step_keeps_the_chosen_picture_and_finishes_with_it() {
    let game = world(GAME, 1);
    let defs = game.definition();
    let mut made = named(defs, "Sable");

    // It is optional: a character is finished with none, left for later
    let view = draft::view(defs, &made).unwrap();
    let step = view.steps.iter().find(|s| s.id == "portrait").unwrap();
    assert_eq!(step.kind, StepViewKind::Picture);
    assert_eq!(step.picture, None);
    assert!(view.problems.is_empty(), "{:?}", view.problems);
    assert_eq!(draft::finish(defs, &made).unwrap().portrait, None);

    // Chosen, it is the draft's answer, and the character's portrait
    draft::choose(defs, &mut made, "portrait", &picture(Some("pic-1"))).unwrap();
    assert_eq!(
        made.choices.get("portrait"),
        Some(&Choice::Picture("pic-1".into()))
    );
    let view = draft::view(defs, &made).unwrap();
    let step = view.steps.iter().find(|s| s.id == "portrait").unwrap();
    assert_eq!(step.picture.as_deref(), Some("pic-1"));
    let finished = draft::finish(defs, &made).unwrap();
    assert_eq!(finished.portrait.as_deref(), Some("pic-1"));
    assert_eq!(finished.name, "Sable");

    // Later again takes it off
    draft::choose(defs, &mut made, "portrait", &picture(None)).unwrap();
    assert!(!made.choices.contains_key("portrait"));
    assert_eq!(draft::finish(defs, &made).unwrap().portrait, None);

    // A step takes its own kind of answer, and no empty id
    let refused = draft::choose(defs, &mut made, "name", &picture(Some("pic-1")));
    assert!(refused.is_err());
    let refused = draft::choose(defs, &mut made, "portrait", &picture(Some("")));
    assert!(refused.is_err());
    let refused = draft::choose(
        defs,
        &mut made,
        "portrait",
        &Request::Text { text: "x".into() },
    );
    assert!(refused.is_err());
}

#[test]
fn a_library_keeps_the_choices_without_the_picture_which_is_its_own_portrait() {
    let game = world(GAME, 1);
    let defs = game.definition();
    let mut made = named(defs, "Sable");
    draft::choose(defs, &mut made, "portrait", &picture(Some("pic-1"))).unwrap();
    let kept = edit::made_from(&made).without_pictures();
    assert!(!kept.choices.contains_key("portrait"));
    assert!(kept.choices.contains_key("name"));
    // Made again from what it keeps, it has the same name and no picture
    let again = draft::finish(defs, &kept).unwrap();
    assert_eq!((again.name.as_str(), again.portrait), ("Sable", None));
}

#[test]
fn an_edit_does_not_change_the_portrait() {
    let game = world(GAME, 1);
    let defs = game.definition();
    let made = named(defs, "Sable");
    let kept = edit::made_from(&made);
    let editing = edit::start(defs, &kept, "sable-1", "Sable", None);
    let view = draft::view(defs, &editing).unwrap();
    let step = view.steps.iter().find(|s| s.id == "portrait").unwrap();
    assert!(step.fixed, "a portrait is changed beside an edit");
    let mut editing = editing;
    let refused = draft::choose(defs, &mut editing, "portrait", &picture(Some("pic-2")));
    assert!(refused.is_err());
}

#[test]
fn a_seat_takes_its_characters_portrait_and_gives_it_back() {
    let mut game = world(GAME, 1);
    let ann = id(&game, "ann");
    assert_eq!(game.returned_character(ann).portrait, None);

    // A character with a portrait: the world's picture 7
    let outcome = game
        .seat_library_character(
            ann,
            "GM",
            "sable-1",
            "Sable",
            &BTreeMap::new(),
            &[],
            None,
            Some((7, "Sable by the fire")),
            &[],
            &[],
        )
        .unwrap();
    assert!(matches!(
        outcome,
        charming_rpg_engine::Outcome::Accepted { .. }
    ));
    assert_eq!(
        game.portrait_of(ann, charming_rpg_engine::Viewer::gm(None)),
        Some(7)
    );
    assert_eq!(game.returned_character(ann).portrait, Some(7));

    // The world's own Portrait... changes it, and that is what goes back
    game.set_portrait(
        ann,
        Some(9),
        "Sable, older".into(),
        charming_rpg_engine::Viewer::gm(None),
    )
    .unwrap();
    assert_eq!(game.returned_character(ann).portrait, Some(9));

    // A character with none brings none: the seat's own is not the new
    // character's
    game.seat_library_character(
        ann,
        "GM",
        "bram-1",
        "Bram",
        &BTreeMap::new(),
        &[],
        None,
        None,
        &[],
        &[],
    )
    .unwrap();
    assert_eq!(game.returned_character(ann).portrait, None);
}

const GAME_ART: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}

entity_type "hero" {
  container "pack" {
    holds = ware
  }
}

entity_type "ware" {}

definition "rope" {
  type  = ware
  name  = "Rope"
  description = "A rope."
  image = "rope.webp"
}

definition "lamp" {
  type  = ware
  name  = "Lamp"
  description = "A lamp."
  image = "lamp.webp"
}

definition "candle" {
  type  = ware
  name  = "Candle"
  description = "A candle."
}

choice_process "creation" {
  label   = "Make a hero"
  creates = hero
  sheet   = hero

  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.name
  }

  step "wares" {
    kind   = "choose"
    label  = "Wares"
    from   = ware
    to     = self.pack
    min    = 0
    max    = 2
  }

  step "portrait" {
    kind  = "picture"
    label = "Portrait"
    of    = self.pack
    art   = ["tent.webp", "lamp.webp"]
  }
}

view "hero" {
  subject = viewer
  panels  = []
}

scenario "hall" {
  name    = "Hall"
  version = "1"
  system  = s
  players = [ann]
  gm      = "manual"
}

entity "ann" {
  type = hero
  name = "Ann"
}
"#;

fn offered(
    game: &charming_rpg_dsl::model::GameDefinition,
    made: &draft::Draft,
) -> Vec<(String, String)> {
    let view = draft::view(game, made).unwrap();
    let step = view.steps.iter().find(|s| s.id == "portrait").unwrap();
    step.offered
        .iter()
        .map(|o| (o.id.clone(), o.label.clone()))
        .collect()
}

/// A `picture` step offers the game system's own pictures: those of what the
/// draft has chosen, then its `art`, each once; one of them is the portrait,
/// refused if it is not offered, and left off if what offered it is changed
/// (see A character's portrait in docs/engine/characters.md).
#[test]
fn a_picture_step_offers_the_games_own_pictures_and_keeps_one_as_the_portrait() {
    let game = world(GAME_ART, 1);
    let defs = game.definition();
    let mut made = named(defs, "Sable");

    // Nothing chosen: the `art` alone
    assert_eq!(
        offered(defs, &made),
        [
            ("art:tent.webp".to_string(), "Tent".to_string()),
            ("art:lamp.webp".to_string(), "Lamp".to_string()),
        ]
    );

    // The rope's, a candle having none, and the lamp's once only
    let pick = |made: &mut draft::Draft, names: &[&str]| {
        let chosen = names.iter().map(|n| n.to_string()).collect();
        draft::choose(defs, made, "wares", &Request::Picked { chosen }).unwrap();
    };
    pick(&mut made, &["rope", "candle"]);
    assert_eq!(
        offered(defs, &made),
        [
            ("art:rope.webp".to_string(), "Rope".to_string()),
            ("art:tent.webp".to_string(), "Tent".to_string()),
            ("art:lamp.webp".to_string(), "Lamp".to_string()),
        ]
    );
    pick(&mut made, &["lamp", "rope"]);
    assert_eq!(offered(defs, &made).len(), 3);
    assert_eq!(offered(defs, &made)[0].1, "Lamp");

    // Not offered: refused. Offered: the draft's answer, and the portrait
    let refused = draft::choose(
        defs,
        &mut made,
        "portrait",
        &picture(Some("art:ghost.webp")),
    );
    assert!(refused.is_err());
    draft::choose(defs, &mut made, "portrait", &picture(Some("art:rope.webp"))).unwrap();
    let view = draft::view(defs, &made).unwrap();
    let step = view.steps.iter().find(|s| s.id == "portrait").unwrap();
    assert_eq!(step.picture.as_deref(), Some("art:rope.webp"));
    assert_eq!(
        draft::finish(defs, &made).unwrap().portrait.as_deref(),
        Some("art:rope.webp")
    );

    // The rope is put back: it is no longer offered, so it is not shown as
    // chosen, and the character is finished without it
    pick(&mut made, &["lamp"]);
    let view = draft::view(defs, &made).unwrap();
    let step = view.steps.iter().find(|s| s.id == "portrait").unwrap();
    assert_eq!(step.picture, None);
    assert_eq!(draft::finish(defs, &made).unwrap().portrait, None);
    // And one of the library's is still its owner's to check
    draft::choose(defs, &mut made, "portrait", &picture(Some("pic-1"))).unwrap();
    assert_eq!(
        draft::finish(defs, &made).unwrap().portrait.as_deref(),
        Some("pic-1")
    );
    // A library keeps the choices without any portrait, game's or not
    draft::choose(defs, &mut made, "portrait", &picture(Some("art:tent.webp"))).unwrap();
    let kept = edit::made_from(&made).without_pictures();
    assert_eq!(draft::finish(defs, &kept).unwrap().portrait, None);
}
