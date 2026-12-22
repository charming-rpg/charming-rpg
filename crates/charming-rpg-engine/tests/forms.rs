//! Forms (see The GM's table on the page in docs/page/gm-screen.md): a sheet's `line`, `card` and `badge`, drawn by the
//! sheet nearest on an entity's type's chain, falling back where a sheet
//! has none, and kept to what the viewer may see.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::model::{FormKind, PlaceName};
use charming_rpg_engine::Viewer;
use charming_rpg_engine::explain::Explained;
use charming_rpg_engine::sheet::{FormModel, PartModel, Place};

mod support;
use charming_rpg_engine::world::Value;
use support::{id, read, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"

  turns {
    mode    = "encounter"
    from    = creature
    actions = 0
    roll "initiative" {
      dice = "1d20"
    }
  }
}
entity_type "place" {}
entity_type "rock" {}
entity_type "creature" {
  attribute "HP" {
    type    = number
    default = 3
  }
  attribute "MAX_HP" {
    type    = number
    default = 10
  }
  attribute "AC" {
    type    = number
    default = 12
    label   = "Armour class"
  }
  attribute "MARKS" {
    type    = list(string)
    default = ["Prone", "Grappled", "Poisoned", "Frightened"]
  }
}
entity_type "monster" {
  extends = creature
  attribute "CR" {
    type    = string
    default = "1/4"
  }
}
entity_type "goblin" {
  extends = monster
}
entity_type "hero" {
  extends = creature
}
entity_type "ghost" {
  extends = creature
}
sheet "creature" {
  subject_type = creature
  summary      = "AC ${subject.AC}"
  page "main" {
    label = "Main"
    group "g" {
      row {
        value = subject.AC
      }
      row "where" {
        label = "Where"
        value = place == null ? "a page" : place.name
      }
    }
  }
}
sheet "ghost" {
  subject_type = ghost
  card {
    row "actor" {
      label = "Seen by"
      value = place.actor.name
    }
    row "action" {
      label = "Doing"
      value = place.action
      when  = place.action != null
    }
    row "conditions" {
      label = "Conditions"
      value = join([for s in statuses(subject) : s.name if s.condition], ", ")
      when  = place.name == "party"
    }
  }
  page "main" {
    label = "Main"
    group "g" {
      row {
        value = subject.AC
      }
    }
  }
}
sheet "monster" {
  subject_type = monster
  summary      = "CR ${subject.CR}"
  line {
    track {
      value   = subject.HP
      max     = subject.MAX_HP
      visible = false
    }
    chips {
      items = subject.HP * 2 <= subject.MAX_HP ? ["Bloodied"] : []
    }
    stat {
      label = "AC"
      value = subject.AC + 0
    }
    actions "gm" {
      label = "GM"
      command "hurt" {
        label  = "Damage"
        inputs = { by = subject.AC - 10 }
      }
    }
    row "initiative" {
      label = "Initiative"
      value = place.initiative
      when  = place.name == "turns"
    }
    text "deck" {
      label = "Turn"
      value = place.up ? "Up" : place.next ? "On deck" : "Waiting"
      when  = place.name == "turns"
    }
  }
  badge {
    track {
      value   = subject.HP
      max     = subject.MAX_HP
      visible = false
    }
    chips {
      items = subject.MARKS
    }
  }
  page "stat_block" {
    label = "Stat block"
    group "g" {
      row {
        value = subject.CR
      }
    }
  }
}
status "stuck" {
  applies_to = creature
  label      = "Stuck"
  condition  = true
}
status "glowing" {
  applies_to = creature
  label      = "Glowing"
}
command "hurt" {
  label = "Hurt"
  for   = creature
  param "by" {
    type    = number
    label   = "How much"
    default = 1
  }
  effect "change" {
    attribute = self.HP
    by        = -param.by
  }
}
scenario "t" {
  name    = "T"
  system  = s
  players = [brannoc]
}
entity "crypt" {
  type = place
}
entity "goblin" {
  type     = goblin
  name     = "Goblin warrior"
  location = crypt
}
entity "brannoc" {
  type     = hero
  name     = "Brannoc"
  location = crypt
}
entity "ghost" {
  type     = ghost
  name     = "Ghost"
  location = crypt
}
entity "stone" {
  type     = rock
  name     = "Stone"
  location = crypt
}
"#;

