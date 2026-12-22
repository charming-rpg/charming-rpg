//! Walks: one step at a time, with rules, reactions and Prompts part way
//! (see The `walk` effect in docs/engine/maps.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::Point;
use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind};
use charming_rpg_engine::world::{Edit, EntityId, Value};
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{act, id, p, world};

/// The start of a game with a field, a walker, and a guard who can trip it.
const FIELD: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {
  is_map = true
}
entity_type "being" {
  attribute "MOVE" {
    type    = number
    default = 15
  }
  attribute "ARRIVED" {
    type    = number
    default = -1
  }
  attribute "WHY" {
    type    = string
    default = ""
  }
  attribute "STRUCK" {
    type    = number
    default = 0
  }
  attribute "HEARD" {
    type    = number
    default = 0
  }
}
event "arrived" {}
action "walk" {
  label = "Walk"
  actor = being
  effect "walk" {
    entity = self
    path   = [point(2, 1), point(3, 1), point(4, 1), point(5, 1)]
    spends = self.MOVE
    then   = arrived
  }
  # Written after the walk, and runs first
  effect "set" {
    attribute = self.WHY
    value     = "before"
  }
}
rule "note_arrival" {
  applies_to = being
  on         = arrived
  effect "set" {
    attribute = self.ARRIVED
    value     = trigger.steps
  }
  effect "set" {
    attribute = self.WHY
    value     = default(trigger.stopped, "arrived")
  }
}
map "field" {
  type    = place
  name    = "Field"
  grid    = "square"
  columns = 10
  rows    = 10
  scale   = 5
}
entity "uugh" {
  type     = being
  name     = "Uugh"
  location = field
  at       = point(1, 1)
}
entity "guard" {
  type     = being
  name     = "Guard"
  location = field
  at       = point(3, 2)
}
"#;

const SCENARIO: &str = r#"
scenario "t" {
  name   = "T"
  system = s
  player = uugh
}
"#;

const TWO_SEATS: &str = r#"
scenario "t" {
  name    = "T"
  system  = s
  players = [uugh, guard]
}
"#;

fn number(game: &Game<MemoryStorage>, who: EntityId, attribute: &str) -> Value {
    game.attribute(who, attribute).unwrap()
}

fn steps(game: &Game<MemoryStorage>) -> Vec<Point> {
    game.timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Moved { to_at, .. } => *to_at,
            _ => None,
        })
        .collect()
}

fn passes_of_steps(game: &Game<MemoryStorage>) -> Vec<u32> {
    game.timeline()
        .unwrap()
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::Moved { .. }))
        .map(|e| e.pass)
        .collect()
}

fn game(extra: &str) -> Game<MemoryStorage> {
    world(&format!("{FIELD}{SCENARIO}{extra}"), 7)
}

fn two_seats(extra: &str) -> Game<MemoryStorage> {
    world(&format!("{FIELD}{TWO_SEATS}{extra}"), 7)
}

#[test]
fn a_walk_takes_each_step_in_turn_and_pays_for_it() {
    let mut game = game("");
    let uugh = id(&game, "uugh");
    assert!(matches!(act(&mut game, "walk"), Outcome::Accepted { .. }));
    // 15 buys three steps of 5, and the fourth would go below 0.
    assert_eq!(steps(&game), vec![p(2, 1), p(3, 1), p(4, 1)]);
    assert_eq!(game.world().position(uugh), Some(p(4, 1)));
    assert_eq!(number(&game, uugh, "MOVE"), Value::whole(0));
    // `then` says how it went, and came after everything written after it.
    assert_eq!(number(&game, uugh, "ARRIVED"), Value::whole(3));
    assert_eq!(number(&game, uugh, "WHY"), Value::String("spent".into()));
}

#[test]
fn steps_nobody_listens_to_use_no_pass() {
    let mut game = game("");
    act(&mut game, "walk");
    assert_eq!(passes_of_steps(&game), vec![1, 1, 1]);
}

#[test]
fn a_rule_on_each_step_sees_how_the_step_went() {
    let mut game = game(
        r#"
rule "count" {
  applies_to = being
  on         = engine.moved
  when       = trigger.how == "walk" && trigger.from == point(trigger.step, 1)
  effect "change" {
    attribute = self.HEARD
    by        = 1
  }
}
"#,
    );
    let uugh = id(&game, "uugh");
    act(&mut game, "walk");
    assert_eq!(number(&game, uugh, "HEARD"), Value::whole(3));
    let passes = passes_of_steps(&game);
    assert!(passes.windows(2).all(|w| w[0] < w[1]), "{passes:?}");
}

