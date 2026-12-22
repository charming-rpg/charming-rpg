//! Load errors for a roll modifier's `maximise` (see A roll's dice maximised
//! in docs/dsl/rolls.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

const BASE: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {}
entity_type "place" {}
roll_tag "healing" {}
roll_flag "advantage" {}
status "hopeful" {
  applies_to = being
  label      = "Hopeful"
BODY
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
  type     = being
  location = home
}
"#;

fn load(body: &str) -> String {
    let text = BASE.replace("BODY", body);
    match load_sources(&[("test.charmrpg", &text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

fn modifier(inside: &str) -> String {
    load(&format!(
        "  roll_modifier {{\n    rolls = [healing]\n{inside}\n  }}"
    ))
}

#[test]
fn maximise_is_a_modifier_on_its_own() {
    assert_eq!(modifier("    maximise = true"), "");
    for other in [
        "    flag     = advantage",
        "    add      = \"1d4\"",
        "    scale    = 2\n    round    = \"down\"",
        "    at_least = 0",
    ] {
        let out = modifier(&format!("    maximise = true\n{other}"));
        assert!(out.contains("`maximise`"), "{other}: {out}");
        assert!(out.contains("modifier of its own"), "{other}: {out}");
    }
}

#[test]
fn maximise_is_only_ever_true() {
    let out = modifier("    maximise = false");
    assert!(out.contains("`maximise` which is not `true`"), "{out}");
    let out = modifier("    maximise = 3");
    assert!(out.contains("`maximise` which is not `true`"), "{out}");
}

#[test]
fn a_modifier_with_nothing_to_do_says_what_it_may_do() {
    let out = modifier("");
    assert!(out.contains("`maximise = true`"), "{out}");
}
