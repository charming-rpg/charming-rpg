//! Sheets (see Sheets in docs/dsl/sheets.md): pages, groups and components worked out for a
//! viewer, in a small game system, so nothing here depends on one game.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::explain::{Explained, NotExplained};
use charming_rpg_engine::sheet::{Cell, PartModel, SheetModel};
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::world::EntityId;
use charming_rpg_engine::{Game, Viewer};

mod support;
use support::{content, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "origin" {}
entity_type "thing" {
  attribute "HEAVY" {
    type    = bool
    default = false
  }
}
entity_type "being" {
  attribute "STR" {
    type    = number
    default = 14
    label   = "Strength"
    short   = "How strong."
  }
  attribute "DEX" {
    type    = number
    default = 8
    label   = "Dexterity"
  }
  attribute "SECRET" {
    type    = number
    default = 7
    visible = viewer == self
  }
  attribute "TRAINED" {
    type    = set(string)
    default = ["Athletics"]
  }
  attribute "WISHES" {
    type    = set(string)
    default = ["Fame"]
    visible = viewer == self
  }
  attribute "ORIGIN" {
    type    = origin
    default = null
  }
  attribute "NOTES" {
    type       = string
    default    = "Mine."
    written_by = "player"
    visible    = viewer == self
  }
  container "pack" {
    holds = thing
  }
  derived "STR_MOD" {
    value = floor((self.STR - 10) / 2)
  }
  derived "DEX_MOD" {
    value = floor((self.DEX - 10) / 2)
  }
}
table "abilities" {
  key  = "KEY"
  rows = [{ KEY = "STR", NAME = "Strength" }, { KEY = "DEX", NAME = "Dexterity" }]
  column "KEY" {
    type = string
  }
  column "NAME" {
    type = string
  }
}
table "skills" {
  key  = "SKILL"
  rows = [{ SKILL = "Athletics", ABILITY = "STR" }, { SKILL = "Stealth", ABILITY = "DEX" }]
  column "SKILL" {
    type = string
  }
  column "ABILITY" {
    type = string
  }
}
function "mod_of" {
  param "who" {}
  param "key" {
    type = string
  }
  value = param.key == "STR" ? param.who.STR_MOD : param.who.DEX_MOD
}
sheet "being" {
  subject_type = being

  page "main" {
    label = "Main"

    column {
      width = "wide"

      group "abilities" {
        label  = "Abilities"
        layout = "cards"

        repeat {
          for_each = table.abilities
          card {
            label = each.NAME
            stat {
              value  = mod_of(subject, each.KEY)
              format = "signed"
              help   = "Added to ${each.NAME} checks."
            }
            repeat {
              for_each = [for r in table.skills : r if r.ABILITY == each.KEY]
              row {
                label  = each.SKILL
                value  = mod_of(subject, each.ABILITY) + (contains(subject.TRAINED, each.SKILL) ? 2 : 0)
                format = "signed"
                mark   = contains(subject.TRAINED, each.SKILL) ? "trained" : null
                source = subject.ORIGIN
              }
            }
          }
        }
      }
    }

    column {
      width = "narrow"

      group "raw" {
        label = "Scores"
        row "str" {
          value = subject.STR
        }
        row "secret" {
          value = subject.SECRET + 1
        }
        row "broken" {
          label = "Broken"
          value = subject.STR / 0
        }
        chips "trained" {
          items = subject.TRAINED
        }
        text "notes" {
          value = subject.NOTES
        }
      }

      group "fighting" {
        label = "In a fight"
        when  = in_encounter(subject)
        row {
          value = subject.DEX
        }
      }
    }
  }

  page "secret" {
    label   = "Secret"
    visible = viewer == subject
    group "only" {
      row {
        value = subject.DEX
      }
    }
  }
  page "next" {
    label = "Next"
    group "g" {
      preview "train" {
        command = train
        rows    = [subject.STR, subject.STR_MOD, subject.SECRET]
      }
      preview "gamble" {
        command = gamble
        rows    = [subject.DEX]
      }
      journal {
        about = subject
      }
    }
  }
  page "pack" {
    label = "Pack"
    group "pack" {
      list "things" {
        items    = subject.pack
        action   = drop
        group_by = each.HEAVY ? "Heavy" : "Light"
        filter "heavy" {
          label = "Heavy"
          when  = each.HEAVY
        }
        column "weight" {
          label = "Weight"
          value = each.HEAVY ? 10 : 1
        }
      }
    }
    group "wishes" {
      repeat {
        for_each = subject.WISHES
        row {
          value = each
        }
      }
    }
    group "others" {
      repeat {
        select {
          from  = being
          where = each != subject
        }
        row {
          value = each.name
        }
      }
    }
  }
}
action "drop" {
  actor = being
  label = "Drop ${input.thing.name}"
  input "thing" {
    select {
      from  = thing
      in    = self
      where = contains(self.pack, each)
    }
  }
  require {
    condition = !input.thing.HEAVY
    reason    = "It is stuck."
  }
  effect "move" {
    entity = input.thing
    to     = self.location
  }
}
command "train" {
  label = "Train"
  for   = being
  effect "change" {
    attribute = self.STR
    by        = 2
  }
}
command "gamble" {
  label = "Gamble"
  for   = being
  roll "luck" {
    dice = "1d6"
  }
  effect "change" {
    attribute = self.DEX
    by        = roll.luck.total
  }
}
view "character_sheet" {
  subject = viewer
  sheet   = being
}
scenario "t" {
  name    = "T"
  system  = s
  players = [hero, other]
}
entity "home" {
  type = place
}
entity "elf" {
  type = origin
  name = "Elf"
}
entity "hero" {
  type     = being
  name     = "Hero"
  location = home
  ORIGIN   = elf
}
entity "stone" {
  type     = thing
  name     = "Stone"
  location = hero
  holder   = "pack"
  HEAVY    = true
}
entity "feather" {
  type     = thing
  name     = "Feather"
  location = hero
  holder   = "pack"
}
entity "other" {
  type     = being
  name     = "Other"
  location = home
}
"#;

fn id(game: &Game<MemoryStorage>, key: &str) -> EntityId {
    game.by_key(key).unwrap()
}

/// Every part of a page, cards opened, in order.
fn parts(sheet: &SheetModel) -> Vec<&PartModel> {
    fn walk<'p>(parts: &'p [PartModel], out: &mut Vec<&'p PartModel>) {
        for p in parts {
            out.push(p);
            if let PartModel::Card { parts, .. } = p {
                walk(parts, out);
            }
        }
    }
    let mut out = Vec::new();
    for g in sheet.columns.iter().flat_map(|c| &c.groups) {
        walk(&g.parts, &mut out);
    }
    out
}