fn kinds(form: &FormModel) -> Vec<String> {
    form.parts
        .iter()
        .map(|p| {
            let json = serde_json::to_value(p).unwrap();
            json["kind"].as_str().unwrap().to_string()
        })
        .collect()
}

#[test]
fn an_entity_is_drawn_by_the_nearest_sheet() {
    let game = world(GAME, 1);
    let gm = Viewer::gm(None);
    // A goblin is a monster before it is a creature.
    let line = game
        .form_of(id(&game, "goblin"), Place::at(PlaceName::List), gm)
        .unwrap();
    assert_eq!(line.sheet.as_deref(), Some("monster"));
    assert_eq!(line.drawn, Some(FormKind::Line));
    assert_eq!(line.title, "Goblin warrior");
    assert_eq!(kinds(&line), ["track", "chips", "stat", "actions"]);
    // A hero is drawn by the creature's sheet, which has no forms: its
    // line is its name and its summary.
    let line = game
        .form_of(id(&game, "brannoc"), Place::at(PlaceName::List), gm)
        .unwrap();
    assert_eq!(line.sheet.as_deref(), Some("creature"));
    assert_eq!(line.drawn, None);
    assert_eq!(line.summary.as_deref(), Some("AC 12"));
    assert!(line.parts.is_empty());
    // A stone has no sheet: its name alone.
    let line = game
        .form_of(id(&game, "stone"), Place::at(PlaceName::List), gm)
        .unwrap();
    assert_eq!((line.sheet, line.title.as_str()), (None, "Stone"));
}

#[test]
fn a_form_missing_falls_back() {
    let game = world(GAME, 1);
    let gm = Viewer::gm(None);
    let goblin = id(&game, "goblin");
    // A card is drawn as the line, in a box.
    let card = game
        .form_of(goblin, Place::at(PlaceName::Hover), gm)
        .unwrap();
    assert_eq!(
        (card.form, card.drawn),
        (FormKind::Card, Some(FormKind::Line))
    );
    assert_eq!(kinds(&card), ["track", "chips", "stat", "actions"]);
    // Its sheet's summary too, for a client to show beside its name, as a
    // GM's party card does
    assert_eq!(card.summary.as_deref(), Some("CR 1/4"));
    // A badge with none is nothing; a card with no line is the summary.
    let hero = id(&game, "brannoc");
    let badge = game.form_of(hero, Place::at(PlaceName::Token), gm).unwrap();
    assert_eq!((badge.drawn, badge.summary), (None, None));
    assert!(badge.parts.is_empty());
    let card = game.form_of(hero, Place::at(PlaceName::Hover), gm).unwrap();
    assert_eq!(card.summary.as_deref(), Some("AC 12"));
}

#[test]
fn players_see_what_a_form_shows_them() {
    let game = world(GAME, 1);
    let goblin = id(&game, "goblin");
    let gm = game
        .form_of(goblin, Place::at(PlaceName::List), Viewer::gm(None))
        .unwrap();
    let player = game
        .form_of(
            goblin,
            Place::at(PlaceName::List),
            Viewer::player(Some(id(&game, "brannoc"))),
        )
        .unwrap();
    // The GM sees the hit points; the player, from one form, sees that it
    // is bloodied and not by how much.
    assert_eq!(kinds(&gm), ["track", "chips", "stat", "actions"]);
    assert_eq!(kinds(&player), ["chips", "stat"]);
    let PartModel::Chips { chips, .. } = &player.parts[0] else {
        panic!("{player:?}");
    };
    let texts: Vec<&str> = chips.iter().map(|c| c.text.as_str()).collect();
    assert_eq!(texts, ["Bloodied"]);
    let PartModel::Stat { value, path, .. } = &player.parts[1] else {
        panic!("{player:?}");
    };
    assert_eq!((path.as_str(), value.text.as_str()), ("line/stat", "12"));
}

