//! A deep chain of functions is checked in time that does not grow with its calls (see the checker's function calls).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

/// Twenty functions, each calling the one before twice, and a rule that
/// uses the last: a body checked at every call is checked a million times.
#[test]
fn a_chain_of_functions_calling_twice_is_checked_quickly() {
    let mut text = String::from(
        r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "STR" {
    type = number
  }
  derived "HIT" {
    value = f20(self.STR)
  }
}
entity_type "place" {}
function "f0" {
  param "x" {
    type = number
  }
  value = param.x + 1
}
"#,
    );
    for i in 1..=20 {
        text.push_str(&format!(
            "function \"f{i}\" {{\n  param \"x\" {{\n    type = number\n  }}\n  value = f{p}(param.x) + f{p}(param.x + 1)\n}}\n",
            p = i - 1
        ));
    }
    text.push_str(
        r#"
scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
}
entity "home" {
  type = place
}
entity "hero" {
  type = being
  STR  = 1
}
"#,
    );
    let start = std::time::Instant::now();
    let result = load_sources(&[("a.charmrpg", &text)], true);
    let took = start.elapsed();
    assert!(result.is_ok(), "{:?}", result.err().map(|e| e.diagnostics));
    assert!(took.as_secs() < 5, "took {took:?}");
    eprintln!("took {took:?}");
}
