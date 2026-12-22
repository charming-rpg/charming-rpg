//! What `charming-rpg check` holds a session question to (see Session questions
//! in docs/dsl/session-questions.md): what the GM is asked as a session starts, and the command each
//! answer runs for the party.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

fn game(rest: &str) -> String {
    format!(
        r#"
system "s" {{
  name    = "S"
  version = "1"
}}
entity_type "hero" {{
  attribute "XP" {{
    type    = number
    default = 0
  }}
}}
entity "ann" {{
  type = hero
}}
scenario "sc" {{
  name   = "Sc"
  system = s
  player = ann
}}
command "rest" {{
  label = "Rest"
  for   = hero
  party = true

  effect "change" {{
    attribute = self.XP
    by        = 1
  }}
}}
command "alone" {{
  label = "Alone"
  for   = hero

  effect "change" {{
    attribute = self.XP
    by        = 1
  }}
}}
command "worth" {{
  label = "Worth"
  for   = hero
  party = true

  param "amount" {{
    type = number
  }}

  effect "change" {{
    attribute = self.XP
    by        = param.amount
  }}
}}
{rest}"#
    )
}

fn errors(rest: &str) -> String {
    let text = game(rest);
    load_sources(&[("game.charmrpg", &text)], true)
        .err()
        .map(|f| f.render())
        .unwrap_or_default()
}

const ASKED: &str = r#"
session_question "rested" {
  question     = "Did the party rest since last time?"
  from_session = 2

  answer "rest" {
    label   = "Rest"
    command = rest
  }
}
"#;

#[test]
fn a_session_question_loads_with_its_answers_and_the_session_it_asks_from() {
    assert_eq!(errors(ASKED), "");
    let text = game(ASKED);
    let game = load_sources(&[("game.charmrpg", &text)], true).unwrap();
    let asked = game.session_question("rested").unwrap();
    assert_eq!(asked.question, "Did the party rest since last time?");
    assert_eq!(asked.from_session, 2);
    assert_eq!(asked.answers.len(), 1);
    assert_eq!(asked.answers[0].label, "Rest");
    assert_eq!(asked.answers[0].command, "rest");
}

#[test]
fn a_question_asks_from_the_first_session_unless_it_says_so() {
    let text = ASKED.replace("  from_session = 2\n", "");
    let text = game(&text);
    let game = load_sources(&[("game.charmrpg", &text)], true).unwrap();
    assert_eq!(game.session_question("rested").unwrap().from_session, 1);
}

#[test]
fn an_answer_must_run_a_command_which_is_for_the_party() {
    let said = errors(&ASKED.replace("command = rest", "command = alone"));
    assert!(
        said.contains("runs `alone`, which is not offered for the whole party")
            && said.contains("add `party = true`"),
        "{said}"
    );
}

#[test]
fn an_answer_gives_no_values_so_its_command_needs_none() {
    let said = errors(&ASKED.replace("command = rest", "command = worth"));
    assert!(
        said.contains("which needs `amount` from the GM")
            && said.contains("give the parameter a `default`"),
        "{said}"
    );
}

#[test]
fn what_a_session_question_lacks_is_said() {
    let said = errors(r#"session_question "q" { }"#);
    assert!(said.contains("needs `question`"), "{said}");
    assert!(said.contains("needs at least one `answer`"), "{said}");

    let said = errors(
        r#"
session_question "q" {
  question = "Well?"

  answer "a" {
    command = rest
  }
  answer "b" {
    label = "B"
  }
  answer "c" {
    label   = "C"
    command = nothing_of_the_kind
  }
}
"#,
    );
    assert!(said.contains("needs `label`"), "{said}");
    assert!(said.contains("needs `command`"), "{said}");
    assert!(said.contains("nothing_of_the_kind"), "{said}");

    let said = errors(&ASKED.replace("from_session = 2", "from_session = 0"));
    assert!(
        said.contains("`from_session` is a whole number, 1 or more"),
        "{said}"
    );
}

#[test]
fn two_session_questions_may_not_share_a_name() {
    let said = errors(&format!("{ASKED}{ASKED}"));
    assert!(said.contains("rested"), "{said}");
}
