//! `any`, `all`, `count` and `filter` read a condition for each item, as
//! `each`, and `union`, `without` and `flatten` join lists: `charming-rpg check`
//! holds them to their shape (see Expressions in docs/dsl/expressions.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;

const BASE: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "STR" {
    type    = number
    default = 1
  }
  attribute "TAGS" {
    type    = list(string)
    default = []
  }
  attribute "GROUPS" {
    type    = list(list(string))
    default = []
  }
}
entity_type "place" {}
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
  name     = "Hero"
  location = home
}
"#;

/// What `charming-rpg check` says of `derived "D" { value = <value> }`.
fn said(value: &str) -> String {
    let text = format!(
        "{BASE}entity_type \"hero\" {{\n  extends = being\n  derived \"D\" {{\n    value = {value}\n  }}\n}}\n"
    );
    match load_sources(&[("game.charmrpg", &text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

#[test]
fn what_is_written_well_is_accepted() {
    for ok in [
        "any(self.TAGS, each == \"a\")",
        "all([1, 2], each > 0)",
        "any([true, false])",
        "count(self.TAGS, each != \"a\") + count([true, false])",
        "length(filter(self.TAGS, each != \"a\"))",
        "length(union(self.TAGS, [\"a\"])) + length(without(self.TAGS, [\"a\"]))",
        "length(flatten(self.GROUPS)) + length(flatten([self.TAGS, [\"a\"]]))",
    ] {
        assert_eq!(said(ok), "", "{ok}");
    }
}

#[test]
fn a_condition_is_true_or_false() {
    for (bad, name) in [
        ("any(self.TAGS, 2 + 1)", "any"),
        ("all(self.TAGS, 1)", "all"),
        ("count(self.TAGS, \"a\")", "count"),
        ("length(filter(self.TAGS, \"a\"))", "filter"),
    ] {
        let out = said(bad);
        assert!(
            out.contains(&format!(
                "what `{name}` reads for each item must be true or false"
            )),
            "{bad}: {out}"
        );
    }
}

#[test]
fn each_is_read_only_inside_the_condition() {
    let out = said("count([each], true)");
    assert!(out.contains("each"), "{out}");
    assert!(!out.is_empty(), "{out}");
    let out = said("length(filter(self.TAGS, true)) + length(self.TAGS)");
    assert_eq!(out, "");
}

#[test]
fn the_number_of_arguments_is_held_to() {
    for (bad, said_of) in [
        ("count()", "`count` takes 1 or 2 arguments"),
        ("any(self.TAGS, true, true)", "`any` takes 1 or 2 arguments"),
        ("length(filter(self.TAGS))", "`filter` takes 2 arguments"),
        ("length(union(self.TAGS))", "`union` takes 2 arguments"),
        ("length(without(self.TAGS))", "`without` takes 2 arguments"),
        (
            "length(flatten(self.TAGS, self.TAGS))",
            "`flatten` takes 1 argument",
        ),
    ] {
        let out = said(bad);
        assert!(out.contains(said_of), "{bad}: {out}");
    }
}

#[test]
fn flatten_refuses_what_is_not_a_list_where_it_is_seen() {
    for bad in [
        "flatten([[1], 2])",
        "flatten(3)",
        "flatten([\"a\", [\"b\"]])",
    ] {
        let out = said(&format!("length({bad})"));
        assert!(
            out.contains("`flatten` takes a list of lists"),
            "{bad}: {out}"
        );
    }
}

#[test]
fn a_content_function_may_not_take_a_built_in_name() {
    for name in ["count", "filter", "union", "without", "flatten"] {
        let text = format!("{BASE}function \"{name}\" {{\n  param \"x\" {{}}\n  value = 1\n}}\n");
        let out = match load_sources(&[("game.charmrpg", &text)], true) {
            Ok(_) => String::new(),
            Err(f) => f.render(),
        };
        assert!(out.contains("a built-in function"), "{name}: {out}");
    }
}

/// The warnings `charming-rpg check` gives of `rest`, each with its help.
fn warned_of(rest: &str) -> Vec<(String, String)> {
    let text = format!("{BASE}{rest}");
    let game = load_sources(&[("game.charmrpg", &text)], true)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    charming_rpg_dsl::warnings(&game)
        .into_iter()
        .map(|d| (d.message, d.help.unwrap_or_default()))
        .collect()
}

/// The warnings of a function's value, which reads `param.who`.
fn warned(value: &str) -> Vec<(String, String)> {
    warned_of(&format!(
        "function \"f\" {{\n  param \"who\" {{}}\n  value = {value}\n}}\nentity_type \"hero\" {{\n  extends = being\n  derived \"D\" {{\n    value = f(self)\n  }}\n}}\n"
    ))
}

#[test]
fn a_longer_form_is_warned_of_with_the_shorter_one() {
    for (long, short) in [
        (
            "[for t in param.who.TAGS : t if t != \"a\" && length(t) > 1]",
            "filter(param.who.TAGS, each != \"a\" && length(each) > 1)",
        ),
        ("[for t in param.who.TAGS : t]", "param.who.TAGS"),
        (
            "length([for t in param.who.TAGS : t if t == \"a\"])",
            "count(param.who.TAGS, each == \"a\")",
        ),
        (
            "length(filter(param.who.TAGS, each == \"a\"))",
            "count(param.who.TAGS, each == \"a\")",
        ),
        (
            "any([for t in param.who.TAGS : t == \"a\"])",
            "any(param.who.TAGS, each == \"a\")",
        ),
        (
            "all([for t in param.who.TAGS : t == \"a\"])",
            "all(param.who.TAGS, each == \"a\")",
        ),
        (
            "sum([for t in param.who.TAGS : t == \"a\" ? 1 : 0])",
            "count(param.who.TAGS, each == \"a\")",
        ),
        ("try(param.who.TAGS[0], null)", "first(param.who.TAGS)"),
        (
            "try({ a = 1, b = 2 }[param.who.STR], 3)",
            "switch(param.who.STR, { a = 1, b = 2 }, 3)",
        ),
    ] {
        let found = warned(long);
        let help = format!("write `{short}`");
        assert!(
            found
                .iter()
                .any(|(m, h)| m.ends_with("has a shorter form") && *h == help),
            "{long}: {found:?}"
        );
        // And the shorter one is taken, with nothing said of it
        assert_eq!(warned(short), [], "{short}");
    }
}

#[test]
fn what_has_no_shorter_form_is_not_warned_of() {
    for fine in [
        // It gathers something else, or says the place of each
        "[for t in param.who.TAGS : length(t) if t != \"a\"]",
        "[for i, t in param.who.TAGS : t if i > 0]",
        "length([for t in param.who.TAGS : t == \"a\"])",
        "sum([for t in param.who.TAGS : t == \"a\" ? 2 : 0])",
        // Its condition has an `each` of its own, which would hide the item
        "[for t in param.who.TAGS : t if any([\"a\", \"b\"], each == t)]",
        "any(param.who.TAGS, length([for t in [\"a\"] : t if t == each]) > 0)",
        "try(param.who.TAGS[1], null)",
        "try(param.who.TAGS[0], \"none\")",
    ] {
        assert_eq!(warned(fine), [], "{fine}");
    }
}

#[test]
fn a_long_form_put_in_from_a_let_is_said_where_it_is_written() {
    let found = warned_of(
        "function \"f\" {\n  param \"who\" {}\n  let {\n    kept = [for t in param.who.TAGS : t if t != \"a\"]\n  }\n  value = length(let.kept) > 0 ? let.kept : null\n}\nentity_type \"hero\" {\n  extends = being\n  derived \"D\" {\n    value = f(self)\n  }\n}\n",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].0.starts_with("`[for x in list : x if ...]`"),
        "{found:?}"
    );
}

#[test]
fn any_of_a_list_of_entities_is_refused_with_no_condition() {
    let beings = "filter(contents(self), is_a(each, entity_type.being))";
    for f in ["any", "all", "count"] {
        for list in [beings, "statuses(self)"] {
            let out = said(&format!("{f}({list})"));
            assert!(
                out.contains(&format!("`{f}` of one list needs a list of true and false")),
                "{f}({list}): {out}"
            );
        }
    }
    assert_eq!(said("any(contents(self), each.name == \"Hero\")"), "");
}

#[test]
fn a_rule_which_asks_what_is_always_true_is_warned_of() {
    let rule = |head: &str, when: &str| {
        warned_of(&format!(
            "event \"hurt\" {{\n  message = \"Ow.\"\n}}\nrule \"r\" {{\n  {head}\n  when = {when}\n  effect \"set\" {{\n    attribute = entity.hero.STR\n    value     = 2\n  }}\n}}\n"
        ))
        .into_iter()
        .filter(|(m, _)| m.contains("is always true here"))
        .count()
    };
    let hurt = "applies_to = being\n  on = event.hurt";
    let roll = "applies_to = being\n  on = engine.roll_made";
    assert_eq!(rule(hurt, "self.STR > 1 && trigger.target == self"), 1);
    assert_eq!(rule(roll, "trigger.roll.roller == self && self.STR > 1"), 1);
    assert_eq!(rule(roll, "self == trigger.roll.roller"), 1);
    // It may be false on either side of `||`, or where nobody is `self`
    assert_eq!(rule(roll, "trigger.roll.roller == self || self.STR > 1"), 0);
    assert_eq!(rule(roll, "trigger.roll.against == self"), 0);
    assert_eq!(rule("on = event.hurt", "trigger.target == entity.hero"), 0);
}
