//! Ticks which fail are halted and rolled back (see Errors while running in docs/engine/ticks.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see Worlds in docs/engine/worlds.md, Engine Behaviour)

use charming_rpg_dsl::expr::ExprKind;
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::Value;
use charming_rpg_engine::{Game, Outcome, PASS_LIMIT};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "STR" {
    type    = number
    default = 1
  }
  slot "hand" {
    holds = being
  }
  derived "REACH" {
    value = self.STR + self.hand.STR
  }
}
panel "attributes" {
  kind = "attributes"
}
view "sheet" {
  subject = viewer
  panels  = [attributes]
}
entity_type "place" {}
event "ping" {}
event "pong" {}
rule "ping_pong" {
  on = ping
  effect "emit" {
    event = pong
  }
}
rule "pong_ping" {
  on = pong
  effect "emit" {
    event = ping
  }
}
action "loop" {
  label = "Loop"
  actor = being
  effect "change" {
    attribute = self.STR
    by        = 1
  }
  effect "emit" {
    event = ping
  }
}
action "oops" {
  label = "Oops"
  actor = being
  effect "change" {
    attribute = self.STR
    by        = 1
  }
  effect "set" {
    attribute = self.STR
    value     = self.STR + self.hand.STR
  }
}
action "bad_set" {
  label = "Bad set"
  actor = being
  effect "set" {
    attribute = self.STR
    value     = self.location.name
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
  location = home
}
"#;

fn game() -> Game<MemoryStorage> {
    let defs = charming_rpg_dsl::load_sources(&[("game.charmrpg", GAME)], true)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    Game::create(defs, MemoryStorage::default(), Box::new(FixedClock(0))).unwrap()
}

/// Content the checker has not passed, such as definitions stored by an
/// older version, may call a built-in function with too few arguments. It is
/// an error, as the checker would say, and not a crash.
#[test]
fn a_built_in_given_too_few_arguments_is_an_error() {
    let mut defs = charming_rpg_dsl::load_sources(&[("game.charmrpg", GAME)], true).unwrap();
    let reach = defs
        .entity_types
        .iter_mut()
        .flat_map(|t| &mut t.derived)
        .find(|d| d.name == "REACH")
        .unwrap();
    reach.value.kind = ExprKind::Call("length".to_string(), Vec::new());
    let game = Game::create(defs, MemoryStorage::default(), Box::new(FixedClock(0))).unwrap();
    let hero = game.world().by_key("hero").unwrap().id;
    let e = game.attribute(hero, "REACH").unwrap_err();
    assert_eq!(e.message, "`length` takes 1 argument");
}

fn halted(game: &mut Game<MemoryStorage>, action: &str) -> String {
    let inputs = Default::default();
    match game.submit(action, &inputs).unwrap() {
        Outcome::Halted { reason } => reason,
        other => panic!("expected the tick to halt, got {other:?}"),
    }
}

#[test]
fn the_pass_limit_halts_and_rolls_back() {
    let mut game = game();
    let hero = game.by_key("hero").unwrap();
    let reason = halted(&mut game, "loop");
    assert!(
        reason.contains(&format!("halted after {PASS_LIMIT} Passes")),
        "{reason}"
    );
    assert!(
        reason.contains("rule ping_pong") && reason.contains("rule pong_ping"),
        "{reason}"
    );
    // The STR change in the same tick was rolled back.
    assert_eq!(game.attribute(hero, "STR").unwrap(), Value::whole(1));
    assert_eq!(game.world().tick, 0);
    let timeline = game.timeline().unwrap();
    let last = timeline.last().unwrap();
    assert!(matches!(last.kind, EntryKind::Halted { .. }));
    // Only the action and the halt are recorded, not the rolled back changes.
    assert!(
        !game
            .timeline()
            .unwrap()
            .iter()
            .any(|e| matches!(e.kind, EntryKind::AttributeChanged { .. }))
    );
}

#[test]
fn runtime_errors_halt_explain_and_roll_back() {
    let mut game = game();
    let hero = game.by_key("hero").unwrap();
    let reason = halted(&mut game, "oops");
    assert!(
        reason.contains("`self.hand.STR` is nothing, because hero's hand is empty"),
        "{reason}"
    );
    assert!(
        reason.contains("use `default(self.hand.STR, ...)`"),
        "{reason}"
    );
    assert!(
        reason.contains("game.charmrpg:"),
        "points to the DSL line: {reason}"
    );
    assert_eq!(game.attribute(hero, "STR").unwrap(), Value::whole(1));
    assert!(
        game.storage()
            .entries
            .iter()
            .any(|e| matches!(e.kind, EntryKind::Halted { .. }))
    );
}

#[test]
fn values_of_the_wrong_type_are_refused_when_set() {
    // What a location is is not known before play, so this is caught when it runs.
    let mut game = game();
    let hero = game.by_key("hero").unwrap();
    let reason = halted(&mut game, "bad_set");
    assert!(
        reason.contains("`STR` is a number, but this value is text"),
        "{reason}"
    );
    assert_eq!(game.attribute(hero, "STR").unwrap(), Value::whole(1));
}

#[test]
fn derived_attribute_errors_are_explained_and_recorded() {
    let mut game = game();
    let view = game.view("sheet", None).unwrap();
    assert_eq!(view.errors.len(), 1, "{:?}", view.errors);
    assert!(
        view.errors[0]
            .contains("REACH of hero: `self.hand.STR` is nothing, because hero's hand is empty"),
        "{:?}",
        view.errors
    );
    game.record_errors(&view.errors).unwrap();
    game.record_errors(&view.errors).unwrap();
    let recorded = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::Error { .. }))
        .count();
    assert_eq!(recorded, 1, "each error is recorded once per tick");
}

