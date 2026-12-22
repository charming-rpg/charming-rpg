//! `revisit` and `on_edit`: what an edit may change, and how it applies (see
//! Editing a character in play in docs/engine/characters.md).

use charming_rpg_dsl::load_sources;
use charming_rpg_dsl::model::{EditPolicy, Revisit};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "LIFE" {
    type    = number
    default = 0
    short   = "How hurt you can be."
  }
  attribute "COIN" {
    type    = number
    default = 0
  }
  attribute "TITLE" {
    type    = string
    default = ""
  }
  derived "HALF" {
    value = self.LIFE / 2
  }
}
panel "stats" {
  kind = "attributes"
}
view "sheet" {
  subject_type = being
  panels       = [stats]
}
choice_process "making" {
  label   = "Make one"
  creates = being
  sheet   = sheet
  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.name
    NAME_REVISIT
  }
  step "life" {
    kind    = "assign"
    label   = "Life"
    short   = "Choose."
    min     = 1
    max     = 6
    LIFE_REVISIT
    option "LIFE" {}
  }
  ON_EDIT
}
"#;

fn game(name: &str, life: &str, on_edit: &str) -> String {
    GAME.replace("NAME_REVISIT", name)
        .replace("LIFE_REVISIT", life)
        .replace("ON_EDIT", on_edit)
}

fn errors(text: &str) -> String {
    match load_sources(&[("s.charmrpg", text)], false) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

fn warnings(text: &str) -> String {
    match load_sources(&[("s.charmrpg", text)], false) {
        Ok(g) => charming_rpg_dsl::warnings(&g)
            .iter()
            .map(|d| d.message.clone())
            .collect::<Vec<_>>()
            .join("\n"),
        Err(f) => panic!("{}", f.render()),
    }
}

#[test]
fn steps_say_whether_they_may_be_revisited() {
    let text = game(
        "",
        "revisit = \"gm\"",
        "on_edit {\n    COIN = \"keep\"\n    TITLE = \"replace\"\n    LIFE = \"raise\"\n  }",
    );
    let g = match load_sources(&[("s.charmrpg", text.as_str())], false) {
        Ok(g) => g,
        Err(f) => panic!("{}", f.render()),
    };
    let Some(p) = &g.choice_process else {
        panic!("no process");
    };
    let revisits: Vec<Revisit> = p.steps.iter().map(|s| s.revisit).collect();
    assert_eq!(revisits, vec![Revisit::Always, Revisit::Gm]);
    assert_eq!(p.edit_policy("COIN", true), EditPolicy::Keep);
    assert_eq!(p.edit_policy("TITLE", false), EditPolicy::Replace);
    assert_eq!(p.edit_policy("LIFE", true), EditPolicy::Raise);
    // The defaults: `add` for a number, `replace` for anything else.
    assert_eq!(p.edit_policy("HEALTH", true), EditPolicy::Add);
    assert_eq!(p.edit_policy("name", false), EditPolicy::Replace);
    assert_eq!(warnings(&text), "");
}

#[test]
fn revisit_is_one_of_three() {
    let e = errors(&game("", "revisit = \"sometimes\"", ""));
    assert!(
        e.contains("`revisit` must be \"always\", \"gm\" or \"never\""),
        "{e}"
    );
}

#[test]
fn on_edit_is_held_to_the_type_made() {
    let e = errors(&game(
        "",
        "",
        "on_edit {\n    TITLE = \"add\"\n    HALF = \"keep\"\n    LUCK = \"keep\"\n    COIN = \"sometimes\"\n  }",
    ));
    assert!(
        e.contains("`TITLE` is text, so an edit cannot add to it"),
        "{e}"
    );
    assert!(
        e.contains("`HALF` is derived, so an edit does not change it"),
        "{e}"
    );
    assert!(e.contains("`being` has no attribute `LUCK`"), "{e}");
    assert!(
        e.contains("`COIN` must be \"add\", \"replace\", \"keep\" or \"raise\""),
        "{e}"
    );
    // A floor is a number, as a difference is
    let e = errors(&game("", "", "on_edit {\n    TITLE = \"raise\"\n  }"));
    assert!(
        e.contains("`TITLE` is text, so an edit cannot raise it"),
        "{e}"
    );
}

#[test]
fn a_process_which_can_never_be_edited_is_warned_of() {
    let w = warnings(&game("revisit = \"never\"", "revisit = \"never\"", ""));
    assert!(
        w.contains("so a character it makes can never be edited"),
        "{w}"
    );
    assert!(w.contains("so a name can never be mended"), "{w}");
}

#[test]
fn a_negative_length_or_number_of_rerolls_is_an_error() {
    let text = game("max_length = -5", "", "").replace(
        "  step \"life\" {",
        "  step \"luck\" {\n    kind      = \"roll\"\n    label     = \"Luck\"\n    dice      = \"1d6\"\n    attribute = self.COIN\n    rerolls   = -1\n  }\n  step \"life\" {",
    );
    let out = errors(&text);
    assert!(out.contains("`max_length` must be 0 or more"), "{out}");
    assert!(out.contains("`rerolls` must be 0 or more"), "{out}");
}
