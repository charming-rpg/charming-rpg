//! Commands, events, procedures and abilities.

use super::*;

#[test]
fn commands_are_checked() {
    let check = |command: &str| {
        let text = format!("{BASE}\n{command}\n");
        match load_sources(&[("test.charmrpg", &text)], true) {
            Ok(game) => {
                assert_eq!(game.commands.len(), 1);
                String::new()
            }
            Err(f) => f.render(),
        }
    };
    let good = "command \"hurt\" {\n  label = \"Hurt\"\n  for   = being\n  param \"amount\" {\n    type    = number\n    label   = \"How much\"\n    options = [1, 2]\n    default = 1\n  }\n  effect \"change\" {\n    attribute = self.LIF\n    by        = -param.amount\n  }\n}";
    assert_eq!(check(good), "");
    assert!(check(&good.replace("  for   = being\n", "")).contains("needs `for`"));
    assert!(check(&good.replace("  label = \"Hurt\"\n", "")).contains("needs `label`"));
    assert!(
        check(&good.replace("type    = number", "type    = attribute(number)"))
            .contains("is an attribute")
    );
    assert!(check(&good.replace("    type    = number\n", "")).contains("needs a `type`"));
    assert!(
        check(&good.replace("options = [1, 2]", "options = 3"))
            .contains("`options` must be a list")
    );
    assert!(
        check(&good.replace("default = 1", "default = \"one\""))
            .contains("`default` must be a number")
    );
    assert!(check(&good.replace("self.LIF", "self.NOPE")).contains("NOPE"));
    // A function's parameter has a `label`, for the workshop to ask with
    // where the function is a condition it offers (see Conditions a game
    // offers in docs/dsl/abilities.md)
    let function = "function \"p\" {\n  label = \"P\"\n  param \"x\" {\n    label = \"X\"\n  }\n  value = 1\n}";
    let text = format!("{BASE}\n{function}\n");
    let game = load_sources(&[("test.charmrpg", &text)], true).unwrap();
    assert_eq!(
        game.function("p").unwrap().params[0].label.as_deref(),
        Some("X")
    );
}

/// An event with a `label` is offered to a GM's trigger, and its
/// parameters take `label` and `options`, as a command's (see Events in
/// DSL.md).
#[test]
fn an_event_a_gm_may_send_is_checked_as_a_command() {
    let check = |event: &str| {
        let text = format!("{BASE}\n{event}\n");
        match load_sources(&[("test.charmrpg", &text)], true) {
            Ok(game) => {
                let ev = game.event("sprung").unwrap();
                assert_eq!(ev.label.as_deref(), Some("A trap"));
                assert_eq!(ev.params[0].label.as_deref(), Some("Save"));
                assert!(ev.params[0].options.is_some());
                String::new()
            }
            Err(f) => f.render(),
        }
    };
    let good = "event \"sprung\" {\n  label = \"A trap\"\n  param \"ability\" {\n    type    = string\n    label   = \"Save\"\n    options = [\"STR\", \"DEX\"]\n    default = \"DEX\"\n  }\n  param \"dc\" {\n    type    = number\n    label   = \"DC\"\n    default = 15\n  }\n}";
    assert_eq!(check(good), "");
    // Nothing asks for an option of an event no GM sends
    let unlabelled = check(&good.replace("  label = \"A trap\"\n", ""));
    assert!(
        unlabelled.contains("`ability` has `options`, but event `sprung` has no `label`"),
        "{unlabelled}"
    );
    // An option of the wrong type, and every error, not only the first
    let wrong = check(
        &good
            .replace("[\"STR\", \"DEX\"]", "[\"STR\", 3]")
            .replace("default = 15", "default = \"high\"")
            .replace("    type    = number\n", "    type    = point\n"),
    );
    assert!(
        wrong.contains("each option of `ability` must be text, but this is a number"),
        "{wrong}"
    );
    assert!(
        wrong.contains("`dc` of event `sprung` is a point, which a GM's trigger cannot give"),
        "{wrong}"
    );
    assert!(wrong.contains("`default` must be a point"), "{wrong}");
    assert!(
        check(&good.replace("    type    = number\n", "")).contains("needs a `type`"),
        "a value the GM is asked for has a type"
    );
    // A command's option of the wrong type is reported too
    let command = "command \"hurt\" {\n  label = \"Hurt\"\n  for   = being\n  param \"amount\" {\n    type    = number\n    options = [1, \"two\"]\n  }\n}";
    let text = format!("{BASE}\n{command}\n");
    let Err(failed) = load_sources(&[("test.charmrpg", &text)], true) else {
        panic!("it loaded");
    };
    assert!(
        failed
            .render()
            .contains("each option of `amount` must be a number, but this is text"),
        "{}",
        failed.render()
    );
    // A function's parameter has `options`, for the workshop to offer
    let function = "function \"p\" {\n  param \"x\" {\n    options = [1]\n  }\n  value = 1\n}";
    let text = format!("{BASE}\n{function}\n");
    let game = load_sources(&[("test.charmrpg", &text)], true).unwrap();
    assert!(game.function("p").unwrap().params[0].options.is_some());
}

