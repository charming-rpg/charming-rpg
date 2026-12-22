//! Functions, procedures and division (see Procedures and Functions in docs/dsl/procedures.md), in a small game
//! system, so each feature is shown on its own.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::Value;
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{act, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "HP" {
    type = number
  }
  attribute "SCORE" {
    type = number
  }
  attribute "COUNT" {
    type    = number
    default = 0
  }
  attribute "ZERO" {
    type    = number
    default = 0
  }
}
entity_type "place" {}
event "tick" {}

function "half" {
  param "x" {
    type = number
  }
  value = floor(param.x / 2)
}
function "modifier" {
  param "score" {
    type = number
  }
  value = floor((param.score - 10) / 2)
}

procedure "hurt" {
  param "who" {}
  param "amount" {
    type    = number
    default = 1
  }
  require {
    condition = param.who.HP > 0
    reason    = "${param.who.name} is already down"
  }
  effect "change" {
    attribute = param.who.HP
    by        = -param.amount
  }
}
procedure "count" {
  param "counter" {
    type = attribute(number)
  }
  effect "change" {
    attribute = param.counter
    by        = 1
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
    total  = roll.r.total
  }
}

action "hurt_self" {
  label = "Hurt self"
  actor = being
  effect "hurt" {
    who = self
  }
}
action "tally" {
  label = "Tally"
  actor = being
  effect "count" {
    counter = self.COUNT
  }
}
action "work_out" {
  label = "Work out"
  actor = being
  let {
    halved   = half(self.SCORE)
    mod      = modifier(self.SCORE)
    exact    = floor(9999 / 10000)
    rounded  = floor(9999 / 10000 + 0)
    up       = ceil(self.SCORE / 2)
    nearest  = round(self.SCORE / 2)
    fraction = self.SCORE / 3
  }
  effect "set" {
    attribute = self.SCORE
    value     = let.halved
  }
}
action "divide_by_zero" {
  label = "Divide by zero"
  actor = being
  effect "set" {
    attribute = self.SCORE
    value     = self.SCORE / self.ZERO
  }
}
action "try" {
  label = "Try (${call.t.chance}%)"
  actor = being
  effect "attempt" "t" {
    chance = 50
  }
  message = "Rolled ${call.t.total}: %{ if call.t.hit }yes%{ else }no%{ endif }"
}
action "chain" {
  label = "Chain"
  actor = being
  let {
    doubled = roll.d.total * 2
    first   = call.t.total
    both    = let.first + call.u.total
  }
  roll "d" {
    dice = "1d6"
  }
  effect "attempt" "t" {
    chance = let.doubled
  }
  effect "attempt" "u" {
    chance = let.first
  }
  effect "set" {
    attribute = self.SCORE
    value     = let.both
  }
}
action "wait" {
  label = "Wait"
  actor = being
  effect "emit" {
    event  = tick
    target = self
  }
}
rule "hurt_on_tick" {
  on = tick
  effect "hurt" {
    who    = trigger.target
    amount = 2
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
  HP       = HP_VALUE
  SCORE    = 9
}
"#;

fn game(hp: &str) -> Game<MemoryStorage> {
    let text = GAME.replace("HP_VALUE", hp);
    world(&text, 0)
}

fn number(game: &Game<MemoryStorage>, attr: &str) -> String {
    match game.attribute(game.by_key("hero").unwrap(), attr).unwrap() {
        Value::Number(n) => n.to_string(),
        other => panic!("{attr} is {other:?}"),
    }
}

fn value(game: &Game<MemoryStorage>, name: &str) -> (Value, Vec<String>) {
    game.timeline()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            EntryKind::Value {
                name: n,
                value,
                reads,
            } if n == name => Some((value.clone(), reads.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no value {name}"))
}

fn whole(n: i64) -> Value {
    Value::Number(Decimal::from_int(n).unwrap())
}

#[test]
fn a_procedures_requirements_are_the_actions_requirements() {
    let mut game = game("3");
    act(&mut game, "hurt_self");
    assert_eq!(number(&game, "HP"), "2", "the default amount is 1");
    let mut game = self::game("0");
    let option = game
        .actions()
        .into_iter()
        .find(|o| o.action == "hurt_self")
        .unwrap();
    assert_eq!(option.unavailable.as_deref(), Some("Hero is already down"));
    assert!(matches!(
        act(&mut game, "hurt_self"),
        Outcome::Rejected { reason } if reason == "Hero is already down"
    ));
}

#[test]
fn a_rules_call_which_fails_its_requirement_is_skipped_and_recorded() {
    let mut game = game("0");
    assert!(matches!(act(&mut game, "wait"), Outcome::Accepted { .. }));
    assert_eq!(number(&game, "HP"), "0");
    let skipped = game
        .timeline()
        .unwrap()
        .iter()
        .find_map(|e| match &e.kind {
            EntryKind::Call {
                procedure, skipped, ..
            } if procedure == "hurt" => skipped.clone(),
            _ => None,
        })
        .unwrap();
    assert_eq!(game.render(&skipped), "Hero is already down");

    let mut game = self::game("5");
    act(&mut game, "wait");
    assert_eq!(number(&game, "HP"), "3");
}

#[test]
fn an_attribute_parameter_changes_the_attribute_itself() {
    let mut game = game("1");
    act(&mut game, "tally");
    act(&mut game, "tally");
    assert_eq!(number(&game, "COUNT"), "2");
    let args = game
        .timeline()
        .unwrap()
        .iter()
        .find_map(|e| match &e.kind {
            EntryKind::Call { args, .. } => Some(args.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(args, ["counter = COUNT of Hero = 0"]);
}

#[test]
fn division_is_exact_and_rounding_is_the_game_systems_choice() {
    let mut game = game("1");
    assert!(matches!(
        act(&mut game, "work_out"),
        Outcome::Accepted { .. }
    ));
    // SCORE is 9.
    assert_eq!(value(&game, "halved").0, whole(4));
    assert_eq!(
        value(&game, "mod").0,
        whole(-1),
        "(9 - 10) / 2, rounded down"
    );
    assert_eq!(value(&game, "up").0, whole(5));
    assert_eq!(
        value(&game, "nearest").0,
        whole(5),
        "4.5, half away from zero"
    );
    assert_eq!(
        value(&game, "fraction").0,
        Value::Number(Decimal::parse("3").unwrap())
    );
    // Rounding a division written directly inside `floor` uses the exact
    // quotient; anything else is rounded to 3 decimal places first.
    assert_eq!(value(&game, "exact").0, whole(0));
    assert_eq!(value(&game, "rounded").0, whole(1));
    assert_eq!(number(&game, "SCORE"), "4");
    // Function calls are recorded with what the function read.
    assert_eq!(
        value(&game, "halved").1,
        ["SCORE of Hero = 9", "half(9) = 4"]
    );
}

#[test]
fn dividing_by_zero_halts_the_tick_with_the_line() {
    let mut game = game("1");
    let Outcome::Halted { reason } = act(&mut game, "divide_by_zero") else {
        panic!("the tick was not halted");
    };
    assert!(reason.contains("divides by 0"), "{reason}");
    assert!(reason.contains("game.charmrpg:"), "{reason}");
    assert_eq!(number(&game, "SCORE"), "9", "the tick was rolled back");
}

#[test]
fn a_procedures_rolls_and_results_are_read_by_its_caller() {
    let mut game = game("1");
    let labels: Vec<String> = game.actions().into_iter().map(|o| o.label).collect();
    assert!(labels.contains(&"Try (50%)".to_string()), "{labels:?}");
    let rng = game.world().rng;
    game.actions();
    assert_eq!(game.world().rng, rng, "listing actions never rolls");
    act(&mut game, "try");
    // Seed 0: the first roll is 36 (see rng.rs).
    assert!(
        game.event_log().contains(&"Rolled 36: yes".to_string()),
        "{:?}",
        game.event_log()
    );
    let timeline = game.timeline().unwrap();
    let roll = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::Roll { .. }))
        .unwrap();
    assert_eq!(roll.actor, "procedure attempt");
    let timeline = game.timeline().unwrap();
    let call = timeline.iter().find(|e| Some(e.id) == roll.cause).unwrap();
    assert!(matches!(&call.kind, EntryKind::Call { name: Some(n), .. } if n == "t"));
}

#[test]
fn a_let_which_needs_a_roll_is_worked_out_as_soon_as_it_can_be_so_a_later_call_reads_it() {
    let mut game = game("1");
    act(&mut game, "chain");
    let (doubled, _) = value(&game, "doubled");
    let (first, _) = value(&game, "first");
    let (both, _) = value(&game, "both");
    // Each is worked out straight after what it reads: the roll, then each
    // call, so the calls after read them.
    let order: Vec<String> = game
        .timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Value { name, .. } => Some(name.clone()),
            EntryKind::Call {
                name: Some(n),
                args,
                ..
            } => Some(format!("call {n} {args:?}")),
            _ => None,
        })
        .filter(|l| !l.starts_with("result"))
        .collect();
    let chance = |v: &Value| match v {
        Value::Number(n) => format!("[\"chance = {n}\"]"),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        order,
        [
            "doubled".to_string(),
            format!("call t {}", chance(&doubled)),
            "first".to_string(),
            format!("call u {}", chance(&first)),
            "both".to_string(),
        ]
    );
    assert_eq!(
        game.attribute(game.by_key("hero").unwrap(), "SCORE")
            .unwrap(),
        both
    );
}