#[test]
fn a_rule_can_end_a_walk_part_way_and_what_is_left_is_not_paid_for() {
    let mut game = game(
        r#"
rule "trip" {
  applies_to = being
  on         = engine.moved
  when       = trigger.step == 2
  effect "stop_walk" {
    entity = self
  }
}
"#,
    );
    let uugh = id(&game, "uugh");
    act(&mut game, "walk");
    assert_eq!(steps(&game), vec![p(2, 1), p(3, 1)]);
    assert_eq!(number(&game, uugh, "MOVE"), Value::whole(5));
    assert_eq!(number(&game, uugh, "WHY"), Value::String("stopped".into()));
    assert_eq!(number(&game, uugh, "ARRIVED"), Value::whole(2));
}

/// The opportunity attack: a reaction with a Prompt, part way, a roll, and a
/// walk stopped by it.
const STRIKE: &str = r#"
reaction "strike" {
  actor = being
  on    = engine.moved
  when  = self != trigger.target && trigger.step == 2
  label = "Strike at ${trigger.target.name}?"
  effect "change" {
    attribute = self.STRUCK
    by        = 1
  }
  effect "stop_walk" {
    entity = trigger.target
  }
}
"#;

#[test]
fn a_reaction_stops_the_tick_part_way_and_the_answer_stops_the_walk() {
    let mut game = two_seats(STRIKE);
    let (uugh, guard) = (id(&game, "uugh"), id(&game, "guard"));
    let outcome = act(&mut game, "walk");
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    // Nothing is committed while it waits, and the run so far is kept.
    assert_eq!(game.world().position(uugh), Some(p(1, 1)));
    assert_eq!(game.prompt().unwrap().key.actor, guard);
    let run: Vec<_> = game
        .stopped_run()
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::Moved { .. }))
        .collect();
    assert_eq!(run.len(), 2);
    // A viewer is shown how far it has got.
    assert_eq!(game.shown_position(uugh), Some(p(3, 1)));
    assert_eq!(game.shown_position(guard), Some(p(3, 2)));

    assert!(matches!(
        game.answer(true, Answerer::Player).unwrap(),
        Outcome::Accepted { .. }
    ));
    assert_eq!(steps(&game), vec![p(2, 1), p(3, 1)]);
    assert_eq!(game.world().position(uugh), Some(p(3, 1)));
    assert_eq!(number(&game, guard, "STRUCK"), Value::whole(1));
    assert_eq!(number(&game, uugh, "WHY"), Value::String("stopped".into()));
    assert_eq!(number(&game, uugh, "MOVE"), Value::whole(5));
}

#[test]
fn saying_no_lets_the_walk_go_on() {
    let mut game = two_seats(STRIKE);
    let (uugh, guard) = (id(&game, "uugh"), id(&game, "guard"));
    act(&mut game, "walk");
    game.answer(false, Answerer::Player).unwrap();
    assert_eq!(steps(&game), vec![p(2, 1), p(3, 1), p(4, 1)]);
    assert_eq!(number(&game, guard, "STRUCK"), Value::whole(0));
    assert_eq!(number(&game, uugh, "WHY"), Value::String("spent".into()));
}

/// Two Prompts in one walk, and a roll in the rule before each.
const ROLLING: &str = r#"
action "stroll" {
  label = "Stroll"
  actor = being
  effect "walk" {
    entity = self
    path   = [point(2, 1), point(3, 1), point(4, 1)]
    then   = arrived
  }
}
procedure "swing" {
  roll "swing" {
    dice = "1d100"
  }
  effect "set" {
    attribute = self.HEARD
    value     = roll.swing.total
  }
}
rule "swing_at" {
  applies_to = being
  on         = engine.moved
  effect "swing" {}
}
reaction "shove" {
  actor = being
  on    = engine.moved
  when  = self != trigger.target
  label = "Shove ${trigger.target.name} at step ${trigger.step}?"
  effect "change" {
    attribute = self.STRUCK
    by        = 1
  }
}
"#;

fn rolls(game: &Game<MemoryStorage>) -> Vec<(u64, u64)> {
    game.timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Roll {
                rng_before,
                rng_after,
                ..
            } => Some((*rng_before, *rng_after)),
            _ => None,
        })
        .collect()
}

