//! An option the character maker lists drawn by its type's `card` form, in
//! the place `"option"`, of its definition (see An option drawn by its
//! game's card in ENGINE.md), in a small game written here.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::model::{FormKind, GameDefinition, PlaceName};
use charming_rpg_engine::draft::{self, Draft, OptionView, Request};
use charming_rpg_engine::sheet::{FormModel, PartModel};

const SYSTEM: &str = r#"
system "stall" {
  name    = "Stall"
  version = "1"
}
entity_type "hero" {
  slot "path" {
    holds = path
  }
  container "pack" {
    holds = ware
  }
}
entity_type "path" {
  attribute "KEY" {
    type    = string
    default = ""
  }
  attribute "REACH" {
    type    = number
    default = 5
  }
  derived "LONG" {
    value = self.REACH * 2
  }
  attribute "RIVALS" {
    type    = list(definition)
    default = []
  }
}
definition "witch" {
  type        = path
  name        = "Witch"
  image       = "witch.webp"
  description = "Charms."
  KEY         = "witch"
  REACH       = 30
  RIVALS      = [definition.tinker]
}
definition "tinker" {
  type        = path
  name        = "Tinker"
  description = "Gadgets."
  KEY         = "tinker"
}
entity_type "ware" {}
definition "rope" {
  type        = ware
  name        = "Rope"
  description = "Long."
}
sheet "path_sheet" {
  subject_type = path
  card {
    row "reach" {
      label = "Reach"
      value = subject.REACH
      when  = place.name == "option"
    }
    row "long" {
      label = "Long"
      value = subject.LONG
      when  = place.name == "option"
    }
    row "key" {
      label = "Key"
      value = "${subject.KEY} ${subject.name}"
      when  = place.name == "option"
    }
    text "words" {
      label = "Words"
      value = subject.description
      when  = place.name == "option"
    }
    chips "rivals" {
      label = "Rivals"
      items = subject.RIVALS
      when  = place.name == "option"
    }
    row "held" {
      label = "Held"
      value = subject.location == null ? "nowhere" : "somewhere"
    }
    row "who" {
      label = "Who"
      value = viewer.name
    }
  }
  page "main" {
    label = "Main"
    group "g" {
      row {
        value = subject.REACH
      }
    }
  }
}
sheet "hero_sheet" {
  subject_type = hero
  page "main" {
    label = "Main"
    group "g" {
      row {
        label = "Path"
        value = subject.path.KEY
      }
      row "shown_path" {
        label = "Which"
        value = subject.path
      }
    }
  }
}
choice_process "making" {
  label   = "Make one"
  creates = hero
  sheet   = hero_sheet
  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.name
  }
  step "path" {
    kind  = "choose"
    label = "Path"
    short = "Choose one."
    from  = path
    to    = self.path
    min   = 1
  }
  step "wares" {
    kind  = "choose"
    label = "Wares"
    short = "Choose one."
    from  = ware
    to    = self.pack
    max   = 1
  }
}
"#;

fn game() -> GameDefinition {
    charming_rpg_dsl::load_sources(&[("system.charmrpg", SYSTEM)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()))
}

fn draft_of(game: &GameDefinition) -> Draft {
    let mut d = draft::new_draft(game, 1).unwrap();
    let name = Request::Text {
        text: "Wren".into(),
    };
    draft::choose(game, &mut d, "name", &name).unwrap();
    d
}

fn options(game: &GameDefinition, d: &Draft, step: &str) -> Vec<OptionView> {
    draft::options(game, d, step, None, None, 1)
        .unwrap()
        .options
}

