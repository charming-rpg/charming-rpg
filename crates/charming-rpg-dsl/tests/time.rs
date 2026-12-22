//! Load errors for Game Time, requests and scheduled events (see Time in docs/engine/time.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

/// A small game system, with or without time (`TIME` is replaced), to which
/// each test adds the blocks it needs.
const BASE: &str = r#"
system "s" {
  name    = "S"
  version = "1"
TIME
}
entity_type "being" {
  attribute "LIF" {
    type    = number
    default = 3
  }
}
entity_type "place" {}
event "round_passes" {}
event "wake" {
  param "by" {}
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
GM
}
entity "home" {
  type = place
}
entity "hero" {
  type     = being
  location = home
}
"#;

const TIME: &str =
    "  time {\n    unit   = \"round\"\n    event  = round_passes\n    action = 1\n  }";

fn load(time: &str, gm: &str, extra: &str) -> String {
    let text = format!("{}{extra}", BASE.replace("TIME", time).replace("GM", gm));
    match load_sources(&[("test.charmrpg", &text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

fn action(time: &str, body: &str) -> String {
    load(
        time,
        "",
        &format!("action \"a\" {{\n  label = \"A\"\n  actor = being\n{body}\n}}\n"),
    )
}

#[test]
fn time_is_valid() {
    assert_eq!(load(TIME, "", ""), "");
    assert_eq!(load(TIME, "  gm = \"manual\"", ""), "");
    assert_eq!(
        action(
            TIME,
            "  takes = self.LIF\n  message = \"Round ${time.now}\"\n  effect \"request_time\" {\n    amount = 2\n    reason = \"rest\"\n  }\n  effect \"schedule\" {\n    event  = wake\n    target = self\n    after  = 1\n    args {\n      by = self\n    }\n  }"
        ),
        ""
    );
}

#[test]
fn time_needs_a_time_block() {
    let out = action(
        "",
        "  takes = 1\n  message = \"Round ${time.now}\"\n  effect \"request_time\" {\n    amount = 2\n  }\n  effect \"schedule\" {\n    event = wake\n    after = 1\n    args {\n      by = self\n    }\n  }",
    );
    for what in ["`takes`", "`time.now`", "`request_time`", "`schedule`"] {
        assert!(
            out.contains(&format!(
                "{what} needs Game Time, but this game system has no `time` block"
            )),
            "{what}: {out}"
        );
    }
    assert!(out.contains("add a `time` block"), "{out}");
}

#[test]
fn amounts_of_time_are_numbers() {
    let out = action(
        TIME,
        "  takes = \"long\"\n  effect \"request_time\" {\n    amount = true\n  }\n  effect \"schedule\" {\n    event = round_passes\n    after = \"soon\"\n  }",
    );
    assert!(out.contains("`takes`"), "{out}");
    assert!(out.contains("`amount`"), "{out}");
    assert!(out.contains("`after`"), "{out}");
}

#[test]
fn a_request_for_time_may_be_long_and_long_is_true_or_false() {
    let request = |long: &str| {
        action(
            TIME,
            &format!("  effect \"request_time\" {{\n    amount = 4800\n    long   = {long}\n  }}"),
        )
    };
    assert_eq!(request("true"), "");
    assert_eq!(request("self.LIF > 1"), "");
    let out = request("\"yes\"");
    assert!(out.contains("`long`"), "{out}");
    let out = request("3");
    assert!(out.contains("`long`"), "{out}");
}

#[test]
fn a_scheduled_events_arguments_are_checked_as_for_emit() {
    let out = action(
        TIME,
        "  effect \"schedule\" {\n    event = wake\n    after = 1\n    args {\n      bye = self\n    }\n  }",
    );
    assert!(out.contains("event `wake` has no parameter `bye`"), "{out}");
    assert!(out.contains("event `wake` needs `by` in `args`"), "{out}");
}

#[test]
fn the_time_event_has_no_parameters() {
    let time = TIME.replace("round_passes", "wake");
    let out = load(&time, "", "");
    assert!(
        out.contains("event `wake` is the time event, so it cannot have parameters"),
        "{out}"
    );
    let out = load(&TIME.replace("round_passes", "round_pass"), "", "");
    assert!(out.contains("unknown event `round_pass`"), "{out}");
}

#[test]
fn a_function_cannot_read_time() {
    let out = load(
        TIME,
        "",
        "function \"f\" {\n  param \"x\" {}\n  value = time.now + param.x\n}\n",
    );
    assert!(out.contains("a function cannot read `time.now`"), "{out}");
    let out = action(TIME, "  message = \"${time.later}\"");
    assert!(out.contains("unknown `time.later`"), "{out}");
}

#[test]
fn the_gm_is_auto_or_manual() {
    let out = load(TIME, "  gm = robot", "");
    assert!(out.contains("`gm` must be \"auto\" or \"manual\""), "{out}");
    let out = load(TIME, "  gm = auto", "");
    assert!(out.contains("`gm` must be \"auto\" or \"manual\""), "{out}");
}

#[test]
fn an_entity_attribute_can_default_to_null() {
    let base = BASE.replace(
        "  attribute \"LIF\" {",
        "  attribute \"FOE\" {\n    type    = being\n    default = null\n  }\n  attribute \"LIF\" {",
    );
    let text = base.replace("TIME", TIME).replace("GM", "");
    if let Err(f) = load_sources(&[("test.charmrpg", &text)], true) {
        panic!("{}", f.render());
    }
}

#[test]
fn a_mistake_in_a_procedure_is_reported_once() {
    // Checked where it is defined, and again where it is used, here first
    // in `first`, which comes before it
    let out = load(
        "",
        "",
        "procedure \"first\" {\n  effect \"later\" {}\n}\nprocedure \"later\" {\n  effect \"schedule\" {\n    event = round_passes\n    after = 1\n  }\n}\naction \"a\" {\n  label = \"A\"\n  actor = being\n  effect \"later\" {}\n}\n",
    );
    assert_eq!(
        out.matches("`schedule` needs Game Time").count(),
        1,
        "{out}"
    );
}

#[test]
fn the_time_event_has_no_target() {
    let out = action(
        TIME,
        "  effect \"emit\" {\n    event  = round_passes\n    target = self\n  }\n  effect \"schedule\" {\n    event  = round_passes\n    target = self\n    after  = 1\n  }",
    );
    assert_eq!(
        out.matches("event `round_passes` is the time event, so it has no target")
            .count(),
        2,
        "{out}"
    );
}

#[test]
fn a_scheduled_event_or_request_may_be_given_a_key_and_unschedule_cancels_by_it() {
    let out = action(
        TIME,
        "  effect \"request_time\" {\n    amount = 600\n    key    = [\"rest\", self]\n  }\n  effect \"schedule\" {\n    event = wake\n    after = 600\n    key   = [\"rest\", self]\n    args {\n      by = self\n    }\n  }\n  effect \"unschedule\" {\n    key = [\"rest\", self]\n  }",
    );
    assert_eq!(out, "");
}

#[test]
fn unschedule_needs_a_key_and_game_time() {
    let out = action(TIME, "  effect \"unschedule\" {}");
    assert!(out.contains("effect `unschedule` needs `key`"), "{out}");
    let out = action(
        TIME,
        "  effect \"unschedule\" {\n    key = \"rest\"\n    after = 1\n  }",
    );
    assert!(out.contains("after"), "{out}");
    let out = action("", "  effect \"unschedule\" {\n    key = \"rest\"\n  }");
    assert!(
        out.contains("`unschedule` needs Game Time, but this game system has no `time` block"),
        "{out}"
    );
}