/// A procedure with a `label` is offered to a GM's ending as a reward, and
/// its parameters take `label` and `options` (see Procedures offered as
/// rewards in docs/dsl/procedures.md).
#[test]
fn a_procedure_a_gm_may_give_is_checked() {
    let check = |procedure: &str| {
        let text = format!("{BASE}\n{procedure}\n");
        match load_sources(&[("test.charmrpg", &text)], true) {
            Ok(game) => {
                let p = game.procedure("grant").unwrap();
                assert_eq!(p.label.as_deref(), Some("Grant"));
                assert_eq!(p.params[1].label.as_deref(), Some("Amount"));
                assert!(p.params[1].options.is_some());
                String::new()
            }
            Err(f) => f.render(),
        }
    };
    let good = "procedure \"grant\" {\n  label = \"Grant\"\n  param \"who\" {\n    type  = being\n    label = \"Who\"\n  }\n  param \"amount\" {\n    type    = number\n    label   = \"Amount\"\n    options = [1, 2]\n    default = 1\n  }\n  param \"gear\" {\n    type    = definition(item)\n    label   = \"Gear\"\n    default = null\n  }\n  effect \"change\" {\n    attribute = param.who.LIF\n    by        = param.amount\n  }\n}";
    assert_eq!(check(good), "");
    // Nothing asks for an option of a procedure no GM gives
    let unlabelled = check(&good.replace("  label = \"Grant\"\n", ""));
    assert!(
        unlabelled.contains("`amount` has `options`, but procedure `grant` has no `label`"),
        "{unlabelled}"
    );
    // A parameter with no type, one of a type a form cannot give, and two
    // of entity types: every error, not only the first
    let wrong = check(
        &good
            .replace("    type    = number\n", "")
            .replace(
                "    type    = definition(item)\n",
                "    type    = list(number)\n",
            )
            .replace(
                "  effect",
                "  param \"other\" {\n    type = being\n  }\n  effect",
            ),
    );
    assert!(
        wrong.contains("parameter `amount` of procedure `grant` needs a `type`"),
        "{wrong}"
    );
    assert!(
        wrong.contains(
            "`gear` of procedure `grant` is a list of numbers, which an ending cannot give"
        ),
        "{wrong}"
    );
    assert!(
        wrong.contains("parameter `other` of procedure `grant` is an entity, as `who` is"),
        "{wrong}"
    );
}

#[test]
fn ready_blocks_group_and_difficulty_are_checked() {
    let turns = "system \"s\" {\n  turns {\n    mode = \"always\"\n    from = being\n    roll \"i\" {\n      dice = \"1d20\"\n    }\nEXTRA\n  }";
    let check = |extra: &str, more: &str, with_turns: bool| {
        let mut text = BASE.to_string();
        if with_turns {
            text = text.replace("system \"s\" {", &turns.replace("EXTRA", extra));
        }
        text.push_str(more);
        match load_sources(&[("test.charmrpg", &text)], true) {
            Ok(_) => String::new(),
            Err(f) => f.render(),
        }
    };
    let ready = "ready \"near\" {\n  label = \"When one comes near\"\n  actor = being\n  on    = engine.moved\n  when  = trigger.target != self\n  costs {\n    LIF = 1\n  }\n}\n";
    let danger = "function \"danger\" {\n  param \"with\" {}\n  value = length(param.with) > 2 ? \"Hard\" : \"Fair\"\n}\n";
    let good = "    group = self.STR\n    difficulty = danger";
    assert_eq!(check(good, &format!("{ready}{danger}"), true), "");
    assert!(
        check("", ready, false).contains("this game system has no turns, so no action can be held"),
        "{}",
        check("", ready, false)
    );
    let on_a_roll = ready.replace("engine.moved", "engine.roll_made");
    assert!(check("", &on_a_roll, true).contains("cannot wait for `engine.roll_made`"));
    let unpaid = ready.replace("LIF = 1", "HIT = 1");
    assert!(check("", &unpaid, true).contains("cost `HIT` is not a stored attribute"));
    let no_actor = ready.replace("  actor = being\n", "");
    assert!(check("", &no_actor, true).contains("needs `actor`"));
    let twice = format!("{ready}{ready}");
    assert!(check("", &twice, true).contains("defined more than once"));
    assert!(check("    difficulty = dangr", danger, true).contains("did you mean `danger`?"));
    let two = danger.replace("param \"with\" {}", "param \"with\" {}\n  param \"and\" {}");
    assert!(check("    difficulty = danger", &two, true).contains("takes one parameter"));
    assert!(check("    difficulty = \"danger\"", danger, true).contains("names a function"));
    assert!(check("    group = self.NOPE", "", true).contains("NOPE"));
}