#[test]
fn a_badge_shows_three_marks_at_most() {
    let game = world(GAME, 1);
    let badge = game
        .form_of(
            id(&game, "goblin"),
            Place::at(PlaceName::Token),
            Viewer::gm(None),
        )
        .unwrap();
    let PartModel::Chips { chips, .. } = &badge.parts[1] else {
        panic!("{badge:?}");
    };
    let texts: Vec<&str> = chips.iter().map(|c| c.text.as_str()).collect();
    assert_eq!(texts, ["Prone", "Grappled", "Poisoned"]);
}

#[test]
fn a_value_of_a_form_is_explained_by_its_path() {
    let game = world(GAME, 1);
    let goblin = id(&game, "goblin");
    let viewer = Viewer::player(Some(id(&game, "brannoc")));
    let e = game
        .explain_sheet("monster", goblin, "line/stat", viewer)
        .unwrap();
    assert_eq!((e.label.as_str(), e.value.as_str()), ("AC", "12"));
    assert!(matches!(e.start, Explained::Derived { .. }), "{e:?}");
    // What the player may not see is not explained to them.
    assert!(
        game.explain_sheet("monster", goblin, "line/track", viewer)
            .is_err()
    );
}

fn row_text(form: &FormModel, path: &str) -> Option<String> {
    form.parts.iter().find_map(|p| match p {
        PartModel::Row { value, .. } | PartModel::Text { value, .. } if value.path == path => {
            Some(value.text.clone())
        }
        _ => None,
    })
}

#[test]
fn the_turn_order_draws_each_slot_in_its_place() {
    let mut game = world(GAME, 1);
    assert!(game.turn_forms(Viewer::gm(None)).is_empty());
    game.set_encounter(true, None).unwrap();
    let forms = game.turn_forms(Viewer::gm(None));
    // A slot each, for the goblin, Brannoc and the ghost, in order.
    assert_eq!(forms.len(), 3);
    let slots: Vec<Option<usize>> = forms
        .iter()
        .map(|f| f.place.as_ref().unwrap().slot)
        .collect();
    assert_eq!(slots, [Some(0), Some(1), Some(2)]);
    let up: Vec<(bool, bool)> = forms
        .iter()
        .map(|f| f.place.as_ref().map(|p| (p.up, p.next)).unwrap())
        .collect();
    assert_eq!(up, [(true, false), (false, true), (false, false)]);
    // The goblin's line reads its place: its Initiative, and its turn.
    let goblin = forms
        .iter()
        .find(|f| f.subject == id(&game, "goblin"))
        .unwrap();
    let rolled = goblin.place.as_ref().unwrap().initiative.unwrap();
    assert_eq!(
        row_text(goblin, "line/initiative"),
        Some(rolled.to_string())
    );
    let deck = match goblin.place.as_ref().unwrap().slot {
        Some(0) => "Up",
        Some(1) => "On deck",
        _ => "Waiting",
    };
    assert_eq!(row_text(goblin, "line/deck").as_deref(), Some(deck));
    // In a list, the same line leaves out what only the turn order shows.
    let listed = game
        .form_of(
            id(&game, "goblin"),
            Place::at(PlaceName::List),
            Viewer::gm(None),
        )
        .unwrap();
    assert_eq!(row_text(&listed, "line/initiative"), None);
    // place_of gives an entity its slot.
    let place = game.place_of(
        PlaceName::Turns,
        id(&game, "goblin"),
        None,
        None,
        Viewer::gm(None),
    );
    assert_eq!(Some(place), goblin.place);
}

