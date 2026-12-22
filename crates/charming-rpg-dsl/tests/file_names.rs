//! A file's kind is told by its extension whatever its case, as a content
//! file's is (see Files in docs/dsl/files.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

const SYSTEM: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "LIF" {
    type    = number
    default = 3
  }
}
action "wave" {
  label = "Wave"
  actor = being
  message = text.hello
}
"#;

#[test]
fn a_text_file_is_one_whatever_the_case_of_its_extension() {
    for file in ["text/hello.txt", "text/hello.TXT"] {
        let game = load_sources(&[("a.charmrpg", SYSTEM), (file, "Hello there")], false);
        assert!(
            game.is_ok(),
            "{file}: {:?}",
            game.err().map(|f| f.diagnostics)
        );
    }
}