fn play_with_prompts(answers: &[bool]) -> (Vec<Point>, Vec<(u64, u64)>, Value) {
    let mut game = two_seats(ROLLING);
    let uugh = id(&game, "uugh");
    let mut outcome = act(&mut game, "stroll");
    let mut given = answers.iter();
    while matches!(outcome, Outcome::Waiting { .. }) {
        let yes = *given.next().unwrap();
        outcome = game.answer(yes, Answerer::Player).unwrap();
    }
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert!(given.next().is_none());
    (steps(&game), rolls(&game), number(&game, uugh, "HEARD"))
}

#[test]
fn a_rerun_makes_the_same_steps_and_rolls() {
    // Each answer reruns the tick from its start.
    let first = play_with_prompts(&[true, false, true]);
    let second = play_with_prompts(&[true, false, true]);
    assert_eq!(first, second);
    assert_eq!(first.0, vec![p(2, 1), p(3, 1), p(4, 1)]);
    assert_eq!(first.1.len(), 3);
    let mut game = two_seats(ROLLING);
    act(&mut game, "stroll");
    let mut more = 0;
    while game.prompt().is_some() {
        more += 1;
        game.answer(true, Answerer::Gm).unwrap();
    }
    assert_eq!(more, 3);
}

#[test]
fn a_walk_stopped_at_a_prompt_survives_a_restart_of_the_program() {
    let mut game = two_seats(ROLLING);
    act(&mut game, "stroll");
    let stored = game.world().stopped.clone().unwrap();
    let text = serde_json::to_string(&stored).unwrap();
    let back: charming_rpg_engine::world::Stopped = serde_json::from_str(&text).unwrap();
    assert_eq!(back, stored);
}

#[test]
fn how_far_a_walk_got_outlasts_a_restart_and_goes_once_it_is_done() {
    let mut game = two_seats(ROLLING);
    let uugh = id(&game, "uugh");
    let start = game.world().position(uugh);
    act(&mut game, "stroll");
    let shown = game.shown_position(uugh);
    assert_ne!(shown, start);
    let text = serde_json::to_string(&game.world().stopped).unwrap();
    assert!(text.contains("walked"), "{text}");
    // Rules go on reading the world, whose rerun starts where it did.
    assert_eq!(game.world().position(uugh), start);
    while game.prompt().is_some() {
        game.answer(false, Answerer::Gm).unwrap();
        assert!(
            game.world().stopped.is_some()
                || game.shown_position(uugh) == game.world().position(uugh)
        );
    }
    assert_eq!(game.shown_position(uugh), game.world().position(uugh));
}

#[test]
fn a_gms_placing_sets_nothing_off_and_moves_no_dice() {
    let mut game = two_seats(STRIKE);
    let (uugh, guard) = (id(&game, "uugh"), id(&game, "guard"));
    let rng = game.world().rng;
    let place = Edit::Place {
        entity: uugh,
        map: None,
        at: p(4, 4),
        facing: None,
    };
    let outcome = game.edit(place, None).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(game.world().position(uugh), Some(p(4, 4)));
    assert_eq!(game.prompt(), None);
    assert_eq!(number(&game, guard, "STRUCK"), Value::whole(0));
    assert_eq!(game.world().rng, rng);
}

#[test]
fn a_push_on_a_step_ends_the_walk_with_moved() {
    let mut game = game(
        r#"
rule "push" {
  applies_to = being
  on         = engine.moved
  when       = trigger.how == "walk" && trigger.step == 1
  effect "walk" {
    entity = self
    path   = [point(2, 2)]
    forced = true
  }
}
"#,
    );
    let uugh = id(&game, "uugh");
    act(&mut game, "walk");
    assert_eq!(steps(&game), vec![p(2, 1), p(2, 2)]);
    assert_eq!(number(&game, uugh, "WHY"), Value::String("moved".into()));
    // A forced step pays nothing.
    assert_eq!(number(&game, uugh, "MOVE"), Value::whole(10));
}

#[test]
fn a_wall_stops_a_walk_with_blocked() {
    let walled = FIELD.replace(
        "  scale   = 5\n}",
        r#"  scale   = 5
  wall {
    points = [point(3, 0), point(3, 3)]
  }
}"#,
    );
    let mut game = world(&format!("{walled}{SCENARIO}"), 7);
    let uugh = id(&game, "uugh");
    act(&mut game, "walk");
    assert_eq!(steps(&game), vec![p(2, 1)]);
    assert_eq!(number(&game, uugh, "WHY"), Value::String("blocked".into()));
    // It pays for what it did, and not for the step it could not take.
    assert_eq!(number(&game, uugh, "MOVE"), Value::whole(10));
}