/// The cell at a path.
fn cell<'s>(sheet: &'s SheetModel, path: &str) -> &'s Cell {
    parts(sheet)
        .into_iter()
        .find_map(|p| match p {
            PartModel::Stat { value, .. }
            | PartModel::Row { value, .. }
            | PartModel::Text { value, .. }
                if value.path == path =>
            {
                Some(value)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no cell at {path}: {sheet:#?}"))
}

#[test]
fn a_signed_zero_has_its_sign() {
    let source = GAME.replace("  ORIGIN   = elf\n", "  ORIGIN   = elf\n  STR      = 10\n");
    let game = world(&source, 1);
    let hero = id(&game, "hero");
    let sheet = game
        .sheet_for("being", hero, None, Viewer::player(Some(hero)))
        .unwrap();
    assert_eq!(cell(&sheet, "main/abilities/STR/stat").text, "+0");
}

#[test]
fn a_sheet_is_worked_out_in_groups_with_paths() {
    let game = world(GAME, 1);
    let hero = id(&game, "hero");
    let sheet = game
        .sheet_for("being", hero, None, Viewer::player(Some(hero)))
        .unwrap();
    assert_eq!(sheet.page, "main");
    assert_eq!(sheet.title, "Hero");
    let groups: Vec<&str> = sheet
        .columns
        .iter()
        .flat_map(|c| &c.groups)
        .map(|g| g.name.as_str())
        .collect();
    // Not in an Encounter, so "In a fight" is left out.
    assert_eq!(groups, ["abilities", "raw"]);

    // Skills under their ability, each named by its row's key.
    assert_eq!(cell(&sheet, "main/abilities/STR/stat").text, "+2");
    assert_eq!(cell(&sheet, "main/abilities/DEX/stat").text, "\u{2212}1");
    assert_eq!(cell(&sheet, "main/abilities/STR/Athletics").text, "+4");
    assert_eq!(cell(&sheet, "main/abilities/DEX/Stealth").text, "\u{2212}1");
    let athletics = parts(&sheet)
        .into_iter()
        .find_map(|p| match p {
            PartModel::Row {
                label,
                mark,
                source,
                ..
            } if label == "Athletics" => Some((mark.clone(), source.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(athletics.0.as_deref(), Some("trained"));
    assert_eq!(athletics.1.unwrap().name, "Elf");
    assert_eq!(sheet.key.marks[0].name, "trained");

    // One attribute is explained as that attribute; a formula by its path.
    let str_cell = cell(&sheet, "main/raw/str");
    assert_eq!(str_cell.attribute.as_deref(), Some("STR"));
    let stat = cell(&sheet, "main/abilities/STR/stat");
    assert!(stat.explains && stat.attribute.is_none());

    // A label and help come from the attribute when the sheet says none.
    let row = parts(&sheet)
        .into_iter()
        .find_map(|p| match p {
            PartModel::Row {
                label, help, value, ..
            } if value.path == "main/raw/str" => Some((label.clone(), help.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(row, ("Strength".into(), Some("How strong.".into())));

    // The page is listed, and the secret page too, for the hero.
    let tabs: Vec<&str> = sheet.pages.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(tabs, ["main", "secret", "next", "pack"]);
}

#[test]
fn entries_named_the_same_are_told_apart_past_any_name_taken() {
    let words = r#"      group "words" {
        label = "Words"
        repeat {
          for_each = ["a", "a~2", "a"]
          row {
            value = each
          }
        }
      }

      group "raw" {"#;
    let source = GAME.replace("      group \"raw\" {", words);
    assert_ne!(source, GAME, "test setup");
    let game = world(&source, 1);
    let hero = id(&game, "hero");
    let sheet = game
        .sheet_for("being", hero, None, Viewer::player(Some(hero)))
        .unwrap();
    let paths: Vec<&str> = parts(&sheet)
        .into_iter()
        .filter_map(|p| match p {
            PartModel::Row { value, .. } if value.path.starts_with("main/words/") => {
                Some(value.path.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(paths, ["main/words/a", "main/words/a~2", "main/words/a~3"]);
}

#[test]
fn one_value_failing_fails_one_cell() {
    let game = world(GAME, 1);
    let hero = id(&game, "hero");
    let player = game
        .sheet_for("being", hero, None, Viewer::player(Some(hero)))
        .unwrap();
    let broken = cell(&player, "main/raw/broken");
    assert_eq!(broken.text, "—");
    // A player is not told why; the rest of the sheet is there.
    assert!(broken.error.is_none() && player.errors.is_empty());
    assert_eq!(cell(&player, "main/raw/str").text, "14");

    let gm = game
        .sheet_for("being", hero, None, Viewer::gm(None))
        .unwrap();
    assert!(cell(&gm, "main/raw/broken").error.is_some());
    assert_eq!(gm.errors.len(), 1, "{:?}", gm.errors);
    assert!(
        gm.errors[0].starts_with("main/raw/broken: "),
        "{:?}",
        gm.errors
    );
}

#[test]
fn a_value_reading_what_the_viewer_cannot_see_is_hidden() {
    let game = world(GAME, 1);
    let (hero, other) = (id(&game, "hero"), id(&game, "other"));
    let own = game
        .sheet_for("being", hero, None, Viewer::player(Some(hero)))
        .unwrap();
    assert_eq!(cell(&own, "main/raw/secret").text, "8");

    let theirs = game
        .sheet_for("being", hero, None, Viewer::player(Some(other)))
        .unwrap();
    let secret = cell(&theirs, "main/raw/secret");
    assert!(secret.hidden);
    assert_eq!(secret.text, "?");
    // A page whose `visible` says no is not offered, nor given.
    let tabs: Vec<&str> = theirs.pages.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(tabs, ["main", "next", "pack"]);
    // Nor what a `repeat` goes over, though its rows read only `each`.
    let pack = |viewer| game.sheet_for("being", hero, Some("pack"), viewer).unwrap();
    assert_eq!(
        cell(&pack(Viewer::player(Some(hero))), "pack/wishes/Fame").text,
        "Fame"
    );
    let theirs_pack = pack(Viewer::player(Some(other)));
    assert!(
        !parts(&theirs_pack)
            .iter()
            .any(|p| matches!(p, PartModel::Row { value, .. } if value.text == "Fame"))
    );
    assert!(
        game.sheet_for("being", hero, Some("secret"), Viewer::player(Some(other)))
            .is_err()
    );
    // Explaining it says nothing either.
    assert_eq!(
        game.explain_sheet(
            "being",
            hero,
            "main/raw/secret",
            Viewer::player(Some(other))
        ),
        Err(NotExplained::NotFound)
    );
}

#[test]
fn a_value_is_explained_by_its_path() {
    let game = world(GAME, 1);
    let hero = id(&game, "hero");
    let viewer = Viewer::player(Some(hero));
    let e = game
        .explain_sheet("being", hero, "main/abilities/STR/Athletics", viewer)
        .unwrap();
    assert_eq!(e.value, "+4");
    let Explained::Derived { reads, formula, .. } = &e.start else {
        panic!("{e:?}");
    };
    let read: Vec<&str> = reads
        .iter()
        .filter_map(|r| r.attribute.as_deref())
        .collect();
    assert!(
        read.contains(&"STR_MOD") && read.contains(&"TRAINED"),
        "{read:?}"
    );
    // A player is told the parts, not the author's formula; the GM both
    assert_eq!(*formula, None);
    let all = game
        .explain_sheet(
            "being",
            hero,
            "main/abilities/STR/Athletics",
            Viewer::gm(None),
        )
        .unwrap();
    let Explained::Derived { formula, .. } = &all.start else {
        panic!("{all:?}");
    };
    assert!(formula.as_deref().unwrap().contains("mod_of"));

    // One attribute is explained as the attribute is.
    let e = game
        .explain_sheet("being", hero, "main/raw/str", viewer)
        .unwrap();
    assert_eq!((e.attribute.as_str(), e.value.as_str()), ("STR", "14"));
    assert!(matches!(e.start, Explained::Stored { .. }));

    assert_eq!(
        game.explain_sheet("being", hero, "main/raw/nothing", viewer),
        Err(NotExplained::NotFound)
    );
}

#[test]
fn notes_are_written_by_their_player_only() {
    let game = world(GAME, 1);
    let (hero, other) = (id(&game, "hero"), id(&game, "other"));
    let writes = |viewer: Viewer| {
        let sheet = game.sheet_for("being", hero, None, viewer).unwrap();
        parts(&sheet).into_iter().find_map(|p| match p {
            PartModel::Text {
                writes, seen_by, ..
            } => Some((writes.clone(), seen_by.clone())),
            _ => None,
        })
    };
    assert_eq!(
        writes(Viewer::player(Some(hero))),
        Some((Some("NOTES".into()), "some".into()))
    );
    assert_eq!(writes(Viewer::player(Some(other))).unwrap().0, None);
    assert_eq!(writes(Viewer::gm(None)).unwrap().0, Some("NOTES".into()));
}

#[test]
fn a_view_with_a_sheet_gives_its_first_page() {
    let game = world(GAME, 1);
    let hero = id(&game, "hero");
    let view = game
        .view_for("character_sheet", None, Viewer::player(Some(hero)))
        .unwrap();
    assert!(view.panels.is_empty());
    let sheet = view.sheet.unwrap();
    assert_eq!(
        (sheet.sheet.as_str(), sheet.page.as_str()),
        ("being", "main")
    );
    let json = serde_json::to_value(&sheet).unwrap();
    assert_eq!(json["columns"][0]["groups"][0]["parts"][0]["kind"], "card");
}

/// Vigil's fighters are always in turns, so a group shown only in an
/// Encounter is shown.
#[test]
fn in_encounter_reads_the_order_of_turns() {
    let mut files: Vec<(String, String)> = Vec::new();
    for dir in ["systems/vigil", "scenarios/vigil_night"] {
        // Vigil's own sheet makes way for this test's, as a type has one.
        for path in charming_rpg_dsl::hcl_files(&content(dir))
            .unwrap()
            .into_iter()
            .filter(|p| !p.ends_with("sheet.charmrpg"))
        {
            files.push((
                path.display().to_string(),
                std::fs::read_to_string(&path).unwrap(),
            ));
        }
    }
    let theme = content("themes/parchment");
    for entry in std::fs::read_dir(&theme).unwrap().flatten() {
        let path = entry.path();
        files.push((
            path.display().to_string(),
            std::fs::read_to_string(&path).unwrap(),
        ));
    }
    let extra = r#"
sheet "fighter" {
  subject_type = fighter
  page "p" {
    label = "P"
    group "g" {
      when = in_encounter(subject)
      row {
        value = subject.GUARD
      }
    }
  }
}
"#;
    files.push(("extra.charmrpg".into(), extra.into()));
    let sources: Vec<(&str, &str)> = files
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    let defs =
        charming_rpg_dsl::load_sources(&sources, true).unwrap_or_else(|f| panic!("{}", f.render()));
    let mut game =
        Game::create_seeded(defs, MemoryStorage::default(), Box::new(FixedClock(0)), 1).unwrap();
    let ash = id(&game, "ash");
    let groups = |game: &Game<MemoryStorage>| {
        game.sheet_for("fighter", ash, None, Viewer::gm(None))
            .unwrap()
            .columns
            .iter()
            .flat_map(|c| &c.groups)
            .count()
    };
    let before = groups(&game);
    game.set_encounter(true, None).unwrap();
    assert_eq!((before, groups(&game)), (0, 1));
}

#[test]
fn a_list_offers_each_entrys_action_with_why_not() {
    let game = world(GAME, 1);
    let (hero, other) = (id(&game, "hero"), id(&game, "other"));
    let sheet = game
        .sheet_for("being", hero, Some("pack"), Viewer::player(Some(hero)))
        .unwrap();
    let PartModel::List {
        entries, filters, ..
    } = parts(&sheet)[0]
    else {
        panic!("{sheet:#?}");
    };
    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["Stone", "Feather"]);
    assert_eq!(entries[0].group.as_deref(), Some("Heavy"));
    assert_eq!(entries[0].filters, ["heavy"]);
    assert!(entries[1].filters.is_empty());
    assert_eq!(filters[0].label, "Heavy");
    assert_eq!(entries[0].cells[0].text, "10");
    assert_eq!(entries[0].cells[0].path, "pack/pack/things/e4/weight");
    assert_eq!(entries[0].actions[0].label, "Drop Stone");
    assert_eq!(
        entries[0].actions[0].unavailable.as_deref(),
        Some("It is stuck.")
    );
    assert_eq!(entries[1].actions[0].unavailable, None);

    // Another sees what is in the pack, and has no buttons for it.
    let theirs = game
        .sheet_for("being", hero, Some("pack"), Viewer::player(Some(other)))
        .unwrap();
    let PartModel::List { entries, .. } = parts(&theirs)[0] else {
        panic!("{theirs:#?}");
    };
    assert!(entries.iter().all(|e| e.actions.is_empty()));
}

/// A figure's slots, with what each holds, and a worn picture only while it
/// holds something; and a container's list, named together (see Sheets in
/// DSL.md).
#[test]
fn a_figure_shows_each_slot_at_its_anchor() {
    let game_text = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "gear" {}
entity_type "being" {
  slot "body" {
    holds = gear
  }
  slot "hand" {
    holds = gear
  }
  container "rings" {
    holds = gear
  }
}
sheet "being" {
  subject_type = being
  theme        = "fig"
  page "p" {
    label = "P"
    group "g" {
      figure "body" {
        image = "figure.svg"
        slot "body" {
          label  = "Armour"
          anchor = "torso"
          worn   = "jerkin.svg"
        }
        slot "hand" {
          anchor = "hand-right"
          side   = "right"
          worn   = "jerkin.svg"
        }
        slot "rings" {
          anchor = "hand-right"
        }
      }
    }
  }
}
scenario "t" {
  name    = "T"
  system  = s
  players = [hero]
}
entity "home" {
  type = place
}
entity "hero" {
  type     = being
  name     = "Hero"
  location = home
}
entity "leather" {
  type        = gear
  name        = "Leather"
  description = "Supple."
  location    = hero
  holder      = "body"
}
entity "gold_ring" {
  type        = gear
  name        = "Gold ring"
  description = "Warm."
  location    = hero
  holder      = "rings"
}
entity "iron_ring" {
  type     = gear
  name     = "Iron ring"
  location = hero
  holder   = "rings"
}
"#;
    let svg = r#"<svg><g id="torso"/><g id="hand-right"/></svg>"#;
    let files = [
        ("systems/s/game.charmrpg", game_text),
        ("themes/fig/theme.charmrpg", "theme \"fig\" {}\n"),
        ("themes/fig/figure.svg", svg),
        ("themes/fig/jerkin.svg", svg),
    ];
    let defs =
        charming_rpg_dsl::load_sources(&files, true).unwrap_or_else(|f| panic!("{}", f.render()));
    let game =
        Game::create_seeded(defs, MemoryStorage::default(), Box::new(FixedClock(0)), 1).unwrap();
    let hero = id(&game, "hero");
    let sheet = game
        .sheet_for("being", hero, None, Viewer::player(Some(hero)))
        .unwrap();
    let PartModel::Figure { image, slots, .. } = parts(&sheet)[0] else {
        panic!("{sheet:#?}");
    };
    assert_eq!(
        (image.theme.as_str(), image.file.as_str()),
        ("fig", "figure.svg")
    );
    let body = &slots[0];
    assert_eq!(
        (body.label.as_str(), body.holds.text.as_str()),
        ("Armour", "Leather")
    );
    assert!(body.filled && body.worn.is_some());
    assert_eq!(body.description.as_deref(), Some("Supple."));
    let hand = &slots[1];
    assert_eq!(
        (hand.anchor.as_str(), hand.holds.text.as_str()),
        ("hand-right", "—")
    );
    assert!(!hand.filled && hand.worn.is_none());
    let rings = &slots[2];
    assert_eq!(rings.holds.text, "Gold ring, Iron ring");
    assert!(rings.filled);
    assert_eq!(rings.description, None, "a tooltip only of one");
}

#[test]
fn a_preview_shows_what_a_command_would_do_and_does_nothing() {
    let game = world(GAME, 1);
    let (hero, other) = (id(&game, "hero"), id(&game, "other"));
    let before = game.world().clone();
    let sheet = game
        .sheet_for("being", hero, Some("next"), Viewer::player(Some(other)))
        .unwrap();
    let previews: Vec<_> = parts(&sheet)
        .into_iter()
        .filter_map(|p| match p {
            PartModel::Preview { rows, error, .. } => Some((rows.clone(), error.clone())),
            _ => None,
        })
        .collect();
    let rows: Vec<(String, String, String)> = previews[0]
        .0
        .iter()
        .map(|r| (r.label.clone(), r.before.clone(), r.after.clone()))
        .collect();
    // What the viewer may not see is left out.
    assert_eq!(
        rows,
        [
            ("Strength".to_string(), "14".to_string(), "16".to_string()),
            ("STR MOD".to_string(), "2".to_string(), "3".to_string()),
        ]
    );
    // Dice would tell what is to come.
    assert!(previews[1].1.as_deref().unwrap().contains("left to chance"));
    assert_eq!(game.world(), &before);
}

#[test]
fn a_note_is_written_by_its_player_and_on_the_timeline() {
    let mut game = world(GAME, 1);
    let (hero, other) = (id(&game, "hero"), id(&game, "other"));
    let note = || charming_rpg_engine::world::Value::String("Find the sword.".into());
    let refused = game
        .write_as_player(hero, "NOTES", note(), Viewer::player(Some(other)))
        .unwrap();
    assert!(
        matches!(refused, charming_rpg_engine::Outcome::Rejected { .. }),
        "{refused:?}"
    );
    let refused = game
        .write_as_player(hero, "STR", note(), Viewer::player(Some(hero)))
        .unwrap();
    assert!(matches!(
        refused,
        charming_rpg_engine::Outcome::Rejected { .. }
    ));
    let done = game
        .write_as_player(hero, "NOTES", note(), Viewer::player(Some(hero)))
        .unwrap();
    assert!(
        matches!(done, charming_rpg_engine::Outcome::Accepted { .. }),
        "{done:?}"
    );
    let e = game
        .explain(hero, "NOTES", Viewer::player(Some(hero)))
        .unwrap();
    assert_eq!(e.value, "Find the sword.");
    let Explained::Stored { latest, .. } = e.start else {
        panic!("{e:?}");
    };
    assert_eq!(latest.unwrap().cause, "written by Hero's player");
}

#[test]
fn a_note_is_kept_as_plain_text_however_it_is_written() {
    // Held by the engine, so a client other than the server's is held too
    let mut game = world(GAME, 1);
    let hero = id(&game, "hero");
    let text = |t: &str| charming_rpg_engine::world::Value::String(t.into());
    let refused = game
        .write_as_player(
            hero,
            "NOTES",
            text("<i>secret</i>"),
            Viewer::player(Some(hero)),
        )
        .unwrap();
    let charming_rpg_engine::Outcome::Rejected { reason } = refused else {
        panic!("{refused:?}");
    };
    assert!(reason.contains("`<i` would read as markup"), "{reason}");
    // The GM writing it through the same door is held the same way
    let refused = game
        .write_as_player(hero, "NOTES", text("bell\u{7}"), Viewer::gm(None))
        .unwrap();
    assert!(matches!(
        refused,
        charming_rpg_engine::Outcome::Rejected { .. }
    ));
    let done = game
        .write_as_player(hero, "NOTES", text("a\r\nb"), Viewer::player(Some(hero)))
        .unwrap();
    assert!(
        matches!(done, charming_rpg_engine::Outcome::Accepted { .. }),
        "{done:?}"
    );
    let e = game
        .explain(hero, "NOTES", Viewer::player(Some(hero)))
        .unwrap();
    assert_eq!(e.value, "a\nb");
}

/// A `repeat` goes over a selector as a panel's list does: the hero's sheet
/// lists every other being, by a `select`, as the viewer sees them (see
/// Sheets in docs/dsl/sheets.md).
#[test]
fn a_repeat_goes_over_a_selector() {
    let game = world(GAME, 1);
    let [hero, other] = ["hero", "other"].map(|k| id(&game, k));
    let page = game
        .sheet_for("being", hero, Some("pack"), Viewer::gm(None))
        .unwrap();
    let path = format!("pack/others/e{}", other.0);
    assert_eq!(cell(&page, &path).text, "Other");
    let both = GAME.replace(
        "        select {\n          from  = being\n          where = each != subject\n        }",
        "        for_each = [subject]\n        select {\n          from = being\n        }",
    );
    let refused = charming_rpg_dsl::load_sources(&[("game.charmrpg", both.as_str())], true)
        .err()
        .map(|f| f.render())
        .unwrap_or_default();
    assert!(
        refused.contains("give it `for_each` or a `select` block, not both"),
        "{refused}"
    );
}
