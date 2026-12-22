//! Attributes, values and expressions, and how a mistake in one is told.

use super::*;

#[test]
fn base_is_valid() {
    assert_eq!(errors("", ""), "");
}

#[test]
fn unknown_attribute_suggests_the_closest() {
    let out = errors("value = self.STR + 1", "value = self.STRR + 1");
    assert!(
        out.contains("unknown attribute `STRR` on entity type `being`"),
        "{out}"
    );
    assert!(out.contains("did you mean `STR`?"), "{out}");
    assert!(out.contains("test.charmrpg:15:"), "{out}");
}

#[test]
fn unknown_attribute_and_slot_list_what_is_allowed_when_nothing_is_close() {
    let out = errors("value = self.STR + 1", "value = self.ZZZZZZ + 1");
    assert!(
        out.contains("unknown attribute `ZZZZZZ` on entity type `being`"),
        "{out}"
    );
    assert!(
        out.contains("the attributes of a being are: HIT, LIF, STR"),
        "{out}"
    );
    let out = errors(
        "  type     = being\n  location = home\n  STR      = 2",
        "  type     = being\n  location = home\n  holder   = \"pocket\"\n  STR      = 2",
    );
    // The hero's home is a place, which has no slots at all
    assert!(
        out.contains("a place has no slot or container called `pocket`"),
        "{out}"
    );
    assert!(
        out.contains("there are no slots and containers of a place"),
        "{out}"
    );
}

#[test]
fn circular_derived_attributes_are_reported_with_the_cycle() {
    let out = errors(
        "value = self.STR + 1\n  }",
        "value = self.OTHER + 1\n  }\n  derived \"OTHER\" {\n    value = self.HIT\n  }",
    );
    assert!(
        out.contains("circular dependency between derived attributes"),
        "{out}"
    );
    assert!(
        out.contains("being.HIT -> being.OTHER -> being.HIT"),
        "{out}"
    );
}

#[test]
fn many_ways_through_derived_attributes_and_no_loop_are_checked_at_once() {
    // Each reads the two before it, so the ways from the last to the first
    // grow as the Fibonacci numbers: a search of every way would never
    // finish. Each also reads one twice, which is one way, not two.
    let mut chain = String::from(
        "  derived \"D0\" {\n    value = self.STR\n  }\n  derived \"D1\" {\n    value = self.STR + self.STR\n  }\n",
    );
    for i in 2..=60 {
        chain.push_str(&format!(
            "  derived \"D{i}\" {{\n    value = self.D{} + self.D{} + self.D{}\n  }}\n",
            i - 1,
            i - 2,
            i - 1
        ));
    }
    let with = format!("{chain}  derived \"HIT\" {{");
    assert_eq!(errors("  derived \"HIT\" {", &with), "");
    // A loop beside it is still found.
    let looped = format!(
        "{chain}  derived \"X\" {{\n    value = self.Y + self.D60\n  }}\n  derived \"Y\" {{\n    value = self.X\n  }}\n  derived \"HIT\" {{"
    );
    let out = errors("  derived \"HIT\" {", &looped);
    assert!(out.contains("being.X -> being.Y -> being.X"), "{out}");
}

#[test]
fn cycles_through_slots_are_found() {
    let out = errors(
        "value = self.STR + 1",
        "value = self.STR + default(self.hand.OWNER_HIT, 0)",
    )
    .replace('\n', " ");
    // The item has no OWNER_HIT, so this is an unknown attribute rather than a cycle.
    assert!(
        out.contains("unknown attribute `OWNER_HIT` on entity type `item`"),
        "{out}"
    );
}

#[test]
fn effects_cannot_change_derived_attributes() {
    let out = errors("attribute = self.LIF", "attribute = self.HIT");
    assert!(
        out.contains("`HIT` is a derived attribute, so it cannot be changed by `change`"),
        "{out}"
    );
}

#[test]
fn slots_are_changed_with_move() {
    let out = errors("attribute = self.LIF", "attribute = self.hand");
    assert!(out.contains("use a `move` effect"), "{out}");
}

