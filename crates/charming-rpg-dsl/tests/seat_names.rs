//! Words which are read as they are shown name a character as it is now, and
//! `charming-rpg check` warns of one which writes a seat's name out (see Words
//! read as they are shown in docs/dsl/text-templates.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::expr::ExprKind;
use charming_rpg_dsl::load_sources;

fn game(rest: &str) -> String {
    game_with("", rest)
}

fn game_with(trigger: &str, rest: &str) -> String {
    format!(
        r#"
system "s" {{
  name    = "S"
  version = "1"
  turns {{
    mode  = "encounter"
    from  = being
    roll "initiative" {{
      dice = "1d20"
    }}
  }}
}}
entity_type "place" {{
  is_map = true
}}
entity_type "being" {{
  attribute "XP" {{
    type    = number
    default = 0
  }}
}}
definition "rat" {{
  type = being
  name = "Rat"
}}
scenario "sc" {{
  name    = "Sc"
  system  = s
  players = [ann]
  gm      = "manual"
}}
map "yard" {{
  type    = place
  grid    = "square"
  columns = 10
  rows    = 10
  scale   = 5
  region "gate" {{
    cells = [point(1, 1)]
  }}
  {trigger}
}}
entity "ann" {{
  type     = being
  name     = "Ann"
  location = yard
}}
{rest}"#,
        trigger = trigger
    )
}

fn errors(rest: &str) -> String {
    let text = game(rest);
    load_sources(&[("game.charmrpg", &text)], true)
        .err()
        .map(|f| f.render())
        .unwrap_or_default()
}

fn warnings(rest: &str) -> Vec<(String, String)> {
    let text = game(rest);
    let game = load_sources(&[("game.charmrpg", &text)], true).unwrap();
    charming_rpg_dsl::warnings(&game)
        .into_iter()
        .map(|d| (d.message, d.help.unwrap_or_default()))
        .collect()
}

const NAMED: &str = r#"
ending "won" {
  label      = "Won"
  read_aloud = "The village thanks ${entity.ann.name}."
  notes      = "${entity.ann.name} may ask for more."
  rewards    = "10 XP for ${entity.ann.name}"
}
encounter "rats" {
  place      = entity.yard
  read_aloud = "Rats come for ${entity.ann.name}."
  notes      = "Ann's friends"
  creature "rats" {
    definition = definition.rat
  }
}
"#;

#[test]
fn an_endings_and_an_encounters_words_may_be_templates() {
    assert_eq!(errors(NAMED), "");
    let text = game(NAMED);
    let game = load_sources(&[("game.charmrpg", &text)], true).unwrap();
    let ending = &game.endings[0];
    for words in [&ending.read_aloud, &ending.notes, &ending.rewards] {
        assert!(matches!(
            words.as_ref().unwrap().kind,
            ExprKind::Template(_)
        ));
    }
    let encounter = &game.encounters[0];
    assert!(matches!(
        encounter.read_aloud.as_ref().unwrap().kind,
        ExprKind::Template(_)
    ));
    // Plain words stay plain
    assert_eq!(
        encounter.notes.as_ref().unwrap().literal(),
        Some("Ann's friends")
    );
}

#[test]
fn words_which_read_what_is_not_there_are_refused() {
    let out = errors(
        r#"
ending "won" {
  label      = "Won"
  read_aloud = "Thanks, ${entity.nobody.name}."
}
"#,
    );
    assert!(out.contains("nobody"), "{out}");
    // No `self`: an ending is no one's
    let out = errors(
        r#"
ending "won" {
  label = "Won"
  notes = "${self.name} won."
}
"#,
    );
    assert!(out.contains("self"), "{out}");
}

#[test]
fn a_seats_name_written_out_is_warned_of_with_what_to_write() {
    let found = warnings(
        r#"
ending "won" {
  label      = "Won"
  read_aloud = "The village thanks Ann."
  rewards    = "Ann: 10 XP"
}
encounter "rats" {
  place = entity.yard
  notes = "Rats take Ann's pack."
  creature "rats" {
    definition = definition.rat
  }
}
"#,
    );
    let said: Vec<_> = found
        .iter()
        .filter(|(m, _)| m.contains("writes `Ann`"))
        .collect();
    assert_eq!(said.len(), 3, "{found:?}");
    assert!(said[0].0.contains("ending `won`") && said[0].0.contains("`read_aloud`"));
    assert!(said[0].0.contains("seat `ann`"));
    assert_eq!(
        said[0].1,
        "write `${entity.ann.name}`, so a renamed Ann is called by the new name"
    );
    assert!(
        said.iter()
            .any(|(m, _)| m.contains("encounter `rats`") && m.contains("`notes`"))
    );
}

#[test]
fn the_name_as_a_template_or_another_word_is_not_warned_of() {
    let found = warnings(
        r#"
ending "won" {
  label      = "Won"
  read_aloud = "The village thanks ${entity.ann.name}, and Annabel, and ann."
}
"#,
    );
    assert!(
        !found.iter().any(|(m, _)| m.contains("writes")),
        "{found:?}"
    );
}

#[test]
fn the_name_of_a_trigger_s_message_is_warned_of_too() {
    let text = game_with(
        r#"trigger "gate" {
    where   = region.gate
    on      = "enter"
    message = "Ann stops at the gate."
    stop    = true
  }"#,
        "",
    );
    let game = load_sources(&[("game.charmrpg", &text)], true).unwrap();
    let found: Vec<_> = charming_rpg_dsl::warnings(&game)
        .into_iter()
        .map(|d| d.message)
        .collect();
    assert!(
        found
            .iter()
            .any(|m| m.contains("trigger `gate`") && m.contains("`message`")),
        "{found:?}"
    );
}