/// Errors a view found are noted, not recorded, as reading records nothing,
/// and recorded as something is next done, once each; those noted in an
/// earlier tick are let go, as the world has changed since.
#[test]
fn an_actions_panel_whose_actor_cannot_be_worked_out_says_why() {
    let game = game_with(
        r#"
panel "acts" {
  kind  = "actions"
  actor = subject.hand.STR > 0 ? subject : null
}
view "acting" {
  subject = viewer
  panels  = [acts]
}
"#,
    );
    let view = game.view("acting", None).unwrap();
    assert_eq!(view.errors.len(), 1, "{:?}", view.errors);
    assert!(
        view.errors[0].contains("hand is empty"),
        "{:?}",
        view.errors
    );
}

#[test]
fn errors_a_view_found_wait_for_something_to_be_done() {
    let mut game = game();
    let errors = |g: &Game<MemoryStorage>| {
        g.timeline()
            .unwrap()
            .iter()
            .filter(|e| matches!(e.kind, EntryKind::Error { .. }))
            .count()
    };
    let view = game.view("sheet", None).unwrap();
    assert_eq!(view.errors.len(), 1, "{:?}", view.errors);
    game.note_errors(&view.errors);
    game.note_errors(&view.errors);
    assert_eq!(errors(&game), 0, "a view records nothing");
    game.record_noted().unwrap();
    game.record_noted().unwrap();
    assert_eq!(errors(&game), 1, "recorded once");

    let hero = game.by_key("hero").unwrap();
    game.note_errors(&view.errors);
    let set = charming_rpg_engine::world::Edit::Set {
        entity: hero,
        attribute: "STR".into(),
        value: Value::whole(4),
    };
    assert!(matches!(
        game.edit(set, None).unwrap(),
        Outcome::Accepted { .. }
    ));
    let length = game.timeline().unwrap().len();
    game.record_noted().unwrap();
    assert_eq!(
        game.timeline().unwrap().len(),
        length,
        "noted in an earlier tick"
    );
}