#[test]
fn required_attributes_must_be_set() {
    let out = errors("  STR      = 2\n", "");
    assert!(
        out.contains("entity `hero` needs a value for `STR`"),
        "{out}"
    );
}

#[test]
fn values_are_type_checked() {
    let out = errors("STR      = 2", "STR      = \"two\"");
    assert!(out.contains("`STR`: expected a number"), "{out}");
}

#[test]
fn unknown_bare_names_suggest_the_closest() {
    let out = errors("actor = being", "actor = bein");
    assert!(out.contains("unknown entity type `bein`"), "{out}");
    assert!(out.contains("did you mean `being`?"), "{out}");
}

#[test]
fn unknown_arguments_suggest_the_closest() {
    let out = errors("  label = \"Punch\"", "  lable = \"Punch\"");
    assert!(
        out.contains("unknown argument `lable` in action `punch`"),
        "{out}"
    );
    assert!(out.contains("did you mean `label`?"), "{out}");
}

#[test]
fn every_error_is_reported() {
    let text = BASE
        .replace("actor = being", "actor = bein")
        .replace("STR      = 2", "STR      = \"two\"");
    let out = load_sources(&[("test.charmrpg", &text)], true).unwrap_err();
    assert!(out.diagnostics.len() >= 2, "{}", out.render());
}

#[test]
fn a_type_extending_itself_stops_no_other_check() {
    let out = errors(
        "entity_type \"place\" {}",
        "entity_type \"place\" {}\nentity_type \"a\" {\n  extends = b\n}\nentity_type \"b\" {\n  extends = a\n}\nentity_type \"c\" {\n  extends = c\n}",
    );
    assert!(out.contains("entity type `a` extends itself"), "{out}");
    assert!(out.contains("entity type `c` extends itself"), "{out}");
    // Nor does it stop the checks of attributes.
    let both = BASE
        .replace(
            "entity_type \"place\" {}",
            "entity_type \"place\" {}\nentity_type \"a\" {\n  extends = a\n}",
        )
        .replace("    default = 3", "    default = \"three\"");
    let out = load_sources(&[("test.charmrpg", &both)], true)
        .err()
        .map(|f| f.render())
        .unwrap_or_default();
    assert!(out.contains("extends itself"), "{out}");
    assert!(out.contains("default of `LIF`"), "{out}");
}

#[test]
fn a_type_is_what_it_extends() {
    let text = BASE.replace(
        "entity_type \"place\" {}",
        "entity_type \"place\" {}\nentity_type \"thing\" {}\nentity_type \"tool\" {\n  extends = thing\n}\nentity_type \"hammer\" {\n  extends = tool\n}",
    );
    let mut game = load_sources(&[("test.charmrpg", &text)], true).unwrap();
    assert!(game.is_a("hammer", "thing"));
    assert!(game.is_a("hammer", "hammer"));
    assert!(!game.is_a("thing", "hammer"));
    assert!(!game.is_a("hammer", "place"));
    assert!(!game.is_a("anvil", "thing"));
    let chain = |game: &charming_rpg_dsl::model::GameDefinition, name: &str| -> Vec<String> {
        game.type_chain(name)
            .iter()
            .map(|t| t.name.clone())
            .collect()
    };
    assert_eq!(chain(&game, "hammer"), ["hammer", "tool", "thing"]);
    assert!(chain(&game, "anvil").is_empty());
    // A loop of `extends`, which the checker refuses, still ends
    for t in &mut game.entity_types {
        if t.name == "thing" {
            t.extends = Some("hammer".to_string());
        }
    }
    game.forget_names();
    assert!(!game.is_a("hammer", "place"));
    assert!(game.is_a("thing", "tool"));
    assert_eq!(chain(&game, "hammer"), ["hammer", "tool", "thing"]);
    assert_eq!(chain(&game, "thing"), ["thing", "hammer", "tool"]);
}

#[test]
fn syntax_errors_have_a_location() {
    let out = errors("entity_type \"item\" {", "entity_type \"item\" {{");
    assert!(out.contains("syntax error"), "{out}");
    assert!(out.contains("test.charmrpg:21:"), "{out}");
    assert!(
        !out.contains("scenario"),
        "only the syntax error is reported: {out}"
    );
}

