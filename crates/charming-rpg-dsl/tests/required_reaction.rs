//! A reaction which is `required`: its Prompt cannot be answered no (see Required reactions in
//! docs/dsl/rolls.md), so nothing may leave it quietly unasked.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

fn game(reaction: &str) -> String {
    format!(
        r#"
system "s" {{
  name    = "S"
  version = "1"
}}
entity_type "place" {{}}
entity_type "hero" {{
  attribute "SLOTS" {{
    type    = number
    default = 3
  }}
}}
event "hurt" {{}}
{reaction}
scenario "sc" {{
  name   = "Sc"
  system = s
  player = hero
}}
entity "home" {{
  type = place
}}
entity "hero" {{
  type     = hero
  location = home
}}
"#
    )
}

const SAVE: &str = r#"
reaction "save" {
  actor    = hero
  on       = hurt
  required = true
  label    = "Make the save?"
  EXTRA
}
"#;

#[test]
fn a_required_reaction_loads_and_says_so() {
    let text = game(&SAVE.replace("EXTRA", ""));
    let defs = load_sources(&[("game.charmrpg", &text)], true)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    assert!(
        defs.reactions
            .iter()
            .find(|r| r.name == "save")
            .unwrap()
            .required
    );
}

#[test]
fn a_required_reaction_may_not_be_left_unasked_by_costs_or_a_require_block() {
    for (extra, said) in [
        ("costs {\n    SLOTS = 1\n  }", "cannot have `costs`"),
        (
            "require {\n    condition = self.SLOTS > 0\n    reason = \"None\"\n  }",
            "cannot have a `require` block",
        ),
    ] {
        let text = game(&SAVE.replace("EXTRA", extra));
        let failure = load_sources(&[("game.charmrpg", &text)], true).unwrap_err();
        assert!(failure.render().contains(said), "{}", failure.render());
    }
}