#[test]
fn a_forced_walk_is_stopped_by_a_token_which_blocks() {
    // Pushed along the row, into the guard at (4, 1): it stops beside it.
    let blocking = FIELD
        .replace(
            r#"entity_type "being" {"#,
            r#"entity_type "being" {
  token {
    blocks = true
  }"#,
        )
        .replace("at       = point(3, 2)", "at       = point(4, 1)")
        .replace("    spends = self.MOVE\n", "    forced = true\n");
    let mut game = world(&format!("{blocking}{SCENARIO}"), 7);
    let uugh = id(&game, "uugh");
    act(&mut game, "walk");
    assert_eq!(steps(&game), vec![p(2, 1), p(3, 1)]);
    assert_eq!(number(&game, uugh, "WHY"), Value::String("blocked".into()));
}

#[test]
fn a_token_which_blocks_stops_a_walk_and_a_window_does_not() {
    let blocking = FIELD
        .replace(
            r#"entity_type "being" {"#,
            r#"entity_type "being" {
  token {
    blocks = true
  }"#,
        )
        .replace("at       = point(3, 2)", "at       = point(4, 1)");
    let mut game = world(&format!("{blocking}{SCENARIO}"), 7);
    let uugh = id(&game, "uugh");
    act(&mut game, "walk");
    assert_eq!(steps(&game), vec![p(2, 1), p(3, 1)]);
    assert_eq!(number(&game, uugh, "WHY"), Value::String("blocked".into()));

    let window = FIELD.replace(
        "  scale   = 5\n}",
        r#"  scale   = 5
  wall {
    points = [point(3, 0), point(3, 3)]
    stops  = ["sight"]
  }
}"#,
    );
    let mut game = world(&format!("{window}{SCENARIO}"), 7);
    act(&mut game, "walk");
    assert_eq!(steps(&game).len(), 3);
}

#[test]
fn a_token_which_crowds_can_be_passed_but_not_stopped_on() {
    let crowding = FIELD
        .replace(
            r#"entity_type "being" {"#,
            r#"entity_type "being" {
  token {
    crowds = true
  }"#,
        )
        .replace("at       = point(3, 2)", "at       = point(3, 1)")
        .replace(
            "path   = [point(2, 1), point(3, 1), point(4, 1), point(5, 1)]",
            "path   = [point(2, 1), point(3, 1), point(4, 1)]",
        );
    let mut game = world(&format!("{crowding}{SCENARIO}"), 7);
    act(&mut game, "walk");
    assert_eq!(steps(&game), vec![p(2, 1), p(3, 1), p(4, 1)]);

    let crowding = crowding.replace("at       = point(3, 1)", "at       = point(4, 1)");
    let mut game = world(&format!("{crowding}{SCENARIO}"), 7);
    let uugh = id(&game, "uugh");
    act(&mut game, "walk");
    assert_eq!(steps(&game), vec![p(2, 1), p(3, 1)]);
    assert_eq!(number(&game, uugh, "WHY"), Value::String("blocked".into()));
}

#[test]
fn a_route_with_a_gap_is_an_error_in_the_game() {
    let gap = FIELD.replace(
        "path   = [point(2, 1), point(3, 1), point(4, 1), point(5, 1)]",
        "path   = [point(2, 1), point(4, 1)]",
    );
    let mut game = world(&format!("{gap}{SCENARIO}"), 7);
    let outcome = act(&mut game, "walk");
    let Outcome::Halted { reason } = outcome else {
        panic!("{outcome:?}");
    };
    assert!(reason.contains("is not next to (2, 1)"), "{reason}");
}

#[test]
fn something_not_on_a_map_cannot_walk() {
    let held = FIELD.replace("  at       = point(1, 1)\n", "");
    let mut game = world(&format!("{held}{SCENARIO}"), 7);
    let outcome = act(&mut game, "walk");
    let Outcome::Halted { reason } = outcome else {
        panic!("{outcome:?}");
    };
    assert!(reason.contains("Uugh is not standing on a map"), "{reason}");
}

