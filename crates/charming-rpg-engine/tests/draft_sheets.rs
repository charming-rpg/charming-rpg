//! The sheet beside the steps of making a character (see The sheet in character creation
//! in docs/engine/sheets.md), on Dicey's rules with a sheet in place of its view.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::draft::{self, Request};
use charming_rpg_engine::sheet::{Cell, GroupModel, PartModel, SheetModel};

mod support;
use support::content;

const SHEET: &str = r#"
sheet "hero_sheet" {
  subject_type = hero

  page "main" {
    label = "Main"

    group "scores" {
      label  = "Attributes"
      layout = "badges"
      stat "brawn" {
        value = subject.BRAWN
      }
      stat "grit" {
        value = subject.GRIT
      }
    }
    group "standing" {
      label = "Standing"
      row "stamina" {
        value = subject.STAMINA
      }
      row "life" {
        value = subject.LIFE
      }
      row "purse" {
        label = "Coin"
        value = subject.PURSE + 0
      }
      row "weapon" {
        label = "Weapon"
        value = subject.weapon.name
      }
    }
    group "chosen" {
      label = "Chosen so far"
      when  = drafting
      row "left" {
        label = "Coin left"
        value = draft.left.coin
      }
    }
  }

  page "later" {
    label = "Later"
    group "later" {
      row "nerve" {
        value = subject.NERVE
      }
    }
  }
}
"#;

/// Dicey, its process showing `hero_sheet`'s main page.
fn dicey() -> GameDefinition {
    let mut files: Vec<(String, String)> = Vec::new();
    for path in charming_rpg_dsl::hcl_files(&content("systems/dicey")).unwrap() {
        let mut text = std::fs::read_to_string(&path).unwrap();
        text = text.replace(
            "  sheet   = character_sheet\n",
            "  sheet   = hero_sheet\n  sheet_pages = [main]\n",
        );
        files.push((path.display().to_string(), text));
    }
    files.push(("sheet.charmrpg".into(), SHEET.into()));
    let sources: Vec<(&str, &str)> = files
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    charming_rpg_dsl::load_sources(&sources, false).unwrap_or_else(|f| panic!("{}", f.render()))
}

fn groups(sheet: &SheetModel) -> Vec<&GroupModel> {
    sheet.columns.iter().flat_map(|c| &c.groups).collect()
}