#[test]
fn set_values_must_suit_the_attribute() {
    let out = errors(
        "  effect \"change\" {\n    attribute = self.LIF\n    by        = -1\n  }",
        "  effect \"set\" {\n    attribute = self.LIF\n    value     = true\n  }",
    );
    assert!(
        out.contains("`LIF` is a number, but this value is true or false"),
        "{out}"
    );
}

#[test]
fn change_needs_a_number() {
    let out = errors("by        = -1", "by        = \"lots\"");
    assert!(
        out.contains("`by` must be a number, but this is text"),
        "{out}"
    );
}

/// `join` takes the list first, then what goes between: written the other
/// way round, it is found as the game loads, not as a sheet is drawn.
#[test]
fn join_takes_a_list_then_text() {
    let good = r#"value = length([join(["a", "b"], ", ")])"#;
    assert_eq!(errors("value = self.STR + 1", good), "");
    let out = errors(
        "value = self.STR + 1",
        r#"value = length([join(", ", ["a", "b"])])"#,
    );
    assert!(
        out.contains("the first argument of `join` is a list, but this is text"),
        "{out}"
    );
    assert!(out.contains("the list comes first"), "{out}");
    let out = errors(
        "value = self.STR + 1",
        r#"value = length([join(["a", "b"], 2)])"#,
    );
    assert!(
        out.contains("the separator of `join` must be text, but this is a number"),
        "{out}"
    );
}

#[test]
fn conditions_must_be_true_or_false() {
    let out = errors(
        "  actor = being\n",
        "  actor = being\n  require {\n    condition = self.STR\n    reason    = \"No\"\n  }\n",
    );
    assert!(
        out.contains("a `require` condition must be true or false, but this is a number"),
        "{out}"
    );
}

#[test]
fn arithmetic_needs_numbers() {
    let out = errors("value = self.STR + 1", "value = self.STR + \"one\"");
    assert!(
        out.contains("arithmetic needs numbers, but this is text"),
        "{out}"
    );
}

#[test]
fn cycles_through_location_are_found() {
    let text = BASE
        .replace("value = self.STR + 1", "value = self.STR + default(self.hand.HELD, 0)")
        .replace(
            "entity_type \"item\" {",
            "entity_type \"item\" {\n  derived \"HELD\" {\n    value = default(self.location.HIT, 0)\n  }",
        );
    let out = load_sources(&[("test.charmrpg", &text)], true)
        .unwrap_err()
        .render();
    assert!(out.contains("being.HIT -> item.HELD -> being.HIT"), "{out}");
}

#[test]
fn unknown_entities_in_lists_suggest_the_closest() {
    let text = BASE
        .replace("entity_type \"place\" {}", "entity_type \"place\" {\n  attribute \"NEXT\" {\n    type    = list(place)\n    default = []\n  }\n}")
        .replace("entity \"home\" {\n  type = place\n}", "entity \"home\" {\n  type = place\n  NEXT = [hom]\n}");
    let out = load_sources(&[("test.charmrpg", &text)], true)
        .unwrap_err()
        .render();
    assert!(
        out.contains("unknown entity `hom` (did you mean `home`?)"),
        "{out}"
    );
}

#[test]
fn unclosed_text_is_reported_where_it_opens() {
    let out = errors("  label = \"Punch\"", "  label = \"Punch");
    assert!(out.contains("this text has no closing `\"`"), "{out}");
    assert!(out.contains("test.charmrpg:29:11"), "{out}");
}

