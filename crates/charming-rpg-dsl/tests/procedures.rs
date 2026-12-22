//! Load errors for functions, procedures and division (see Procedures and Functions in docs/dsl/procedures.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

/// A small game system, to which each test adds the blocks it needs.
const BASE: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "STR" {
    type = number
  }
  attribute "LIF" {
    type    = number
    default = 3
  }
  attribute "NAME_TAG" {
    type    = string
    default = ""
  }
  derived "HIT" {
    value = self.STR + 1
  }
}
entity_type "place" {}
event "tick" {}
procedure "hurt" {
  param "who" {}
  param "amount" {
    type    = number
    default = 1
  }
  require {
    condition = param.who.LIF > 0
    reason    = "already down"
  }
  effect "change" {
    attribute = param.who.LIF
    by        = -param.amount
  }
}
procedure "attempt" {
  param "chance" {
    type = number
  }
  roll "r" {
    dice     = "1d100"
    succeeds = this.total <= param.chance
  }
  result {
    chance = param.chance
    hit    = roll.r.succeeded
  }
}
function "double" {
  param "x" {
    type = number
  }
  value = param.x * 2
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
  STR      = 2
}
"#;

fn errors(extra: &str) -> String {
    let text = format!("{BASE}{extra}");
    match load_sources(&[("test.charmrpg", &text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

fn action(body: &str) -> String {
    errors(&format!(
        "action \"a\" {{\n  label = \"A\"\n  actor = being\n{body}\n}}\n"
    ))
}

#[test]
fn base_is_valid() {
    assert_eq!(errors(""), "");
    assert_eq!(
        action(
            "  effect \"hurt\" {\n    who = self\n  }\n  effect \"attempt\" \"t\" {\n    chance = double(10)\n  }"
        ),
        ""
    );
}

#[test]
fn functions_and_procedures_cannot_use_themselves() {
    let out = errors(
        "function \"f\" {\n  param \"x\" {}\n  value = g(param.x)\n}\nfunction \"g\" {\n  param \"x\" {}\n  value = f(param.x)\n}\n",
    );
    assert!(
        out.contains("function `f` uses itself: f -> g -> f"),
        "{out}"
    );
    let out = errors("procedure \"p\" {\n  effect \"p\" {}\n}\n");
    assert!(out.contains("procedure `p` uses itself: p -> p"), "{out}");
}

#[test]
fn names_cannot_clash_with_the_engines() {
    let out = errors("function \"max\" {\n  value = 1\n}\n");
    assert!(out.contains("`max` is a built-in function"), "{out}");
    let out = errors("function \"select\" {\n  value = 1\n}\n");
    assert!(
        out.contains("`select` is kept for a built-in function to come"),
        "{out}"
    );
    let out = errors("procedure \"move\" {}\n");
    assert!(out.contains("`move` is a built-in effect"), "{out}");
    let out = errors("function \"double\" {\n  value = 1\n}\n");
    assert!(
        out.contains("function `double` is defined more than once"),
        "{out}"
    );
}

#[test]
fn function_arguments_are_checked() {
    let out = action("  let {\n    x = double()\n  }");
    assert!(out.contains("`double` takes 1 argument"), "{out}");
    let out = action("  let {\n    x = double(\"two\")\n  }");
    assert!(
        out.contains("parameter `x` of `double` is a number, but this is text"),
        "{out}"
    );
}

#[test]
fn functions_only_use_their_parameters() {
    let out = errors("function \"f\" {\n  value = self.STR\n}\n");
    assert!(out.contains("unknown name `self`"), "{out}");
    assert!(
        out.contains("a function can only use its parameters"),
        "{out}"
    );
}

#[test]
fn procedure_arguments_are_checked() {
    let out = action("  effect \"hurt\" {\n    whom = self\n  }");
    assert!(
        out.contains("procedure `hurt` has no parameter `whom`"),
        "{out}"
    );
    assert!(out.contains("did you mean `who`?"), "{out}");
    assert!(out.contains("procedure `hurt` needs `who`"), "{out}");
    let out = action("  effect \"hurt\" {\n    who    = self\n    amount = \"lots\"\n  }");
    assert!(
        out.contains("parameter `amount` of `hurt` is a number, but this is text"),
        "{out}"
    );
}

#[test]
fn a_mistake_inside_a_procedure_is_found_where_it_is_used() {
    // `param.who` is only known to be a being where `hurt2` is used, and
    // the mistake is reported once however often it is used.
    let out = errors(
        "procedure \"hurt2\" {\n  param \"who\" {}\n  effect \"change\" {\n    attribute = param.who.LIFE\n    by        = 1\n  }\n}\naction \"a\" {\n  label = \"A\"\n  actor = being\n  effect \"hurt2\" {\n    who = self\n  }\n  effect \"hurt2\" {\n    who = self\n  }\n}\n",
    );
    assert_eq!(
        out.matches("unknown attribute `LIFE` on entity type `being`")
            .count(),
        1,
        "{out}"
    );
}

#[test]
fn calls_are_named_once_and_results_read_by_name() {
    let out = action(
        "  effect \"attempt\" \"t\" {\n    chance = 1\n  }\n  effect \"attempt\" \"t\" {\n    chance = 2\n  }",
    );
    assert!(
        out.contains("there is already a call called `t` here"),
        "{out}"
    );
    let out =
        action("  effect \"attempt\" \"t\" {\n    chance = 1\n  }\n  message = \"${call.u.hit}\"");
    assert!(out.contains("unknown name `u`"), "{out}");
    let out =
        action("  effect \"change\" \"c\" {\n    attribute = self.LIF\n    by        = 1\n  }");
    assert!(
        out.contains("only a call to a procedure can be named"),
        "{out}"
    );
}

#[test]
fn labels_know_only_results_which_need_no_roll() {
    let ok = errors(
        "roll_flag \"advantage\" {}\naction \"a\" {\n  label = \"A ${call.t.chance} ${call.t.roll.r.flags.advantage}\"\n  actor = being\n  effect \"attempt\" \"t\" {\n    chance = 1\n  }\n}\n",
    );
    assert_eq!(ok, "");
    let out = errors(
        "action \"a\" {\n  label = \"A ${call.t.hit}\"\n  actor = being\n  effect \"attempt\" \"t\" {\n    chance = 1\n  }\n}\n",
    );
    assert!(
        out.contains("`hit` uses roll `r`, so it is only worked out after the roll"),
        "{out}"
    );
}

#[test]
fn a_procedure_with_requirements_needs_arguments_known_before_the_roll() {
    let out = action(
        "  roll \"r\" {\n    dice = \"1d6\"\n  }\n  effect \"hurt\" {\n    who    = self\n    amount = roll.r.total\n  }",
    );
    assert!(
        out.contains(
            "this uses roll `r`, but `hurt` has requirements, which are checked before the roll"
        ),
        "{out}"
    );
    // A procedure without requirements can use the roll.
    let out = action(
        "  roll \"r\" {\n    dice = \"1d6\"\n  }\n  effect \"attempt\" {\n    chance = roll.r.total\n  }",
    );
    assert_eq!(out, "");
}

#[test]
fn attribute_parameters_need_an_attribute() {
    let proc = "procedure \"bump\" {\n  param \"stat\" {\n    type = attribute(number)\n  }\n  effect \"change\" {\n    attribute = param.stat\n    by        = 1\n  }\n}\n";
    let ok = errors(&format!(
        "{proc}action \"a\" {{\n  label = \"A\"\n  actor = being\n  effect \"bump\" {{\n    stat = self.STR\n  }}\n}}\n"
    ));
    assert_eq!(ok, "");
    let out = errors(&format!(
        "{proc}action \"a\" {{\n  label = \"A\"\n  actor = being\n  effect \"bump\" {{\n    stat = 3\n  }}\n}}\n"
    ));
    assert!(out.contains("`attribute` must name an attribute"), "{out}");
    let out = errors(&format!(
        "{proc}action \"a\" {{\n  label = \"A\"\n  actor = being\n  effect \"bump\" {{\n    stat = self.NAME_TAG\n  }}\n}}\n"
    ));
    assert!(
        out.contains("parameter `stat` is an attribute which is a number, but `NAME_TAG` is text"),
        "{out}"
    );
    // Changing a parameter which is a value is a mistake.
    let out = errors(
        "procedure \"bad\" {\n  param \"n\" {\n    type = number\n  }\n  effect \"change\" {\n    attribute = param.n\n    by        = 1\n  }\n}\n",
    );
    assert!(
        out.contains("parameter `n` is a value, not an attribute"),
        "{out}"
    );
    let out = errors(
        "function \"f\" {\n  param \"a\" {\n    type = attribute(number)\n  }\n  value = 1\n}\n",
    );
    assert!(out.contains("functions only take values"), "{out}");
}

#[test]
fn watchers_cannot_use_procedures() {
    let out =
        errors("watcher \"w\" {\n  becomes = true\n  effect \"hurt\" {\n    who = null\n  }\n}\n");
    assert!(
        out.contains("a watcher cannot use procedure `hurt`"),
        "{out}"
    );
}

#[test]
fn remainder_is_arithmetic() {
    assert_eq!(action("  let {\n    x = 7 % 2\n  }"), "");
    let out = action("  let {\n    x = \"a\" % 2\n  }");
    assert!(out.contains("arithmetic"), "{out}");
}

#[test]
fn a_let_value_named_like_a_result_is_not_mistaken_for_it() {
    // `attempt` has a result `hit` which needs a roll; the action's own
    // `hit` does not, so `hurt` can use it.
    let out = action(
        "  let {\n    hit = 1\n  }\n  effect \"attempt\" \"t\" {\n    chance = 1\n  }\n  effect \"hurt\" {\n    who    = self\n    amount = let.hit\n  }",
    );
    assert_eq!(out, "");
}

#[test]
fn event_arguments_are_checked() {
    let event = "event \"poked\" {\n  param \"by\" {}\n  param \"how\" {\n    type    = number\n    default = 1\n  }\n}\n";
    let emit = |args: &str| {
        errors(&format!(
            "{event}action \"a\" {{\n  label = \"A\"\n  actor = being\n  effect \"emit\" {{\n    event  = poked\n    target = self\n    args {{\n{args}\n    }}\n  }}\n}}\n"
        ))
    };
    assert_eq!(emit("      by = self"), "");
    let out = emit("      bye = self");
    assert!(
        out.contains("event `poked` has no parameter `bye`"),
        "{out}"
    );
    assert!(out.contains("event `poked` needs `by` in `args`"), "{out}");
    let out = emit("      by  = self\n      how = \"hard\"");
    assert!(
        out.contains("parameter `how` of event `poked` is a number, but this is text"),
        "{out}"
    );
    // Rules read the arguments as `trigger.<name>`.
    let rule = "rule \"r\" {\n  on = poked\n  effect \"change\" {\n    attribute = trigger.by.LIF\n    by        = -trigger.how\n  }\n}\n";
    assert_eq!(errors(&format!("{event}{rule}")), "");
    let out = errors(&format!(
        "{event}{}",
        rule.replace("trigger.how", "trigger.hwo")
    ));
    assert!(out.contains("unknown name `hwo`"), "{out}");
    let out = errors("event \"e\" {\n  param \"target\" {}\n}\n");
    assert!(
        out.contains("`target` is already part of every event"),
        "{out}"
    );
}

#[test]
fn a_rules_message_can_use_its_calls() {
    let rule = "rule \"r\" {\n  on = tick\n  effect \"attempt\" \"t\" {\n    chance = 50\n  }\n  message = \"MESSAGE\"\n}\n";
    assert_eq!(
        errors(&rule.replace("MESSAGE", "Rolled: ${call.t.hit}")),
        ""
    );
    let out = errors(&rule.replace("MESSAGE", "Rolled: ${call.u.hit}"));
    assert!(out.contains("unknown name `u`"), "{out}");
}

#[test]
fn an_is_a_test_in_when_narrows_the_entity_type() {
    // `being` has no FUR, but the effect only applies to beasts, so a
    // procedure given any being can change a beast's FUR.
    let extra = "entity_type \"beast\" {\n  extends = being\n  attribute \"FUR\" {\n    type    = number\n    default = 0\n  }\n}\nprocedure \"groom\" {\n  param \"who\" {}\n  effect \"change\" {\n    WHEN\n    attribute = param.who.FUR\n    by        = 1\n  }\n}\naction \"g\" {\n  label = \"G\"\n  actor = being\n  effect \"groom\" {\n    who = self\n  }\n}\n";
    assert_eq!(
        errors(&extra.replace(
            "WHEN",
            "when      = self.LIF > 0 && is_a(param.who, entity_type.beast)"
        )),
        ""
    );
    let out = errors(&extra.replace("WHEN", "when      = self.LIF > 0"));
    assert!(
        out.contains("unknown attribute `FUR` on entity type `being`"),
        "{out}"
    );
}

#[test]
fn an_argument_must_be_of_its_parameters_type_or_be_shown_to_be() {
    // Bunny Trouble's `check` was given Uugh, a `being` with no STARTLED,
    // for a parameter of `creature`, a type extending `being`, and nothing
    // said so until it was played.
    let game = "entity_type \"creature\" {\n  extends = being\n  attribute \"STARTLED\" {\n    type    = bool\n    default = false\n  }\n}\nprocedure \"startle\" {\n  param \"who\" {\n    type = creature\n  }\n  effect \"set\" {\n    attribute = param.who.STARTLED\n    value     = true\n  }\n}\n";
    let out = errors(&format!(
        "{game}action \"a\" {{\n  label = \"A\"\n  actor = being\n  effect \"startle\" {{\n    who = self\n  }}\n}}\n"
    ));
    assert!(
        out.contains("parameter `who` of `startle` is a creature, but this is a being"),
        "{out}"
    );
    assert!(out.contains("1 error"), "said once: {out}");
    // An effect's own `when` shows it, as before.
    let out = errors(&format!(
        "{game}action \"a\" {{\n  label = \"A\"\n  actor = being\n  effect \"startle\" {{\n    when = is_a(self, entity_type.creature)\n    who  = self\n  }}\n}}\n"
    ));
    assert_eq!(out, "");
    // So does a rule's `when`.
    let out = errors(&format!(
        "{game}rule \"r\" {{\n  on         = tick\n  applies_to = being\n  when       = is_a(self, entity_type.creature)\n  effect \"set\" {{\n    attribute = self.STARTLED\n    value     = true\n  }}\n}}\n"
    ));
    assert_eq!(out, "");
    // And an action's `when`, for the whole action, its calls too.
    let out = errors(&format!(
        "{game}action \"a\" {{\n  label = \"A\"\n  actor = being\n  when  = is_a(self, entity_type.creature)\n  effect \"startle\" {{\n    who = self\n  }}\n}}\n"
    ));
    assert_eq!(out, "");
    // And a requirement, for what comes after it.
    let out = errors(&format!(
        "{game}action \"a\" {{\n  label = \"A\"\n  actor = being\n  require {{\n    condition = is_a(self, entity_type.creature)\n    reason    = \"not a creature\"\n  }}\n  effect \"set\" {{\n    attribute = self.STARTLED\n    value     = true\n  }}\n}}\n"
    ));
    assert_eq!(out, "");
}

#[test]
fn a_rejected_name_hides_nothing() {
    // The built-in `length` is still used where the rejected function is not.
    let out = errors(
        "function \"length\" {\n  value = 1\n}\naction \"a\" {\n  label = \"A ${length(\"ab\")}\"\n  actor = being\n}\n",
    );
    assert!(out.contains("`length` is a built-in function"), "{out}");
    assert!(!out.contains("takes 0 arguments"), "{out}");
    assert!(out.contains("1 error"), "{out}");
    // A second definition is rejected, and the first is used.
    let out = errors(
        "function \"double\" {\n  value = 1\n}\naction \"a\" {\n  label = \"A ${double(2)}\"\n  actor = being\n}\n",
    );
    assert!(
        out.contains("function `double` is defined more than once"),
        "{out}"
    );
    assert!(out.contains("1 error"), "{out}");
}

#[test]
fn a_rolls_field_is_not_mistaken_for_a_calls_result() {
    // `attempt` has a result `hit`, which needs its roll; a roll of the
    // action's own, read in the label, is not known before the roll either,
    // but is reported as itself.
    let out = errors(
        "action \"a\" {\n  label = \"A ${roll.q.hit}\"\n  actor = being\n  roll \"q\" {\n    dice = \"1d6\"\n  }\n  effect \"attempt\" \"t\" {\n    chance = 1\n  }\n}\n",
    );
    assert!(out.contains("`hit` is not known before the roll"), "{out}");
    assert!(!out.contains("uses roll `r`"), "{out}");
}

#[test]
fn the_engines_events_cannot_be_emitted() {
    let out = action("  effect \"emit\" {\n    event = engine.roll_made\n  }");
    assert!(
        out.contains(
            "`engine.roll_made` is one of the engine's own events, which only the engine sends"
        ),
        "{out}"
    );
}

#[test]
fn roll_mistakes_are_explained_where_they_are() {
    // A procedure's rolls are not an action's
    let out = errors(
        "procedure \"twice\" {\n  roll \"r\" {\n    dice = \"1d6\"\n  }\n  roll \"r\" {\n    dice = \"1d6\"\n  }\n}\n",
    );
    assert!(
        out.contains("there is already a roll called `r` here"),
        "{out}"
    );
    // A roll's dice are worked out before it is made
    let out = errors(
        "procedure \"own\" {\n  roll \"r\" {\n    dice = this.total > 0 ? \"1d6\" : \"1d4\"\n  }\n}\n",
    );
    assert!(
        out.contains("`total` is not known before the roll"),
        "{out}"
    );
    assert!(out.contains("in its own `dice`"), "{out}");
}

#[test]
fn a_set_after_a_set_of_the_same_in_one_moment_is_warned_of() {
    // Scorching Ray's three hits each set Life from what it was before the
    // first, so the last won, and the target gained Life.
    let warned = |effects: &str| {
        let text = format!(
            "{BASE}procedure \"scorch\" {{\n  param \"who\" {{}}\n  effect \"set\" {{\n    attribute = param.who.LIF\n    value     = param.who.LIF - 2\n  }}\n}}\naction \"a\" {{\n  label = \"A\"\n  actor = being\n{effects}\n}}\n"
        );
        let game = load_sources(&[("test.charmrpg", &text)], true).unwrap();
        charming_rpg_dsl::warnings(&game)
            .iter()
            .map(|d| d.message.clone())
            .collect::<Vec<_>>()
    };
    let twice =
        "  effect \"scorch\" {\n    who = self\n  }\n  effect \"scorch\" {\n    who = self\n  }";
    assert_eq!(
        warned(twice),
        [
            "this sets `self.LIF`, which an earlier effect also sets in the same moment, so only the last counts"
        ]
    );
    // A `change` adds to what is there, and a `set` of another is no matter.
    let fine = "  effect \"hurt\" {\n    who = self\n  }\n  effect \"hurt\" {\n    who = self\n  }\n  effect \"scorch\" {\n    who = self\n  }\n  effect \"set\" {\n    attribute = self.STR\n    value     = 1\n  }";
    assert!(warned(fine).is_empty(), "{:?}", warned(fine));
}

#[test]
fn a_call_reads_a_let_worked_out_before_it_but_not_one_after() {
    let chain = |second: &str| {
        action(&format!(
            "  let {{\n    first = call.t.chance\n    second = call.u.chance\n  }}\n  effect \"attempt\" \"t\" {{\n    chance = 1\n  }}\n  effect \"attempt\" \"u\" {{\n    chance = let.first\n  }}\n  effect \"attempt\" \"v\" {{\n    chance = {second}\n  }}"
        ))
    };
    assert_eq!(chain("let.second"), "");
    let out = action(
        "  let {\n    later = call.u.chance\n  }\n  effect \"attempt\" \"t\" {\n    chance = let.later\n  }\n  effect \"attempt\" \"u\" {\n    chance = 1\n  }",
    );
    assert!(
        out.contains("`later` uses call `u`, so it is only worked out after the roll"),
        "{out}"
    );
    assert!(out.contains("after the last call it reads"), "{out}");
    // The label knows only what is known before the rolls.
    let out = errors(
        "action \"a\" {\n  label = \"A ${let.first}\"\n  actor = being\n  let {\n    first = call.t.hit\n  }\n  effect \"attempt\" \"t\" {\n    chance = 1\n  }\n}\n",
    );
    assert!(out.contains("`first` uses call `t`"), "{out}");
}
