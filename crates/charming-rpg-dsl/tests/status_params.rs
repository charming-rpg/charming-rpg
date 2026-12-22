//! Load errors for a status's own `param`s, and what an effect gives them
//! (see A status's own params in docs/dsl/statuses.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

const BASE: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "HP" {
    type    = number
    default = 3
  }
}
entity_type "place" {}
STATUS
action "cast" {
  label = "Cast"
  actor = being
EFFECT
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

const CHARM: &str = r#"status "charm" {
  applies_to = being
  label      = "Charm"
  param "level" {
    type = number
  }
  param "note" {
    type    = string
    default = ""
  }
}"#;

fn load(status: &str, effect: &str) -> String {
    let text = BASE.replace("STATUS", status).replace("EFFECT", effect);
    match load_sources(&[("test.charmrpg", &text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

fn start(params: &str) -> String {
    format!("  effect \"status\" {{\n    status = charm\n    target = self\n{params}\n  }}")
}

#[test]
fn a_status_with_params_and_an_effect_which_gives_them_load() {
    assert_eq!(
        load(CHARM, &start("    params {\n      level = 3\n    }")),
        ""
    );
    assert_eq!(
        load(
            CHARM,
            &start("    params {\n      level = 3\n      note  = \"hi\"\n    }")
        ),
        ""
    );
}

#[test]
fn a_param_not_given_is_an_error_where_it_is_started() {
    let out = load(CHARM, &start(""));
    assert!(
        out.contains("status `charm` needs its param `level`"),
        "{out}"
    );
    assert!(out.contains("test.charmrpg:"), "{out}");
    // One with a default is not needed
    assert!(!out.contains("`note`"), "{out}");
}

#[test]
fn a_param_not_declared_is_an_error_naming_what_is_declared() {
    let out = load(
        CHARM,
        &start("    params {\n      level = 3\n      lvl   = 3\n    }"),
    );
    assert!(
        out.contains("status `charm` declares no param `lvl`"),
        "{out}"
    );
    assert!(out.contains("its params are level, note"), "{out}");
}

#[test]
fn a_param_is_held_to_its_type() {
    let out = load(CHARM, &start("    params {\n      level = \"high\"\n    }"));
    assert!(out.contains("param `level` is a number"), "{out}");
}

#[test]
fn a_param_cannot_take_a_name_an_instance_has() {
    let out = load(
        "status \"charm\" {\n  applies_to = being\n  label = \"Charm\"\n  param \"stacks\" {\n    type = number\n    default = 1\n  }\n}",
        "",
    );
    assert!(out.contains("a name an instance already has"), "{out}");
}

#[test]
fn an_instance_reads_its_param_and_no_other() {
    let read = |field: &str| {
        load(
            &CHARM.replace(
                "param \"note\"",
                &format!("bonus {{\n    HP = instance.{field}\n  }}\n  param \"note\""),
            ),
            &start("    params {\n      level = 3\n    }"),
        )
    };
    assert_eq!(read("level"), "");
    let out = read("levl");
    assert!(out.contains("levl"), "{out}");
}