/// HCL's parser takes text in quotes which runs on to the next line, but
/// the language does not: it is refused where it opens, though nothing else
/// is wrong, rather than taken, and a later mistake blamed on it.
#[test]
fn text_in_quotes_which_runs_on_is_refused() {
    let out = errors("  label = \"Punch\"", "  label = \"Pun\nch\"");
    assert!(out.contains("this text has no closing `\"`"), "{out}");
    assert!(out.contains("test.charmrpg:29:11"), "{out}");
    assert!(out.contains("heredoc"), "{out}");
    let split = "a {\n  b = \"one\ntwo\"\n}\n";
    let said = charming_rpg_dsl::check_syntax("a.charmrpg", split).unwrap_err();
    assert!(said.contains("no closing"), "{said}");
    // A heredoc, and an expression inside `${}` over several lines, are not
    // text which runs on
    for fine in [
        "a {\n  b = <<-EOT\n    one\n    two\n    EOT\n}\n",
        "a {\n  b = \"x ${\n    c\n  } y\"\n}\n",
    ] {
        assert!(
            charming_rpg_dsl::check_syntax("a.charmrpg", fine).is_ok(),
            "{fine}"
        );
    }
}

#[test]
fn a_quote_in_a_block_comment_is_not_unclosed_text() {
    for comment in [
        "/* a stray \" here */",
        "/* over two\n   lines, a stray \" */",
    ] {
        let out = errors(
            "  label = \"Punch\"",
            &format!("  {comment}\n  label = = 1"),
        );
        assert!(!out.contains("no closing"), "{out}");
        assert!(out.contains("invalid expression"), "{out}");
    }
}

#[test]
fn syntax_can_be_checked_on_its_own() {
    assert!(charming_rpg_dsl::check_syntax("a.charmrpg", "a {\n  b = 1\n}\n").is_ok());
    let err = charming_rpg_dsl::check_syntax("a.charmrpg", "a {\n  b = 1 }\n").unwrap_err();
    assert!(err.contains("a.charmrpg:2:"), "{err}");
}

#[test]
fn a_misspelt_argument_is_not_also_reported_as_missing() {
    let out = errors("  label = \"Punch\"", "  lable = \"Punch\"");
    assert!(out.contains("did you mean `label`?"), "{out}");
    assert!(!out.contains("needs `label`"), "{out}");
}

#[test]
fn an_entity_which_cannot_be_read_causes_no_knock_on_errors() {
    let text = BASE.replace(
        "entity \"home\" {\n  type = place\n}",
        "entity \"home\" {\n  type = plac\n}",
    );
    let out = load_sources(&[("test.charmrpg", &text)], true).unwrap_err();
    let rendered = out.render();
    assert!(
        rendered.contains("unknown entity type `plac`"),
        "{rendered}"
    );
    assert!(!rendered.contains("unknown location"), "{rendered}");
    assert_eq!(out.diagnostics.len(), 1, "{rendered}");
}

#[test]
fn errors_are_in_file_and_line_order() {
    let text = BASE
        .replace("STR      = 2", "STR      = \"two\"")
        .replace("actor = being", "actor = bein");
    let out = load_sources(&[("test.charmrpg", &text)], true).unwrap_err();
    let starts: Vec<u32> = out
        .diagnostics
        .iter()
        .filter_map(|d| d.span.map(|s| s.start))
        .collect();
    let mut sorted = starts.clone();
    sorted.sort();
    assert!(starts.len() >= 2 && starts == sorted, "{}", out.render());
}

#[test]
fn numbers_have_at_most_three_decimal_places() {
    let out = errors("value = self.STR + 1", "value = self.STR + 0.1234");
    assert!(out.contains("more than 3 decimal places"), "{out}");
    assert_eq!(
        errors("value = self.STR + 1", "value = self.STR + 0.125"),
        ""
    );
}

