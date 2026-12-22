//! `${for_gm("...")}` in a message is read by the GM alone, so it is held
//! to the one place the engine reads it (see Log messages in docs/dsl/text-templates.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

fn loaded(action_body: &str) -> Result<(), String> {
    let text = format!(
        r#"
system "s" {{
  name    = "S"
  version = "1"
}}
entity_type "being" {{
  attribute "WORD" {{
    type    = string
    default = "x"
  }}
}}
action "say" {{
  label = "Say"
  actor = being
  {action_body}
}}
"#
    );
    load_sources(&[("test.charmrpg", &text)], false)
        .map(|_| ())
        .map_err(|f| f.render())
}

#[test]
fn it_is_written_directly_in_a_message() {
    loaded(r#"message = "It opens.${for_gm(" Inside is ${self.WORD}.")}""#).unwrap();
    loaded(r#"message = "It opens.%{ if true }${for_gm(" Inside.")}%{ endif }""#).unwrap();
}

#[test]
fn it_is_refused_anywhere_else() {
    for body in [
        r#"message = for_gm("Inside.")"#,
        r#"message = "It opens. ${upper(for_gm("Inside."))}""#,
        r#"let { said = for_gm("Inside.") }"#,
    ] {
        let why = loaded(body).unwrap_err();
        assert!(
            why.contains("`for_gm` is written directly in a message"),
            "{body}: {why}"
        );
    }
}

#[test]
fn it_takes_one_argument_of_text() {
    let why = loaded(r#"message = "It opens.${for_gm()}""#).unwrap_err();
    assert!(why.contains("`for_gm` takes 1 argument"), "{why}");
    let why = loaded(r#"message = "It opens.${for_gm(3)}""#).unwrap_err();
    assert!(why.contains("for_gm"), "{why}");
}