/// Setting an attribute to the value it has is done, and records nothing
/// (see Reading changes nothing in docs/API.md).
#[test]
fn an_attribute_set_to_its_value_records_nothing() {
    let mut game = game();
    let hero = game.by_key("hero").unwrap();
    let set = |value: i64| charming_rpg_engine::world::Edit::Set {
        entity: hero,
        attribute: "STR".into(),
        value: Value::whole(value),
    };
    let length = game.timeline().unwrap().len();
    let tick = game.world().tick;
    let outcome = game.edit(set(1), Some("as it was".into())).unwrap();
    assert_eq!(outcome, Outcome::Accepted { tick: *tick });
    assert_eq!(
        game.timeline().unwrap().len(),
        length,
        "{:?}",
        game.timeline().unwrap().last()
    );
    assert!(matches!(
        game.edit(set(2), None).unwrap(),
        Outcome::Accepted { .. }
    ));
    assert!(game.timeline().unwrap().len() > length);
}

/// A rule which doubles a list each Pass would run the server out of
/// memory long before the Pass limit, so the size of what it makes is
/// charged, and the step budget halts it (see The budget of steps in docs/engine/ticks.md).
#[test]
fn a_list_growing_without_end_is_halted_by_the_step_budget() {
    let mut game = game_with(
        r#"
event "grow" {}
entity_type "heap" {
  attribute "ITEMS" {
    type    = list(number)
    default = [1]
  }
}
entity "pile" {
  type     = heap
  location = home
}
rule "double" {
  on         = grow
  applies_to = heap
  effect "set" {
    attribute = self.ITEMS
    value     = concat(self.ITEMS, self.ITEMS)
  }
  effect "emit" {
    event  = grow
    target = self
  }
}
action "start_growing" {
  label = "Grow"
  actor = being
  effect "emit" {
    event  = grow
    target = entity.pile
  }
}
"#,
    );
    let pile = game.by_key("pile").unwrap();
    let reason = halted(&mut game, "start_growing");
    assert!(
        reason.contains(&format!(
            "used all of its {} steps",
            charming_rpg_engine::budget::STEP_BUDGET
        )),
        "{reason}"
    );
    assert!(reason.contains("rule double ("), "{reason}");
    assert!(
        !reason.contains("Passes"),
        "the Pass limit was not reached: {reason}"
    );
    // Rolled back, as for any halt.
    assert_eq!(
        game.attribute(pile, "ITEMS").unwrap(),
        Value::List(vec![Value::whole(1)])
    );
}

/// What is worked out to be shown, outside any tick, has a budget of steps
/// too, so content which runs away cannot hold up a request for a view, a
/// sheet or a list of actions (see The budget of steps in docs/engine/ticks.md).
#[test]
fn content_which_runs_away_while_being_shown_is_cut_short() {
    let game = game_with(
        r#"
action "runaway" {
  label = "Run ${length([for a in range(0, 300) : length([for b in range(0, 300) : length([for c in range(0, 300) : c])])])}"
  actor = being
}
"#,
    );
    let hero = game.by_key("hero").unwrap();
    let started = std::time::Instant::now();
    let actions = game.actions_for(hero);
    let label = &actions
        .iter()
        .find(|a| a.action == "runaway")
        .unwrap()
        .label;
    assert!(label.contains("ERROR"), "{label}");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
}

/// The game with extra blocks, for errors which need their own action.
fn game_with(extra: &str) -> Game<MemoryStorage> {
    let text = format!("{GAME}{extra}");
    let defs = charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    Game::create(defs, MemoryStorage::default(), Box::new(FixedClock(0))).unwrap()
}

#[test]
fn an_error_says_where_it_is_and_what_to_do_about_it() {
    // See Errors in AGENTS.md: what went wrong, where, and what to do.
    let mut game = game_with(
        r#"
action "read_past_the_end" {
  label = "Read past the end"
  actor = being
  effect "set" {
    attribute = self.STR
    value     = [1, 2][self.STR + 4]
  }
}
action "count_too_far" {
  label = "Count too far"
  actor = being
  effect "set" {
    attribute = self.STR
    value     = floor(9000000000000000 / 0.001)
  }
}
"#,
    );
    let reason = halted(&mut game, "read_past_the_end");
    assert!(
        reason.contains("this list of 2"),
        "says how long it is: {reason}"
    );
    assert!(reason.contains("try("), "says what to do: {reason}");
    assert!(reason.contains("game.charmrpg:"), "says where: {reason}");

    let reason = halted(&mut game, "count_too_far");
    assert!(
        reason.contains("numbers hold up to"),
        "says what a number holds: {reason}"
    );
    assert!(reason.contains("game.charmrpg:"), "says where: {reason}");
}