#[test]
fn a_card_knows_who_acts() {
    let mut game = world(GAME, 1);
    let (ghost, brannoc) = (id(&game, "ghost"), id(&game, "brannoc"));
    // A player pointing at a token acts as their character.
    let player = Viewer::player(Some(brannoc));
    let place = game.place_of(PlaceName::Hover, ghost, None, None, player);
    let card = game.form_of(ghost, place, player).unwrap();
    assert_eq!(row_text(&card, "card/actor").as_deref(), Some("Brannoc"));
    assert_eq!(row_text(&card, "card/action"), None);
    // Choosing a target, the card knows what is being done.
    let place = game.place_of(
        PlaceName::Target,
        ghost,
        None,
        Some("attack".into()),
        player,
    );
    let card = game.form_of(ghost, place, player).unwrap();
    assert_eq!(row_text(&card, "card/action").as_deref(), Some("attack"));
    // For the GM, who acts is whoever's turn it is.
    let gm = Viewer::gm(None);
    assert_eq!(
        game.place_of(PlaceName::Hover, ghost, None, None, gm).actor,
        None
    );
    game.set_encounter(true, None).unwrap();
    let up = game.turn_of()[0];
    let place = game.place_of(PlaceName::Hover, ghost, None, None, gm);
    assert_eq!(place.actor, Some(up));
    // A form's value is explained in its place.
    let e = game
        .explain_sheet_at("ghost", ghost, "card/actor", Some(&place), gm)
        .unwrap();
    assert_eq!(e.value, game.name(up));
}

#[test]
fn a_page_is_drawn_in_no_place() {
    let game = world(GAME, 1);
    let brannoc = id(&game, "brannoc");
    let sheet = game
        .sheet_for("creature", brannoc, None, Viewer::gm(None))
        .unwrap();
    let json = serde_json::to_string(&sheet).unwrap();
    assert!(json.contains("\"a page\""), "{json}");
}

#[test]
fn a_command_in_a_line_is_the_gms_alone() {
    let mut game = world(GAME, 1);
    let goblin = id(&game, "goblin");
    let gm = game
        .form_of(goblin, Place::at(PlaceName::List), Viewer::gm(None))
        .unwrap();
    let Some(PartModel::Actions { buttons, path, .. }) = gm
        .parts
        .iter()
        .find(|p| matches!(p, PartModel::Actions { .. }))
    else {
        panic!("{gm:?}");
    };
    assert_eq!(path, "line/gm");
    let offer = buttons[0].command.as_ref().unwrap();
    assert_eq!(
        (buttons[0].label.as_str(), offer.command.as_str()),
        ("Damage", "hurt")
    );
    // The sheet's input is the param's default: armour class 12, less 10.
    assert_eq!(offer.params[0].default, Some(Value::whole(2)));
    // Run as the page does, on the goblin alone.
    game.run_command(
        "hurt",
        &[goblin],
        [("by".to_string(), Value::whole(2))].into(),
    )
    .unwrap();
    assert_eq!(read(&game, "goblin", "HP"), Value::whole(1));
    // A player is not offered it at all.
    let player = game
        .form_of(
            goblin,
            Place::at(PlaceName::List),
            Viewer::player(Some(id(&game, "brannoc"))),
        )
        .unwrap();
    let buttons: usize = player
        .parts
        .iter()
        .map(|p| match p {
            PartModel::Actions { buttons, .. } => buttons.len(),
            _ => 0,
        })
        .sum();
    assert_eq!(buttons, 0);
}

const EMBEDDING: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "beast" {
  attribute "BITE" {
    type    = number
    default = 4
    label   = "Bite"
  }
}
entity_type "druid" {
  attribute "SHAPE" {
    type    = beast
    default = null
  }
}
sheet "beast" {
  subject_type = beast
  line {
    stat {
      label = "Bite"
      value = subject.BITE + 1
    }
  }
  page "stat_block" {
    label = "Stat block"
    group "g" {
      row "bite" {
        value = subject.BITE
      }
      row "more" {
        label = "Bite, plus one"
        value = subject.BITE + 1
      }
    }
  }
}
sheet "druid" {
  subject_type = druid
  page "druid" {
    label = "Druid"
    group "wild" {
      label = "Wild shape"
      when  = subject.SHAPE != null
      sheet {
        sheet = beast
        of    = subject.SHAPE
      }
    }
    group "shapes" {
      sheet "known" {
        sheet = beast
        of    = subject.SHAPE
        form  = "line"
      }
    }
  }
}
scenario "t" {
  name    = "T"
  system  = s
  players = [wren]
}
entity "glade" {
  type = place
}
entity "bear" {
  type     = beast
  name     = "Bear"
  location = glade
}
entity "wren" {
  type     = druid
  name     = "Wren"
  location = glade
  SHAPE    = bear
}
"#;