#[test]
fn a_walk_has_at_most_200_steps() {
    let far = FIELD
        .replace(
            "  columns = 10\n  rows    = 10",
            "  columns = 300\n  rows    = 3",
        )
        .replace(
            "path   = [point(2, 1), point(3, 1), point(4, 1), point(5, 1)]",
            "path   = [for i in self.PLAN : point(i, 1)]",
        )
        .replace(
            r#"attribute "MOVE" {"#,
            r#"attribute "PLAN" {
    type    = list(number)
    default = []
  }
  attribute "MOVE" {"#,
        );
    let plan: Vec<String> = (2..=202).map(|i| i.to_string()).collect();
    let far = far.replace(
        "  at       = point(1, 1)\n",
        &format!(
            "  at       = point(1, 1)\n  PLAN     = [{}]\n",
            plan.join(", ")
        ),
    );
    let mut game = world(&format!("{far}{SCENARIO}"), 7);
    let outcome = act(&mut game, "walk");
    let Outcome::Halted { reason } = outcome else {
        panic!("{outcome:?}");
    };
    assert!(reason.contains("at most 200"), "{reason}");
}

#[test]
fn steps_do_not_count_towards_the_pass_limit() {
    // 150 steps, each answered by a rule with an event of its own, is more
    // than the 100 Passes of the limit.
    let far = FIELD
        .replace(
            "  columns = 10\n  rows    = 10",
            "  columns = 300\n  rows    = 3",
        )
        .replace(
            "path   = [point(2, 1), point(3, 1), point(4, 1), point(5, 1)]",
            "path   = [for i in self.PLAN : point(i, 1)]",
        )
        .replace("spends = self.MOVE\n", "")
        .replace(
            r#"attribute "MOVE" {"#,
            r#"attribute "PLAN" {
    type    = list(number)
    default = []
  }
  attribute "MOVE" {"#,
        );
    let plan: Vec<String> = (2..=151).map(|i| i.to_string()).collect();
    let far = far.replace(
        "  at       = point(1, 1)\n",
        &format!(
            "  at       = point(1, 1)\n  PLAN     = [{}]\n",
            plan.join(", ")
        ),
    );
    let extra = r#"
event "ping" {}
rule "on_step" {
  applies_to = being
  on         = engine.moved
  effect "emit" {
    event  = ping
    target = self
  }
}
rule "on_ping" {
  applies_to = being
  on         = ping
  effect "change" {
    attribute = self.HEARD
    by        = 1
  }
}
"#;
    let mut game = world(&format!("{far}{SCENARIO}{extra}"), 7);
    let uugh = id(&game, "uugh");
    let outcome = act(&mut game, "walk");
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(number(&game, uugh, "HEARD"), Value::whole(150));
    assert!(game.timeline().unwrap().iter().any(|e| e.pass > 100));
}

#[test]
fn rules_which_keep_starting_walks_are_stopped() {
    // Each step is answered with another walk, and steps do not count
    // towards the Pass limit, so only the limit on walks ends this.
    let mut game = game(
        r#"
action "pace" {
  label = "Pace"
  actor = being
  effect "walk" {
    entity = self
    path   = [point(1, 2)]
  }
}
rule "again_and_again" {
  applies_to = being
  on         = engine.moved
  effect "walk" {
    entity = self
    path   = [trigger.to == point(1, 2) ? point(1, 1) : point(1, 2)]
    forced = true
  }
}
"#,
    );
    let outcome = act(&mut game, "pace");
    let Outcome::Halted { reason } = outcome else {
        panic!("{outcome:?}");
    };
    assert!(reason.contains("more than 100 walks"), "{reason}");
}

#[test]
fn a_step_can_make_a_becomes_rule_fire() {
    let mut game = game(
        r#"
rule "worn_out" {
  applies_to = being
  becomes    = self.MOVE <= 5
  effect "stop_walk" {
    entity = self
  }
}
"#,
    );
    let uugh = id(&game, "uugh");
    act(&mut game, "walk");
    assert_eq!(steps(&game), vec![p(2, 1), p(3, 1)]);
    assert_eq!(number(&game, uugh, "WHY"), Value::String("stopped".into()));
}

#[test]
fn face_turns_something_on_a_map() {
    let mut game = game(
        r#"
action "turn" {
  label = "Turn"
  actor = being
  effect "face" {
    entity  = self
    degrees = 450
  }
}
"#,
    );
    let uugh = id(&game, "uugh");
    act(&mut game, "turn");
    let facing = game.world().entity(uugh).unwrap().location.clone().unwrap();
    assert_eq!(facing.placement().unwrap().facing, 90);
    assert!(game.timeline().unwrap().iter().any(|e| matches!(
        &e.kind,
        EntryKind::AttributeChanged { attribute, .. } if attribute == "facing"
    )));
}

