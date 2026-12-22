//! Sheets and themes (see Sheets in docs/dsl/sheets.md): each component held to its form, and
//! a theme's files to being only pictures and styles.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;
use charming_rpg_dsl::model::{ButtonDoes, ComponentKind, FormKind, SheetPart};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "origin" {}
entity_type "being" {
  attribute "STR" {
    type    = number
    default = 10
  }
  attribute "ORIGIN" {
    type    = origin
    default = null
  }
  slot "hand" {
    holds = being
  }
}
action "wave" {
  actor = being
  label = "Wave"
}
"#;

const THEME: &str = r#"
theme "plain" {
  css = "plain.css"
  shape "shield" {
    image = "shapes.svg"
  }
  mark "trained" {
    label  = "Trained"
    symbol = "shapes.svg#gem"
  }
  source "origin" {
    type  = origin
    label = "Origin"
  }
  source "class" {
    type  = class
    label = "Class"
  }
}
"#;

const SVG: &str =
    r##"<svg xmlns="http://www.w3.org/2000/svg"><g id="gem"/><g id="hand-right"/></svg>"##;

/// The errors of a game with this sheet, and the theme.
fn errors_with(sheet: &str, svg: &str, css: &str) -> String {
    let files = [
        ("systems/s/game.charmrpg", GAME),
        ("systems/s/sheet.charmrpg", sheet),
        ("themes/plain/theme.charmrpg", THEME),
        ("themes/plain/shapes.svg", svg),
        ("themes/plain/plain.css", css),
    ];
    match load_sources(&files, false) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

fn errors(sheet: &str) -> String {
    errors_with(sheet, SVG, ".sheet-stat { color: red; }")
}

fn sheet(group: &str) -> String {
    format!(
        r#"
sheet "being" {{
  subject_type = being
  theme        = "plain"
  page "main" {{
    label = "Main"
    group "g" {{
      {group}
    }}
  }}
}}
"#
    )
}

#[test]
fn a_sheet_with_its_theme_loads() {
    let text = sheet(
        r#"
      stat {
        value = subject.STR
        shape = "shield"
      }
      repeat {
        for_each = [1, 2]
        row {
          value  = each
          mark   = each > 1 ? "trained" : null
          source = subject.ORIGIN
        }
      }
      figure "body" {
        image = "shapes.svg"
        slot "hand" {
          anchor = "hand-right"
        }
      }"#,
    );
    let files = [
        ("systems/s/game.charmrpg", GAME),
        ("systems/s/sheet.charmrpg", text.as_str()),
        ("themes/plain/theme.charmrpg", THEME),
        ("themes/plain/shapes.svg", SVG),
        ("themes/plain/plain.css", ".a {}"),
    ];
    let game = load_sources(&files, false).unwrap_or_else(|f| panic!("{}", f.render()));
    let theme = game.theme("plain").unwrap();
    assert_eq!(theme.chain[0].css.as_deref(), Some("plain.css"));
    assert_eq!(theme.pictures[0].ids, ["gem", "hand-right"]);
    // A shared theme colours types other games have; only this game's are
    // kept.
    let sources: Vec<&str> = theme.sources.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(sources, ["origin"]);
    // The theme's files are not kept with the sources.
    assert!(
        game.sources
            .files
            .iter()
            .all(|f| f.path.ends_with(".charmrpg"))
    );
}

#[test]
fn components_are_held_to_their_form() {
    let e = errors(&sheet(
        r#"
      row {
        value = subject.STR
        mark  = "chosen"
      }
      stat {
        value = subject.STR
        shape = "star"
        format = "loud"
      }
      track {
        value = subject.STR
      }
      repeat {
        for_each = subject.STR
        row {
          value = each
        }
      }
      figure {
        image = "shapes.svg"
        slot "hand" {
          anchor = "hand-left"
        }
      }"#,
    ));
    assert!(e.contains("theme `plain` has no mark `chosen`"), "{e}");
    assert!(e.contains("theme `plain` has no shape `star`"), "{e}");
    assert!(
        e.contains("`format` must be \"plain\", \"signed\", \"dice\", \"distance\" or \"count\""),
        "{e}"
    );
    assert!(
        e.contains("a track needs `max`, unless what it shows is an attribute with a `max`"),
        "{e}"
    );
    assert!(e.contains("`for_each` goes over a list"), "{e}");
    assert!(e.contains("has no element with id `hand-left`"), "{e}");
}

#[test]
fn names_in_a_sheet_are_unique() {
    let text = r#"
sheet "being" {
  subject_type = being
  page "main" {
    label = "Main"
    group "g" {
      row "a" {
        value = 1
      }
      row "a" {
        value = 2
      }
    }
    group "g" {}
  }
  page "main" {
    label = "Again"
  }
}
"#;
    let e = errors(text);
    assert!(e.contains("two parts here are called `a`"), "{e}");
    assert!(e.contains("page `main` has two groups called `g`"), "{e}");
    assert!(
        e.contains("sheet `being` has two pages called `main`"),
        "{e}"
    );
}

#[test]
fn a_detail_cannot_show_its_own_sheet() {
    let text = r#"
sheet "being" {
  subject_type = being
  page "main" {
    label = "Main"
    group "g" {
      list {
        items  = [subject.hand]
        detail = being
      }
    }
  }
}
"#;
    assert!(errors(text).contains("shows itself, through"));
}

#[test]
fn a_list_action_needs_an_input_for_the_entry() {
    let e = errors(&sheet(
        r#"
      list {
        items  = [subject.hand]
        action = wave
      }"#,
    ));
    assert!(
        e.contains("action `wave` has no input to give each entry to"),
        "{e}"
    );
}

#[test]
fn a_figure_needs_a_theme() {
    let text = r#"
sheet "being" {
  subject_type = being
  page "main" {
    label = "Main"
    group "g" {
      figure {
        image = "body.svg"
      }
    }
  }
}
"#;
    assert!(errors(text).contains("a figure is a picture of the sheet's theme"));
}

#[test]
fn a_theme_is_only_pictures_and_styles() {
    let ok = sheet("row {\n value = 1\n}");
    let e = errors_with(&ok, "<svg onload=\"x()\"></svg>", ".a {}");
    assert!(
        e.contains("picture `shapes.svg` of the theme cannot be used"),
        "{e}"
    );
    assert!(e.contains("event attribute"), "{e}");
    let e = errors_with(&ok, SVG, "} body { display: none }");
    assert!(e.contains("stylesheet `plain.css` cannot be used"), "{e}");
    let missing = ok.replace("\"plain\"", "\"fancy\"");
    assert!(errors(&missing).contains("there is no theme `fancy`"));
}

#[test]
fn a_theme_file_which_cannot_be_read_says_so() {
    // It was said not to be there, so the author looked for a missing file
    let root = std::env::temp_dir().join(format!("charming-sheets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let system = root.join("systems/s");
    let theme = root.join("themes/plain");
    std::fs::create_dir_all(&system).unwrap();
    std::fs::create_dir_all(&theme).unwrap();
    std::fs::write(system.join("game.charmrpg"), GAME).unwrap();
    std::fs::write(system.join("sheet.charmrpg"), sheet("row {\n value = 1\n}")).unwrap();
    std::fs::write(theme.join("theme.charmrpg"), THEME).unwrap();
    std::fs::write(theme.join("shapes.svg"), SVG).unwrap();
    // There, but a folder
    std::fs::create_dir(theme.join("plain.css")).unwrap();
    let render = || match charming_rpg_dsl::load_system(&system) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    };
    let e = render();
    assert!(
        e.contains("the theme's file `plain.css` cannot be read: "),
        "{e}"
    );
    assert!(!e.contains("has no file"), "{e}");
    // Not there at all
    std::fs::remove_dir(theme.join("plain.css")).unwrap();
    let e = render();
    assert!(e.contains("the theme has no file `plain.css`"), "{e}");
    std::fs::write(theme.join("plain.css"), ".a {}").unwrap();
    assert_eq!(render(), "");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_view_shows_panels_or_a_sheet() {
    let text = r#"
sheet "being" {
  subject_type = being
  page "main" {
    label = "Main"
  }
}
panel "p" {
  kind = "attributes"
}
view "v" {
  subject_type = being
  sheet        = being
  panels       = [p]
}
"#;
    assert!(errors(text).contains("has both `panels` and a `sheet`"));
}

#[test]
fn a_panels_text_is_checked_against_what_its_views_show() {
    // dicey's creation panel read five attributes dicey never declared, and
    // nothing said so.
    let panel = |text: &str| {
        format!(
            r#"
panel "p" {{
  kind = "summary"
  text = "{text}"
}}
view "v" {{
  subject_type = being
  panels       = [p]
}}
"#
        )
    };
    let out = errors(&panel("${subject.STEP} steps"));
    assert!(out.contains("STEP"), "{out}");
    assert_eq!(errors(&panel("${subject.STR} strength")), "");
    // Shown of two types, it has only what both have.
    let two = format!(
        "{}view \"w\" {{\n  subject_type = origin\n  panels       = [p]\n}}\n",
        panel("${subject.STR} strength")
    );
    assert!(errors(&two).contains("STR"), "{two}");
    // A mistake which is not about the subject is said once.
    let two = format!(
        "{}view \"w\" {{\n  subject_type = origin\n  panels       = [p]\n}}\n",
        panel("${nothing(1)}")
    );
    assert_eq!(
        errors(&two).matches("error:").count(),
        1,
        "{}",
        errors(&two)
    );
}

#[test]
fn only_an_assign_step_says_how_its_values_are_written() {
    let text = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {}
choice_process "making" {
  label   = "Make one"
  creates = being
  sheet   = nothing
  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.name
    format    = "signed"
  }
}
"#;
    let e = match load_sources(&[("s.charmrpg", text)], false) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    };
    assert!(e.contains("only an `assign` step has it"), "{e}");
}

#[test]
fn a_key_for_another_kind_of_step_is_reported() {
    // Every key is read whatever the kind, so these were once dropped
    let text = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {}
choice_process "making" {
  label   = "Make one"
  creates = being
  sheet   = nothing
  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.name
    dice      = "1d6"
    min       = 1
    option "BRAWN" {}
    option "WITS" {}
    require {
      condition = true
      reason    = "Never"
    }
  }
}
"#;
    let e = match load_sources(&[("s.charmrpg", text)], false) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    };
    for said in [
        "`dice` are what a `roll` step rolls, so only a `roll` step has it, not step `name`, a `text` step",
        "`min` is the least the step gives or takes, so only an `assign` or `choose` or `forget` step has it",
        "`require` is what a `choose` step's options need, so only a `choose` or `advance` or `forget` step has it",
    ] {
        assert!(e.contains(said), "{said}\n{e}");
    }
    // Once for each key, however many blocks
    assert_eq!(e.matches("`option` is").count(), 1, "{e}");
}