#[test]
fn an_error_in_a_message_shows_error_and_the_tick_goes_on() {
    // See Null in docs/dsl/language-rules.md: a message never stops a tick. A part which cannot
    // be worked out shows `ERROR`, and the Timeline says what went wrong.
    let mut game = game_with(
        r#"
event "hurt" {
  message = "Hurt ${trigger.target.STR + trigger.target.hand.STR}."
}
action "shout" {
  label   = "Shout"
  actor   = being
  message = "Reach ${self.STR + self.hand.STR}, then on.%{ for x in self.STR } ${x}%{ endfor }"
  effect "change" {
    attribute = self.STR
    by        = 1
  }
  effect "emit" {
    event  = hurt
    target = self
  }
}
"#,
    );
    let inputs = Default::default();
    let outcome = game.submit("shout", &inputs).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    let hero = game.by_key("hero").unwrap();
    assert_eq!(game.attribute(hero, "STR").unwrap(), Value::whole(2));
    let said: Vec<String> = game
        .timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Message { message } => Some(game.render(message)),
            _ => None,
        })
        .collect();
    assert_eq!(said, ["Reach ERROR, then on.ERROR", "Hurt ERROR."]);
    let errors: Vec<(String, Option<u64>)> = game
        .timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Error { message } => Some((message.clone(), e.cause)),
            _ => None,
        })
        .collect();
    assert_eq!(errors.len(), 3, "{errors:?}");
    assert!(errors[0].0.contains("hand is empty"), "{errors:?}");
    assert!(errors[1].0.contains("`for` needs a list"), "{errors:?}");
    assert!(
        errors.iter().all(|(m, _)| m.contains("game.charmrpg:")),
        "{errors:?}"
    );
    // Each is caused by the message it is in.
    for (_, cause) in &errors {
        let timeline = game.timeline().unwrap();
        let entry = timeline.iter().find(|e| Some(e.id) == *cause).unwrap();
        assert!(matches!(entry.kind, EntryKind::Message { .. }), "{entry:?}");
    }
}

/// A rule run by a roll's event is a rule run like any other: it takes a
/// step, and a loop it is in names it (see The budget of steps in docs/engine/ticks.md).
#[test]
fn a_loop_through_a_rule_on_a_roll_names_that_rule() {
    let mut game = game_with(
        r#"
event "again" {}
procedure "toss" {
  roll "toss" {
    dice = "1d6"
  }
}
rule "on_the_roll" {
  on = engine.roll_resolved
  effect "emit" {
    event = again
  }
}
rule "toss_again" {
  on = again
  effect "toss" {}
}
action "toss" {
  label = "Toss"
  actor = being
  effect "toss" {}
}
"#,
    );
    let reason = halted(&mut game, "toss");
    assert!(reason.contains("Passes"), "{reason}");
    assert!(reason.contains("rule toss_again"), "{reason}");
    assert!(reason.contains("rule on_the_roll"), "{reason}");
}