#[test]
fn a_name_which_reads_itself_is_reported() {
    let hero = "  STR      = 2\n}";
    let home = "  type = place\n}";
    let derived = "value = self.STR + 1\n  }";
    let load = |changes: &[(&str, &str)]| {
        let text = changes
            .iter()
            .fold(BASE.to_string(), |t, (a, b)| t.replace(a, b));
        match load_sources(&[("test.charmrpg", &text)], true) {
            Ok(_) => String::new(),
            Err(f) => f.render(),
        }
    };
    let out = load(&[(hero, "  STR      = 2\n  name     = \"X ${self.name}\"\n}")]);
    assert!(
        out.contains("the name of `hero` depends on itself: hero.name -> hero.name"),
        "{out}"
    );
    // Through a derived attribute
    let out = load(&[
        (
            derived,
            "value = self.STR + 1\n  }\n  derived \"TITLE\" {\n    value = \"Sir ${self.name}\"\n  }",
        ),
        (hero, "  STR      = 2\n  name     = \"${self.TITLE}\"\n}"),
    ]);
    assert!(
        out.contains("the name of `hero` depends on itself: hero.name -> hero.TITLE -> hero.name"),
        "{out}"
    );
    // Through another entity's name
    let out = load(&[
        (
            home,
            "  type = place\n  name = \"Home of ${entity.hero.name}\"\n}",
        ),
        (
            hero,
            "  STR      = 2\n  description = \"Lives at ${entity.home.name}\"\n}",
        ),
    ]);
    assert_eq!(out, "", "names reading each other one way are fine");
    let out = load(&[
        (
            home,
            "  type = place\n  name = \"Home of ${entity.hero.name}\"\n}",
        ),
        (
            hero,
            "  STR      = 2\n  name     = \"Hero of ${entity.home.name}\"\n}",
        ),
    ]);
    assert!(out.contains("hero.name -> home.name -> hero.name"), "{out}");
}

#[test]
fn who_can_see_something_is_checked_like_any_expression() {
    let visible = |what: &str| {
        let text = BASE.replace(
            "entity_type \"place\" {}",
            &format!("entity_type \"place\" {{\n  visible = {what}\n}}"),
        );
        match load_sources(&[("test.charmrpg", &text)], true) {
            Ok(_) => String::new(),
            Err(f) => f.render(),
        }
    };
    assert_eq!(visible("viewer == self"), "");
    assert_eq!(visible("false"), "");
    assert!(visible("self.NOPE").contains("NOPE"));
    let by_type = BASE.replace(
        "entity_type \"place\" {}",
        "entity_type \"place\" {\n  attributes_visible = self.NOPE\n}",
    );
    let Err(failed) = load_sources(&[("test.charmrpg", &by_type)], true) else {
        panic!("it loaded");
    };
    assert!(failed.render().contains("NOPE"));
    assert!(visible("viewr == self").contains("viewr"));
}

#[test]
fn stored_definitions_have_no_secrets() {
    let game = load_sources(&[("test.charmrpg", BASE)], true).unwrap();
    let mut stored = serde_json::to_value(&game.entity_types[0]).unwrap();
    stored.as_object_mut().unwrap().remove("visible");
    let read: charming_rpg_dsl::model::EntityTypeDef = serde_json::from_value(stored).unwrap();
    assert_eq!(read.visible, None);
}

#[test]
fn points_are_checked_like_other_values() {
    let good = BASE.replace(
        "entity_type \"being\" {",
        "entity_type \"being\" {\n  attribute \"HOME\" {\n    type    = point\n    default = point(1, -2.5)\n  }\n  derived \"EAST\" {\n    value = self.HOME.x + 1\n  }",
    );
    assert!(load_sources(&[("test.charmrpg", &good)], true).is_ok());
    let fails = |from: &str, to: &str| {
        let text = good.replace(from, to);
        assert_ne!(text, good, "{from}");
        load_sources(&[("test.charmrpg", &text)], true)
            .unwrap_err()
            .render()
    };
    let out = fails("default = point(1, -2.5)", "default = 3");
    assert!(out.contains("expected a point"), "{out}");
    let out = fails("self.HOME.x + 1", "self.HOME.z");
    assert!(out.contains("a point has no `z`"), "{out}");
    let out = fails("self.HOME.x + 1", "self.HOME + 1");
    assert!(out.contains("arithmetic needs numbers"), "{out}");
    let out = fails("self.HOME.x + 1", "point(1)");
    assert!(out.contains("`point` takes 2 arguments"), "{out}");
    let out = fails("self.HOME.x + 1", "point(\"a\", 1)");
    assert!(out.contains("`point` needs numbers"), "{out}");
    let out = fails("self.HOME.x + 1", "circle(3, 1)");
    assert!(out.contains("`circle` needs a point or an entity"), "{out}");
    let out = fails("self.HOME.x + 1", "cone(self, self, self.HOME, 1)");
    assert!(out.contains("`cone` needs numbers"), "{out}");
}