#[test]
fn a_sheet_shows_another_inside_it() {
    let game = world(EMBEDDING, 1);
    let wren = id(&game, "wren");
    let viewer = Viewer::player(Some(wren));
    let sheet = game.sheet_for("druid", wren, None, viewer).unwrap();
    let parts: Vec<&PartModel> = sheet
        .columns
        .iter()
        .flat_map(|c| &c.groups)
        .flat_map(|g| &g.parts)
        .collect();
    let PartModel::Sheet {
        sheet: shown,
        subject,
        title,
        pages,
        path,
        ..
    } = parts[0]
    else {
        panic!("{parts:?}");
    };
    assert_eq!(
        (shown.as_str(), *subject, title.as_str(), path.as_str()),
        ("beast", id(&game, "bear"), "Bear", "druid/wild/sheet")
    );
    // The bear's page, its paths under the component's.
    let PartModel::Row { value, .. } = &pages[0].columns[0].groups[0].parts[1] else {
        panic!("{pages:?}");
    };
    assert_eq!(
        (value.path.as_str(), value.text.as_str()),
        ("druid/wild/sheet/stat_block/g/more", "5")
    );
    // A form, in place of pages.
    let PartModel::Sheet { form, path, .. } = parts[1] else {
        panic!("{parts:?}");
    };
    let form = form.as_ref().unwrap();
    assert_eq!(
        (form.place.as_ref(), form.drawn),
        (None, Some(FormKind::Line))
    );
    let PartModel::Stat { value, .. } = &form.parts[0] else {
        panic!("{form:?}");
    };
    assert_eq!(path, "druid/shapes/known");
    assert_eq!(value.path, "druid/shapes/known/line/stat");
    // Each is explained by its path in the sheet it is in.
    let e = game
        .explain_sheet("druid", wren, "druid/wild/sheet/stat_block/g/more", viewer)
        .unwrap();
    assert_eq!(
        (e.label.as_str(), e.value.as_str()),
        ("Bite, plus one", "5")
    );
    let e = game
        .explain_sheet("druid", wren, "druid/wild/sheet/stat_block/g/bite", viewer)
        .unwrap();
    assert_eq!(
        (e.attribute.as_str(), e.entity),
        ("BITE", id(&game, "bear"))
    );
}

#[test]
fn a_status_may_be_a_condition_which_a_form_reads() {
    let mut game = world(GAME, 1);
    let ghost = id(&game, "ghost");
    for status in ["glowing", "stuck"] {
        game.edit(
            charming_rpg_engine::world::Edit::StartStatus {
                until: None,
                entity: ghost,
                status: status.into(),
                lasts: None,
                anyway: false,
                source: None,
            },
            None,
        )
        .unwrap();
    }
    let offered: Vec<(String, bool)> = game
        .statuses_for(ghost)
        .into_iter()
        .map(|s| (s.status, s.condition))
        .collect();
    assert!(offered.contains(&("stuck".into(), true)));
    assert!(offered.contains(&("glowing".into(), false)));
    // In the party panel the card reads its place, and the conditions alone.
    let card = game
        .form_of(ghost, Place::at(PlaceName::Party), Viewer::gm(None))
        .unwrap();
    assert_eq!(row_text(&card, "card/conditions").as_deref(), Some("Stuck"));
    let card = game
        .form_of(ghost, Place::at(PlaceName::Hover), Viewer::gm(None))
        .unwrap();
    assert_eq!(row_text(&card, "card/conditions"), None);
}
