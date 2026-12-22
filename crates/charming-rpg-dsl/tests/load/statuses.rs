//! Statuses, what they change and what they give.

use super::*;

/// What is wrong with BASE and `status`, with an action of another type.
fn status_errors(status: &str) -> String {
    let text = format!(
        "{BASE}\nentity_type \"beast\" {{}}\naction \"gnaw\" {{\n  label = \"Gnaw\"\n  actor = beast\n}}\n{status}"
    );
    match load_sources(&[("test.charmrpg", &text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

const SHEEP: &str = r#"
group "form" {}
status "sheep" {
  applies_to = being
  label      = "Sheep"
  group      = form
  closes     = [hand]
  removes    = [punch]

  values {
    name = "${under.name}, a sheep"
    STR  = min(under.STR, 1)
    HIT  = under.STR
  }

  stores {
    LIF = 3
  }

  on_start {
    message = "Baa."
  }

  on_end {
    message = "${instance.name} is gone."

    effect "change" {
      attribute = self.LIF
      by        = min(instance.LIF, 0)
    }
  }
}
"#;

#[test]
fn a_status_says_what_it_changes() {
    let text = format!("{BASE}\n{SHEEP}");
    let game = match load_sources(&[("test.charmrpg", &text)], true) {
        Ok(g) => g,
        Err(f) => panic!("{}", f.render()),
    };
    let sheep = game.status("sheep").unwrap();
    assert_eq!(sheep.applies_to, "being");
    assert_eq!(sheep.group.as_deref(), Some("form"));
    let names: Vec<&str> = sheep.values.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["name", "STR", "HIT"]);
    assert_eq!(sheep.stores[0].0, "LIF");
    assert_eq!(sheep.closes, ["hand"]);
    assert_eq!(sheep.removes, ["punch"]);
    assert!(sheep.adds.is_empty());
    assert_eq!(sheep.on_end.effects.len(), 1);
    assert!(sheep.on_start.message.is_some());
}

#[test]
fn definitions_stored_before_statuses_have_none() {
    let game = load_sources(&[("s.charmrpg", BASE)], true).unwrap();
    let mut stored = serde_json::to_value(&game).unwrap();
    stored.as_object_mut().unwrap().remove("statuses");
    let read: charming_rpg_dsl::model::GameDefinition = serde_json::from_value(stored).unwrap();
    assert!(read.statuses.is_empty());
}

/// A status of `being`, with `body` in it.
fn status_with(body: &str) -> String {
    status_errors(&format!(
        "status \"o\" {{
  applies_to = being\n  label = \"O\"\n  {body}\n}}\n"
    ))
}

#[test]
fn a_status_needs_what_it_applies_to_and_a_label() {
    let out = status_errors("status \"o\" {}\n");
    assert!(out.contains("status `o` needs `applies_to`"), "{out}");
    assert!(out.contains("status `o` needs `label`"), "{out}");
}

#[test]
fn statuses_cannot_share_a_name() {
    let one = "status \"o\" {\n  applies_to = being\n  label = \"O\"\n}\n";
    let out = status_errors(&format!("{one}{one}"));
    assert!(
        out.contains("status `o` is defined more than once"),
        "{out}"
    );
}

#[test]
fn a_keyword_which_is_not_one_of_its_words_says_which_are_and_how_to_write_one() {
    let out = status_with("repeat = \"sideways\"");
    assert!(
        out.contains(
            "`repeat` must be \"restart\", \"keep\", \"longest\", \"stack\" or \"separate\", not \"sideways\""
        ),
        "{out}"
    );
    assert!(out.contains("e.g. `repeat = \"restart\"`"), "{out}");
    // Written without quotes it is not text, and says so
    let out = status_with("repeat = keep");
    assert!(out.contains("`repeat` must be \"restart\""), "{out}");
    assert!(!out.contains(", not \"keep\""), "{out}");
}

#[test]
fn a_name_defined_twice_says_where_it_was_first_and_what_to_do() {
    let one = "status \"o\" {\n  applies_to = being\n  label = \"O\"\n}\n";
    let out = status_errors(&format!("{one}{one}"));
    assert!(out.contains("first defined at"), "{out}");
    assert!(out.contains("give each status a name of its own"), "{out}");
}

#[test]
fn a_status_names_real_attributes() {
    let out = status_with("values {\n STRR = 1\n}");
    assert!(out.contains("unknown attribute `STRR`"), "{out}");
    assert!(out.contains("did you mean `STR`?"), "{out}");
}

#[test]
fn a_status_cannot_replace_where_something_is_or_what_it_is() {
    for name in ["location", "type", "position", "facing", "map"] {
        let out = status_with(&format!("values {{\n {name} = null\n}}"));
        assert!(out.contains(&format!("cannot replace `{name}`")), "{out}");
    }
}

#[test]
fn a_slot_is_closed_and_not_replaced() {
    let out = status_with("values {\n hand = null\n}");
    assert!(out.contains("use `closes = [hand]`"), "{out}");
}

#[test]
fn only_a_stored_attribute_can_be_in_stores() {
    let out = status_with("stores {\n HIT = 1\n}");
    assert!(out.contains("`HIT` is a derived attribute"), "{out}");
    let out = status_with("stores {\n name = \"Baa\"\n}");
    assert!(out.contains("`name` cannot be in `stores`"), "{out}");
}

#[test]
fn an_attribute_is_replaced_or_stored_but_not_both() {
    let out = status_with("values {\n LIF = 1\n}\nstores {\n LIF = 3\n}");
    assert!(out.contains("`LIF` is in both"), "{out}");
}

#[test]
fn an_attribute_is_given_once() {
    let out = status_with("values {\n STR = 1\n STR = 2\n}");
    assert!(out.contains("redefined attribute"), "{out}");
}

#[test]
fn a_status_value_fits_its_attribute() {
    let out = status_with("values {\n STR = \"big\"\n}");
    assert!(
        out.contains("`STR` is a number, but this value is text"),
        "{out}"
    );
    let out = status_with("values {\n name = 3\n}");
    assert!(out.contains("`name` is text"), "{out}");
}

#[test]
fn values_read_under_and_not_self() {
    let out = status_with("values {\n STR = self.STR + 1\n}");
    assert!(out.contains("`self` would ask this status again"), "{out}");
    assert_eq!(status_with("values {\n STR = under.STR + 1\n}"), "");
    let out = status_with("values {\n STR = under.SRT\n}");
    assert!(out.contains("SRT"), "{out}");
}

#[test]
fn under_and_form_belong_to_statuses() {
    let out = errors("by        = -1", "by        = under.STR");
    assert!(
        out.contains("only available in a status's `values`"),
        "{out}"
    );
    let out = errors("by        = -1", "by        = instance.STR");
    assert!(
        out.contains("only available in a status's `on_start`"),
        "{out}"
    );
}

#[test]
fn form_can_be_read_and_not_changed() {
    let out =
        status_with("on_end {\n effect \"change\" {\n attribute = instance.LIF\n by = 1\n }\n}");
    assert!(
        out.contains("`instance` can be read, but not changed"),
        "{out}"
    );
}

#[test]
fn a_status_closes_what_its_type_has() {
    let out = status_with("closes = [paw]");
    assert!(out.contains("`closes` names `paw`"), "{out}");
    let out = status_with("closes = hand");
    assert!(out.contains("expected a list of names"), "{out}");
}

#[test]
fn a_status_gives_and_takes_actions_its_type_can_take() {
    let out = status_with("adds = [nosuch]");
    assert!(out.contains("nosuch"), "{out}");
    let out = status_with("adds = [gnaw]");
    assert!(
        out.contains("`adds` names `gnaw`, an action of `beast`"),
        "{out}"
    );
    let out = status_with("adds = [punch]\nremoves = [punch]");
    assert!(out.contains("`punch` is in both"), "{out}");
}

#[test]
fn every_mistake_in_a_status_is_reported() {
    let out = status_with("closes = [paw]\nvalues {\n STRR = 1\n}\non_start {\n message = nope\n}");
    assert!(out.contains("`closes` names `paw`"), "{out}");
    assert!(out.contains("unknown attribute `STRR`"), "{out}");
    assert!(out.contains("unknown name `nope`"), "{out}");
}

#[test]
fn one_on_end_only() {
    let out = status_with("on_end {}\non_end {}");
    assert!(out.contains("more than one `on_end`"), "{out}");
}

#[test]
fn has_status_names_a_status() {
    let out = errors(
        "by        = -1",
        "by        = has_status(self, \"sheep\") ? 1 : 0",
    );
    assert!(
        out.contains("must be a status, e.g. `status.sheep`"),
        "{out}"
    );
    let out = errors(
        "by        = -1",
        "by        = has_status(self, status.nope) ? 1 : 0",
    );
    assert!(out.contains("unknown status `nope`"), "{out}");
}

#[test]
fn underlying_reads_as_its_argument_does() {
    assert_eq!(
        errors("by        = -1", "by        = underlying(self).STR"),
        ""
    );
    let out = errors("by        = -1", "by        = underlying(self).SRT");
    assert!(out.contains("SRT"), "{out}");
    let out = errors("by        = -1", "by        = underlying(self, self).STR");
    assert!(out.contains("underlying"), "{out}");
}

#[test]
fn status_effects_name_a_status_and_something_it_can_go_on() {
    let start = |status: &str, target: &str| {
        status_errors(&format!(
            "status \"o\" {{
  applies_to = being\n  label = \"O\"\n}}\naction \"a\" {{\n  label = \"A\"\n  actor = being\n  effect \"status\" {{\n    status = {status}\n    target  = {target}\n  }}\n  effect \"end_status\" {{\n    status = {status}\n    target  = {target}\n  }}\n}}\n"
        ))
    };
    assert_eq!(start("o", "self"), "");
    assert_eq!(start("status.o", "self"), "");
    assert!(start("nope", "self").contains("nope"));
    let out = start("o", "entity.home");
    assert!(out.contains("status `o` applies to `being`"), "{out}");
    let out = start("o", "1");
    assert!(out.contains("status `o` applies to `being`"), "{out}");
}

#[test]
fn status_effects_need_both_arguments() {
    let out = errors(
        "effect \"change\" {\n    attribute = self.LIF\n    by        = -1\n  }",
        "effect \"status\" {}",
    );
    assert!(out.contains("needs `status`"), "{out}");
    assert!(out.contains("needs `target`"), "{out}");
}

#[test]
fn lasts_needs_a_game_with_time_and_a_number() {
    let body = |lasts: &str| {
        status_errors(&format!(
            "status \"o\" {{
  applies_to = being\n  label = \"O\"\n}}\naction \"a\" {{\n  label = \"A\"\n  actor = being\n  effect \"status\" {{\n    status = o\n    target  = self\n    lasts   = {lasts}\n  }}\n}}\n"
        ))
    };
    let out = body("3");
    assert!(out.contains("`lasts`") && out.contains("time"), "{out}");
    let out = status_errors(
        "status \"o\" {\n  applies_to = being\n  label = \"O\"\n}\naction \"a\" {\n  label = \"A\"\n  actor = being\n  effect \"end_status\" {\n    status = o\n    target  = self\n    lasts   = 3\n  }\n}\n",
    );
    assert!(out.contains("unknown argument `lasts`"), "{out}");
}

#[test]
fn a_status_can_only_give_an_action_its_type_can_take_and_take_away_narrower_ones() {
    let text = BASE.replace(
        "entity_type \"item\" {",
        "entity_type \"hero_being\" {\n  extends = being\n}\naction \"pose\" {\n  label = \"Pose\"\n  actor = hero_being\n}\nentity_type \"item\" {",
    );
    let with = |body: &str| {
        let text = format!(
            "{text}\nstatus \"o\" {{\n  applies_to = being\n  label = \"O\"\n  {body}\n}}\n"
        );
        match load_sources(&[("test.charmrpg", &text)], true) {
            Ok(_) => String::new(),
            Err(f) => f.render(),
        }
    };
    assert_eq!(with("removes = [pose]"), "");
    let out = with("adds = [pose]");
    assert!(out.contains("`adds` names `pose`"), "{out}");
}

#[test]
fn a_rule_priority_is_a_name() {
    use charming_rpg_dsl::model::Priority;
    let rule = |priority: &str| {
        format!(
            "event \"e\" {{}}\nrule \"r\" {{\n  on = e\n{priority}  effect \"emit\" {{\n    event = e\n  }}\n}}\nscenario \"sc\""
        )
    };
    for (written, read) in [
        ("", Priority::Normal),
        ("  priority = \"first\"\n", Priority::First),
        ("  priority = \"last\"\n", Priority::Last),
    ] {
        let text = BASE.replace("scenario \"sc\"", &rule(written));
        let game = load_sources(&[("test.charmrpg", &text)], true)
            .unwrap_or_else(|f| panic!("{}", f.render()));
        assert_eq!(game.rules[0].priority, read, "{written}");
    }
    let out = errors("scenario \"sc\"", &rule("  priority = 1\n"));
    assert!(
        out.contains("`priority` must be \"first\" or \"last\""),
        "{out}"
    );
}

#[test]
fn a_status_names_a_declared_group() {
    assert_eq!(status_errors(SHEEP), "");
    let out = status_errors(&SHEEP.replace("group      = form", "group      = from"));
    assert!(out.contains("unknown group `from`"), "{out}");
    assert!(out.contains("did you mean `form`?"), "{out}");
    let out = status_errors(&SHEEP.replace("group      = form", "group      = \"form\""));
    assert!(
        out.contains("a group is named, not written as text"),
        "{out}"
    );
    assert!(out.contains("declare it with `group \"form\" {}`"), "{out}");
}

#[test]
fn a_definition_is_a_value_of_its_own_type() {
    let with = |ty: &str, value: &str| {
        errors(
            "entity_type \"place\" {}",
            &format!(
                "entity_type \"place\" {{\n  attribute \"STOCK\" {{\n    type    = {ty}\n    default = null\n  }}\n}}\ndefinition \"stick\" {{\n  type = item\n}}\ndefinition \"ogre\" {{\n  type = being\n  STR  = 9\n}}\nentity \"shed\" {{\n  type  = place\n  STOCK = {value}\n}}"
            ),
        )
    };
    assert_eq!(with("definition(item)", "stick"), "");
    assert_eq!(with("definition(item)", "definition.stick"), "");
    assert_eq!(with("definition", "ogre"), "");
    let out = with("definition(item)", "ogre");
    assert!(
        out.contains("`ogre` is a definition of a being, but one of a item is needed"),
        "{out}"
    );
    let out = with("definition(item)", "stik");
    assert!(out.contains("unknown definition `stik`"), "{out}");
    assert!(out.contains("did you mean `stick`?"), "{out}");
    let out = with("definition(item)", "\"stick\"");
    assert!(out.contains("expected a definition of a item"), "{out}");
}

#[test]
fn which_definition_an_entity_came_from_can_be_read_and_not_replaced() {
    let read = errors(
        "  effect \"change\" {\n    attribute = self.LIF\n    by        = -1\n  }",
        "  effect \"change\" {\n    attribute = self.LIF\n    by        = -1\n    when      = self.definition == definition.ogre || is_a(self, definition.ogre)\n  }",
    );
    assert!(read.contains("unknown definition `ogre`"), "{read}");
    let text = BASE.replace(
        "  effect \"change\" {\n    attribute = self.LIF\n    by        = -1\n  }",
        "  effect \"change\" {\n    attribute = self.LIF\n    by        = -1\n    when      = self.definition == definition.ogre || is_a(self, definition.ogre)\n  }",
    ) + "definition \"ogre\" {\n  type = being\n  STR  = 9\n}\n";
    assert!(load_sources(&[("test.charmrpg", &text)], true).is_ok());
    let out = errors(
        "    by        = -1\n  }",
        "    by        = -1\n  }\n  effect \"set\" {\n    attribute = self.definition\n    value     = null\n  }",
    );
    assert!(
        out.contains("`definition` is a built-in attribute"),
        "{out}"
    );
}

#[test]
fn rules_on_rolls_can_say_which_rolls() {
    let rule = |on: &str, rolls: &str| {
        let text = format!(
            "{BASE}roll_tag \"attack\" {{}}\nevent \"e\" {{}}\nrule \"r\" {{\n  on    = {on}\n  rolls = {rolls}\n  effect \"emit\" {{\n    event = e\n  }}\n}}\n"
        );
        match load_sources(&[("test.charmrpg", &text)], true) {
            Ok(game) => {
                assert!(game.rules[0].when.is_some(), "rolls is a condition");
                String::new()
            }
            Err(f) => f.render(),
        }
    };
    assert_eq!(rule("engine.roll_made", "[attack]"), "");
    let out = rule("e", "[attack]");
    assert!(
        out.contains("`rolls` is only for a rule or reaction on a roll"),
        "{out}"
    );
    let out = rule("engine.roll_resolved", "[atack]");
    assert!(out.contains("unknown roll tag `atack`"), "{out}");
}

#[test]
fn a_status_has_no_order() {
    let out = status_errors(&SHEEP.replace(
        "  group      = form\n",
        "  group      = form\n  order      = 10\n",
    ));
    assert!(
        out.contains("unknown argument `order` in status `sheep`"),
        "{out}"
    );
}