fn cell<'s>(sheet: &'s SheetModel, path: &str) -> &'s Cell {
    groups(sheet)
        .into_iter()
        .flat_map(|g| &g.parts)
        .find_map(|p| match p {
            PartModel::Stat { value, .. } | PartModel::Row { value, .. } if value.path == path => {
                Some(value)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no {path}: {sheet:#?}"))
}

fn value(id: &str, n: i64) -> Request {
    Request::Value {
        id: id.into(),
        value: Decimal::from_int(n).unwrap(),
    }
}

#[test]
fn a_draft_has_the_sheet_of_play_with_what_only_a_draft_shows() {
    let game = dicey();
    let made = draft::new_draft(&game, 1).unwrap();
    let sheet = draft::sheet(&game, &made, None, false).unwrap();
    assert_eq!(sheet.page, "main");
    // Only the pages the process names.
    let tabs: Vec<&str> = sheet.pages.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(tabs, ["main"]);
    let names: Vec<&str> = groups(&sheet).iter().map(|g| g.name.as_str()).collect();
    assert_eq!(names, ["scores", "standing", "chosen"]);

    // Each group knows the steps which fill it.
    assert_eq!(groups(&sheet)[0].steps, ["attributes"]);
    assert!(groups(&sheet)[1].steps.contains(&"attributes".to_string()));
    assert!(groups(&sheet)[1].steps.contains(&"coin".to_string()));

    // No weapon is chosen yet, so it is still to choose, and says where;
    // the purse starts at 0, which is a value.
    let weapon = cell(&sheet, "main/standing/weapon");
    assert_eq!(weapon.text, "To choose");
    assert_eq!(weapon.step.as_deref(), Some("weapon"));
    assert!(weapon.error.is_none());
    // Not its key, before it has a name.
    assert_eq!(sheet.title, "Unnamed");
    // Gone past with none chosen, a weapon is no longer to choose.
    let mut passed = made;
    passed.reached.push("armour".into());
    let sheet = draft::sheet(&game, &passed, None, false).unwrap();
    assert_eq!(cell(&sheet, "main/standing/weapon").text, "—");
    assert_eq!(cell(&sheet, "main/standing/purse").text, "0");
    assert_eq!(cell(&sheet, "main/chosen/left").text, "0");
}

#[test]
fn a_preview_marks_each_cell_it_changes() {
    let game = dicey();
    let made = draft::new_draft(&game, 1).unwrap();
    let after = draft::preview_sheet(&game, &made, "attributes", &value("GRIT", 3), None).unwrap();
    let grit = cell(&after, "main/scores/grit");
    assert_eq!((grit.text.as_str(), grit.was.as_deref()), ("3", Some("1")));
    let stamina = cell(&after, "main/standing/stamina");
    assert_eq!(
        (stamina.text.as_str(), stamina.was.as_deref()),
        ("14", Some("10"))
    );
    assert_eq!(cell(&after, "main/scores/brawn").was, None);
    // The draft itself is unchanged.
    let now = draft::sheet(&game, &made, None, false).unwrap();
    assert_eq!(cell(&now, "main/scores/grit").text, "1");
}

#[test]
fn a_library_character_has_its_sheet_read_only() {
    let game = dicey();
    let finished = draft::Finished {
        name: "Ash".into(),
        entity_type: "hero".into(),
        attributes: [(
            "GRIT".to_string(),
            charming_rpg_engine::world::Value::whole(4),
        )]
        .into(),
        items: Vec::new(),
        portrait: None,
    };
    let sheet = draft::finished_sheet(&game, &finished, None).unwrap();
    assert_eq!(sheet.title, "Ash");
    assert_eq!(cell(&sheet, "main/scores/grit").text, "4");
    // Not being made, so nothing only a draft shows.
    let names: Vec<&str> = groups(&sheet).iter().map(|g| g.name.as_str()).collect();
    assert_eq!(names, ["scores", "standing"]);
}

#[test]
fn review_shows_what_finishing_changes() {
    let game = dicey();
    let made = draft::new_draft(&game, 1).unwrap();
    let now = draft::sheet(&game, &made, None, false).unwrap();
    let done = draft::sheet(&game, &made, None, true).unwrap();
    let life = cell(&done, "main/standing/life");
    assert_eq!(life.text, cell(&now, "main/standing/stamina").text);
    assert_eq!(
        life.was.as_deref(),
        Some(cell(&now, "main/standing/life").text.as_str())
    );
    // Dicey's finish sets Life from Stamina, the character's own, so it says
    // only when.
    assert_eq!(life.because.as_deref(), Some("set when you finish"));
}

/// A score bought from a table, which finishing then raises past the
/// table's end, as a race's bonus does: Review works out what was spent
/// from the score bought, not the score finished.
#[test]
fn review_spends_what_was_bought_not_what_finishing_makes() {
    let text = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "STR" {
    type    = number
    default = 8
    short   = "Strong."
  }
}
table "costs" {
  key  = "SCORE"
  rows = [{ SCORE = 8, COST = 0 }, { SCORE = 9, COST = 1 }, { SCORE = 10, COST = 2 }]

  column "SCORE" {
    type = number
  }
  column "COST" {
    type = number
  }
}
sheet "being" {
  subject_type = being
  page "p" {
    label = "P"
    group "g" {
      row "str" {
        value = subject.STR + 0
      }
      row "left" {
        value = draft.left.points
      }
    }
  }
}
choice_process "making" {
  label   = "Make one"
  creates = being
  sheet   = being
  budget "points" {
    short = "For Strength."
    total = 2
  }
  step "name" {
    kind      = "text"
    label     = "Name"
    short     = "Who?"
    attribute = self.name
  }
  step "scores" {
    kind  = "assign"
    label = "Scores"
    min   = 8
    max   = 10
    cost  = { points = table.costs[this.value].COST }
    option "STR" {}
  }
  finish {
    STR = self.STR + 2
  }
}
"#;
    let game = charming_rpg_dsl::load_sources(&[("s.charmrpg", text)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let mut made = draft::new_draft(&game, 1).unwrap();
    draft::choose(&game, &mut made, "scores", &value("STR", 10)).unwrap();
    let done = draft::sheet(&game, &made, None, true).unwrap();
    assert_eq!(cell(&done, "p/g/str").text, "12");
    assert_eq!(cell(&done, "p/g/left").text, "0");
}

/// A value worked out from scores not given yet waits on them, while any of
/// them is, through the derived values it reads. A score itself is to
/// choose; what is worked out from it needs the step.
#[test]
fn what_is_handed_out_is_to_choose_until_given() {
    let text = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "STR" {
    type    = number
    default = 8
    short   = "Strong."
  }
  attribute "DEX" {
    type    = number
    default = 8
    short   = "Quick."
  }
  derived "STR_MOD" {
    value = floor((self.STR - 10) / 2)
  }
}
sheet "being" {
  subject_type = being
  page "p" {
    label = "P"
    group "g" {
      row "str" {
        value = subject.STR_MOD
      }
      row "dex" {
        value = subject.DEX + 0
      }
    }
  }
}
choice_process "making" {
  label   = "Make one"
  creates = being
  sheet   = being
  step "name" {
    kind      = "text"
    label     = "Name"
    short     = "Who?"
    attribute = self.name
  }
  step "scores" {
    kind   = "assign"
    label  = "Scores"
    values = [15, 8]
    min    = 8
    max    = 15
    option "STR" {}
    option "DEX" {}
  }
}
"#;
    let game = charming_rpg_dsl::load_sources(&[("s.charmrpg", text)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let mut made = draft::new_draft(&game, 1).unwrap();
    let sheet = draft::sheet(&game, &made, None, false).unwrap();
    assert_eq!(cell(&sheet, "p/g/str").text, "Needs Scores");
    assert_eq!(cell(&sheet, "p/g/str").step.as_deref(), Some("scores"));
    assert_eq!(cell(&sheet, "p/g/dex").text, "To choose");
    draft::choose(&game, &mut made, "scores", &value("STR", 15)).unwrap();
    let sheet = draft::sheet(&game, &made, None, false).unwrap();
    assert_eq!(cell(&sheet, "p/g/str").text, "2");
    // The step is begun, and Dexterity is still to give.
    assert_eq!(cell(&sheet, "p/g/dex").text, "To choose");
}

/// An `assign` option it does not offer is not waiting to be given: a
/// value which reads it waits on the step still to choose, not on the one
/// done (A sixth play, 3, in the play-test reviews of a fifth edition game, where Strength
/// said "Needs Background increases" once the increases were given).
#[test]
fn an_option_not_offered_is_not_waited_on() {
    let text = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "STR" {
    type    = number
    default = 8
    short   = "Strong."
  }
  attribute "STR_UP" {
    type    = number
    default = 0
    short   = "Stronger."
  }
  attribute "DEX_UP" {
    type    = number
    default = 0
    short   = "Quicker."
  }
  attribute "STRONG" {
    type    = bool
    default = false
    short   = "Born strong."
  }
  derived "STR_TOTAL" {
    value = self.STR_UP + self.STR
  }
}
sheet "being" {
  subject_type = being
  page "p" {
    label = "P"
    group "g" {
      row "str" {
        value = subject.STR_TOTAL
      }
    }
  }
}
choice_process "making" {
  label   = "Make one"
  creates = being
  sheet   = being
  step "name" {
    kind      = "text"
    label     = "Name"
    short     = "Who?"
    attribute = self.name
  }
  step "raise" {
    kind  = "assign"
    label = "Raise"
    min   = 0
    max   = 2
    option "STR_UP" {
      when = self.STRONG
    }
    option "DEX_UP" {}
  }
  step "scores" {
    kind   = "assign"
    label  = "Scores"
    values = [15]
    min    = 8
    max    = 15
    option "STR" {}
  }
}
"#;
    let game = charming_rpg_dsl::load_sources(&[("s.charmrpg", text)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let mut made = draft::new_draft(&game, 1).unwrap();
    draft::choose(&game, &mut made, "raise", &value("DEX_UP", 2)).unwrap();
    // A later choice tidies away what the step does not offer
    let named = Request::Text { text: "Pip".into() };
    draft::choose(&game, &mut made, "name", &named).unwrap();
    let sheet = draft::sheet(&game, &made, None, false).unwrap();
    assert_eq!(cell(&sheet, "p/g/str").text, "Needs Scores");
    assert_eq!(cell(&sheet, "p/g/str").step.as_deref(), Some("scores"));
}

/// A value of the draft's sheet worked out by a formula is explained by its
/// path, as play's is.
#[test]
fn a_draft_value_is_explained_by_its_path() {
    let game = dicey();
    let made = draft::new_draft(&game, 1).unwrap();
    let e = draft::explain(&game, &made, "main/standing/purse").unwrap();
    assert_eq!(e.value, "0");
    let charming_rpg_engine::explain::Explained::Derived { reads, .. } = &e.start else {
        panic!("{e:?}");
    };
    assert!(
        reads
            .iter()
            .any(|r| r.attribute.as_deref() == Some("PURSE")),
        "{reads:?}"
    );
    // One attribute is explained as that attribute.
    let e = draft::explain(&game, &made, "main/scores/grit").unwrap();
    assert_eq!(e.attribute, "GRIT");
    assert!(draft::explain(&game, &made, "main/nowhere").is_err());
}

/// A process showing a view, whose derived value reads what a step has not
/// given yet.
const UNGIVEN: &str = r#"
system "s" {
  name    = "S"
  version = "0.1.0"
}
entity_type "hero" {
  attribute "STR" {
    type  = number
    short = "How strong."
  }
  derived "MOD" {
    label = "Strength modifier"
    value = floor((self.STR - 10) / 2)
  }
}
panel "stats" {
  kind = "attributes"
}
view "sheet" {
  subject_type = hero
  panels       = [stats]
}
choice_process "making" {
  label   = "Make one"
  creates = hero
  sheet   = sheet
  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.name
  }
  step "abilities" {
    kind   = "assign"
    label  = "Scores"
    values = [15, 8]
    min    = 8
    max    = 15
    option "STR" {}
  }
}
"#;

#[test]
fn a_value_not_yet_given_shows_a_dash_in_a_view_and_the_draft_goes_on() {
    let game = charming_rpg_dsl::load_sources(&[("system.charmrpg", UNGIVEN)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let mut d = draft::new_draft(&game, 1).unwrap();
    let view = draft::view(&game, &d).unwrap();
    let row = |view: &draft::DraftView| {
        let row = view.sheet.iter().find(|r| r.label == "Strength modifier");
        row.unwrap().value.clone()
    };
    assert_eq!(row(&view), "\u{2014}");
    assert_eq!(view.errors.len(), 1, "{:?}", view.errors);
    assert!(
        view.errors[0].starts_with("Strength modifier: `self.STR` is nothing"),
        "{:?}",
        view.errors
    );
    let strength = Request::Value {
        id: "STR".into(),
        value: Decimal::from_int(15).unwrap(),
    };
    draft::choose(&game, &mut d, "abilities", &strength).unwrap();
    let view = draft::view(&game, &d).unwrap();
    assert_eq!(row(&view), "2");
    assert!(view.errors.is_empty(), "{:?}", view.errors);
}

/// A `text` step of several lines keeps them, as a player's notes are kept,
/// a new line sent as `\r\n` kept as `\n`, and refuses markup and what is
/// too long; a step of one line still takes one line (see Choice processes
/// in docs/dsl/choice-processes.md, and Notes in ENGINE.md).
#[test]
fn a_text_step_of_several_lines_is_kept_as_a_note_is() {
    let text = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "hero" {
  attribute "STORY" {
    type    = string
    default = ""
  }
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
  step "story" {
    kind       = "text"
    label      = "Story"
    attribute  = self.STORY
    multiline  = true
    max_length = 40
    required   = false
  }
}
view "hero" {
  subject = viewer
  panels  = []
}
"#;
    let game = charming_rpg_dsl::load_sources(&[("s.charmrpg", text)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let mut made = draft::new_draft(&game, 1).unwrap();
    let write = |made: &mut draft::Draft, step: &str, text: &str| {
        let request = Request::Text { text: text.into() };
        draft::choose(&game, made, step, &request).map(|_| ())
    };
    let refused = |r: Result<(), draft::DraftError>| match r {
        Err(draft::DraftError::Refused(m)) => m,
        other => panic!("not refused: {other:?}"),
    };
    assert_eq!(
        refused(write(&mut made, "name", "Pip\nSqueak")),
        "Name is one line of text, without tabs or other control characters"
    );
    write(&mut made, "name", "Pip").unwrap();

    write(
        &mut made,
        "story",
        "From the *marsh*.\r\n\r\n- a net\n\t- a boat",
    )
    .unwrap();
    let view = draft::view(&game, &made).unwrap();
    let story = view.steps.iter().find(|s| s.id == "story").unwrap();
    assert!(story.multiline);
    assert_eq!(story.max_length, Some(40));
    assert_eq!(
        story.text.as_deref(),
        Some("From the *marsh*.\n\n- a net\n\t- a boat")
    );
    // The name's step says nothing of lines
    assert!(
        !view
            .steps
            .iter()
            .find(|s| s.id == "name")
            .unwrap()
            .multiline
    );

    assert_eq!(
        refused(write(&mut made, "story", "Born <b>bold</b>")),
        "Story is plain text, and `<b` would read as markup, which is not kept. Put a space after the `<`, or leave it out."
    );
    assert_eq!(
        refused(write(&mut made, "story", &"a".repeat(41))),
        "Story can be at most 40 characters, and this is 41."
    );
    // Kept as it was, and on the character made
    write(&mut made, "story", "HP < 5, and <3").unwrap();
    let done = draft::finish(&game, &made).unwrap();
    assert_eq!(
        done.attributes.get("STORY"),
        Some(&charming_rpg_engine::world::Value::String(
            "HP < 5, and <3".into()
        ))
    );
}
