//! The shorter forms of MVP 36: what content wrote the long way, said once
//! (see Shorter forms in MVP36.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::Value;

mod support;
use support::{act, id, read, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {
  attribute "STR" {
    type    = number
    default = 14
  }
  attribute "LIF" {
    type    = number
    default = 10
  }
  attribute "MOD" {
    type    = number
    default = 0
  }
}
event "struck" {
  param "by" {
    type = number
  }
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
  name     = "Hero"
  location = home
}
action "strike" {
  label = "Strike"
  actor = being
  effect "emit" {
    event  = struck
    target = self
    args {
      by = 4
    }
  }
}
"#;

fn game(extra: &str) -> charming_rpg_engine::Game<charming_rpg_engine::storage::MemoryStorage> {
    world(&format!("{GAME}{extra}"), 0)
}

fn load(extra: &str) -> String {
    match charming_rpg_dsl::load_sources(&[("game.charmrpg", &format!("{GAME}{extra}"))], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

/// A rule names a value once, and its `when`, message and effects read it
/// (see `let` in rules and functions in MVP36.md).
#[test]
fn a_rules_let_is_worked_out_once_and_read_by_all_that_follows() {
    let rule = r#"
rule "hurt" {
  applies_to = being
  on         = struck
  let {
    lost = trigger.by * 2
    left = self.LIF - let.lost
  }
  when    = let.lost > 0
  message = "${self.name} loses ${let.lost}, leaving ${let.left}."

  effect "set" {
    attribute = self.LIF
    value     = let.left
  }
}
"#;
    let mut game = game(rule);
    act(&mut game, "strike");
    let hero = id(&game, "hero");
    assert_eq!(game.attribute(hero, "LIF").unwrap(), Value::whole(2));
    // Each value is on the Timeline, caused by the rule, with what it read
    let timeline = game.timeline().unwrap();
    let run = timeline
        .iter()
        .find(|e| matches!(&e.kind, EntryKind::RuleRun { rule, .. } if rule == "hurt"))
        .unwrap();
    let values: Vec<(String, Value)> = timeline
        .iter()
        .filter(|e| e.cause == Some(run.id))
        .filter_map(|e| match &e.kind {
            EntryKind::Value { name, value, .. } => Some((name.clone(), value.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        values,
        [
            ("lost".to_string(), Value::whole(8)),
            ("left".to_string(), Value::whole(2)),
        ]
    );
    assert!(
        timeline
            .iter()
            .any(|e| matches!(&e.kind, EntryKind::Message { message } if game.render(message) == "Hero loses 8, leaving 2."))
    );

    // A `when` which reads a `let` and is false runs nothing
    let mut game = world(
        &format!("{GAME}{}", rule.replace("let.lost > 0", "let.lost > 100")),
        0,
    );
    act(&mut game, "strike");
    assert_eq!(game.attribute(hero, "LIF").unwrap(), Value::whole(10));
}

/// A `let` the `when` does not read is worked out only once it holds, so it
/// may read what the `when` checks first.
#[test]
fn a_let_the_when_does_not_read_waits_for_it() {
    let rule = r#"
rule "hurt" {
  applies_to = being
  on         = struck
  let {
    share = trigger.by / self.MOD
  }
  when = self.MOD != 0

  effect "set" {
    attribute = self.LIF
    value     = let.share
  }
}
"#;
    // With MOD 0 the share cannot be worked out, and is not: nothing halts
    let mut game = game(rule);
    act(&mut game, "strike");
    let hero = id(&game, "hero");
    assert_eq!(game.attribute(hero, "LIF").unwrap(), Value::whole(10));
    assert!(
        !game
            .timeline()
            .unwrap()
            .iter()
            .any(|e| matches!(e.kind, EntryKind::Halted { .. })),
        "nothing halts"
    );
}

/// A function's `let` values are put into its value, so it reads as one
/// expression wherever it is called.
#[test]
fn a_functions_let_is_read_by_its_value() {
    let function = r#"
function "modifier_of" {
  param "score" {}
  let {
    over = param.score - 10
    half = floor(let.over / 2)
  }
  value = max(let.half, -5)
}
action "work_out" {
  label = "Work out"
  actor = being
  effect "set" {
    attribute = self.MOD
    value     = modifier_of(self.STR)
  }
}
"#;
    let mut game = game(function);
    act(&mut game, "work_out");
    assert_eq!(
        game.attribute(id(&game, "hero"), "MOD").unwrap(),
        Value::whole(2)
    );
}

#[test]
fn a_let_reads_only_what_is_written_before_it() {
    let out = load(
        r#"
function "f" {
  param "x" {}
  let {
    a = let.b + 1
    b = param.x
  }
  value = let.a
}
"#,
    );
    assert!(
        out.contains("function `f` has no `let` value `b` before this"),
        "{out}"
    );
    let out = load(
        r#"
rule "r" {
  applies_to = being
  on         = struck
  let {
    a = 1
  }
  when = let.aa > 0
}
"#,
    );
    assert!(out.contains("`aa`"), "{out}");
}

/// Put in, a function's `let` values may nest deeper than one expression
/// may, which is refused as one written so would be.
#[test]
fn a_functions_lets_put_in_nest_no_deeper_than_an_expression_may() {
    let mut lets = String::from("    v0 = param.x\n");
    for i in 1..70 {
        lets.push_str(&format!("    v{i} = let.v{} + 1\n", i - 1));
    }
    let out = load(&format!(
        "function \"deep\" {{\n  param \"x\" {{}}\n  let {{\n{lets}  }}\n  value = let.v69\n}}\n"
    ));
    assert!(
        out.contains("with its `let` values put in, function `deep` nests"),
        "{out}"
    );
}

const CHOOSING: &str = r#"
entity_type "chooser" {
  extends = being
  attribute "ABILITY" {
    type    = enum
    values  = ["STR", "DEX"]
    default = "DEX"
  }
  attribute "DEX" {
    type    = number
    default = 16
  }
  attribute "LEVEL" {
    type    = number
    default = 6
  }
  derived "PICKED" {
    label = "Picked"
    value = switch(self.ABILITY, { STR = self.STR / self.MOD, DEX = self.DEX + 1 })
  }
  derived "DICE" {
    label = "Dice"
    value = threshold(self.LEVEL, 1, [5, 2], [11, 3], [17, 4 / self.MOD])
  }
}
entity "picker" {
  type     = chooser
  name     = "Picker"
  location = home
}
"#;

/// `switch` gives its case's result and `threshold` its step's, working out
/// only that one: the other would divide by nothing (see `switch` and
/// `threshold` in MVP36.md).
#[test]
fn switch_and_threshold_work_out_only_the_branch_taken() {
    let game = game(CHOOSING);
    let picker = id(&game, "picker");
    assert_eq!(game.attribute(picker, "PICKED").unwrap(), Value::whole(17));
    assert_eq!(game.attribute(picker, "DICE").unwrap(), Value::whole(2));
    // Explain reads only what the branch taken read, and what chose it
    let e = game
        .explain(picker, "PICKED", charming_rpg_engine::Viewer::gm(None))
        .unwrap();
    let charming_rpg_engine::explain::Explained::Derived { reads, .. } = &e.start else {
        panic!("{e:?}")
    };
    let read: Vec<String> = reads.iter().filter_map(|r| r.attribute.clone()).collect();
    assert!(read.contains(&"DEX".to_string()), "{read:?}");
    assert!(!read.contains(&"STR".to_string()), "{read:?}");
    assert!(!read.contains(&"MOD".to_string()), "{read:?}");

    for (level, dice) in [(1, 1), (4, 1), (5, 2), (10, 2), (11, 3), (16, 3)] {
        let text = format!(
            "{GAME}{}",
            CHOOSING.replace("default = 6", &format!("default = {level}"))
        );
        let game = world(&text, 0);
        let picker = id(&game, "picker");
        assert_eq!(
            game.attribute(picker, "DICE").unwrap(),
            Value::whole(dice),
            "level {level}"
        );
    }
}

#[test]
fn switch_and_threshold_are_held_to_their_shape() {
    // An enum with a case for each value needs nothing for any other
    assert_eq!(load(CHOOSING), "");
    let missing = CHOOSING.replace("STR = self.STR / self.MOD, ", "");
    assert!(
        load(&missing).contains("`switch` has no case for STR"),
        "{}",
        load(&missing)
    );
    let stranger = CHOOSING.replace("STR = self.STR / self.MOD", "CON = 1, STR = 2");
    assert!(
        load(&stranger).contains("`CON` is not one of the values `switch` is given"),
        "{}",
        load(&stranger)
    );
    // Not an enum: it needs a fallback
    let open = CHOOSING.replace("switch(self.ABILITY,", "switch(self.name,");
    assert!(
        load(&open).contains("`switch` needs a third argument"),
        "{}",
        load(&open)
    );
    let unordered = CHOOSING.replace("[5, 2], [11, 3]", "[11, 3], [5, 2]");
    assert!(
        load(&unordered).contains("the steps of `threshold` go up"),
        "{}",
        load(&unordered)
    );
}

/// `for i, e in`, `clamp`, `first` and `dice` (see Smaller functions in
/// MVP36.md).
#[test]
fn the_smaller_forms_give_what_they_say() {
    let numbered = r#"
action "work_out" {
  label = "Work out"
  actor = being
  effect "set" {
    attribute = self.MOD
    value     = sum([for i, n in [10, 20, 30] : i * n]) + clamp(self.STR, 1, 5) + first([7, 8]) + default(first([]), 100)
  }
  effect "set" {
    attribute = self.LIF
    value     = length(dice(2, 6)) + (dice(2, 6) == "2d6" ? 1 : 0)
  }
}
"#;
    let mut game = game(numbered);
    act(&mut game, "work_out");
    let hero = id(&game, "hero");
    // 0*10 + 1*20 + 2*30 = 80, then 5, 7 and 100
    assert_eq!(game.attribute(hero, "MOD").unwrap(), Value::whole(192));
    assert_eq!(game.attribute(hero, "LIF").unwrap(), Value::whole(4));
    // The checker holds dice written out to what notation allows
    let out = load(&numbered.replace("dice(2, 6)) +", "dice(101, 6)) +"));
    assert!(out.contains("error"), "{out}");
}

const CONDITIONS: &str = r#"
status "incapacitated" {
  applies_to = being
  label      = "Incapacitated"
}
status "stunned" {
  applies_to = being
  label      = "Stunned"
  counts_as  = [incapacitated]
}
status "poisoned" {
  applies_to = being
  label      = "Poisoned"
}
entity_type "patient" {
  extends = being
  derived "OUT" {
    value = has_status(self, status.incapacitated)
  }
  derived "EITHER" {
    value = has_any_status(self, [status.poisoned, status.incapacitated])
  }
  derived "COUNTED" {
    value = length(statuses(self, status.incapacitated)) * 10 + length(statuses(self, status.stunned))
  }
}
entity "patient" {
  type     = patient
  name     = "Patient"
  location = home
}
action "stun" {
  label = "Stun"
  actor = being
  effect "status" {
    status = stunned
    target = entity.patient
  }
}
"#;

/// A status which counts as another is that one to `has_status`,
/// `has_any_status` and `statuses(e, status.x)`, as SRD 5.2.1's stunned
/// includes incapacitated (see Lists of statuses, and `counts_as` in
/// MVP36.md).
#[test]
fn a_status_counts_as_those_it_includes() {
    let mut game = game(CONDITIONS);
    let patient = id(&game, "patient");
    let read = |game: &charming_rpg_engine::Game<charming_rpg_engine::storage::MemoryStorage>,
                a: &str| { game.attribute(patient, a).unwrap() };
    assert_eq!(read(&game, "OUT"), Value::Bool(false));
    assert_eq!(read(&game, "EITHER"), Value::Bool(false));
    act(&mut game, "stun");
    assert_eq!(read(&game, "OUT"), Value::Bool(true));
    assert_eq!(read(&game, "EITHER"), Value::Bool(true));
    assert_eq!(read(&game, "COUNTED"), Value::whole(11));

    let looping = CONDITIONS.replace(
        "status \"incapacitated\" {\n  applies_to = being",
        "status \"incapacitated\" {\n  applies_to = being\n  counts_as  = [stunned]",
    );
    let out = load(&looping);
    assert!(
        out.contains("status `incapacitated` counts as itself, through `stunned`, `incapacitated`"),
        "{out}"
    );
}

/// `sort_by`, `min_by` and `max_by` order a list by what a key gives for
/// each item, as `each`, as a selector's `order_by` does: numbers before
/// text, nothing last, ties in the list's order (see `sort_by`, `min_by` and
/// `max_by` in MVP36.md).
#[test]
fn sort_by_min_by_and_max_by_order_by_a_key_of_each() {
    let ordering = r#"
entity "big" {
  type     = being
  name     = "Big"
  location = home
  STR      = 18
}
entity "small" {
  type     = being
  name     = "Small"
  location = home
  STR      = 8
}
action "order" {
  label = "Order"
  actor = being
  effect "set" {
    attribute = self.MOD
    value     = sum([for i, n in sort_by([30, null, 10, 20], each) : n == null ? 0 : n * (i + 1)])
  }
  effect "set" {
    attribute = self.LIF
    value     = min_by([entity.big, entity.small, self], each.STR).STR + max_by([entity.small, entity.big], each.STR).STR
  }
}
"#;
    let mut game = game(ordering);
    act(&mut game, "order");
    let hero = id(&game, "hero");
    // 10*1 + 20*2 + 30*3, and nothing last
    assert_eq!(game.attribute(hero, "MOD").unwrap(), Value::whole(140));
    assert_eq!(game.attribute(hero, "LIF").unwrap(), Value::whole(26));
    // The key is a number or text
    let out = load(&ordering.replace("each.STR).STR +", "each).STR +"));
    assert!(out.contains("`min_by` orders by a number or text"), "{out}");
}

/// `any`, `all`, `count` and `filter` read a condition for each item, as
/// `each`; `union`, `without` and `flatten` join and cut lists. `any`, `all`
/// and `count` of one list keep their meaning (see Expressions in docs/dsl/expressions.md).
#[test]
fn the_list_forms_read_each_item_and_join_lists() {
    let lists = r#"
entity "big" {
  type     = being
  name     = "Big"
  location = home
  STR      = 18
}
entity "small" {
  type     = being
  name     = "Small"
  location = home
  STR      = 8
}
action "lists" {
  label = "Lists"
  actor = being
  effect "set" {
    attribute = self.MOD
    value     = count([entity.big, entity.small, self], each.STR > 10) * 1000 + count([true, false, true]) * 100 + length(filter([entity.big, entity.small], each.STR > 10)) * 10 + (any([entity.small], each.STR > 10) ? 0 : 1) + (all([entity.big, self], each.STR > 10) ? 0 : 5)
  }
  effect "set" {
    attribute = self.LIF
    value     = length(union([1, 2, 3], [3, 4, 2, 5, 5])) * 100 + length(without([1, 2, 3, 2], [2])) * 10 + sum(flatten([[1, 2], [], [3]]))
  }
}
"#;
    let mut game = game(lists);
    act(&mut game, "lists");
    let hero = id(&game, "hero");
    // two of STR 14, 18, 8 are over 10; two trues; one big; none of the small; both of the others
    assert_eq!(
        game.attribute(hero, "MOD").unwrap(),
        Value::whole(2000 + 200 + 10 + 1)
    );
    // 1 2 3 4 5, then 1 and 3, then 1 + 2 + 3
    assert_eq!(
        game.attribute(hero, "LIF").unwrap(),
        Value::whole(500 + 20 + 6)
    );
    // The condition is true or false, a list of lists is one
    let out = load(&lists.replace("each.STR > 10) * 1000", "each.STR) * 1000"));
    assert!(
        out.contains("what `count` reads for each item must be true or false"),
        "{out}"
    );
    let out = load(&lists.replace("[[1, 2], [], [3]]", "[[1, 2], 3]"));
    assert!(out.contains("`flatten` takes a list of lists"), "{out}");
    let out = load(&lists.replace("flatten([[1, 2], [], [3]])", "flatten([1], [2])"));
    assert!(out.contains("`flatten` takes 1 argument"), "{out}");
    let out = load(&lists.replace(
        "filter([entity.big, entity.small], each.STR > 10)",
        "filter([entity.big])",
    ));
    assert!(out.contains("`filter` takes 2 arguments"), "{out}");
    // `each` is read only in the second argument
    let out = load(&lists.replace(
        "count([entity.big, entity.small, self], each.STR > 10)",
        "count([each], true)",
    ));
    assert!(out.contains("each"), "{out}");
}

const BAG: &str = r#"
entity_type "item" {
  attribute "WEIGHT" {
    type    = number
    default = 1
  }
}
entity_type "carrier" {
  extends = being
  container "bag" {
    holds = item
  }
  container "pocket" {
    holds = item
  }
}
entity "porter" {
  type     = carrier
  name     = "Porter"
  location = home
}
entity "stone" {
  type     = item
  name     = "Stone"
  location = porter
  holder   = "bag"
  WEIGHT   = 3
}
entity "feather" {
  type     = item
  name     = "Feather"
  location = porter
  holder   = "bag"
}
entity "coin" {
  type     = item
  name     = "Coin"
  location = porter
  holder   = "pocket"
}
"#;

/// An effect with `for_each` runs once for each item of a list, with
/// `each` the item, its `when` read for each (see `for_each` on options and
/// on effects in MVP36.md).
#[test]
fn an_effect_runs_for_each_item_of_a_list() {
    let each = r#"
action "weigh" {
  label = "Weigh"
  actor = being
  effect "change" {
    for_each  = entity.porter.bag
    when      = each.WEIGHT > 0
    attribute = each.WEIGHT
    by        = 10
  }
  effect "change" {
    for_each  = [1, 2, 3]
    attribute = self.MOD
    by        = each
  }
}
"#;
    let mut game = game(&format!("{BAG}{each}"));
    act(&mut game, "weigh");
    assert_eq!(read(&game, "stone", "WEIGHT"), Value::whole(13));
    assert_eq!(read(&game, "feather", "WEIGHT"), Value::whole(11));
    assert_eq!(read(&game, "coin", "WEIGHT"), Value::whole(1));
    assert_eq!(read(&game, "hero", "MOD"), Value::whole(6));
}

/// A call to a procedure with `for_each` is made for each item.
#[test]
fn a_call_is_made_for_each_item_of_a_list() {
    let calls = format!(
        "{BAG}procedure \"p\" {{\n  param \"item\" {{}}\n  effect \"change\" {{\n    attribute = param.item.WEIGHT\n    by        = 10\n  }}\n}}\naction \"a\" {{\n  label = \"A\"\n  actor = being\n  effect \"p\" {{\n    for_each = entity.porter.bag\n    when     = each.WEIGHT > 0\n    item     = each\n  }}\n}}\n"
    );
    let mut weighed = game(&calls);
    act(&mut weighed, "a");
    assert_eq!(read(&weighed, "stone", "WEIGHT"), Value::whole(13));
    assert_eq!(read(&weighed, "feather", "WEIGHT"), Value::whole(11));
    assert_eq!(read(&weighed, "coin", "WEIGHT"), Value::whole(1));
}

/// Three blows, each a call of its own with its own roll, and what they came
/// to read as a list, `call.blows`.
const BLOWS: &str = r#"
procedure "blow" {
  param "by" {}
  roll "hit" {
    dice     = "1d20"
    succeeds = this.total >= 1
  }
  result {
    by    = param.by
    total = roll.hit.total
    dealt = roll.hit.succeeded ? param.by : 0
  }
  effect "change" {
    attribute = self.LIF
    by        = -param.by
  }
}
action "blows" {
  label = "Blows"
  actor = being
  let {
    dealt = sum([for b in call.blows : b.dealt])
  }
  message = "Blows of ${join([for b in call.blows : b.by], ", ")}, ${let.dealt} in all."
  effect "blow" "blows" {
    for_each = [1, 2, 3]
    when     = each != 2
    by       = each
  }
  effect "change" {
    for_each  = call.blows
    when      = each.roll.hit.made && each.total == each.roll.hit.total
    attribute = self.MOD
    by        = each.by * 10
  }
  effect "set" {
    attribute = self.STR
    value     = let.dealt + count(call.blows, each.by > 1)
  }
}
action "none" {
  label = "None"
  actor = being
  effect "blow" "blows" {
    for_each = filter([1, 2, 3], each > 3)
    by       = each
  }
  effect "set" {
    attribute = self.STR
    value     = length(call.blows)
  }
}
"#;

/// A call which rolls and gives results may have `for_each`: each call rolls
/// for itself, and `call.<name>` is the list of what those made gave.
#[test]
fn a_call_for_each_of_a_list_gives_a_list_of_results() {
    let mut game = game(BLOWS);
    act(&mut game, "blows");
    let rolls = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::Roll { .. }))
        .count();
    assert_eq!(rolls, 2, "the one left out by `when` is not rolled");
    assert_eq!(read(&game, "hero", "LIF"), Value::whole(6));
    assert_eq!(read(&game, "hero", "MOD"), Value::whole(40));
    assert_eq!(read(&game, "hero", "STR"), Value::whole(5));
    let said = game.event_log().join("\n");
    assert!(said.contains("Blows of 1, 3, 4 in all."), "{said}");
    // A list with nothing in it makes no call, and is a list still
    act(&mut game, "none");
    assert_eq!(read(&game, "hero", "STR"), Value::whole(0));
}

/// A player who rolls their own dice is asked for each call's, one at a time.
#[test]
fn each_call_for_a_list_waits_for_its_own_roll() {
    use charming_rpg_engine::Outcome;
    use charming_rpg_engine::timeline::Answerer;
    let watch = r#"
reaction "watch" {
  actor    = being
  actor_is = "rolling"
  on       = engine.roll_resolved
  label    = "Watch?"
  effect "change" {
    attribute = self.MOD
    by        = 100
  }
}
"#;
    let mut game = game(&format!("{BLOWS}{watch}"));
    let mut outcome = act(&mut game, "blows");
    for (n, yes) in [true, false].into_iter().enumerate() {
        assert!(
            matches!(outcome, Outcome::Waiting { .. }),
            "{n}: {outcome:?}"
        );
        outcome = game.answer(yes, Answerer::Player).unwrap();
    }
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(read(&game, "hero", "MOD"), Value::whole(140));
    assert_eq!(read(&game, "hero", "LIF"), Value::whole(6));
}

#[test]
fn the_results_of_a_call_for_each_of_a_list_are_held_to_its_form() {
    let with = |from: &str, to: &str| {
        assert!(BLOWS.contains(from), "{from}");
        load(&BLOWS.replacen(from, to, 1))
    };
    // Known only once the calls are made
    let out = with("label = \"Blows\"", "label = \"${length(call.blows)}\"");
    assert!(
        out.contains("`blows` uses call `blows`, one for each of a list, so it is only worked out after the roll"),
        "{out}"
    );
    let out = with("each.by * 10", "each.bye * 10");
    assert!(out.contains("bye"), "{out}");
    let out = with("value     = let.dealt +", "value     = call.blows.dealt +");
    assert!(out.contains("dealt"), "{out}");
}

/// A selector `in` a container chooses among what it holds.
#[test]
fn a_selector_in_a_container_chooses_among_what_it_holds() {
    let pick = r#"
action "pick" {
  label = "Pick ${input.thing.name}"
  actor = carrier
  input "thing" {
    select {
      from = item
      in   = self.bag
    }
  }
  effect "set" {
    attribute = input.thing.WEIGHT
    value     = 0
  }
}
"#;
    let game = game(&format!("{BAG}{pick}"));
    let porter = id(&game, "porter");
    let labels: Vec<String> = game
        .actions_for(porter)
        .into_iter()
        .filter(|o| o.action == "pick")
        .map(|o| o.label)
        .collect();
    assert_eq!(labels, ["Pick Stone", "Pick Feather"]);
}

const COOL: &str = r#"
entity_type "runner" {
  extends = being
  attribute "COOL" {
    type    = number
    default = 4
    label   = "Cool"
    max     = self.MAX_COOL
    min     = 0
  }
  attribute "MAX_COOL" {
    type    = number
    default = 6
  }
}
entity "runner" {
  type     = runner
  name     = "Runner"
  location = home
}
status "buoyed" {
  applies_to = runner
  label      = "Buoyed"
  bonus {
    COOL = 10
  }
}
action "rest" {
  label = "Rest"
  actor = being
  effect "change" {
    attribute = entity.runner.COOL
    by        = 5
  }
}
action "fall" {
  label = "Fall"
  actor = being
  effect "set" {
    attribute = entity.runner.COOL
    value     = -3
  }
}
action "buoy" {
  label = "Buoy"
  actor = being
  effect "status" {
    status = buoyed
    target = entity.runner
  }
}
"#;

/// An attribute's `max` and `min`, read on the entity, hold every write
/// and bonus, and the Timeline and Explain say so (see An attribute's `max`
/// and `min` in MVP36.md).
#[test]
fn an_attribute_is_held_to_its_max_and_min() {
    let mut game = game(COOL);
    act(&mut game, "rest");
    assert_eq!(read(&game, "runner", "COOL"), Value::whole(6));
    let held = game.timeline().unwrap().iter().find_map(|e| match &e.kind {
        EntryKind::AttributeChanged {
            attribute,
            held_from,
            ..
        } if attribute == "COOL" => Some(*held_from),
        _ => None,
    });
    assert_eq!(
        held,
        Some(Some(
            charming_rpg_dsl::decimal::Decimal::from_int(9).unwrap()
        ))
    );
    act(&mut game, "fall");
    assert_eq!(read(&game, "runner", "COOL"), Value::whole(0));
    // A bonus past its most is held as it is read, and Explain says so
    act(&mut game, "buoy");
    assert_eq!(read(&game, "runner", "COOL"), Value::whole(6));
    let runner = id(&game, "runner");
    let e = game
        .explain(runner, "COOL", charming_rpg_engine::Viewer::gm(None))
        .unwrap();
    let last = e.parts.last().unwrap();
    assert_eq!(
        (last.label.as_str(), last.by.as_str()),
        ("Held at its maximum", "6")
    );

    // A limit is a number, and cannot read what it holds
    let out = load(&COOL.replace("max     = self.MAX_COOL", "max     = self.COOL + 1"));
    assert!(
        out.contains("the `max` of `COOL` reads `COOL` itself"),
        "{out}"
    );
    let out = load(&format!(
        "{COOL}entity_type \"tagged\" {{\n  attribute \"TAG\" {{\n    type    = string\n    default = \"\"\n    max     = 5\n  }}\n}}\n"
    ));
    assert!(
        out.contains("only a number has a `max` or `min`, and `TAG` is"),
        "{out}"
    );
}

/// The first scenario hears `engine.world_started` as the world begins, as
/// a later chapter hears `engine.chapter_started`: at once with an
/// automatic GM, and when the GM chooses with one who plays by hand (see An
/// event as a world begins in MVP36.md).
#[test]
fn a_world_sets_itself_up_as_it_begins() {
    let setup = r#"
rule "set_up" {
  applies_to = being
  on         = engine.world_started

  effect "set" {
    attribute = self.MOD
    value     = 3
  }
}
"#;
    let game = game(setup);
    assert_eq!(read(&game, "hero", "MOD"), Value::whole(3));
    assert!(!game.chapter_event_waiting());

    let by_hand = format!("{GAME}{setup}").replace(
        "  player = hero\n",
        "  player = hero\n  gm     = \"manual\"\n",
    );
    let mut game = world(&by_hand, 0);
    assert_eq!(read(&game, "hero", "MOD"), Value::whole(0));
    assert!(game.chapter_event_waiting());
    game.run_chapter_event().unwrap();
    assert_eq!(read(&game, "hero", "MOD"), Value::whole(3));
    assert!(!game.chapter_event_waiting());
}

/// One side of a pair kept by a status reads the other through
/// `statuses_from`, and ends only its own with `end_status`'s `source` (see
/// Pairs kept by statuses in MVP36.md).
#[test]
fn a_pair_kept_by_a_status_is_read_from_either_side() {
    let pair = r#"
status "chased" {
  applies_to = being
  label      = "Chased"
  repeat     = "separate"
  max        = 8
  per_source = 1
}
entity_type "hunter" {
  extends = being
  derived "QUARRY" {
    value = first(statuses_from(self, status.chased)).target
  }
}
entity "hound" {
  type     = hunter
  name     = "Hound"
  location = home
}
entity "wolf" {
  type     = hunter
  name     = "Wolf"
  location = home
}
action "set_on" {
  label = "Set on"
  actor = being
  effect "status" {
    status = chased
    target = self
    source = entity.hound
  }
  effect "status" {
    status = chased
    target = self
    source = entity.wolf
  }
}
action "call_off" {
  label = "Call off"
  actor = being
  effect "end_status" {
    status = chased
    target = self
    source = entity.hound
  }
}
"#;
    let mut game = game(pair);
    let hero = id(&game, "hero");
    assert_eq!(read(&game, "hound", "QUARRY"), Value::Null);
    act(&mut game, "set_on");
    assert_eq!(read(&game, "hound", "QUARRY"), Value::Entity(hero));
    act(&mut game, "call_off");
    assert_eq!(read(&game, "hound", "QUARRY"), Value::Null);
    assert_eq!(read(&game, "wolf", "QUARRY"), Value::Entity(hero));
}

/// Text kept in a file of its own, `text/<name>.txt`, is named
/// `text.<name>` and worked out where it is used, with that place's names
/// (see Text in files in MVP36.md).
#[test]
fn text_in_a_file_is_worked_out_where_it_is_named() {
    let named = r#"
action "greet" {
  label   = "Greet"
  actor   = being
  message = text.greeting
}
"#;
    let text = "${self.name} waves.%{ if self.STR > 10 } Strongly.%{ endif }\n";
    let files = |game: &str| {
        charming_rpg_dsl::load_sources(
            &[("game.charmrpg", game), ("text/greeting.txt", text)],
            true,
        )
    };
    let defs = files(&format!("{GAME}{named}")).unwrap_or_else(|f| panic!("{}", f.render()));
    let mut game = charming_rpg_engine::Game::create_seeded(
        defs,
        charming_rpg_engine::storage::MemoryStorage::default(),
        Box::new(charming_rpg_engine::storage::FixedClock(0)),
        0,
    )
    .unwrap();
    act(&mut game, "greet");
    assert!(game.timeline().unwrap().iter().any(|e| matches!(&e.kind, EntryKind::Message { message } if game.render(message) == "Hero waves. Strongly.")));

    let out = match files(&format!(
        "{GAME}{}",
        named.replace("text.greeting", "text.greting")
    )) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    };
    assert!(
        out.contains("there is no text `greting`, a file `text/greting.txt`"),
        "{out}"
    );
    assert!(out.contains("did you mean `text.greeting`?"), "{out}");
}

/// An opposed roll: whoever opposes it rolls first, against the roller, and
/// the higher total wins unless the roll says otherwise (see Opposed rolls
/// in MVP36.md).
#[test]
fn an_opposed_roll_is_two_rolls_and_the_higher_wins() {
    let contest = r#"
entity "ogre" {
  type     = being
  name     = "Ogre"
  location = home
}
action "wrestle" {
  label = "Wrestle"
  actor = being
  roll "contest" {
    dice         = "10d2"
    opposed_by   = entity.ogre
    opposed_dice = "1d2"
  }
  effect "set" {
    attribute = self.MOD
    value     = roll.contest.opposed.total
  }
  effect "set" {
    attribute = self.LIF
    value     = roll.contest.succeeded ? 1 : 0
  }
}
"#;
    let mut game = game(contest);
    act(&mut game, "wrestle");
    let theirs = read(&game, "hero", "MOD");
    assert!(
        theirs == Value::whole(1) || theirs == Value::whole(2),
        "{theirs:?}"
    );
    assert_eq!(read(&game, "hero", "LIF"), Value::whole(1));
    // Both rolls are on the Timeline, the opponent's first, as theirs
    let ogre = id(&game, "ogre");
    let rolls: Vec<(String, Option<charming_rpg_engine::world::EntityId>)> = game
        .timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Roll { name, .. } => Some((name.clone(), e.target)),
            _ => None,
        })
        .collect();
    assert_eq!(rolls[0], ("contest (opposed)".to_string(), Some(ogre)));
    assert_eq!(rolls[1].0, "contest");

    // At least as high an opposing total, and it fails, as a tie does
    let mut game = world(
        &format!("{GAME}{}", contest.replace("\"1d2\"", "\"20d2\"")),
        0,
    );
    act(&mut game, "wrestle");
    assert_eq!(read(&game, "hero", "LIF"), Value::whole(0));
}

/// A clock belongs to no character: read as `clock.<name>`, changed as an
/// attribute is, held to its segments, and heard as it fills (see Clocks in
/// MVP36.md).
#[test]
fn a_clock_fills_and_says_so() {
    let alarm = r#"
clock "alarm" {
  label    = "The alarm"
  segments = 4
  visible  = viewer != null
}
clock "plot" {
  label    = "The plot"
  segments = 6
}
action "make_noise" {
  label = "Make noise"
  actor = being
  effect "change" {
    attribute = clock.alarm
    by        = 3
  }
}
rule "raised" {
  applies_to = being
  on         = engine.clock_filled
  when       = trigger.clock == "alarm"

  effect "set" {
    attribute = self.MOD
    value     = clock.alarm
  }
}
"#;
    let mut game = game(alarm);
    act(&mut game, "make_noise");
    assert_eq!(read(&game, "hero", "MOD"), Value::whole(0));
    act(&mut game, "make_noise");
    // Held to its four segments, and heard as it filled
    assert_eq!(read(&game, "hero", "MOD"), Value::whole(4));
    let hero = id(&game, "hero");
    let seen: Vec<String> = game
        .clocks_seen(charming_rpg_engine::Viewer::player(Some(hero)))
        .into_iter()
        .map(|c| format!("{} {} of {}", c.label, c.filled, c.segments))
        .collect();
    assert_eq!(seen, ["The alarm 4 of 4"]);
    assert_eq!(
        game.clocks_seen(charming_rpg_engine::Viewer::gm(None))
            .len(),
        2
    );
    // The GM sets one
    game.edit(
        charming_rpg_engine::world::Edit::Clock {
            clock: "plot".into(),
            value: charming_rpg_dsl::decimal::Decimal::from_int(2).unwrap(),
        },
        None,
    )
    .unwrap();
    let plot = &game.clocks_seen(charming_rpg_engine::Viewer::gm(None))[1];
    assert_eq!(plot.filled, "2");
}

/// A budget is an attribute which fills again: on its `refill`'s events,
/// to its `to`, or its `max`, before the rules on them run (see Budgets in
/// MVP36.md).
#[test]
fn a_budget_fills_again_on_its_events() {
    let budget = r#"
event "new_round" {}
entity_type "fighter" {
  extends = being
  attribute "REACTIONS" {
    type    = number
    default = 1
    max     = 1
    refill {
      on = [new_round]
    }
  }
  attribute "MOVE_LEFT" {
    type    = number
    default = 0
    refill {
      on = new_round
      to = self.STR * 2
    }
  }
}
entity "fighter" {
  type     = fighter
  name     = "Fighter"
  location = home
}
rule "seen" {
  applies_to = fighter
  on         = new_round
  effect "set" {
    attribute = self.MOD
    value     = self.REACTIONS + self.MOVE_LEFT
  }
}
action "react" {
  label = "React"
  actor = being
  effect "change" {
    attribute = entity.fighter.REACTIONS
    by        = -1
  }
}
action "next_round" {
  label = "Next round"
  actor = being
  effect "emit" {
    event  = new_round
    target = entity.fighter
  }
}
"#;
    let mut game = game(budget);
    act(&mut game, "react");
    assert_eq!(read(&game, "fighter", "REACTIONS"), Value::whole(0));
    act(&mut game, "next_round");
    assert_eq!(read(&game, "fighter", "REACTIONS"), Value::whole(1));
    assert_eq!(read(&game, "fighter", "MOVE_LEFT"), Value::whole(28));
    // The rules on the event see it filled
    assert_eq!(read(&game, "fighter", "MOD"), Value::whole(29));
}

/// The Event Log says a held value as a person would, keeping what was
/// asked, and says nothing of one which did not change (the Timeline has
/// it all).
#[test]
fn the_log_says_a_held_value_plainly_and_a_value_which_did_not_change_not_at_all() {
    let mut game = game(&COOL.replace(
        "label   = \"Cool\"",
        "label   = \"Cool\"\n    logged  = true",
    ));
    let cool = |game: &charming_rpg_engine::Game<charming_rpg_engine::storage::MemoryStorage>| {
        game.event_log()
            .into_iter()
            .filter(|l| l.contains("cool"))
            .collect::<Vec<_>>()
    };
    act(&mut game, "rest");
    assert_eq!(cool(&game), ["Runner's cool went from 4 to 6 (held at 6)."]);
    // Resting again changes nothing: not said
    act(&mut game, "rest");
    assert_eq!(cool(&game).len(), 1, "{:?}", cool(&game));
    act(&mut game, "fall");
    assert_eq!(
        cool(&game)[1],
        "Runner's cool went from 6 to 0 (held at 0)."
    );
    act(&mut game, "fall");
    assert_eq!(cool(&game).len(), 2, "{:?}", cool(&game));
}

/// A seat is given its values with those held to a `max` or `min` last,
/// whatever their names sort as, so Cool 9 is not held to the old most, 6,
/// because "COOL" sorts before "MAX_COOL" (hit points came in at 1 of 10).
#[test]
fn a_seat_is_given_its_limited_values_after_the_limits_they_read() {
    let mut game = game(COOL);
    let seat = id(&game, "runner");
    let values = std::collections::BTreeMap::from([
        ("COOL".to_string(), Value::whole(9)),
        ("MAX_COOL".to_string(), Value::whole(9)),
    ]);
    let out = game
        .seat_character(seat, "Wren", &values, &[], None, &[])
        .unwrap();
    assert!(matches!(out, charming_rpg_engine::Outcome::Accepted { .. }));
    assert_eq!(read(&game, "runner", "COOL"), Value::whole(9));
    assert_eq!(read(&game, "runner", "MAX_COOL"), Value::whole(9));
}

/// A character's edit writes its limited values last too, so a level's
/// Cool and Most Cool, as the edit lists them by name, are not held to the
/// old most (hit points gave 10 of 17).
#[test]
fn an_applied_edit_writes_its_limited_values_after_the_limits_they_read() {
    use charming_rpg_engine::edit::{AppliedEdit, Change, ValueChange};
    let mut game = game(COOL);
    let seat = id(&game, "runner");
    let change = Change {
        values: ["COOL", "MAX_COOL"]
            .map(|a| ValueChange {
                attribute: a.to_string(),
                label: a.to_string(),
                was: "6".into(),
                will: "9".into(),
                value: Value::whole(9),
                because: None,
            })
            .to_vec(),
        ..Change::default()
    };
    let applied = AppliedEdit {
        at: 0,
        world: None,
        change,
    };
    let system = charming_rpg_dsl::load_system(&support::content("systems/dicey"))
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let made_from = charming_rpg_engine::draft::new_draft(&system, 1).unwrap();
    let out = game
        .apply_character_edit(seat, "Level".into(), applied, made_from, &[])
        .unwrap();
    assert!(matches!(out, charming_rpg_engine::Outcome::Accepted { .. }));
    assert_eq!(read(&game, "runner", "COOL"), Value::whole(9));
}

const BUDGETS: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {
  attribute "LIF" {
    type    = number
    default = 10
    refill {
      recovery = [long_rest]
    }
  }
  attribute "RAGES" {
    type    = number
    default = 3
    max     = 3
    refill {
      recovery = [long_rest]
    }
  }
  attribute "FOCUS" {
    type    = number
    default = 4
    max     = 4
    refill {
      recovery = [short_rest, long_rest]
      by       = 2
    }
  }
  attribute "SPENT" {
    type    = bool
    default = false
    refill {
      recovery = [short_rest]
    }
  }
  attribute "STEPS" {
    type    = number
    default = 0
    refill {
      on = [heard]
      to = 5
      by = 2
    }
  }
  attribute "ECHOED" {
    type    = number
    default = 0
  }
  attribute "NOTED" {
    type    = number
    default = 0
  }
}
event "struck" {}
event "wailed" {}
event "heard" {
  on = [struck, wailed]
}
event "echo" {
  on = [heard]
}
recovery "short_rest" {
  label      = "Short Rest"
  applies_to = being
}
recovery "long_rest" {
  label      = "Long Rest"
  applies_to = being
  refill {
    LIF = 7
  }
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
  name     = "Hero"
  location = home
}
action "wear" {
  label = "Wear"
  actor = being
  free  = true
  effect "set" {
    attribute = self.LIF
    value     = 1
  }
  effect "set" {
    attribute = self.RAGES
    value     = 0
  }
  effect "set" {
    attribute = self.FOCUS
    value     = 0
  }
  effect "set" {
    attribute = self.SPENT
    value     = true
  }
}
action "short" {
  label = "Short"
  actor = being
  free  = true
  effect "recover" {
    recovery = short_rest
  }
}
action "long" {
  label = "Long"
  actor = being
  free  = true
  effect "recover" {
    recovery = long_rest
  }
}
action "strike" {
  label = "Strike"
  actor = being
  free  = true
  effect "emit" {
    event  = struck
    target = self
  }
}
action "both" {
  label = "Both"
  actor = being
  free  = true
  effect "emit" {
    event  = struck
    target = self
  }
  effect "emit" {
    event  = wailed
    target = self
  }
}
rule "echoes" {
  on = echo
  effect "change" {
    attribute = trigger.target.ECHOED
    by        = 1
  }
}
rule "notes" {
  on = heard
  effect "change" {
    attribute = trigger.target.NOTED
    by        = 1
  }
}
"#;

fn budgets(extra: &str) -> charming_rpg_engine::Game<charming_rpg_engine::storage::MemoryStorage> {
    world(&format!("{BUDGETS}{extra}"), 0)
}

fn budgets_load(from: &str, to: &str) -> String {
    let text = BUDGETS.replace(from, to);
    match charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

fn number(
    game: &charming_rpg_engine::Game<charming_rpg_engine::storage::MemoryStorage>,
    a: &str,
) -> i64 {
    match read(game, "hero", a) {
        Value::Number(n) => n.to_int().unwrap(),
        other => panic!("{a} is {other:?}"),
    }
}

/// A recovery fills again each attribute whose `refill` names it, to its
/// `max` or default, before the recovery's own `refill`, and `by` takes a
/// number only so far (see A refill on a recovery in MVP36.md).
#[test]
fn a_recovery_fills_again_the_attributes_which_name_it() {
    let mut game = budgets("");
    act(&mut game, "wear");
    assert_eq!(number(&game, "RAGES"), 0);
    // A short rest: Focus back by 2 of 4, the flag all the way, but not Rages or Life
    act(&mut game, "short");
    assert_eq!(number(&game, "FOCUS"), 2);
    assert_eq!(read(&game, "hero", "SPENT"), Value::Bool(false));
    assert_eq!(number(&game, "RAGES"), 0);
    assert_eq!(number(&game, "LIF"), 1);
    act(&mut game, "short");
    assert_eq!(number(&game, "FOCUS"), 4);
    act(&mut game, "short");
    assert_eq!(number(&game, "FOCUS"), 4);
    // A long rest: Rages to its max, and the recovery's own refill sets Life
    // after the attribute's, which would have been its default of 10
    act(&mut game, "long");
    assert_eq!(number(&game, "RAGES"), 3);
    assert_eq!(number(&game, "LIF"), 7);
    // Each change is on the Timeline, caused by the recovery
    let timeline = game.timeline().unwrap();
    let recovered = timeline
        .iter()
        .rev()
        .find(|e| matches!(&e.kind, EntryKind::Recovered { recovery } if recovery == "long_rest"))
        .unwrap()
        .id;
    let rages = timeline.iter().any(|e| {
        e.cause == Some(recovered)
            && matches!(&e.kind, EntryKind::AttributeChanged { attribute, .. } if attribute == "RAGES")
    });
    assert!(
        rages,
        "the refill of RAGES is not recorded as caused by the recovery"
    );
}

/// A refill names events or recoveries, and `by` is a number.
#[test]
fn a_refill_on_a_recovery_is_held_to_its_shape() {
    assert_eq!(
        budgets_load(
            "recovery = [short_rest, long_rest]",
            "recovery = [long_rest]"
        ),
        ""
    );
    let neither = budgets_load(
        "    refill {\n      recovery = [short_rest]\n    }\n",
        "    refill {\n      to = 1\n    }\n",
    );
    assert!(neither.contains("needs `on`"), "{neither}");
    let not_a_recovery = budgets_load("recovery = [short_rest, long_rest]", "recovery = [struck]");
    assert!(not_a_recovery.contains("recovery"), "{not_a_recovery}");
    let not_a_number = budgets_load("by       = 2", "by       = \"two\"");
    assert!(not_a_number.contains("`by`"), "{not_a_number}");
    let for_another = budgets_load(
        "recovery \"short_rest\" {\n  label      = \"Short Rest\"\n  applies_to = being",
        "entity_type \"thing\" {}\nrecovery \"short_rest\" {\n  label      = \"Short Rest\"\n  applies_to = thing",
    );
    assert!(
        for_another.contains("`short_rest` is for a thing"),
        "{for_another}"
    );
}

/// `by` moves a refill on events too: a number only that far towards `to`.
#[test]
fn a_refill_on_events_moves_by_at_most_by() {
    let mut game = budgets("");
    act(&mut game, "strike");
    assert_eq!(number(&game, "STEPS"), 2);
    act(&mut game, "strike");
    act(&mut game, "strike");
    assert_eq!(number(&game, "STEPS"), 5);
}

/// An event is also sent where any of those in its `on` is, once for each
/// sending, with the same `trigger`, and what hears it, a rule or a refill,
/// hears it (see An event heard as several in MVP36.md).
#[test]
fn an_event_is_heard_where_any_of_its_on_is_sent() {
    let mut game = budgets("");
    act(&mut game, "strike");
    assert_eq!(number(&game, "NOTED"), 1);
    // Through another event too
    assert_eq!(number(&game, "ECHOED"), 1);
    assert_eq!(number(&game, "STEPS"), 2);
    // Two sendings are heard twice
    act(&mut game, "both");
    assert_eq!(number(&game, "NOTED"), 3);
    assert_eq!(number(&game, "ECHOED"), 3);
}

/// An event is not sent with itself, directly or through others, and an
/// `on` names events.
#[test]
fn an_event_in_its_own_on_is_refused() {
    let own = budgets_load("on = [struck, wailed]", "on = [heard, wailed]");
    assert!(own.contains("event `heard` is sent with itself"), "{own}");
    let through = budgets_load("on = [heard]", "on = [heard, echo]");
    assert!(through.contains("is sent with itself"), "{through}");
    let not_an_event = budgets_load("on = [struck, wailed]", "on = [struck, long_rest]");
    assert!(not_an_event.contains("long_rest"), "{not_an_event}");
}

const REMAINDERS: &str = r#"
entity_type "wheel" {
  extends = being
  derived "AHEAD" {
    value = (self.STR + 3) % 4
  }
  derived "BEHIND" {
    value = (0 - self.STR - 3) % 4
  }
  derived "BACK" {
    value = self.STR % (0 - 4)
  }
  derived "PART" {
    value = (self.STR + 0.5) % 2
  }
  derived "NONE" {
    value = self.STR % self.MOD
  }
  derived "TWICE" {
    value = 2 * self.STR % 4 + 10 - 9 % 5
  }
}
entity "wheel" {
  type     = wheel
  name     = "Wheel"
  location = home
}
"#;

/// `%` is the remainder, exact, with the sign of the divisor, so it cycles
/// (see Numbers in docs/dsl/language-rules.md).
#[test]
fn a_remainder_has_the_sign_of_the_divisor_and_is_exact() {
    let game = game(REMAINDERS);
    let wheel = id(&game, "wheel");
    let get = |name: &str| game.attribute(wheel, name).unwrap();
    // 17 % 4
    assert_eq!(get("AHEAD"), Value::whole(1));
    // -17 % 4 is 3, not -1
    assert_eq!(get("BEHIND"), Value::whole(3));
    // 14 % -4 is -2
    assert_eq!(get("BACK"), Value::whole(-2));
    // 14.5 % 2, exactly
    assert_eq!(
        get("PART"),
        Value::Number(charming_rpg_dsl::decimal::Decimal::parse("0.5").unwrap())
    );
    // `%` binds as `*` does: (2 * 14) % 4 + 10 - (9 % 5)
    assert_eq!(get("TWICE"), Value::whole(6));
    // Dividing by 0 is an error, as `/` is, and says so in game terms
    let err = game.attribute(wheel, "NONE").unwrap_err().to_string();
    assert!(err.contains("remainder of a division by 0"), "{err}");
    // Explain reads what it was worked out from
    let e = game
        .explain(wheel, "AHEAD", charming_rpg_engine::Viewer::gm(None))
        .unwrap();
    let charming_rpg_engine::explain::Explained::Derived { reads, .. } = &e.start else {
        panic!("{e:?}")
    };
    let read: Vec<String> = reads.iter().filter_map(|r| r.attribute.clone()).collect();
    assert!(read.contains(&"STR".to_string()), "{read:?}");
}

/// A being nobody plays, whose reactions the rules take, and an action which
/// rolls against it.
const OGRE: &str = r#"
entity "ogre" {
  type     = being
  name     = "Ogre"
  location = home
}
action "attack" {
  label = "Attack"
  actor = being
  roll "hit" {
    dice     = "1d20"
    against  = entity.ogre
    succeeds = this.total > 0
  }
}
action "strike_ogre" {
  label = "Strike the ogre"
  actor = being
  effect "emit" {
    event  = struck
    target = entity.ogre
    args {
      by = 4
    }
  }
}
"#;

/// A reaction each being takes by the rules, which marks whoever took it.
fn marking(on: &str, actor_is: &str) -> String {
    format!(
        "{OGRE}reaction \"mark\" {{\n  actor = being\n  {actor_is}\n  on = {on}\n  when = self.LIF > 0\n  unplayed = true\n  label = \"Mark?\"\n  effect \"change\" {{\n    attribute = self.MOD\n    by = 1\n  }}\n}}\n"
    )
}

#[test]
fn actor_is_says_whose_event_a_reaction_answers() {
    use charming_rpg_engine::Outcome;
    // Whether the hero, who is played, was asked, and how often the ogre
    // took it
    let play = |on: &str, actor_is: &str, action: &str| {
        let mut game = game(&marking(on, actor_is));
        let asked = matches!(act(&mut game, action), Outcome::Waiting { .. });
        if asked {
            game.answer(false, charming_rpg_engine::timeline::Answerer::Player)
                .unwrap();
        }
        (asked, read(&game, "ogre", "MOD"))
    };
    let roll = "engine.roll_resolved";
    let (none, once) = (Value::whole(0), Value::whole(1));
    assert_eq!(play(roll, "", "attack"), (true, once.clone()));
    assert_eq!(
        play(roll, "actor_is = \"rolling\"", "attack"),
        (true, none.clone())
    );
    assert_eq!(
        play(roll, "actor_is = \"rolled_against\"", "attack"),
        (false, once.clone())
    );
    let target = "actor_is = \"target\"";
    assert_eq!(play("event.struck", target, "strike"), (true, none));
    assert_eq!(play("event.struck", target, "strike_ogre"), (false, once));
}

#[test]
fn actor_is_fits_the_event_it_is_on() {
    for (on, actor_is, said) in [
        (
            "engine.roll_made",
            "actor_is = \"target\"",
            "a roll has no `\"target\"` of its own",
        ),
        (
            "event.struck",
            "actor_is = \"rolling\"",
            "only a roll has one rolling and one rolled against",
        ),
        (
            "engine.roll_made",
            "actor_is = \"roller\"",
            "`actor_is` must be \"rolling\", \"rolled_against\" or \"target\", not \"roller\"",
        ),
    ] {
        let out = load(&marking(on, actor_is));
        assert!(out.contains(said), "{on} {actor_is}: {out}");
    }
}

/// An action whose `let` values its input and cost read: `twice` is worked
/// out from what the cost then spends.
const SPEND: &str = r#"
action "spend" {
  label = "Spend"
  actor = being
  let {
    most  = self.LIF >= 10 ? 3 : 1
    half  = self.LIF / 2
    spent = let.half - 1
    twice = let.spent * 2
    rest  = self.LIF
  }
  input "n" {
    options = range(1, let.most + 1)
  }
  costs {
    LIF = let.spent
  }
  effect "set" {
    attribute = self.STR
    value     = let.twice
  }
  effect "set" {
    attribute = self.MOD
    value     = let.rest + let.half
  }
}
"#;

#[test]
fn inputs_and_costs_read_a_let_which_is_worked_out_once_before_paying() {
    let mut game = game(SPEND);
    let offered = |game: &charming_rpg_engine::Game<_>| {
        game.actions()
            .into_iter()
            .filter(|o| o.action == "spend")
            .count()
    };
    assert_eq!(offered(&game), 3, "each of the input's options");
    support::act_on(&mut game, "spend", "Spend");
    // LIF was 10, so 4 is spent, and what reads `spent` still reads that 4
    assert_eq!(read(&game, "hero", "LIF"), Value::whole(6));
    assert_eq!(read(&game, "hero", "STR"), Value::whole(8));
    // `half` was read by the cost, through `spent`, so it is 5; `rest`, which
    // no cost reads, is worked out once it is paid, as it always was
    assert_eq!(read(&game, "hero", "MOD"), Value::whole(11));
    let worked_out: Vec<String> = game
        .timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Value { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(worked_out, ["most", "half", "spent", "twice", "rest"]);
    assert_eq!(offered(&game), 1);
}

#[test]
fn an_input_or_cost_reads_no_let_which_is_not_known_yet() {
    let with = |lets: &str, input: &str, rest: &str| {
        load(&format!(
            "action \"a\" {{\n  label = \"A\"\n  actor = being\n  let {{\n    {lets}\n  }}\n  roll \"hit\" {{\n    dice = \"1d20\"\n  }}\n  input \"n\" {{\n    options = {input}\n  }}\n  input \"m\" {{\n    options = [1, 2]\n  }}\n{rest}}}\n"
        ))
    };
    let out = with("x = roll.hit.total\n    y = let.x + 1", "[let.y]", "");
    assert!(
        out.contains("input `n` of action `a` reads `let.y`, which needs roll `hit`"),
        "{out}"
    );
    assert!(
        out.ends_with("1 error\n") || out.contains("1 error"),
        "{out}"
    );
    let out = with(
        "x = roll.hit.total",
        "[1]",
        "  costs {\n    LIF = let.x\n  }\n",
    );
    assert!(
        out.contains("the cost `LIF` of action `a` reads `let.x`, which needs roll `hit`"),
        "{out}"
    );
    let out = with(
        "x = paid == \"\" ? 1 : 2",
        "[1]",
        "  costs {\n    LIF = let.x\n  }\n  instead \"other\" {\n    STR = 1\n  }\n",
    );
    assert!(
        out.contains("the cost `LIF` of action `a` reads `let.x`, which needs `paid`"),
        "{out}"
    );
    // Through a `let`, an input still reads only those before it
    let out = with("x = input.m", "[let.x]", "");
    assert!(
        out.contains("input `n` reads `input.m`, which is chosen after it"),
        "{out}"
    );
    let out = with("x = 1", "[let.z]", "");
    assert!(out.contains("has no `let` value `z`"), "{out}");
}