#[test]
fn players_write_only_what_says_so() {
    let text = GAME.replace(
        "    default = 10\n",
        "    default = 10\n    written_by = \"anyone\"\n",
    );
    let e = match load_sources(&[("s.charmrpg", text.as_str())], false) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    };
    assert!(e.contains("`written_by` can only be \"player\""), "{e}");
}

/// A sheet's `summary` is checked as its parts are.
#[test]
fn a_summary_is_checked() {
    let with = |summary: &str| {
        errors(
            &sheet(
                r#"
      row {
        value = subject.STR
      }"#,
            )
            .replace(
                "  theme        = \"plain\"\n",
                &format!("  theme        = \"plain\"\n  summary      = {summary}\n"),
            ),
        )
    };
    assert_eq!(with(r#""Strength ${subject.STR}""#), "");
    let e = with(r#""Strength ${subject.STRENGTH}""#);
    assert!(e.contains("STRENGTH"), "{e}");
}

/// A sheet with these forms beside its page.
fn forms(forms: &str) -> String {
    format!(
        r#"
sheet "being" {{
  subject_type = being
  theme        = "plain"
  page "main" {{
    label = "Main"
    group "g" {{
      row {{
        value = subject.STR
      }}
    }}
  }}
  {forms}
}}
"#
    )
}

#[test]
fn forms_load_beside_pages() {
    let text = forms(
        r#"
  line {
    track {
      value   = subject.STR
      max     = 20
      visible = false
    }
    stat {
      label = "STR"
      value = subject.STR
      when  = viewer != null
    }
    actions {
      action "wave" {
        action = wave
      }
    }
  }
  card {
    card {
      row {
        value = subject.STR
      }
    }
    list {
      items = [subject]
      column "str" {
        value = each.STR
      }
    }
  }
  badge {
    track {
      value = subject.STR
      max   = 20
    }
    chips {
      items = subject.STR > 10 ? ["Strong"] : []
      mark  = "trained"
    }
  }"#,
    );
    let files = [
        ("systems/s/game.charmrpg", GAME),
        ("systems/s/sheet.charmrpg", text.as_str()),
        ("themes/plain/theme.charmrpg", THEME),
        ("themes/plain/shapes.svg", SVG),
        ("themes/plain/plain.css", ".a {}"),
    ];
    let game = load_sources(&files, false).unwrap_or_else(|f| panic!("{}", f.render()));
    let sheet = game.sheet("being").unwrap();
    let kinds: Vec<&str> = sheet.forms.iter().map(|f| f.kind.noun()).collect();
    assert_eq!(kinds, ["line", "card", "badge"]);
    assert_eq!(sheet.form(FormKind::Line).unwrap().parts.len(), 3);
}

#[test]
fn a_form_holds_what_its_size_can_draw() {
    let e = errors(&forms(
        r#"
  line {
    list {
      items = [subject]
    }
    stat {
      value = subject.NOWHERE
    }
  }
  card {
    list {
      items = [subject]
      column "a" {
        value = 1
      }
      column "b" {
        value = 2
      }
      column "c" {
        value = 3
      }
      column "d" {
        value = 4
      }
    }
    journal {
      about = subject
    }
  }
  badge {
    track {
      value = subject.STR
      max   = 20
    }
    track {
      value = subject.STR
      max   = 20
    }
    stat {
      value = subject.STR
    }
    repeat {
      for_each = [1]
      chips {
        items = [each]
      }
    }
  }"#,
    ));
    assert!(e.contains("a `line` cannot hold a `list`"), "{e}");
    assert!(e.contains("NOWHERE"), "{e}");
    assert!(
        e.contains("a list in a `card` has at most 3 columns, and this has 4"),
        "{e}"
    );
    assert!(e.contains("a `card` cannot hold a `journal`"), "{e}");
    assert!(e.contains("a `badge` cannot hold a `stat`"), "{e}");
    assert!(e.contains("has 2 `track`s"), "{e}");
    assert!(e.contains("a `badge` cannot hold a `repeat`"), "{e}");
}

#[test]
fn a_form_reads_no_draft() {
    let e = errors(&forms(
        r#"
  line {
    row {
      value = drafting ? 1 : 2
    }
  }"#,
    ));
    assert!(e.contains("drafting"), "{e}");
}

#[test]
fn a_sheet_has_one_form_of_each_kind() {
    let e = errors(&forms(
        r#"
  line {
    row {
      value = subject.STR
    }
  }
  line {
    row {
      value = subject.STR
    }
  }
  badge "named" {
    track {
      value = subject.STR
      max   = 20
    }
  }"#,
    ));
    assert!(e.contains("sheet `being` has two `line` forms"), "{e}");
    assert!(e.contains("a `badge` has no name"), "{e}");
}

#[test]
fn a_page_is_not_called_as_a_form() {
    let e = errors(
        r#"
sheet "being" {
  subject_type = being
  page "badge" {
    label = "Badge"
    group "g" {
      row {
        value = subject.STR
      }
    }
  }
}
"#,
    );
    assert!(e.contains("a page cannot be called `badge`"), "{e}");
}

#[test]
fn a_type_has_one_sheet() {
    let page = r#"
  page "main" {
    label = "Main"
    group "g" {
      row {
        value = subject.STR
      }
    }
  }"#;
    let e = errors(&format!(
        "sheet \"one\" {{\n  subject_type = being\n{page}\n}}\nsheet \"two\" {{\n  subject_type = being\n{page}\n}}\n"
    ));
    assert!(
        e.contains("sheets `one` and `two` both show being entities"),
        "{e}"
    );
}

#[test]
fn a_form_reads_its_place() {
    let text = forms(
        r#"
  line {
    row {
      value = place.slot
      when  = place.name == "turns" && place.up
    }
  }
  card {
    row {
      value = place.actor
      when  = place.name != "target" || place.action != null
    }
  }"#,
    );
    assert_eq!(errors(&text), "");
    let e = errors(&forms(
        r#"
  line {
    row {
      value = place.slott
      when  = place.name == "turn"
    }
  }"#,
    ));
    assert!(e.contains("unknown name `slott`"), "{e}");
    assert!(e.contains("there is no place `turn`"), "{e}");
    assert!(e.contains("\"turns\", \"list\""), "{e}");
    // A page reads `place` too, which is null there.
    assert_eq!(
        errors(&sheet(
            r#"
      row {
        value = place == null ? "page" : place.name
      }"#
        )),
        ""
    );
}

#[test]
fn a_card_drawn_of_a_definition_reads_what_a_definition_has() {
    // What a thing made from it has, but where it is
    let ok = forms(
        r#"
  card {
    row {
      label = "Strength"
      value = subject.STR
      when  = place.name == "option"
    }
    text {
      value = subject.description
      when  = place.name == "option" && subject.name != ""
    }
    row {
      label = "Held by"
      value = subject.location
      when  = place.name != "option"
    }
  }"#,
    );
    assert_eq!(errors(&ok), "");
    let refused = |read: &str| {
        errors(&forms(&format!(
            r#"
  card {{
    card {{
      row {{
        label = "Where"
        value = {read}
      }}
      when = place.name == "option"
    }}
  }}"#
        )))
    };
    let e = refused("subject.location");
    assert!(
        e.contains("this is a definition, not an entity, so it has no `location`"),
        "{e}"
    );
    let e = refused("subject.hand");
    assert!(e.contains("so it has no `hand`"), "{e}");
    assert_eq!(refused("subject.STR"), "");
}

#[test]
fn a_sheet_offers_the_gms_commands_on_its_subject() {
    let commands = r#"
entity_type "rock" {}
command "push" {
  label = "Push"
  for   = being
  param "by" {
    type    = number
    default = 1
  }
}
command "crack" {
  label = "Crack"
  for   = rock
}
"#;
    let text = forms(
        r#"
  line {
    actions {
      action "wave" {
        action = wave
      }
      command "push" {
        label  = "Shove"
        inputs = { by = subject.STR }
      }
      command "nudge" {
        command = push
      }
    }
  }"#,
    );
    let game_text = format!("{GAME}{commands}");
    let files = [
        ("systems/s/game.charmrpg", game_text.as_str()),
        ("systems/s/sheet.charmrpg", text.as_str()),
        ("themes/plain/theme.charmrpg", THEME),
        ("themes/plain/shapes.svg", SVG),
        ("themes/plain/plain.css", ".a {}"),
    ];
    let game = load_sources(&files, false).unwrap_or_else(|f| panic!("{}", f.render()));
    let line = game.sheet("being").unwrap().form(FormKind::Line).unwrap();
    let SheetPart::Component(c) = &line.parts[0] else {
        panic!();
    };
    let ComponentKind::Actions { buttons } = &c.kind else {
        panic!();
    };
    let does: Vec<&ButtonDoes> = buttons.iter().map(|b| &b.does).collect();
    assert_eq!(
        does,
        [
            &ButtonDoes::Action("wave".into()),
            &ButtonDoes::Command("push".into()),
            &ButtonDoes::Command("push".into())
        ]
    );

    let wrong = forms(
        r#"
  line {
    actions {
      command "crack" {}
      command "push" {
        inputs = { far = 2 }
      }
      command "fly" {}
    }
  }"#,
    );
    let game_text = format!("{GAME}{commands}");
    let files = [
        ("systems/s/game.charmrpg", game_text.as_str()),
        ("systems/s/sheet.charmrpg", wrong.as_str()),
        ("themes/plain/theme.charmrpg", THEME),
        ("themes/plain/shapes.svg", SVG),
        ("themes/plain/plain.css", ".a {}"),
    ];
    let e = load_sources(&files, false)
        .map(|_| ())
        .unwrap_err()
        .render();
    assert!(
        e.contains("command `crack` is for rock entities, and sheet `being` shows being entities"),
        "{e}"
    );
    assert!(e.contains("command `push` has no param `far`"), "{e}");
    assert!(e.contains("fly"), "{e}");
}

#[test]
fn a_sheet_offers_the_gms_asks_of_its_subject() {
    let asks = r#"
entity_type "rock" {}
ask "check" {
  label    = "Check"
  for      = being
  question = "Check"
  param "dc" {
    type    = number
    default = 10
  }
}
ask "chip" {
  label    = "Chip"
  for      = rock
  question = "Chip"
}
"#;
    let text = forms(
        r#"
  line {
    actions {
      ask "check" {
        inputs = { dc = 15 }
      }
      ask "spot" {
        ask = check
      }
    }
  }"#,
    );
    let game_text = format!("{GAME}{asks}");
    let files = [
        ("systems/s/game.charmrpg", game_text.as_str()),
        ("systems/s/sheet.charmrpg", text.as_str()),
        ("themes/plain/theme.charmrpg", THEME),
        ("themes/plain/shapes.svg", SVG),
        ("themes/plain/plain.css", ".a {}"),
    ];
    let game = load_sources(&files, false).unwrap_or_else(|f| panic!("{}", f.render()));
    let line = game.sheet("being").unwrap().form(FormKind::Line).unwrap();
    let SheetPart::Component(c) = &line.parts[0] else {
        panic!();
    };
    let ComponentKind::Actions { buttons } = &c.kind else {
        panic!();
    };
    let does: Vec<&ButtonDoes> = buttons.iter().map(|b| &b.does).collect();
    assert_eq!(
        does,
        [
            &ButtonDoes::Ask("check".into()),
            &ButtonDoes::Ask("check".into())
        ]
    );

    let wrong = forms(
        r#"
  line {
    actions {
      ask "chip" {}
      ask "check" {
        inputs = { far = 2 }
      }
    }
  }"#,
    );
    let files = [
        ("systems/s/game.charmrpg", game_text.as_str()),
        ("systems/s/sheet.charmrpg", wrong.as_str()),
        ("themes/plain/theme.charmrpg", THEME),
        ("themes/plain/shapes.svg", SVG),
        ("themes/plain/plain.css", ".a {}"),
    ];
    let e = load_sources(&files, false)
        .map(|_| ())
        .unwrap_err()
        .render();
    assert!(
        e.contains("ask `chip` is for rock entities, and sheet `being` shows being entities"),
        "{e}"
    );
    assert!(e.contains("ask `check` has no param `far`"), "{e}");
}

#[test]
fn an_embedded_sheet_is_checked_and_never_shows_itself() {
    let other = r#"
entity_type "rock" {}
sheet "rock" {
  subject_type = rock
  page "rock" {
    label = "Rock"
    group "g" {
      sheet {
        sheet = loop
      }
    }
  }
}
sheet "loop" {
  subject_type = rock
  page "p" {
    label = "P"
    group "g" {
      sheet {
        sheet = rock
      }
    }
  }
}
"#;
    let text = forms(
        r#"
  line {
    sheet {
      sheet = being
    }
  }
  card {
    sheet {
      sheet = rock
      of    = subject
    }
    sheet {
      sheet = being
      page  = "nowhere"
    }
    sheet {
      sheet = being
      page  = "main"
      form  = "line"
    }
    sheet {
      sheet = being
      of    = subject.STR
    }
  }"#,
    );
    let game_text = format!("{GAME}{other}");
    let files = [
        ("systems/s/game.charmrpg", game_text.as_str()),
        ("systems/s/sheet.charmrpg", text.as_str()),
        ("themes/plain/theme.charmrpg", THEME),
        ("themes/plain/shapes.svg", SVG),
        ("themes/plain/plain.css", ".a {}"),
    ];
    let e = load_sources(&files, false)
        .map(|_| ())
        .unwrap_err()
        .render();
    assert!(e.contains("a `line` cannot hold a `sheet`"), "{e}");
    assert!(
        e.contains("sheet `rock` shows rock entities, and this is being entities"),
        "{e}"
    );
    assert!(e.contains("sheet `being` has no page `nowhere`"), "{e}");
    assert!(e.contains("gives both `page` and `form`"), "{e}");
    assert!(e.contains("`of` is the entity sheet `being` shows"), "{e}");
    assert!(
        e.contains("sheet `rock` shows itself, through rock → loop"),
        "{e}"
    );
}

/// A group's layout is one of a fixed set, `prose` among them, for a book's
/// traits and actions; any other name is refused.
#[test]
fn a_groups_layout_may_be_prose() {
    use charming_rpg_dsl::model::GroupLayout;
    let text = sheet(
        r#"
      layout = "prose"
      row "bite" {
        label = "Bite"
        value = "Melee Attack Roll: +4"
      }"#,
    );
    let files = [
        ("systems/s/game.charmrpg", GAME),
        ("systems/s/sheet.charmrpg", text.as_str()),
        ("themes/plain/theme.charmrpg", THEME),
        ("themes/plain/shapes.svg", SVG),
        ("themes/plain/plain.css", ".a {}"),
    ];
    let game = load_sources(&files, false).unwrap_or_else(|f| panic!("{}", f.render()));
    let group = &game.sheets[0].pages[0].columns[0].groups[0];
    assert_eq!(group.layout, GroupLayout::Prose);
    let e = errors(&sheet(r#"layout = "verse""#));
    assert!(
        e.contains(
            "`layout` must be \"rows\", \"cards\", \"badges\", \"grid\" or \"prose\", not \"verse\""
        ),
        "{e}"
    );
    assert!(e.contains("prose"), "{e}");
}

/// A `row` or `stat` may open another page of its sheet, as a line under
/// Attacks opens Spells; `charming-rpg check` holds the name to one of its
/// pages, saying which it has.
#[test]
fn a_value_opens_a_page_of_its_own_sheet() {
    let two = |opens: &str| {
        format!(
            r#"
sheet "being" {{
  subject_type = being
  page "main" {{
    label = "Main"
    group "g" {{
      row "more" {{
        label = "More"
        value = subject.STR
        opens = "{opens}"
      }}
      stat {{
        value = subject.STR
        opens = "{opens}"
      }}
    }}
  }}
  page "spells" {{
    label = "Spells"
    group "s" {{
      row {{
        value = subject.STR
      }}
    }}
  }}
}}
"#
        )
    };
    let text = two("spells");
    let files = [
        ("systems/s/game.charmrpg", GAME),
        ("systems/s/sheet.charmrpg", text.as_str()),
    ];
    let game = load_sources(&files, false).unwrap_or_else(|f| panic!("{}", f.render()));
    let sheet = &game.sheets[0];
    let SheetPart::Component(row) = &sheet.pages[0].columns[0].groups[0].parts[0] else {
        panic!("not a component");
    };
    let ComponentKind::Row { opens, .. } = &row.kind else {
        panic!("not a row");
    };
    assert_eq!(opens.as_deref(), Some("spells"));

    let text = two("nowhere");
    let files = [
        ("systems/s/game.charmrpg", GAME),
        ("systems/s/sheet.charmrpg", text.as_str()),
    ];
    let e = load_sources(&files, false)
        .map(|_| ())
        .unwrap_err()
        .render();
    assert!(
        e.contains("`opens` names page `nowhere`, and sheet `being` has none"),
        "{e}"
    );
    assert!(e.contains("its pages are main, spells"), "{e}");
    assert!(e.contains("sheet.charmrpg:"), "{e}");
}

/// A group with `form` holds the parts of its own sheet's form, then its
/// own, so a page and a card which say the same are written once.
#[test]
fn a_group_shows_its_sheets_own_form() {
    let sheet = |group: &str| {
        format!(
            "sheet \"b\" {{\n  subject_type = being\n  card {{\n    stat \"str\" {{\n      value = subject.STR\n    }}\n    text \"where\" {{\n      value = \"${{place.name}}\"\n      when = place != null\n    }}\n  }}\n  page \"main\" {{\n    label = \"Main\"\n    group \"g\" {{\n{group}\n    }}\n  }}\n}}\n"
        )
    };
    let own =
        "      form = \"card\"\n      row \"more\" {\n        value = subject.STR * 2\n      }";
    let text = format!("{GAME}{}", sheet(own));
    let game = load_sources(&[("game.charmrpg", &text)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let parts = &game.sheets[0].pages[0].columns[0].groups[0].parts;
    let names: Vec<&str> = parts
        .iter()
        .filter_map(|p| match p {
            SheetPart::Component(c) => c.name.as_deref(),
            SheetPart::Repeat { .. } => None,
        })
        .collect();
    assert_eq!(names, ["str", "where", "more"]);
    assert_eq!(parts[..2], game.sheets[0].forms[0].parts[..]);

    let out = errors(&sheet("      form = \"line\""));
    assert!(
        out.contains("group `g` shows its sheet's `line`, and the sheet has none"),
        "{out}"
    );
    let out = errors(&sheet("      form = \"page\""));
    assert!(
        out.contains("`form` must be \"line\", \"card\" or \"badge\", not \"page\""),
        "{out}"
    );
    let again = "      form = \"card\"\n      row \"str\" {\n        value = 1\n      }";
    let out = errors(&sheet(again));
    assert!(out.contains("two parts here are called `str`"), "{out}");
    // What is wrong with a part of the form is said once
    let out = errors(&sheet("      form = \"card\"").replace("subject.STR", "subject.STRONG"));
    assert!(out.contains("1 error"), "{out}");
}
