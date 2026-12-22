//! A template written into prose is worked out first, and what it works out
//! is text, never marks (see A few marks in prose in DSL.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::eval::Eval;

mod support;
use support::{id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "thing" {
  attribute "KIND" {
    type    = string
    default = "a|b"
    help    = "**${self.name}.** is a ${self.KIND}"
  }
}
definition "star" {
  type        = thing
  name        = "*Star* of **Doom**"
  description = "**${self.name}.** It is *bright*."
  help        = "**${self.name}**"
}
entity "ann" {
  type = thing
  name = "Ann"
}
entity "star_one" {
  definition = star
  name       = "5 * 3"
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = ann
}
"#;

#[test]
fn a_name_with_a_star_in_it_is_not_emphasis_in_a_description() {
    let game = world(GAME, 1);
    let eval = Eval::new(game.definition(), game.world());
    let text = eval.description(id(&game, "star_one")).unwrap();
    // The marks round the name are the author's, and the name's own are text
    assert_eq!(text, "**5 \\* 3.** It is *bright*.");
    let plain = charming_rpg_dsl::prose::plain(&text);
    assert_eq!(plain, "5 * 3. It is bright.");
    let blocks = charming_rpg_dsl::prose::read(&text);
    let charming_rpg_dsl::prose::Block::P(spans) = &blocks[0] else {
        panic!("{blocks:?}")
    };
    assert_eq!(spans[0].text, "5 * 3.");
    assert!(spans[0].strong && !spans[0].em);
}

#[test]
fn an_attributes_help_escapes_what_a_template_works_out() {
    let game = world(GAME, 1);
    let eval = Eval::new(game.definition(), game.world());
    let thing = game.definition().attribute("thing", "KIND").unwrap();
    let help = thing.help.as_ref().unwrap();
    let scope = charming_rpg_engine::eval::Scope::of_self(Some(id(&game, "star_one")));
    assert_eq!(eval.prose(help, &scope).unwrap(), "**5 \\* 3.** is a a\\|b");
    // As text, and so in a message, it is as it is
    assert_eq!(eval.text(help, &scope).unwrap(), "**5 * 3.** is a a|b");
}
