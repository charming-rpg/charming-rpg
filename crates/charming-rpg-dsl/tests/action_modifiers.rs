//! An action's settings, and action modifiers: what `charming-rpg check` holds
//! them to, and an action as its modifiers change it (see Action modifiers
//! in docs/dsl/actions.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::expr::{ExprKind, TemplatePart};
use charming_rpg_dsl::load_sources;
use charming_rpg_dsl::model::{EffectKind, GameDefinition};

const BASE: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "ACTIONS" {
    type    = number
    default = 1
  }
  attribute "BONUS" {
    type    = number
    default = 1
  }
  attribute "POINTS" {
    type    = number
    default = 3
  }
  attribute "MARK" {
    type    = number
    default = 0
  }
}
entity_type "place" {}
scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
}
entity "home" {
  type = place
}
entity "hero" {
  type     = being
  location = home
}
action "bolt" {
  label = "Bolt at ${input.target.name}"
  actor = being
  settings {
    range = 120
    speed = "action"
  }
  input "target" {
    options = [for e in contents(self.location) : e if setting.range > 0]
  }
  costs {
    ACTIONS = 1
  }
  message = "Zap."
  effect "set" {
    attribute = self.MARK
    value     = setting.range
  }
}
action_modifier "far" {
  label = "Far"
  actor = being
  group = "Knacks"
  fits  = setting.range != null
  when  = self.POINTS >= 1
  costs {
    POINTS = 1
  }
  settings {
    range = setting.range * 2
  }
  message = " Far."
}
action_modifier "quick" {
  label = "Quick"
  actor = being
  group = "Knacks"
  fits  = setting.speed == "action"
  costs {
    POINTS  = 2
    ACTIONS = -1
    BONUS   = 1
  }
  effect "change" {
    attribute = self.MARK
    by        = 1
  }
}
"#;

fn errors(extra: &str) -> String {
    let text = format!("{BASE}{extra}");
    match load_sources(&[("test.charmrpg", &text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

fn game(extra: &str) -> GameDefinition {
    let text = format!("{BASE}{extra}");
    load_sources(&[("test.charmrpg", &text)], true).unwrap()
}

#[test]
fn settings_and_modifiers_are_valid() {
    assert_eq!(errors(""), "");
}

#[test]
fn a_setting_reads_only_self_and_source() {
    let text = BASE.replace("    speed = \"action\"\n", "    speed = input.target\n");
    let found = match load_sources(&[("test.charmrpg", &text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    };
    assert!(found.contains("input"), "{found}");
}

#[test]
fn an_action_reads_only_its_own_settings() {
    let found = errors(
        "action \"poke\" {\n  label = \"Poke\"\n  actor = being\n  settings {\n    reach = 5\n  }\n  message = \"${setting.range}\"\n}\n",
    );
    assert!(found.contains("range"), "{found}");
}

#[test]
fn no_input_is_called_with_or_setting() {
    for name in ["with", "setting"] {
        let found = errors(&format!(
            "action \"poke\" {{\n  label = \"Poke\"\n  actor = being\n  input \"{name}\" {{\n    options = [1, 2]\n  }}\n}}\n"
        ));
        assert!(found.contains("the language's own"), "{name}: {found}");
    }
}

#[test]
fn a_modifier_needs_a_label_and_an_actor() {
    let found = errors("action_modifier \"bare\" {\n}\n");
    assert!(found.contains("needs `label`"), "{found}");
    assert!(found.contains("needs `actor`"), "{found}");
}

/// The text of a template made of literals and interpolated strings.
fn text(e: &charming_rpg_dsl::expr::Expr) -> String {
    match &e.kind {
        ExprKind::String(s) => s.clone(),
        ExprKind::Template(parts) => parts
            .iter()
            .map(|p| match p {
                TemplatePart::Literal(s) => s.clone(),
                TemplatePart::Interp(e) => text(e),
                _ => "?".into(),
            })
            .collect(),
        _ => "?".into(),
    }
}

#[test]
fn a_modifier_changes_an_action() {
    let game = game("");
    let bolt = game.action("bolt").unwrap();
    let far = game.modified(bolt, &["far".into()]).unwrap();
    assert!(text(&far.label).ends_with(", Far"), "{}", text(&far.label));
    assert_eq!(text(far.message.as_ref().unwrap()), "Zap. Far.");
    // Its cost added as a new one; its `fits` and `when` hold it back
    assert_eq!(far.costs.len(), 2);
    assert!(far.when.is_some());
    // The range, doubled, reads the action's as it was
    let settings = far.settings.unwrap();
    let range = &settings.iter().find(|(n, _)| n == "range").unwrap().1;
    assert!(matches!(range.kind, ExprKind::Binary(..)), "{range:?}");

    let quick = game.modified(bolt, &["quick".into()]).unwrap();
    // ACTIONS is the action's 1 and the modifier's -1, held at 0 at least
    let actions = &quick.costs.iter().find(|(n, _)| n == "ACTIONS").unwrap().1;
    assert!(matches!(&actions.kind, ExprKind::Call(f, _) if f == "max"));
    // Its effect comes first
    assert!(matches!(quick.effects[0].kind, EffectKind::Change { .. }));
    assert!(matches!(quick.effects[1].kind, EffectKind::Set { .. }));
}

#[test]
fn two_of_a_group_and_an_action_with_no_settings_are_refused() {
    let game = game("action \"rest\" {\n  label = \"Rest\"\n  actor = being\n}\n");
    let bolt = game.action("bolt").unwrap();
    let both = game.modified(bolt, &["far".into(), "quick".into()]);
    assert_eq!(both.unwrap_err(), "Only one of Knacks can be chosen.");
    let rest = game.action("rest").unwrap();
    assert!(game.modified(rest, &["far".into()]).is_err());
    assert!(game.modified(bolt, &["nowhere".into()]).is_err());
}