/// A game where each message the engine records in a tick, other than
/// `message`, reads the hero's empty hand.
const UNSAID: &str = r#"
system "s" {
  name    = "S"
  version = "1"
  time {
    unit   = "round"
    event  = round_passes
    action = 1
  }
}
event "round_passes" {}
entity_type "place" {}
entity_type "being" {
  attribute "STR" {
    type    = number
    default = 1
  }
  slot "hand" {
    holds = being
  }
}
roll_tag "check" {}
roll_tag "plain" {}
procedure "attempt" {
  param "tags" {}
  roll "check" {
    dice     = "1d100"
    tags     = param.tags
    succeeds = this.total <= 50
  }
  result {
    success = roll.check.succeeded
  }
}
# Known only once the roll is made, so the action is not refused for it
procedure "lift" {
  param "who" {}
  param "after" {}
  require {
    condition = false
    reason    = "${param.who.STR + param.who.hand.STR} is too heavy, ${param.after}"
  }
}
action "lift" {
  label = "Lift ${self.STR + self.hand.STR}"
  actor = being
  effect "attempt" "first" {
    tags = [roll_tag.plain]
  }
  effect "lift" {
    who   = self
    after = call.first.success
  }
}
action "try" {
  label = "Try"
  actor = being
  effect "attempt" {
    tags = [roll_tag.check]
  }
}
reaction "again" {
  actor = being
  on    = engine.roll_resolved
  rolls = [check]
  when  = trigger.roll.roller == self
  input "how" {
    label        = "How, with ${self.STR + self.hand.STR}?"
    options      = ["fast"]
    option_label = "${each} with ${self.STR + self.hand.STR}"
  }
  label = "Again with ${self.STR + self.hand.STR}?"
}
command "knock" {
  label = "Knock"
  for   = being
  require {
    condition = false
    reason    = "${self.STR + self.hand.STR} is busy"
  }
}
ask "heave" {
  label    = "Heave"
  for      = being
  question = "Heave?"
  require {
    condition = false
    reason    = "${self.STR + self.hand.STR} is busy"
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
  location = home
}
"#;

/// The errors on the Timeline, each with the kind of entry which caused it.
fn errors_and_causes(game: &Game<MemoryStorage>) -> Vec<(String, String)> {
    let timeline = game.timeline().unwrap();
    timeline
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Error { message } => {
                let cause = timeline.iter().find(|c| Some(c.id) == e.cause)?;
                let kind = format!("{:?}", cause.kind);
                let kind = kind.split([' ', '{', '(']).next()?.to_string();
                Some((message.clone(), kind))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn an_error_in_any_message_of_a_tick_is_recorded() {
    // See Null in docs/dsl/language-rules.md: wherever the engine records a message, a part which
    // cannot be worked out shows `ERROR`, and the Timeline says what went
    // wrong, caused by what holds it.
    let defs = charming_rpg_dsl::load_sources(&[("game.charmrpg", UNSAID)], true)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let mut game = Game::create(defs, MemoryStorage::default(), Box::new(FixedClock(0))).unwrap();
    let hero = game.by_key("hero").unwrap();
    let none = Default::default();
    let empty = |errors: &[(String, String)]| {
        errors
            .iter()
            .map(|(m, cause)| {
                assert!(m.contains("hand is empty"), "{m}");
                cause.clone()
            })
            .collect::<Vec<_>>()
    };

    // The time an action takes, with its label as the reason, and a call
    // skipped for a reason.
    let outcome = game.submit("lift", &none).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(empty(&errors_and_causes(&game)), ["Call", "Action"]);

    game.run_command("knock", &[hero], Default::default())
        .unwrap();
    assert_eq!(empty(&errors_and_causes(&game))[2..], ["CommandSkipped"]);

    game.ask("heave", &[hero], Default::default()).unwrap();
    assert_eq!(empty(&errors_and_causes(&game))[3..], ["AskSkipped"]);

    // A reaction's question, its input's label and its option's.
    for _ in 0..20 {
        if game.prompt().is_some() {
            break;
        }
        game.approve_time().ok();
        game.submit("try", &none).unwrap();
    }
    assert!(game.prompt().is_some(), "never offered");
    assert_eq!(
        empty(&errors_and_causes(&game))[4..],
        ["Prompted", "Prompted", "Prompted"]
    );
}

#[test]
fn setting_what_an_effect_before_removed_halts_and_records_no_change() {
    let mut game = game_with(
        r#"
entity "stone" {
  type     = being
  location = home
}
action "remove_then_set" {
  label = "Remove then set"
  actor = being
  effect "remove" {
    entity = entity.stone
  }
  effect "set" {
    attribute = entity.stone.STR
    value     = 5
  }
}
action "remove_then_change" {
  label = "Remove then change"
  actor = being
  effect "remove" {
    entity = entity.stone
  }
  effect "change" {
    attribute = entity.stone.STR
    by        = 1
  }
}
"#,
    );
    for action in ["remove_then_set", "remove_then_change"] {
        let reason = halted(&mut game, action);
        assert!(reason.contains("no longer exists"), "{action}: {reason}");
        assert!(reason.contains("`STR`"), "{action}: {reason}");
        let changed = game.timeline().unwrap().iter().any(|e| {
            matches!(&e.kind, EntryKind::AttributeChanged { attribute, .. } if attribute == "STR")
        });
        assert!(!changed, "{action}: no change is recorded");
        assert!(game.by_key("stone").is_some(), "the tick was rolled back");
    }
}

#[test]
fn undo_names_the_tick_which_went_through_not_one_halted_before_it() {
    let mut game = game_with(
        r#"
action "grow" {
  label = "Grow"
  actor = being
  effect "change" {
    attribute = self.STR
    by        = 1
  }
}
"#,
    );
    halted(&mut game, "oops");
    let inputs = Default::default();
    let outcome = game.submit("grow", &inputs).unwrap();
    assert!(
        matches!(outcome, Outcome::Accepted { tick: 1 }),
        "{outcome:?}"
    );
    let undoable = game.undoable().unwrap();
    assert_eq!(undoable.len(), 1, "{undoable:?}");
    assert!(undoable[0].what.starts_with("Grow"), "{undoable:?}");
    let Outcome::Accepted { .. } = game.undo(1).unwrap() else {
        panic!("tick 1 is undone");
    };
    let undone = game.timeline().unwrap().iter().find_map(|e| match e.kind {
        EntryKind::Undone { first, .. } => Some(first),
        _ => None,
    });
    let timeline = game.timeline().unwrap();
    let grow = timeline
        .iter()
        .find(|e| matches!(&e.kind, EntryKind::Action { action, .. } if action == "grow"));
    assert_eq!(
        undone,
        grow.map(|e| e.id),
        "the halted attempt is not undone"
    );
}

/// A distance off one map is nothing, and no number says what that means,
/// so the error points to `in_range`, which is false then, and not to a
/// `default` which would put what is not there in reach.
#[test]
fn a_distance_which_is_nothing_points_to_in_range() {
    let mut game = game_with(
        r#"
action "measure" {
  label = "Measure"
  actor = being
  effect "set" {
    attribute = self.STR
    value     = distance(self, self.hand) <= 5 ? 2 : 3
  }
}
"#,
    );
    let reason = halted(&mut game, "measure");
    assert!(
        reason
            .contains("`distance(self, self.hand)` is nothing, because the two are not on one map"),
        "{reason}"
    );
    assert!(
        reason.contains("use `in_range(self, self.hand, ...)`, which is false then"),
        "{reason}"
    );
}

#[test]
fn a_name_read_after_its_entity_is_removed_says_where_in_the_content() {
    let mut game = game_with(
        r#"
entity "stone" {
  type     = being
  location = home
}
event "stone_gone" {
  param "who" {}
}
rule "name_the_stone" {
  on = event.stone_gone
  effect "set" {
    attribute = entity.hero.STR
    value     = length("${trigger.who.name}")
  }
}
action "remove_then_name" {
  label = "Remove then name"
  actor = being
  effect "emit" {
    event = stone_gone
    args {
      who = entity.stone
    }
  }
  effect "remove" {
    entity = entity.stone
  }
}
"#,
    );
    let reason = halted(&mut game, "remove_then_name");
    assert!(reason.contains("no longer exists"), "{reason}");
    assert!(reason.contains("game.charmrpg:"), "{reason}");
}