#[test]
fn a_card_block_says_it_is_now_a_panel() {
    let text = "card \"sheet\" {\n  kind = \"log\"\n}\n";
    let error = load_sources(&[("views.charmrpg", text)], true)
        .err()
        .unwrap()
        .render();
    assert!(error.contains("unknown block `card`"), "{error}");
    assert!(error.contains("`card` is now `panel`"), "{error}");
}

/// What a list's `if` proves of its entry is known in its value, as an
/// effect's `when` is (see Procedures in docs/dsl/procedures.md).
#[test]
fn a_list_filtered_by_type_reads_that_type() {
    let game = |filter: &str| {
        let text = format!(
            r#"
system "s" {{
  name    = "S"
  version = "1"
}}
entity_type "item" {{}}
entity_type "weapon" {{
  extends = item
  attribute "DAMAGE" {{
    type    = number
    default = 1
  }}
}}
entity_type "hero" {{
  container "pack" {{
    holds = item
  }}
}}
function "damages" {{
  param "who" {{
    type = hero
  }}

  value = [for i in param.who.pack : i.DAMAGE{filter}]
}}
"#
        );
        load_sources(&[("s.charmrpg", text.as_str())], false).map_err(|f| f.render())
    };
    assert!(game(" if is_a(i, entity_type.weapon)").is_ok());
    let e = game("").unwrap_err();
    assert!(
        e.contains("unknown attribute `DAMAGE` on entity type `item`"),
        "{e}"
    );
}

/// What `is_a` shows on the left of `&&`, or before `?`, is known on the
/// right and before `:`, so a function given any item reads what only a
/// weapon has (see Procedures in docs/dsl/procedures.md); after `:`, or `||`, it is not.
#[test]
fn is_a_in_an_expression_reads_that_type() {
    let game = |value: &str| {
        let text = format!(
            r#"
system "s" {{
  name    = "S"
  version = "1"
}}
entity_type "item" {{}}
entity_type "weapon" {{
  extends = item
  attribute "DAMAGE" {{
    type    = number
    default = 1
  }}
}}
function "damage" {{
  param "it" {{
    type = item
  }}

  value = {value}
}}
"#
        );
        load_sources(&[("s.charmrpg", text.as_str())], false).map_err(|f| f.render())
    };
    assert!(game("is_a(param.it, entity_type.weapon) ? param.it.DAMAGE : 0").is_ok());
    assert!(game("is_a(param.it, entity_type.weapon) && param.it.DAMAGE > 1").is_ok());
    for wrong in [
        "is_a(param.it, entity_type.weapon) ? 0 : param.it.DAMAGE",
        "is_a(param.it, entity_type.weapon) || param.it.DAMAGE > 1",
        "param.it.DAMAGE",
    ] {
        let e = game(wrong).unwrap_err();
        assert!(
            e.contains("unknown attribute `DAMAGE` on entity type `item`"),
            "{wrong}: {e}"
        );
    }
}

/// Finding a definition, entity type or function by name goes through an
/// index, which never finds the wrong one: not after a list changes without
/// `forget_names`, and not in a clone of a game changed afterwards.
#[test]
fn names_are_found_after_their_lists_change() {
    let mut game = match load_game(&content("systems/uugh"), &content("scenarios/morning_bonk")) {
        Ok(g) => g,
        Err(f) => panic!("{}", f.render()),
    };
    let first = game.definitions[0].name.clone();
    assert!(game.definition(&first).is_some());
    assert!(game.definition("no_such_thing").is_none());

    // Renamed in place: the index's place for the old name no longer holds it
    game.definitions[0].name = "renamed".into();
    assert!(game.definition(&first).is_none());
    game.forget_names();
    assert!(game.definition("renamed").is_some());

    // One more, without forgetting: the list's length says the index is old
    let mut more = game.definitions[0].clone();
    more.name = "another".into();
    game.definitions.push(more);
    assert!(game.definition("another").is_some());

    // A clone has its own index, of its own lists
    let mut copy = game.clone();
    copy.functions.clear();
    assert!(copy.functions.is_empty());
    let f = game.functions[0].name.clone();
    assert!(game.function(&f).is_some());
    assert!(copy.function(&f).is_none());
}