#[test]
fn abilities_are_checked() {
    let check = |more: &str| {
        let text = format!("{BASE}{more}");
        match load_sources(&[("test.charmrpg", &text)], true) {
            Ok(_) => String::new(),
            Err(f) => f.render(),
        }
    };
    let kind = "entity_type \"spell\" {\n  ability {\n    holder   = being\n    label    = \"Spells\"\n    uses     = self.USES\n    recovers = [rest]\n    ready {\n      label = \"Prepared\"\n      limit = holder.STR\n    }\n  }\n  attribute \"USES\" {\n    type    = number\n    default = 1\n  }\n}\ndefinition \"zap\" {\n  type = spell\n  name = \"Zap\"\n  USES = 2\n}\nrecovery \"rest\" {\n  label      = \"Rest\"\n  applies_to = being\n  refill {\n    LIF = 3\n  }\n}\n";
    let cast = "action \"cast\" {\n  label   = \"Cast ${source.name}\"\n  actor   = being\n  ability = spell\n  costs {\n    LIF = 1\n  }\n  effect \"change\" {\n    attribute = self.LIF\n    by        = -source.USES\n  }\n}\n";
    let learn = "action \"study\" {\n  label = \"Study\"\n  actor = being\n  effect \"learn\" {\n    ability = definition.zap\n  }\n  effect \"recover\" {\n    recovery = rest\n  }\n}\n";
    assert_eq!(check(&format!("{kind}{cast}{learn}")), "");

    // `source` is the ability, of its kind, and nothing without `ability`.
    let wrong = cast.replace("source.USES", "source.RANK");
    assert!(check(&format!("{kind}{wrong}")).contains("RANK"));
    let no_ability = cast.replace("  ability = spell\n", "");
    assert!(check(&format!("{kind}{no_ability}")).contains("source"));
    let not_a_kind = cast.replace("ability = spell", "ability = item");
    assert!(
        check(&format!("{kind}{not_a_kind}")).contains("must be an Ability Kind"),
        "{}",
        check(&format!("{kind}{not_a_kind}"))
    );
    let unpaid = cast.replace("LIF = 1", "MANA = 1");
    assert!(check(&format!("{kind}{unpaid}")).contains("cost `MANA` is not a stored attribute"));

    // A kind is no thing in the world.
    let with_slot = kind.replace(
        "  attribute \"USES\"",
        "  slot \"pocket\" {\n    holds = item\n  }\n  attribute \"USES\"",
    );
    assert!(check(&with_slot).contains("cannot be a map, stand on one, or hold anything"));
    let no_holder = kind.replace("    holder   = being\n", "");
    assert!(check(&no_holder).contains("needs `holder`"));
    let no_rest = kind.replace("recovers = [rest]", "recovers = [nap]");
    assert!(check(&no_rest).contains("nap"));

    // Only what can have one starts with one, and only an ability is one.
    let wrong_holder = format!(
        "{kind}entity \"stick\" {{\n  type      = item\n  location  = home\n  abilities = [zap]\n}}\n"
    );
    assert!(
        check(&wrong_holder).contains("only a being can have"),
        "{}",
        check(&wrong_holder)
    );
    let not_ability = format!(
        "{kind}definition \"rock\" {{\n  type = item\n}}\nentity \"hero2\" {{\n  type      = being\n  location  = home\n  STR       = 1\n  abilities = [rock]\n}}\n"
    );
    assert!(check(&not_ability).contains("which is not an Ability Kind"));
    let not_a_definition = learn.replace("definition.zap", "self");
    assert!(check(&format!("{kind}{not_a_definition}")).contains("an ability's definition"));
    let bad_refill = kind.replace("LIF = 3", "LIF = \"full\"");
    assert!(check(&bad_refill).contains("`LIF` is a number"));
}