#[test]
fn a_hex_map_faces_along_its_sides() {
    let hex = FIELD
        .replace(
            "  grid    = \"square\"",
            "  grid    = \"hex\"\n  orientation = \"flat\"",
        )
        .replace(
            "path   = [point(2, 1), point(3, 1), point(4, 1), point(5, 1)]",
            "path   = [point(2, 1), point(2, 2), point(1, 3)]",
        );
    let extra = r#"
action "turn" {
  label = "Turn"
  actor = being
  effect "face" {
    entity  = self
    degrees = 90
  }
}
"#;
    let mut game = world(&format!("{hex}{SCENARIO}{extra}"), 7);
    let outcome = act(&mut game, "turn");
    assert!(matches!(outcome, Outcome::Halted { .. }), "{outcome:?}");
    let uugh = id(&game, "uugh");
    act(&mut game, "walk");
    assert_eq!(steps(&game), vec![p(2, 1), p(2, 2), p(1, 3)]);
    // Each step of a hex map is one `scale`.
    assert_eq!(number(&game, uugh, "MOVE"), Value::whole(0));
}

#[test]
fn a_measured_route_is_cut_into_steps_with_the_last_one_shorter() {
    let measured = FIELD
        .replace(
            "  grid    = \"square\"\n  columns = 10\n  rows    = 10\n  scale   = 5",
            "  grid    = \"measured\"\n  width   = 100\n  height  = 100\n  step    = 2",
        )
        .replace(
            "path   = [point(2, 1), point(3, 1), point(4, 1), point(5, 1)]",
            "path   = [point(6, 1)]",
        );
    let mut game = world(&format!("{measured}{SCENARIO}"), 7);
    let uugh = id(&game, "uugh");
    act(&mut game, "walk");
    let half = Decimal::from_thousandths(1_000);
    assert_eq!(
        steps(&game),
        vec![
            Point::new(Decimal::from_int(3).unwrap(), half),
            Point::new(Decimal::from_int(5).unwrap(), half),
            Point::new(Decimal::from_int(6).unwrap(), half),
        ]
    );
    assert_eq!(number(&game, uugh, "MOVE"), Value::whole(10));
}

#[test]
fn diagonals_count_along_the_route() {
    let diagonal = FIELD
        .replace(
            "  version = \"1\"\n}",
            "  version = \"1\"\n  space {\n    unit      = \"foot\"\n    diagonals = [1, 2]\n  }\n}",
        )
        .replace(
            "path   = [point(2, 1), point(3, 1), point(4, 1), point(5, 1)]",
            "path   = [point(2, 2), point(3, 3), point(4, 4)]",
        )
        .replace("default = 15", "default = 100");
    let mut game = world(&format!("{diagonal}{SCENARIO}"), 7);
    let uugh = id(&game, "uugh");
    act(&mut game, "walk");
    // 5, then 10, then 5.
    assert_eq!(number(&game, uugh, "MOVE"), Value::whole(80));
}

#[test]
fn a_cost_can_read_the_step() {
    let costly = FIELD.replace(
        "    spends = self.MOVE\n",
        "    spends = self.MOVE\n    cost   = each.distance * 2\n",
    );
    let mut game = world(&format!("{costly}{SCENARIO}"), 7);
    let uugh = id(&game, "uugh");
    act(&mut game, "walk");
    assert_eq!(steps(&game).len(), 1);
    assert_eq!(number(&game, uugh, "MOVE"), Value::whole(5));
    let cost = game.timeline().unwrap().iter().find_map(|e| match &e.kind {
        EntryKind::Moved { cost, .. } => *cost,
        _ => None,
    });
    assert_eq!(cost, Decimal::from_int(10));
}

#[test]
fn steps_are_on_the_timeline_caused_by_the_walk_and_not_in_the_log() {
    let mut game = game("");
    act(&mut game, "walk");
    let timeline = game.timeline().unwrap();
    let walk = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::Walk { .. }))
        .unwrap();
    assert!(
        timeline
            .iter()
            .filter(|e| matches!(e.kind, EntryKind::Moved { .. }))
            .all(|e| e.cause == Some(walk.id))
    );
    let ended = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::WalkEnded { .. }))
        .unwrap();
    assert!(matches!(
        &ended.kind,
        EntryKind::WalkEnded { steps: 3, stopped: Some(why) } if why == "spent"
    ));
    assert!(game.event_log().is_empty());
    let text = game.entry_text(ended, false);
    assert!(text.contains("after 3 steps: spent"), "{text}");
}

