//! An advancement, beside creation, and its `advance` step (see Advancement in docs/engine/characters.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "hero" {
  attribute "LEVEL" {
    type    = number
    default = 0
  }
  container "callings" {
    holds  = calling
    grants = true
  }
}
entity_type "calling" {
  attribute "KEY" {
    type    = string
    default = ""
  }
}
definition "warden" {
  type        = calling
  name        = "Warden"
  description = "Watches."
  KEY         = "warden"
}
sheet "hero_sheet" {
  subject_type = hero
  page "main" {
    label = "Main"
    group "who" {
      label = "Who"
      row "level" {
        label = "Level"
        value = subject.LEVEL
      }
    }
  }
}
view "hero_view" {
  subject = viewer
  sheet   = hero_sheet
}
choice_process "making" {
  label   = "Make one"
  creates = hero
  sheet   = hero_view
  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.name
  }
}
choice_process "growing" {
  label    = "Gain a level"
  advances = hero
  sheet    = hero_view
  step "calling" {
    kind  = "advance"
    label = "Calling"
    short = "Which gains the level?"
    from  = calling
    to    = self.callings
  }
  finish {
    LEVEL = self.LEVEL + (this.class.KEY == "warden" ? 1 : 0)
  }
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
}
entity "home" {
  type = place
}
entity "hero" {
  type     = hero
  location = home
}
"#;

fn errors(replace: &str, with: &str) -> String {
    assert!(GAME.contains(replace), "{replace}");
    let game = GAME.replace(replace, with);
    load_sources(&[("s/game.charmrpg", game.as_str())], true)
        .err()
        .map(|f| f.render())
        .unwrap_or_default()
}

#[test]
fn an_advancement_loads_beside_creation() {
    let game = load_sources(&[("s/game.charmrpg", GAME)], true)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    assert!(!game.choice_process.as_ref().unwrap().advances);
    let advancement = game.advancement.as_ref().unwrap();
    assert!(advancement.advances);
    assert_eq!(advancement.creates, "hero");
}

#[test]
fn an_advancement_with_no_advance_step_has_no_class() {
    // Without the `advance` step it levels the character itself, and there
    // is no `this.class` to read
    let e = errors(r#"kind  = "advance""#, r#"kind  = "choose""#);
    assert!(e.contains("unknown name `class`"), "{e}");
}

#[test]
fn an_advance_step_is_only_an_advancements_first() {
    let e = errors(
        r#"    kind      = "text"
    label     = "Name"
    attribute = self.name
  }"#,
        r#"    kind      = "text"
    label     = "Name"
    attribute = self.name
  }
  step "again" {
    kind  = "advance"
    label = "Again"
    short = "No."
    from  = calling
    to    = self.callings
  }"#,
    );
    assert!(e.contains("only the first step of an advancement"), "{e}");
}

#[test]
fn a_process_creates_or_advances() {
    let e = errors(
        "  advances = hero\n",
        "  advances = hero\n  creates  = hero\n",
    );
    assert!(
        e.contains("needs `creates`, for creation, or `advances`"),
        "{e}"
    );
}

#[test]
fn this_class_is_only_an_advancements() {
    let e = errors(
        r#"    attribute = self.name
  }
}"#,
        r#"    attribute = self.name
  }
  finish {
    LEVEL = this.class.KEY == "warden" ? 1 : 0
  }
}"#,
    );
    assert!(e.contains("this"), "{e}");
}