fn cell(card: &FormModel, path: &str) -> String {
    card.parts
        .iter()
        .find_map(|p| match p {
            PartModel::Row { path: x, value, .. } | PartModel::Text { path: x, value, .. }
                if x == path =>
            {
                Some(value.text.clone())
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no part `{path}` in {:?}", card.parts))
}

#[test]
fn an_option_is_drawn_by_its_types_card_reading_its_definition() {
    let game = game();
    let d = draft_of(&game);
    let paths = options(&game, &d, "path");
    let witch = paths[0].card.as_ref().expect("the witch has a card");
    assert_eq!(witch.place.as_ref().unwrap().name, PlaceName::Option);
    assert_eq!(witch.drawn, Some(FormKind::Card));
    assert_eq!(witch.title, "Witch");
    // Its own value, a derived one over it, its name and its description
    assert_eq!(cell(witch, "card/reach"), "30");
    assert_eq!(cell(witch, "card/long"), "60");
    assert_eq!(cell(witch, "card/key"), "witch Witch");
    assert_eq!(cell(witch, "card/words"), "Charms.");
    // A default of its type, where it gives none
    let tinker = paths[1].card.as_ref().unwrap();
    assert_eq!(cell(tinker, "card/reach"), "5");
    assert_eq!(cell(tinker, "card/long"), "10");
    // It is in no place, and holds nothing: a read of it is null
    assert_eq!(cell(witch, "card/held"), "nowhere");
    assert_eq!(cell(witch, "card/who"), "Wren");
    assert!(witch.errors.is_empty(), "{:?}", witch.errors);
    // A chip of a definition is its name, with its description
    let rivals = witch
        .parts
        .iter()
        .find_map(|p| match p {
            PartModel::Chips { path, chips, .. } if path == "card/rivals" => Some(chips.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(rivals.len(), 1);
    assert_eq!(rivals[0].text, "Tinker");
    assert_eq!(rivals[0].help.as_deref(), Some("Gadgets."));
}

#[test]
fn a_type_with_no_card_is_drawn_as_before() {
    let game = game();
    let d = draft_of(&game);
    let wares = options(&game, &d, "wares");
    assert_eq!(wares.len(), 1);
    assert!(wares[0].card.is_none());
    assert_eq!(wares[0].short.as_deref(), Some("Long."));
}

#[test]
fn the_cards_do_not_change_what_is_offered_or_chosen() {
    let game = game();
    let mut d = draft_of(&game);
    let chosen = Request::Picked {
        chosen: vec!["witch".into()],
    };
    draft::choose(&game, &mut d, "path", &chosen).unwrap();
    let paths = options(&game, &d, "path");
    assert!(paths[0].chosen);
    assert!(paths[0].card.is_some());
    // A card is not sent where it is not drawn: the JSON has it, once
    let json = serde_json::to_value(&paths[0]).unwrap();
    assert!(json["card"]["parts"].is_array());
    let json = serde_json::to_value(&options(&game, &d, "wares")[0]).unwrap();
    assert!(json.get("card").is_none());
}

#[test]
fn a_gms_picker_draws_a_definition_by_the_same_card() {
    let game = game();
    // The definition pointed at, alone, as the maker draws it, with no hero
    let witch = draft::option_card(&game, "witch").unwrap().unwrap();
    assert_eq!(witch.place.as_ref().unwrap().name, PlaceName::Option);
    assert_eq!(witch.title, "Witch");
    assert_eq!(cell(&witch, "card/reach"), "30");
    assert_eq!(cell(&witch, "card/long"), "60");
    assert_eq!(cell(&witch, "card/words"), "Charms.");
    assert_eq!(cell(&witch, "card/held"), "nowhere");
    assert!(witch.errors.is_empty(), "{:?}", witch.errors);
    // A type with no card has none; one which is not there is refused
    assert!(draft::option_card(&game, "rope").unwrap().is_none());
    assert!(draft::option_card(&game, "nothing").is_err());
}

#[test]
fn an_option_carries_its_definitions_picture() {
    let game = game();
    let d = draft_of(&game);
    let paths = options(&game, &d, "path");
    assert_eq!(paths[0].image.as_deref(), Some("witch.webp"));
    // One with no picture has none, and the JSON leaves it out
    assert_eq!(paths[1].image, None);
    let json = serde_json::to_value(&paths[1]).unwrap();
    assert!(json.get("image").is_none());
    let json = serde_json::to_value(&paths[0]).unwrap();
    assert_eq!(json["image"], "witch.webp");
}

#[test]
fn a_sheet_row_naming_an_entity_carries_its_picture() {
    let game = game();
    let mut d = draft_of(&game);
    let chosen = Request::Picked {
        chosen: vec!["witch".into()],
    };
    draft::choose(&game, &mut d, "path", &chosen).unwrap();
    let sheet = draft::sheet(&game, &d, None, false).unwrap();
    let image = sheet
        .columns
        .iter()
        .flat_map(|c| &c.groups)
        .flat_map(|g| &g.parts)
        .find_map(|p| match p {
            PartModel::Row { path, value, .. } if path.ends_with("shown_path") => {
                Some(value.image.clone())
            }
            _ => None,
        })
        .expect("the row");
    assert_eq!(image.as_deref(), Some("witch.webp"));
}