#[test]
fn a_walk_spends_what_a_status_stores() {
    let text = FIELD.replace(
        "event \"arrived\" {}",
        "event \"arrived\" {}\nstatus \"tired\" {\n  applies_to = being\n  label      = \"Tired\"\n\n  stores {\n    MOVE = 10\n  }\n}\naction \"tire\" {\n  label = \"Tire\"\n  actor = being\n  effect \"status\" {\n    status = tired\n    target  = self\n  }\n}",
    );
    let mut game = world(&format!("{text}{SCENARIO}"), 1);
    let uugh = id(&game, "uugh");
    act(&mut game, "tire");
    act(&mut game, "walk");
    // 10 feet buys two steps of 5, where the character's own 15 would buy three.
    assert_eq!(steps(&game), [p(2, 1), p(3, 1)]);
    assert_eq!(number(&game, uugh, "MOVE"), Value::whole(0));
    let own = &game.world().entity(uugh).unwrap().stored["MOVE"];
    assert_eq!(*own, Value::whole(15));
}

/// Two who walk with Uugh, and one standing apart, with a walk that takes
/// those on Uugh's cell.
const TOGETHER: &str = r#"
entity "bryn" {
  type     = being
  name     = "Bryn"
  location = field
  at       = point(1, 1)
}
entity "tolan" {
  type     = being
  name     = "Tolan"
  location = field
  at       = point(1, 1)
}
action "go_together" {
  label = "Go together"
  actor = being
  effect "walk" {
    entity = self
    path   = [point(2, 1), point(3, 1), point(4, 1)]
    spends = self.MOVE
    with   = [entity.bryn, entity.tolan, entity.guard]
    then   = arrived
  }
}
"#;

fn together(extra: &str) -> Game<MemoryStorage> {
    game(&format!("{TOGETHER}{extra}"))
}

/// Where each step of `who` went, in order.
fn steps_of(game: &Game<MemoryStorage>, who: EntityId) -> Vec<Point> {
    game.timeline()
        .unwrap()
        .iter()
        .filter(|e| e.target == Some(who))
        .filter_map(|e| match &e.kind {
            EntryKind::Moved { to_at, .. } => *to_at,
            _ => None,
        })
        .collect()
}

#[test]
fn companions_step_with_the_walker_and_only_the_walker_pays() {
    let mut game = together("");
    let (uugh, bryn, tolan, guard) = (
        id(&game, "uugh"),
        id(&game, "bryn"),
        id(&game, "tolan"),
        id(&game, "guard"),
    );
    assert!(matches!(
        act(&mut game, "go_together"),
        Outcome::Accepted { .. }
    ));
    let route = vec![p(2, 1), p(3, 1), p(4, 1)];
    assert_eq!(steps_of(&game, uugh), route);
    assert_eq!(steps_of(&game, bryn), route);
    assert_eq!(steps_of(&game, tolan), route);
    // Each step is the walker's, then each companion's in the order given.
    let order: Vec<EntityId> = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::Moved { .. }))
        .filter_map(|e| e.target)
        .collect();
    assert_eq!(&order[..3], &[uugh, bryn, tolan]);
    // The guard was not on Uugh's cell, so stayed, and the Timeline says so.
    assert_eq!(game.world().position(guard), Some(p(3, 2)));
    let timeline = game.timeline().unwrap();
    let walk = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::Walk { .. }))
        .unwrap();
    let EntryKind::Walk { with, left_out, .. } = &walk.kind else {
        unreachable!()
    };
    assert_eq!(with, &vec![bryn, tolan]);
    assert_eq!(left_out, &vec![guard]);
    // `spends` is the walker's alone.
    assert_eq!(number(&game, uugh, "MOVE"), Value::whole(0));
    assert_eq!(number(&game, bryn, "MOVE"), Value::whole(15));
    // `then` is sent to each who walked.
    for who in [uugh, bryn, tolan] {
        assert_eq!(number(&game, who, "ARRIVED"), Value::whole(3));
        assert_eq!(number(&game, who, "WHY"), Value::String("arrived".into()));
    }
}