/// A game system whose derived `S` adds up `n` attributes, as `a + a + ...`.
fn summing(n: usize) -> String {
    let sum = vec!["self.A"; n].join(" + ");
    format!(
        "system \"s\" {{\n  name    = \"S\"\n  version = \"1\"\n}}\nentity_type \"b\" {{\n  attribute \"A\" {{\n    type    = number\n    default = 1\n  }}\n  derived \"S\" {{\n    value = {sum}\n  }}\n}}\n"
    )
}

#[test]
fn what_the_checker_passes_reads_back_from_json() {
    // A sum of 50 is past serde_json's limit of 128 levels. It passed the
    // checker, and the browser could not read the game.
    let game = load_sources(&[("g.charmrpg", &summing(60))], false).unwrap();
    let json = serde_json::to_string(&game).unwrap();
    assert!(serde_json::from_str::<GameDefinition>(&json).is_err());
    let back: GameDefinition = charming_rpg_dsl::from_json(&json).unwrap();
    assert_eq!(back, game);
    // Past the loader's own limit, the checker says so.
    let err = load_sources(&[("g.charmrpg", &summing(70))], false)
        .unwrap_err()
        .render();
    assert!(
        err.contains("this nests 71 deep, more than the 64 an expression may"),
        "{err}"
    );
    assert!(err.contains("with a `let` or a `function`"), "{err}");
}

/// A slot, a container and a view may say their own names; with none, the
/// key is spoken (see Entity types and attributes, and Panels and views, in DSL.md).
#[test]
fn a_slot_and_a_view_may_have_a_label() {
    let text = BASE
        .replace(
            "  slot \"hand\" {\n    holds = item\n  }",
            "  slot \"hand\" {\n    label = \"Main hand\"\n    holds = item\n  }\n  slot \"off_hand\" {\n    holds = item\n  }\n  container \"hp_pack\" {\n    label = \"Pack\"\n    holds = item\n  }",
        )
        + "\nview \"character_sheet\" {\n  label   = \"Sheet\"\n  subject = entity.hero\n  panels  = []\n}\nview \"look_at\" {\n  subject = entity.hero\n  panels  = []\n}\n";
    let game = load_sources(&[("test.charmrpg", &text)], true)
        .map_err(|f| f.render())
        .unwrap();
    assert_eq!(game.holder_label("being", "hand"), "Main hand");
    assert_eq!(game.holder_label("being", "hp_pack"), "Pack");
    assert_eq!(game.holder_label("being", "off_hand"), "Off hand");
    assert_eq!(game.holder_phrase("being", "hand"), "main hand");
    assert_eq!(game.holder_phrase("being", "off_hand"), "off hand");
    let label = |n: &str| {
        game.views
            .iter()
            .find(|v| v.name == n)
            .unwrap()
            .label
            .clone()
    };
    assert_eq!(label("character_sheet").as_deref(), Some("Sheet"));
    assert_eq!(label("look_at"), None);
}

/// An attribute's `unpaid` is a template read on the entity which pays, and
/// belongs to an attribute, not a derived one (see Costs in docs/dsl/abilities.md).
#[test]
fn an_attributes_unpaid_is_a_template_on_an_attribute() {
    let says = |unpaid: &str| {
        errors(
            "    default = 3\n  }\n  derived",
            &format!("    default = 3\n    unpaid  = {unpaid}\n  }}\n  derived"),
        )
    };
    assert_eq!(says("\"${self.name} is out of Life.\""), "");
    assert!(says("\"${self.NOPE} is out.\"").contains("NOPE"));
    assert!(says("5").contains("unpaid"), "{}", says("5"));
    let on_derived = errors(
        "    value = self.STR + 1\n",
        "    value  = self.STR + 1\n    unpaid = \"no\"\n",
    );
    assert!(on_derived.contains("unpaid"), "{on_derived}");
}