#[test]
fn the_walk_with_companions_is_told_on_the_timeline() {
    let mut game = together("");
    act(&mut game, "go_together");
    let texts: Vec<String> = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::Walk { .. }))
        .map(|e| game.entry_text(e, false))
        .collect();
    assert!(
        texts[0].contains("with Bryn and Tolan; Guard not on the same cell, so left behind"),
        "{texts:?}"
    );
}

#[test]
fn a_companion_something_blocks_stays_and_the_walker_goes_on() {
    // A post at (3, 1) blocks only those who have been struck.
    let mut game = together(
        r#"
entity "post" {
  type     = post
  name     = "Post"
  location = field
  at       = point(3, 1)
}
entity_type "post" {
  token {
    blocks = mover.STRUCK > 0
  }
}
"#,
    );
    let (uugh, bryn, tolan) = (id(&game, "uugh"), id(&game, "bryn"), id(&game, "tolan"));
    let struck = Edit::Set {
        entity: bryn,
        attribute: "STRUCK".into(),
        value: Value::whole(1),
    };
    game.edit(struck, None).unwrap();
    act(&mut game, "go_together");
    assert_eq!(game.world().position(uugh), Some(p(4, 1)));
    assert_eq!(game.world().position(tolan), Some(p(4, 1)));
    assert_eq!(game.world().position(bryn), Some(p(2, 1)));
    assert_eq!(number(&game, bryn, "WHY"), Value::String("blocked".into()));
    assert_eq!(number(&game, bryn, "ARRIVED"), Value::whole(1));
}

#[test]
fn those_walking_together_do_not_crowd_each_other() {
    let crowding = FIELD.replace(
        r#"entity_type "being" {"#,
        r#"entity_type "being" {
  token {
    crowds = true
  }"#,
    );
    let mut game = world(&format!("{crowding}{SCENARIO}{TOGETHER}"), 7);
    let (uugh, bryn, tolan) = (id(&game, "uugh"), id(&game, "bryn"), id(&game, "tolan"));
    act(&mut game, "go_together");
    for who in [uugh, bryn, tolan] {
        assert_eq!(game.world().position(who), Some(p(4, 1)));
    }
    // One not walking with them still crowds: the guard on (4, 1) stops the
    // walker a step short, and the companions with it.
    let crowding = crowding.replace("at       = point(3, 2)", "at       = point(4, 1)");
    let mut game = world(&format!("{crowding}{SCENARIO}{TOGETHER}"), 7);
    act(&mut game, "go_together");
    for who in [uugh, bryn, tolan] {
        assert_eq!(game.world().position(who), Some(p(3, 1)));
    }
}

#[test]
fn a_rule_can_stop_a_companion_and_the_walk_goes_on_without_it() {
    let mut game = together(
        r#"
rule "trip_bryn" {
  applies_to = being
  on         = engine.moved
  when       = self.name == "Bryn" && trigger.step == 2
  effect "stop_walk" {
    entity = self
  }
}
"#,
    );
    let (uugh, bryn, tolan) = (id(&game, "uugh"), id(&game, "bryn"), id(&game, "tolan"));
    act(&mut game, "go_together");
    assert_eq!(game.world().position(uugh), Some(p(4, 1)));
    assert_eq!(game.world().position(tolan), Some(p(4, 1)));
    assert_eq!(game.world().position(bryn), Some(p(3, 1)));
    assert_eq!(number(&game, bryn, "WHY"), Value::String("stopped".into()));
    assert_eq!(number(&game, uugh, "WHY"), Value::String("arrived".into()));
}

#[test]
fn a_prompt_part_way_shows_the_companions_where_they_got_to() {
    let mut game = world(&format!("{FIELD}{TWO_SEATS}{TOGETHER}{STRIKE}"), 7);
    let (uugh, bryn) = (id(&game, "uugh"), id(&game, "bryn"));
    let outcome = act(&mut game, "go_together");
    assert!(matches!(outcome, Outcome::Waiting { .. }), "{outcome:?}");
    assert_eq!(game.world().position(bryn), Some(p(1, 1)));
    assert_eq!(game.shown_position(uugh), Some(p(3, 1)));
    // The guard is asked at the walker's second step, before Bryn takes it.
    assert_eq!(game.shown_position(bryn), Some(p(2, 1)));
    game.answer(false, Answerer::Player).unwrap();
    // Asked again at Bryn's second step and Tolan's, then done.
    while game.prompt().is_some() {
        game.answer(false, Answerer::Player).unwrap();
    }
    assert_eq!(game.world().position(bryn), Some(p(4, 1)));
}
