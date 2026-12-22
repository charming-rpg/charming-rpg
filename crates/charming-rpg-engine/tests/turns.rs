//! Turns (see Turns and Encounters in docs/engine/turns.md), in a small game system played two ways: one slot to
//! a character, and slots by side, as in a symbol-dice game.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::{Answerer, EntryKind, TurnEntry};
use charming_rpg_engine::world::{Edit, EntityId, Until, Value};
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{accepted, id, rejected, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"

  time {
    unit   = "round"
    event  = round_passes
    action = 1
  }

  turns {
    mode  = "always"
    from  = being
    event = take_turn
    roll "initiative" {
      dice = "1d20"
    }
  }
}
event "round_passes" {}
event "take_turn" {}
event "start_fight" {}
entity_type "place" {}
entity_type "being" {
  attribute "SIDE" {
    type    = string
    default = "heroes"
  }
  attribute "HITS" {
    type    = number
    default = 0
  }
  attribute "DOWN" {
    type    = bool
    default = false
  }
}
action "poke" {
  label = "Poke"
  actor = being
  effect "change" {
    attribute = self.HITS
    by        = 1
  }
}
action "wink" {
  label = "Wink"
  actor = being
  free  = true
}
action "start" {
  label = "Start"
  actor = being
  effect "start_encounter" {}
}
action "stop" {
  label = "Stop"
  actor = being
  effect "end_encounter" {}
}
rule "rat_bites" {
  on = take_turn
  effect "change" {
    attribute = trigger.target.HITS
    by        = 10
  }
}
scenario "t" {
  name    = "T"
  system  = s
  players = [ann, bob]
}
entity "room" {
  type = place
}
entity "ann" {
  type     = being
  location = room
}
entity "bob" {
  type     = being
  location = room
}
entity "rat" {
  type     = being
  location = room
  SIDE     = "vermin"
}
"#;

fn game_with(replacements: &[(&str, &str)], seed: u64) -> Game<MemoryStorage> {
    let mut text = GAME.to_string();
    for (from, to) in replacements {
        assert!(text.contains(from), "test setup: {from:?}");
        text = text.replace(from, to);
    }
    world(&text, seed)
}

fn plain(seed: u64) -> Game<MemoryStorage> {
    game_with(&[], seed)
}

const SIDES: (&str, &str) = (
    "    event = take_turn\n",
    "    event = take_turn\n    fills = self.SIDE\n",
);
const MANUAL: (&str, &str) = ("  system  = s\n", "  system  = s\n  gm      = \"manual\"\n");

fn act(game: &mut Game<MemoryStorage>, who: EntityId, action: &str) -> Outcome {
    game.submit_as(Some(who), action, &BTreeMap::new(), Answerer::Player)
        .unwrap()
}

/// Starts the turns, by someone acting, whoever's turn it turns out to be.
fn started(game: &mut Game<MemoryStorage>) {
    let ann = id(game, "ann");
    act(game, ann, "no_such_action");
    assert!(game.world().time.turns.is_some());
}

fn hits(game: &Game<MemoryStorage>, key: &str) -> Value {
    game.attribute(id(game, key), "HITS").unwrap()
}

fn seat_in_turn(game: &Game<MemoryStorage>) -> EntityId {
    game.turn_of()[0]
}

fn not_in_turn(game: &Game<MemoryStorage>) -> EntityId {
    let (ann, bob) = (id(game, "ann"), id(game, "bob"));
    if game.turn_of().contains(&ann) {
        bob
    } else {
        ann
    }
}

#[test]
fn the_highest_roll_goes_first_and_the_order_is_recorded() {
    let mut game = plain(1);
    started(&mut game);
    let turns = (*game.world().time.turns).clone().unwrap();
    assert!(turns.slots.windows(2).all(|w| w[0].total >= w[1].total));
    assert_eq!(turns.slots.len(), 3);
    assert!(game.timeline().unwrap().iter().any(|e| matches!(
        &e.kind,
        EntryKind::Turn { what: TurnEntry::Order { slots } } if slots.len() == 3
    )));
    let rolls =
        |e: &&charming_rpg_engine::timeline::Entry| matches!(e.kind, EntryKind::Roll { .. });
    assert_eq!(game.timeline().unwrap().iter().filter(rolls).count(), 3);
}

#[test]
fn the_same_seed_gives_the_same_order() {
    let order = |seed| {
        let mut game = plain(seed);
        started(&mut game);
        (*game.world().time.turns).clone().unwrap().slots
    };
    assert_eq!(order(7), order(7));
}

#[test]
fn acting_out_of_turn_is_refused_and_recorded() {
    let mut game = plain(1);
    started(&mut game);
    let waiting = not_in_turn(&game);
    let outcome = act(&mut game, waiting, "poke");
    let Outcome::Rejected { reason } = outcome else {
        panic!("{outcome:?}");
    };
    assert!(
        reason.starts_with("It is not your turn. It is "),
        "{reason}"
    );
    assert!(matches!(
        game.timeline().unwrap().last().unwrap().kind,
        EntryKind::RejectedAction { .. }
    ));
}

#[test]
fn everyone_acting_is_one_round_not_one_each() {
    let mut game = plain(1);
    started(&mut game);
    let now = |g: &Game<MemoryStorage>| g.world().time.now;
    assert_eq!(now(&game), 0);
    let first = seat_in_turn(&game);
    act(&mut game, first, "poke");
    assert_eq!(now(&game), 0, "time waits for the round");
    let second = seat_in_turn(&game);
    assert_ne!(first, second);
    act(&mut game, second, "poke");
    assert_eq!(now(&game), 1, "the round is over, once");
    assert!(game.world().time.turns.as_ref().unwrap().acted.is_empty());
}

#[test]
fn the_rules_take_a_turn_nobody_plays_for_an_automatic_gm() {
    let mut game = plain(1);
    started(&mut game);
    for _ in 0..2 {
        let who = seat_in_turn(&game);
        act(&mut game, who, "poke");
    }
    assert_eq!(hits(&game, "rat"), Value::whole(10));
}

#[test]
fn a_body_nobody_plays_does_not_hold_up_the_round() {
    // Whichever would have gone first, the turn comes to the other.
    for key in ["ann", "bob"] {
        let mut game = plain(1);
        let (seat, other) = (
            id(&game, key),
            id(&game, if key == "ann" { "bob" } else { "ann" }),
        );
        let edit = Edit::Play {
            seat,
            entity: None,
            lasts: None,
        };
        game.edit(edit, None).unwrap();
        started(&mut game);
        assert_eq!(seat_in_turn(&game), other);
    }
}

#[test]
fn a_manual_gm_is_waited_for_on_a_turn_nobody_plays() {
    let mut game = game_with(&[MANUAL], 1);
    let ann = id(&game, "ann");
    act(&mut game, ann, "no_such_action");
    let rat = id(&game, "rat");
    let mut guard = 0;
    while !game.turn_of().contains(&rat) {
        let who = seat_in_turn(&game);
        act(&mut game, who, "poke");
        guard += 1;
        assert!(guard < 4, "the rat never came up");
    }
    // Nobody can move it on but the GM.
    let outcome = act(&mut game, ann, "poke");
    assert!(matches!(outcome, Outcome::Rejected { .. }), "{outcome:?}");
    game.rules_take_turn().unwrap();
    assert_eq!(hits(&game, "rat"), Value::whole(10));
    assert!(!game.turn_of().contains(&rat));
}

#[test]
fn the_gm_steps_in_at_any_time_and_uses_up_nobodys_turn() {
    let mut game = plain(1);
    started(&mut game);
    let (first, waiting) = (seat_in_turn(&game), not_in_turn(&game));
    let outcome = game
        .submit_as(Some(waiting), "poke", &BTreeMap::new(), Answerer::Gm)
        .unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    let timeline = game.timeline().unwrap();
    let action = timeline
        .iter()
        .rev()
        .find(|e| matches!(e.kind, EntryKind::Action { .. }))
        .unwrap();
    assert_eq!(
        (action.actor.as_str(), action.target),
        ("GM", Some(waiting))
    );
    assert_eq!(game.turn_of(), [first], "it is still their turn");
}

#[test]
fn a_free_action_does_not_end_a_turn() {
    let mut game = plain(1);
    started(&mut game);
    let who = seat_in_turn(&game);
    act(&mut game, who, "wink");
    assert_eq!(game.turn_of(), [who]);
    act(&mut game, who, "poke");
    assert_ne!(game.turn_of(), [who]);
}

#[test]
fn with_no_limit_a_turn_lasts_until_it_is_ended() {
    let mut game = game_with(
        &[(
            "    event = take_turn\n",
            "    event = take_turn\n    actions = 0\n",
        )],
        1,
    );
    started(&mut game);
    let who = seat_in_turn(&game);
    for _ in 0..3 {
        act(&mut game, who, "poke");
    }
    assert_eq!(game.turn_of(), [who]);
    let waiting = not_in_turn(&game);
    let refused = game.end_turn(Some(waiting), Answerer::Player).unwrap();
    assert!(matches!(refused, Outcome::Rejected { .. }), "{refused:?}");
    game.end_turn(Some(who), Answerer::Player).unwrap();
    assert_ne!(game.turn_of(), [who]);
}

#[test]
fn slots_by_side_are_filled_by_anyone_on_it_who_has_not_acted() {
    let mut game = game_with(&[SIDES], 1);
    started(&mut game);
    let (ann, bob) = (id(&game, "ann"), id(&game, "bob"));
    // Ann and Bob each rolled a slot, and either can take the first.
    assert_eq!(game.turn_of(), [ann, bob]);
    act(&mut game, bob, "poke");
    assert_eq!(game.turn_of(), [ann], "Bob has acted this round");
    let outcome = act(&mut game, bob, "poke");
    assert!(matches!(outcome, Outcome::Rejected { .. }), "{outcome:?}");
    act(&mut game, ann, "poke");
    assert_eq!(game.world().time.now, 1);
    assert_eq!(game.turn_of(), [ann, bob], "a new round");
}

#[test]
fn a_slot_nobody_can_use_is_skipped() {
    let acts = (
        "    event = take_turn\n",
        "    event = take_turn\n    acts  = !self.DOWN\n",
    );
    let down = (
        "  type     = being\n  location = room\n  SIDE ",
        "  type     = being\n  location = room\n  DOWN     = true\n  SIDE ",
    );
    let mut game = game_with(&[acts, down], 1);
    started(&mut game);
    for _ in 0..2 {
        let who = seat_in_turn(&game);
        act(&mut game, who, "poke");
    }
    assert_eq!(hits(&game, "rat"), Value::whole(0));
    assert!(game.timeline().unwrap().iter().any(|e| matches!(
        e.kind,
        EntryKind::Turn {
            what: TurnEntry::Skipped { .. }
        }
    )));
}

/// The slot said to come next is the next one someone can take, not a dead
/// creature's, which is skipped as its turn comes (see `a_slot_nobody_can_use_is_skipped`):
/// in the summary, which To hand reads, and as On deck on the turn order.
#[test]
fn the_next_turn_named_is_one_somebody_can_take() {
    let acts = (
        "    event = take_turn\n",
        "    event = take_turn\n    acts  = !self.DOWN\n",
    );
    let mut game = game_with(&[acts], 1);
    started(&mut game);
    let turns = game.summary().turns.unwrap();
    assert_eq!(turns.current, 0);
    assert_eq!(turns.next, Some(1));
    // The creature after the first falls: the next is the one after it
    let second = turns.slots[1].unwrap();
    let third_at = 2;
    let down = Edit::Set {
        entity: second,
        attribute: "DOWN".into(),
        value: Value::Bool(true),
    };
    game.edit(down, None).unwrap();
    let turns = game.summary().turns.unwrap();
    assert_eq!(turns.next, Some(third_at), "{:?}", turns.order);
    let forms = game.turn_forms(charming_rpg_engine::Viewer::gm(None));
    let on_deck: Vec<_> = forms
        .iter()
        .filter_map(|f| f.place.as_ref())
        .filter(|p| p.next)
        .filter_map(|p| p.slot)
        .collect();
    assert_eq!(on_deck, [third_at]);
}

#[test]
fn a_mistake_in_who_acts_halts_and_says_where_it_is() {
    let broken = (
        "    event = take_turn\n",
        "    event = take_turn\n    acts  = self.DOWN ? [true][9] : true\n",
    );
    // From the start: nobody can say whose turn it is, so the tick halts.
    let always = (
        "    event = take_turn\n",
        "    event = take_turn\n    acts  = [true][9]\n",
    );
    let mut game = game_with(&[always], 1);
    let ann = id(&game, "ann");
    let Outcome::Halted { reason } = act(&mut game, ann, "poke") else {
        panic!("the tick was not halted");
    };
    assert!(reason.contains("this list of 1"), "{reason}");
    assert!(reason.contains("game.charmrpg:"), "{reason}");

    // Part way: a player is told why, not that the round is over.
    let mut game = game_with(&[broken], 1);
    let ann = id(&game, "ann");
    started(&mut game);
    for key in ["ann", "bob", "rat"] {
        let down = Edit::Set {
            entity: id(&game, key),
            attribute: "DOWN".into(),
            value: Value::Bool(true),
        };
        game.edit(down, None).unwrap();
    }
    assert!(game.turn_of().is_empty());
    let Outcome::Rejected { reason } = act(&mut game, ann, "poke") else {
        panic!("the action was not refused");
    };
    assert!(
        reason.starts_with("Whose turn it is could not be worked out:"),
        "{reason}"
    );
    assert!(reason.contains("game.charmrpg:"), "{reason}");
}

#[test]
fn in_encounter_mode_there_are_no_turns_until_one_starts() {
    let mut game = game_with(&[("mode  = \"always\"", "mode  = \"encounter\"")], 1);
    let (ann, bob) = (id(&game, "ann"), id(&game, "bob"));
    act(&mut game, ann, "poke");
    act(&mut game, bob, "poke");
    assert_eq!(game.world().time.now, 2, "each action asks for its time");
    assert!(game.world().time.turns.is_none());

    assert!(matches!(
        act(&mut game, ann, "start"),
        Outcome::Accepted { .. }
    ));
    assert!(game.world().time.turns.is_some());
    let who = seat_in_turn(&game);
    act(&mut game, who, "stop");
    assert!(game.world().time.turns.is_none());

    game.set_encounter(true, None).unwrap();
    assert!(game.world().time.turns.is_some());
    assert!(matches!(
        game.set_encounter(true, None).unwrap(),
        Outcome::Rejected { .. }
    ));
    game.set_encounter(false, None).unwrap();
    assert!(game.world().time.turns.is_none());
}

#[test]
fn a_restart_ends_the_turns() {
    let mut game = plain(1);
    started(&mut game);
    game.restart().unwrap();
    assert!(game.world().time.turns.is_none());
}

/// The rat's turn is a roll its target can react to.
const BITING: &str = r#"
roll_tag "bite" {}
procedure "bite" {
  param "by" {}

  roll "bite" {
    dice    = "1d20"
    tags    = [bite]
    against = entity.ann
  }

  effect "change" {
    attribute = entity.ann.HITS
    by        = 1
  }
}
reaction "dodge" {
  actor = being
  on    = engine.roll_made
  rolls = [bite]
  when  = trigger.roll.against == self
  label = "Dodge?"
}
"#;

#[test]
fn a_prompt_in_a_turn_the_rules_take_stops_and_comes_back() {
    let rule = "effect \"change\" {\n    attribute = trigger.target.HITS\n    by        = 10\n  }";
    let call = "effect \"bite\" {\n    by = trigger.target\n  }";
    let mut text = GAME.replace(rule, call);
    text.push_str(BITING);
    let defs = charming_rpg_dsl::load_sources(&[("test.charmrpg", &text)], true)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let mut game =
        Game::create_seeded(defs, MemoryStorage::default(), Box::new(FixedClock(0)), 1).unwrap();
    let ann = id(&game, "ann");
    act(&mut game, ann, "no_such_action");
    let mut guard = 0;
    while game.prompt().is_none() {
        let who = seat_in_turn(&game);
        act(&mut game, who, "poke");
        guard += 1;
        assert!(guard < 6, "the rat never bit");
    }
    assert_eq!(game.prompt().unwrap().key.actor, ann);
    let before = game.world().time.turns.as_ref().unwrap().current;

    // Part of a tick is in hand, so the GM cannot change the world under it.
    let edit = Edit::Set {
        entity: ann,
        attribute: "HITS".into(),
        value: Value::whole(99),
    };
    let refused = game.edit(edit, None).unwrap();
    assert!(matches!(refused, Outcome::Rejected { .. }), "{refused:?}");

    let outcome = game.answer(true, Answerer::Player).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert!(game.prompt().is_none());
    assert_eq!(
        hits(&game, "ann"),
        Value::whole(if guard > 1 { 2 } else { 1 })
    );
    let turns = game.world().time.turns.as_ref().unwrap();
    assert!(
        turns.current != before || game.world().time.now > 0,
        "the turn moved on"
    );
}

/// Statuses which end with a turn (see How one ends in docs/dsl/statuses.md).
const ENDS_ON: &str = r#"
status "braced" {
  applies_to = being
  label      = "Braced"
  ends_on {
    turn_end = source
    next     = true
  }
}
status "flinching" {
  applies_to = being
  label      = "Flinching"
  ends_on {
    turn_end = source
  }
}
status "dazed" {
  applies_to = being
  label      = "Dazed"
  ends_on {
    turn_start = target
  }
}
action "brace" {
  label = "Brace"
  actor = being
  effect "status" {
    status = braced
    target = self
  }
}
action "flinch" {
  label = "Flinch"
  actor = being
  free  = true
  effect "status" {
    status = flinching
    target = self
  }
}
action "doze" {
  label = "Doze"
  actor = being
  free  = true
  effect "status" {
    status = dazed
    target = self
  }
}
"#;

fn has(game: &Game<MemoryStorage>, who: EntityId, status: &str) -> bool {
    game.world()
        .instances
        .iter()
        .any(|i| i.target == who && i.status == status)
}

/// Everyone else takes a turn, until it is `who`'s again.
fn round_to(game: &mut Game<MemoryStorage>, who: EntityId) {
    let mut guard = 0;
    while seat_in_turn(game) != who {
        let other = seat_in_turn(game);
        act(game, other, "poke");
        guard += 1;
        assert!(guard < 6, "it never came back to them");
    }
}

#[test]
fn a_status_ends_with_a_turn_and_next_waits_for_the_one_after() {
    let mut game = world(&format!("{GAME}{ENDS_ON}"), 1);
    started(&mut game);
    let who = seat_in_turn(&game);
    act(&mut game, who, "flinch");
    act(&mut game, who, "doze");
    act(&mut game, who, "brace");
    // This turn has ended: it ends Flinching, but not Braced, which waits
    // for the next.
    assert!(!has(&game, who, "flinching"));
    assert!(has(&game, who, "braced"));
    assert!(has(&game, who, "dazed"));

    round_to(&mut game, who);
    // Dazed ends as the turn starts.
    assert!(!has(&game, who, "dazed"));
    assert!(has(&game, who, "braced"));
    act(&mut game, who, "poke");
    assert!(!has(&game, who, "braced"));

    let ends = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| {
            matches!(&e.kind, EntryKind::StatusEnded { how, .. }
                if *how == charming_rpg_engine::timeline::StatusEnd::EndsOn)
        })
        .count();
    assert_eq!(ends, 3);
}

const PLAIN: &str = r#"
status "plain" {
  applies_to = being
  label      = "Plain"
}
"#;

fn started_by_gm(game: &mut Game<MemoryStorage>, who: EntityId, until: Option<Until>) -> Outcome {
    let edit = Edit::StartStatus {
        until,
        entity: who,
        status: "plain".into(),
        lasts: None,
        anyway: false,
        source: None,
    };
    game.edit(edit, None).unwrap()
}

/// A status the GM starts ends with a turn of its target as the GM says,
/// though the status declares no `ends_on`, with `next` as a status's own.
#[test]
fn a_status_the_gm_starts_ends_with_a_turn_as_they_say() {
    for until in [Until::TurnStart, Until::TurnEnd, Until::NextTurnEnd] {
        let mut game = world(&format!("{GAME}{PLAIN}"), 1);
        started(&mut game);
        let who = seat_in_turn(&game);
        accepted(started_by_gm(&mut game, who, Some(until)));
        assert!(has(&game, who, "plain"), "{until:?}");
        // This turn ends: only a status for its end is over.
        act(&mut game, who, "poke");
        assert_eq!(
            has(&game, who, "plain"),
            until != Until::TurnEnd,
            "{until:?} after"
        );
        // The turn comes round again and starts.
        round_to(&mut game, who);
        assert_eq!(
            has(&game, who, "plain"),
            until == Until::NextTurnEnd,
            "{until:?} started"
        );
        act(&mut game, who, "poke");
        assert!(!has(&game, who, "plain"), "{until:?} at the end");
    }
}

/// With no `until`, or in a game with no turns, nothing changes: it lasts
/// until it is ended, and the GM is told why a turn cannot end it.
#[test]
fn a_status_with_no_turn_to_end_it_lasts_and_a_game_without_turns_says_so() {
    let mut game = world(&format!("{GAME}{PLAIN}"), 1);
    started(&mut game);
    let who = seat_in_turn(&game);
    accepted(started_by_gm(&mut game, who, None));
    act(&mut game, who, "poke");
    round_to(&mut game, who);
    act(&mut game, who, "poke");
    assert!(has(&game, who, "plain"));

    let text = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {}
status "plain" {
  applies_to = being
  label      = "Plain"
}
scenario "t" {
  name    = "T"
  system  = s
  players = [ann]
}
entity "ann" {
  type = being
}
"#;
    let mut still = world(text, 1);
    let ann = id(&still, "ann");
    let Outcome::Halted { reason } = started_by_gm(&mut still, ann, Some(Until::TurnEnd)) else {
        panic!("a game with no turns took it");
    };
    assert_eq!(
        reason,
        "this game has no turns, so nothing can end with one"
    );
    accepted(started_by_gm(&mut still, ann, None));
}

#[test]
fn ends_on_is_checked_when_loaded() {
    let load = |text: &str| match charming_rpg_dsl::load_sources(&[("game.charmrpg", text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    };
    let wrong = ENDS_ON
        .replace(
            "    turn_start = target\n",
            "    turn_start = target\n    next = true\n",
        )
        .replace(
            "    turn_end = source\n  }",
            "    turn_end = source\n    of = target\n  }",
        );
    let out = load(&format!("{GAME}{wrong}"));
    assert!(out.contains("`next` is only for `turn_end`"), "{out}");
    assert!(out.contains("`of` is only for `event`"), "{out}");

    let none = ENDS_ON.replace("    turn_start = target\n", "");
    let out = load(&format!("{GAME}{none}"));
    assert!(
        out.contains("needs one of `turn_start`, `turn_end` or `event`"),
        "{out}"
    );
}

#[test]
fn a_status_rule_stings_as_its_targets_turn_starts() {
    let poison = r#"
status "poisoned" {
  applies_to = being
  label      = "Poisoned"
  repeat     = "stack"
  max        = 5

  rule "sting" {
    on = engine.turn_started
    effect "change" {
      values {
        HITS = instance.stacks
      }
    }
  }
}
action "drink" {
  label = "Drink"
  actor = being
  free  = true
  effect "status" {
    status = poisoned
    target = self
  }
}
"#;
    let mut game = world(&format!("{GAME}{poison}"), 1);
    started(&mut game);
    let who = seat_in_turn(&game);
    let key =
        |game: &Game<MemoryStorage>, id| game.world().entity(id).unwrap().key.clone().unwrap();
    act(&mut game, who, "drink");
    act(&mut game, who, "drink");
    act(&mut game, who, "poke");
    assert_eq!(hits(&game, &key(&game, who)), Value::whole(1));
    round_to(&mut game, who);
    // Two stacks sting as the turn starts, and no one else's turn does.
    assert_eq!(hits(&game, &key(&game, who)), Value::whole(3));
    let stings = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| matches!(&e.kind, EntryKind::RuleRun { rule, .. } if rule == "poisoned.sting"))
        .count();
    assert_eq!(stings, 1);
}

/// Who is in an Encounter, and the order of turns (see The GM in docs/engine/gm.md).
const ENCOUNTER: (&str, &str) = ("mode  = \"always\"", "mode  = \"encounter\"");

/// A wolf in another room, who no fight in this one should pull in.
const WOLF: &str = r#"
entity "den" {
  type = place
}
entity "wolf" {
  type     = being
  location = den
  SIDE     = "wolves"
}
action "call_the_wolf" {
  label = "Call the wolf"
  actor = being
  effect "join_encounter" {
    entity = entity.wolf
  }
}
action "flee" {
  label = "Flee"
  actor = being
  effect "leave_encounter" {
    entity = self
  }
}
action "start_with_rat" {
  label = "Start with the rat"
  actor = being
  effect "start_encounter" {
    with = [self, entity.rat]
  }
}
"#;

fn encounter(seed: u64) -> Game<MemoryStorage> {
    let mut text = GAME.replace(ENCOUNTER.0, ENCOUNTER.1);
    text.push_str(WOLF);
    world(&text, seed)
}

fn participants(game: &Game<MemoryStorage>) -> Vec<EntityId> {
    let turns = game.world().time.turns.as_ref().unwrap();
    turns.participants.iter().map(|(id, _)| *id).collect()
}

fn order(game: &Game<MemoryStorage>) -> Vec<EntityId> {
    let turns = game.world().time.turns.as_ref().unwrap();
    turns.slots.iter().map(|s| s.rolled_by).collect()
}

#[test]
fn an_encounter_takes_in_those_in_the_same_place_not_the_whole_world() {
    let mut game = encounter(1);
    let [ann, bob, rat, wolf] = ["ann", "bob", "rat", "wolf"].map(|k| id(&game, k));
    let (could, ticked) = game.could_take_part();
    assert_eq!(could, [ann, bob, rat, wolf]);
    assert_eq!(ticked, [ann, bob, rat]);
    accepted(game.set_encounter(true, None).unwrap());
    assert_eq!(participants(&game), [ann, bob, rat]);

    // Started by the rules, it is those where whoever started it is.
    let mut game = encounter(1);
    accepted(act(&mut game, ann, "start"));
    assert_eq!(participants(&game), [ann, bob, rat]);
}

/// A creature the game says does not join a fight unless the GM ticks it, as a
/// neutral on the map is not (see `joins` in Turns in docs/dsl/turns.md).
#[test]
fn an_encounter_ticks_by_default_only_those_the_game_says_join() {
    let text = GAME.replace(ENCOUNTER.0, ENCOUNTER.1).replace(
        "    event = take_turn\n",
        "    event = take_turn\n    joins = self.SIDE != \"vermin\"\n",
    );
    let mut game = world(&format!("{text}{WOLF}"), 1);
    let [ann, bob, rat, wolf] = ["ann", "bob", "rat", "wolf"].map(|k| id(&game, k));
    // The rat could, and is not ticked, though it is in the same place
    let (could, ticked) = game.could_take_part();
    assert_eq!(could, [ann, bob, rat, wolf]);
    assert_eq!(ticked, [ann, bob]);
    accepted(game.set_encounter(true, None).unwrap());
    assert_eq!(participants(&game), [ann, bob]);
    // The GM may still choose it
    let mut game = world(&format!("{text}{WOLF}"), 1);
    accepted(game.set_encounter(true, Some(vec![ann, rat])).unwrap());
    assert_eq!(participants(&game), [ann, rat]);
}

/// One who cannot act now (the turns' `acts`: down, dead, fled) is left
/// out of the ticks, as it was left out of the last fight, though it could
/// take part and the GM may tick it.
#[test]
fn an_encounter_does_not_tick_those_who_cannot_act() {
    let text = GAME.replace(ENCOUNTER.0, ENCOUNTER.1).replace(
        "    event = take_turn\n",
        "    event = take_turn\n    acts = !self.DOWN\n",
    );
    let text = text.replace(
        "  type     = being\n  location = room\n  SIDE     = \"vermin\"\n",
        "  type     = being\n  location = room\n  DOWN     = true\n  SIDE     = \"vermin\"\n",
    );
    let mut game = world(&format!("{text}{WOLF}"), 1);
    let [ann, bob, rat, wolf] = ["ann", "bob", "rat", "wolf"].map(|k| id(&game, k));
    let (could, ticked) = game.could_take_part();
    assert_eq!(could, [ann, bob, rat, wolf]);
    assert_eq!(ticked, [ann, bob]);
    // The GM may still tick it
    accepted(game.set_encounter(true, Some(vec![ann, rat])).unwrap());
    assert_eq!(participants(&game), [ann, rat]);
}

#[test]
fn the_gm_or_the_rules_say_who_takes_part() {
    let mut game = encounter(1);
    let [ann, rat, wolf, den] = ["ann", "rat", "wolf", "den"].map(|k| id(&game, k));
    accepted(game.set_encounter(true, Some(vec![wolf, ann])).unwrap());
    assert_eq!(participants(&game), [ann, wolf]);
    assert_eq!(order(&game).len(), 2);
    game.set_encounter(false, None).unwrap();

    let reason = rejected(game.set_encounter(true, Some(vec![den])).unwrap());
    assert!(
        reason.starts_with("Only a being can take part in turns"),
        "{reason}"
    );

    accepted(act(&mut game, ann, "start_with_rat"));
    assert_eq!(participants(&game), [ann, rat]);
}

#[test]
fn someone_joining_rolls_and_goes_in_by_their_total() {
    let mut game = encounter(1);
    let wolf = id(&game, "wolf");
    game.set_encounter(true, None).unwrap();
    let current = game.world().time.turns.as_ref().unwrap().current;
    let up = game.turn_of();
    accepted(game.join_encounter(wolf).unwrap());
    let turns = (*game.world().time.turns).clone().unwrap();
    assert!(turns.slots.windows(2).all(|w| w[0].total >= w[1].total));
    assert_eq!(turns.slots.len(), 4);
    assert!(participants(&game).contains(&wolf));
    // Whoever's turn it was, it still is.
    assert_eq!(game.turn_of(), up);
    let at = order(&game).iter().position(|id| *id == wolf).unwrap();
    assert_eq!(
        turns.current,
        if at <= current { current + 1 } else { current }
    );
    assert!(game.timeline().unwrap().iter().any(|e| matches!(
        e.kind,
        EntryKind::Turn { what: TurnEntry::Joined { who, slot } } if who == wolf && slot == at
    )));
    let again = rejected(game.join_encounter(wolf).unwrap());
    assert_eq!(again, "wolf is already taking part.");
}

#[test]
fn the_rules_bring_someone_in_and_let_them_go() {
    let mut game = encounter(1);
    let wolf = id(&game, "wolf");
    game.set_encounter(true, None).unwrap();
    let who = seat_in_turn(&game);
    accepted(act(&mut game, who, "call_the_wolf"));
    assert!(participants(&game).contains(&wolf));
    let who = seat_in_turn(&game);
    accepted(act(&mut game, who, "flee"));
    assert!(!participants(&game).contains(&who));
    assert!(!order(&game).contains(&who));
}

#[test]
fn leaving_on_your_turn_ends_it() {
    let mut game = encounter(1);
    game.set_encounter(true, None).unwrap();
    let who = seat_in_turn(&game);
    accepted(game.leave_encounter(who).unwrap());
    assert!(!game.turn_of().contains(&who));
    assert_eq!(order(&game).len(), 2);
    assert!(game.timeline().unwrap().iter().any(|e| matches!(
        e.kind,
        EntryKind::Turn { what: TurnEntry::Left { who: w } } if w == who
    )));
    // Nobody left, no Encounter.
    for id in participants(&game) {
        game.leave_encounter(id).unwrap();
    }
    assert!(game.world().time.turns.is_none());
}

#[test]
fn the_gm_moves_a_slot_and_whose_turn_it_is_stays() {
    let mut game = encounter(1);
    game.set_encounter(true, None).unwrap();
    let before = order(&game);
    let up = game.turn_of();
    accepted(game.move_slot(before[2], None).unwrap());
    assert_eq!(order(&game), [before[2], before[0], before[1]]);
    assert_eq!(game.turn_of(), up);
    accepted(game.move_slot(before[2], Some(before[1])).unwrap());
    assert_eq!(order(&game), before);
    assert_eq!(
        game.slot_before(before[0], before[2]),
        Some(Some(before[1]))
    );
    assert_eq!(game.slot_before(before[2], before[0]), Some(None));
    let wolf = id(&game, "wolf");
    let reason = rejected(game.move_slot(wolf, None).unwrap());
    assert_eq!(reason, "wolf has no slot in the order.");
}

#[test]
fn delaying_moves_your_slot_after_a_later_one_for_good() {
    let mut game = game_with(&[ENCOUNTER, MANUAL], 1);
    game.set_encounter(true, None).unwrap();
    let seats = [id(&game, "ann"), id(&game, "bob")];
    let mut guard = 0;
    // Wait for a seat's turn, in a slot with another after it.
    while !game.turn_of().iter().any(|id| seats.contains(id))
        || game.world().time.turns.as_ref().unwrap().current + 1 >= order(&game).len()
    {
        game.rules_take_turn().unwrap();
        let who = game.turn_of();
        if let Some(w) = who.first() {
            game.end_turn(Some(*w), Answerer::Gm).unwrap();
        }
        guard += 1;
        assert!(guard < 10);
    }
    let who = seat_in_turn(&game);
    let current = game.world().time.turns.as_ref().unwrap().current;
    let last = *order(&game).last().unwrap();
    let early = order(&game)[..current].to_vec();
    if let Some(gone) = early.first() {
        let reason = rejected(game.delay_turn(Some(who), Answerer::Player, *gone).unwrap());
        assert!(
            reason.ends_with("has no slot later in this round to go after."),
            "{reason}"
        );
    }
    accepted(game.delay_turn(Some(who), Answerer::Player, last).unwrap());
    assert_eq!(*order(&game).last().unwrap(), who);
    assert!(!game.turn_of().contains(&who));
    assert!(game.timeline().unwrap().iter().any(|e| matches!(
        e.kind,
        EntryKind::Turn { what: TurnEntry::Delayed { who: w } } if w == who
    )));
}

#[test]
fn a_used_turn_cannot_be_delayed() {
    let mut game = game_with(
        &[
            ENCOUNTER,
            (
                "    event = take_turn\n",
                "    event = take_turn\n    actions = 0\n",
            ),
        ],
        1,
    );
    game.set_encounter(true, None).unwrap();
    let mut guard = 0;
    while game.turn_of().is_empty() || game.turn_of() == [id(&game, "rat")] {
        game.rules_take_turn().unwrap();
        guard += 1;
        assert!(guard < 5);
    }
    let who = seat_in_turn(&game);
    act(&mut game, who, "poke");
    let last = *order(&game).last().unwrap();
    let reason = rejected(game.delay_turn(Some(who), Answerer::Player, last).unwrap());
    assert_eq!(
        reason,
        "This turn has already been used, so it cannot be delayed."
    );
}

#[test]
fn rolled_each_round_rolls_again_as_a_round_starts() {
    let each = (
        "    event = take_turn\n",
        "    event = take_turn\n    rolled = \"each_round\"\n",
    );
    let mut game = game_with(&[each], 3);
    started(&mut game);
    let rolls = |g: &Game<MemoryStorage>| {
        g.timeline()
            .unwrap()
            .iter()
            .filter(|e| matches!(e.kind, EntryKind::Roll { .. }))
            .count()
    };
    assert_eq!(rolls(&game), 3);
    for _ in 0..2 {
        let who = seat_in_turn(&game);
        act(&mut game, who, "poke");
    }
    assert_eq!(game.world().time.now, 1);
    assert_eq!(rolls(&game), 6, "everyone rolled again");
    let orders = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| {
            matches!(
                e.kind,
                EntryKind::Turn {
                    what: TurnEntry::Order { .. }
                }
            )
        })
        .count();
    assert_eq!(orders, 2);
}

#[test]
fn the_gm_gives_a_forgotten_action_back() {
    let mut game = plain(1);
    started(&mut game);
    let (first, waiting) = (seat_in_turn(&game), not_in_turn(&game));
    accepted(game.give_action(waiting).unwrap());
    let again = rejected(game.give_action(waiting).unwrap());
    assert!(again.ends_with("already has an action to take."), "{again}");
    // The player takes it, and it counts against nobody's turn.
    accepted(act(&mut game, waiting, "poke"));
    assert_eq!(game.turn_of(), [first], "it is still their turn");
    assert!(game.timeline().unwrap().iter().any(|e| matches!(
        e.kind,
        EntryKind::Turn { what: TurnEntry::Allowed { who } } if who == waiting
    )));
    // Used up.
    rejected(act(&mut game, waiting, "poke"));

    // One not taken can be taken back.
    accepted(game.give_action(waiting).unwrap());
    accepted(game.take_back_action(waiting).unwrap());
    rejected(act(&mut game, waiting, "poke"));
    let none = rejected(game.take_back_action(waiting).unwrap());
    assert!(
        none.ends_with("has no action given to take back."),
        "{none}"
    );
}

#[test]
fn the_gm_allows_an_action_refused_for_being_out_of_turn() {
    let mut game = plain(1);
    started(&mut game);
    let (first, waiting) = (seat_in_turn(&game), not_in_turn(&game));
    let key = game.world().entity(waiting).unwrap().key.clone().unwrap();
    rejected(act(&mut game, waiting, "poke"));
    let refused = game.refused_out_of_turn();
    assert_eq!(refused.len(), 1);
    accepted(game.allow(refused[0]).unwrap());
    assert_eq!(hits(&game, &key), Value::whole(1));
    assert_eq!(game.turn_of(), [first]);
    // Once only.
    assert!(game.refused_out_of_turn().is_empty());
    rejected(game.allow(refused[0]).unwrap());

    // An action refused for another reason is not offered.
    let not_offered = act(&mut game, waiting, "no_such_action");
    rejected(not_offered);
    assert!(game.refused_out_of_turn().is_empty());
}

#[test]
fn the_gm_refuses_an_action_asked_out_of_turn_and_it_goes_with_the_turn() {
    let mut game = plain(1);
    started(&mut game);
    let (first, waiting) = (seat_in_turn(&game), not_in_turn(&game));
    let key = game.world().entity(waiting).unwrap().key.clone().unwrap();
    rejected(act(&mut game, waiting, "poke"));
    let refused = game.refused_out_of_turn();
    assert_eq!(refused.len(), 1);
    accepted(game.refuse(refused[0]).unwrap());
    // Not offered again, not allowed, and nothing happened to the world.
    assert!(game.refused_out_of_turn().is_empty());
    rejected(game.allow(refused[0]).unwrap());
    rejected(game.refuse(refused[0]).unwrap());
    assert_eq!(hits(&game, &key), Value::whole(0));
    assert!(
        game.event_log()
            .iter()
            .any(|l| l.starts_with("The GM did not allow ") && l.contains("Poke")),
        "{:?}",
        game.event_log()
    );

    // One not answered goes when the turn it was asked in ends.
    rejected(act(&mut game, waiting, "poke"));
    assert_eq!(game.refused_out_of_turn().len(), 1);
    game.end_turn(Some(first), Answerer::Gm).unwrap();
    assert!(game.refused_out_of_turn().is_empty());
}

/// The GM is told of an action refused for being out of turn by its label,
/// and by its key spoken if the label cannot be worked out where it is read.
#[test]
fn an_action_refused_out_of_turn_is_named_in_words_not_by_its_key() {
    let mut game = game_with(
        &[(
            "  label = \"Poke\"\n",
            "  label = \"Poke${1 / (self.HITS - self.HITS)}\"\n",
        )],
        1,
    );
    started(&mut game);
    let waiting = not_in_turn(&game);
    rejected(act(&mut game, waiting, "poke"));
    let refused = game.refused_out_of_turn();
    assert_eq!(refused.len(), 1);
    let said = game.refused_words(refused[0]);
    assert!(said.starts_with("Poke, by "), "{said}");
}

/// Reactions for creatures nobody plays, at the end of another's turn (see
/// Reactions for creatures nobody plays in docs/engine/turns.md): the rat, which no seat plays, lurks after each seat's turn,
/// taken by the rules with no Prompt; a reaction with no `unplayed` is not
/// taken for it.
#[test]
fn the_rules_take_a_reaction_for_a_creature_nobody_plays_after_each_turn() {
    let lurking = r#"
reaction "lurk" {
  actor    = being
  on       = engine.turn_ended
  label    = "Lurk?"
  when     = trigger.target != self && self.SIDE == "vermin"
  unplayed = self.DOWN == false
  effect "change" {
    attribute = self.HITS
    by        = 100
  }
}
reaction "sulk" {
  actor = being
  on    = engine.turn_ended
  label = "Sulk?"
  when  = trigger.target != self && self.SIDE == "vermin"
  effect "change" {
    attribute = self.HITS
    by        = 1000
  }
}
scenario "t" {"#;
    let mut game = game_with(&[("scenario \"t\" {", lurking)], 1);
    started(&mut game);
    for _ in 0..2 {
        let who = seat_in_turn(&game);
        act(&mut game, who, "poke");
    }
    let taken: Vec<(String, Answerer)> = game
        .timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Reaction {
                reaction,
                yes: true,
                by,
                ..
            } => Some((reaction.clone(), *by)),
            _ => None,
        })
        .collect();
    assert_eq!(
        taken,
        [
            ("lurk".to_string(), Answerer::Rules),
            ("lurk".to_string(), Answerer::Rules)
        ]
    );
    let Value::Number(n) = hits(&game, "rat") else {
        panic!()
    };
    let n: i64 = n.to_string().parse().unwrap();
    assert_eq!(
        n / 100,
        2,
        "lurked after each seat's turn, and never sulked: {n}"
    );
}

#[test]
fn unplayed_is_a_condition() {
    let text = GAME.replace(
        "scenario \"t\" {",
        "reaction \"lurk\" {\n  actor    = being\n  on       = engine.turn_ended\n  label    = \"Lurk?\"\n  unplayed = 3\n}\nscenario \"t\" {",
    );
    let errors = charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true)
        .err()
        .map(|f| f.render())
        .unwrap_or_default();
    assert!(errors.contains("`unplayed`"), "{errors}");
}

/// Turns handed on, as popcorn Initiative: whoever ends their turn chooses
/// who goes next, of those yet to act this round (see Turns handed on in
/// MVP36.md).
#[test]
fn a_turn_is_handed_on_to_one_yet_to_act() {
    let handed = (
        "    event = take_turn\n",
        "    event = take_turn\n    order = \"handed_on\"\n",
    );
    let mut game = game_with(&[handed, MANUAL], 1);
    started(&mut game);
    let slots: Vec<EntityId> = game
        .world()
        .time
        .turns
        .as_ref()
        .unwrap()
        .slots
        .iter()
        .map(|s| s.rolled_by)
        .collect();
    assert_eq!(slots.len(), 3);
    // The first hands it to the last, who goes next
    accepted(game.hand_on_turn(None, Answerer::Gm, slots[2]).unwrap());
    assert_eq!(game.turn_of(), [slots[2]]);
    assert!(game.summary().turns.unwrap().handed_on);
    // Not to one who has acted this round
    let back = rejected(game.hand_on_turn(None, Answerer::Gm, slots[0]).unwrap());
    assert!(back.contains("no turn left in this round"), "{back}");

    // A game whose turns go in their order is not handed on
    let mut game = game_with(&[MANUAL], 1);
    started(&mut game);
    let other = game.world().time.turns.as_ref().unwrap().slots[2].rolled_by;
    let refused = rejected(game.hand_on_turn(None, Answerer::Gm, other).unwrap());
    assert!(refused.contains("not handed on"), "{refused}");
}

/// The GM brings someone's slot up now, as a hidden character opening a
/// fight: it takes the place of whoever was up, who comes straight after,
/// and the turn is theirs.
#[test]
fn the_gm_brings_a_slot_up_now() {
    let mut game = encounter(1);
    game.set_encounter(true, None).unwrap();
    let before = order(&game);
    let up = before[0];
    accepted(game.turn_now(before[2]).unwrap());
    assert_eq!(order(&game), [before[2], before[0], before[1]]);
    let turns = (*game.world().time.turns).clone().unwrap();
    assert_eq!(turns.slots[turns.current].rolled_by, before[2]);
    assert_eq!(turns.slots[turns.current + 1].rolled_by, up);
    let wolf = id(&game, "wolf");
    let reason = rejected(game.turn_now(wolf).unwrap());
    assert_eq!(reason, "wolf has no slot in the order.");
}

/// A player acting out of turn is told the GM is asked to allow it, as the
/// GM is (see Accommodating players in docs/engine/gm.md).
#[test]
fn acting_out_of_turn_tells_the_player_the_gm_is_asked() {
    let mut game = game_with(&[MANUAL], 1);
    started(&mut game);
    let waiting = not_in_turn(&game);
    let Outcome::Rejected { reason } = act(&mut game, waiting, "poke") else {
        panic!("refused")
    };
    assert!(reason.ends_with("The GM is asked to allow it."), "{reason}");
}

/// What a player is offered out of turn is what the engine accepts: with an
/// automatic GM, who cannot allow it, every action is listed unavailable, with
/// whose turn it is; with one who answers by hand, each is live, with the note
/// that the GM is asked; and in their own turn, nothing is changed.
#[test]
fn the_list_out_of_turn_agrees_with_what_is_accepted() {
    for (manual, replace) in [(false, &[][..]), (true, &[MANUAL][..])] {
        let mut game = game_with(replace, 1);
        started(&mut game);
        let waiting = not_in_turn(&game);
        let mine = seat_in_turn(&game);
        let mut listed = game.seat_actions(waiting);
        assert!(!listed.is_empty());
        game.mark_out_of_turn(&mut listed, waiting);
        let poke = listed.iter().find(|o| o.action == "poke").unwrap();
        if manual {
            assert_eq!(poke.unavailable, None);
            assert_eq!(
                poke.note.as_deref(),
                Some("Not your turn: the GM is asked to allow it")
            );
        } else {
            let why = poke.unavailable.as_deref().unwrap();
            assert!(why.starts_with("It is not your turn. It is "), "{why}");
            assert!(listed.iter().all(|o| o.unavailable.is_some()));
        }
        // What the list said is what happens
        assert!(matches!(
            act(&mut game, waiting, "poke"),
            Outcome::Rejected { .. }
        ));
        // Their own turn: as it was
        let mut own = game.seat_actions(mine);
        game.mark_out_of_turn(&mut own, mine);
        let poke = own.iter().find(|o| o.action == "poke").unwrap();
        assert_eq!((&poke.unavailable, &poke.note), (&None, &None));
    }
}

/// Time runs while exploring: with a manual GM, an action outside an
/// Encounter asks for its time and waits; with time running it passes as
/// it is asked, as for an automatic GM, and the GM still answers in a fight.
#[test]
fn time_runs_while_exploring_and_waits_in_a_fight() {
    let take_one = |game: &mut Game<MemoryStorage>| {
        let ann = id(game, "ann");
        accepted(act(game, ann, "poke"));
    };
    let mut text = GAME
        .replace(ENCOUNTER.0, ENCOUNTER.1)
        .replace(MANUAL.0, MANUAL.1);
    text.push_str(WOLF);
    let mut game = world(&text, 1);
    take_one(&mut game);
    assert!(game.time_request().is_some(), "a manual GM is asked");
    accepted(game.approve_time().unwrap());

    accepted(
        game.edit(
            charming_rpg_engine::world::Edit::TimeRuns { on: true },
            None,
        )
        .unwrap(),
    );
    assert!(game.summary().time_runs);
    let now = game.world().time.now;
    take_one(&mut game);
    assert!(game.time_request().is_none());
    assert!(game.world().time.now > now);

    // In a fight, the end of a round waits for the GM, as ever
    accepted(game.set_encounter(true, None).unwrap());
    for _ in 0..8 {
        if game.time_request().is_some() {
            break;
        }
        game.end_turn(None, Answerer::Gm).unwrap();
    }
    assert!(game.time_request().is_some());
}

/// A round asked for as it ends is asked for by those whose turns it was,
/// as the viewer may see them, and a player whose character took one is told
/// it is theirs (see Time in docs/engine/time.md).
#[test]
fn a_rounds_request_names_those_whose_turns_made_it() {
    let mut text = GAME
        .replace(ENCOUNTER.0, ENCOUNTER.1)
        .replace(MANUAL.0, MANUAL.1);
    text.push_str(WOLF);
    let mut game = world(&text, 1);
    accepted(game.set_encounter(true, None).unwrap());
    for _ in 0..8 {
        if game.time_request().is_some() {
            break;
        }
        // Ann ends her own turn; the GM ends the wolf's
        let ann = id(&game, "ann");
        if !matches!(
            game.end_turn(Some(ann), Answerer::Player).unwrap(),
            Outcome::Accepted { .. }
        ) {
            game.end_turn(None, Answerer::Gm).unwrap();
        }
    }
    let request = game.summary().time_request.unwrap();
    assert!(request.asked_by.contains(&"ann".to_string()), "{request:?}");
    let gm = game
        .summary_as(charming_rpg_engine::Viewer::gm(None))
        .time_request
        .unwrap();
    assert!(
        gm.asked_by.contains(&"ann".to_string()) && !gm.yours,
        "{gm:?}"
    );
    let ann = id(&game, "ann");
    let hers = game
        .summary_as(charming_rpg_engine::Viewer::player(Some(ann)))
        .time_request
        .unwrap();
    assert!(hers.yours, "{hers:?}");
}

/// What is left of a turn: each budget which fills again as a turn starts,
/// a number not hidden, as it is now and the most it fills to. A player is
/// told their own, and the GM whoever's turn it is (see Turns for players
/// in docs/page/playing.md).
#[test]
fn what_is_left_of_a_turn_is_each_budget_refilled_as_it_starts() {
    let budgets = r#"  attribute "MOVES" {
    type    = number
    default = 2
    label   = "Moves"
    refill {
      on = engine.turn_started
    }
  }
  attribute "STEPS" {
    type    = number
    default = 0
    label   = "Steps"
    refill {
      on = engine.turn_started
      to = 5
    }
  }
  attribute "SECRET" {
    type    = number
    default = 1
    hidden  = true
    refill {
      on = engine.turn_started
    }
  }
  attribute "TRIED" {
    type    = bool
    default = false
    label   = "Tried"
    refill {
      on = engine.turn_started
    }
  }
  attribute "ROUNDLY" {
    type    = number
    default = 1
    label   = "Each round"
    refill {
      on = round_passes
    }
  }
  attribute "DOWN" {"#;
    let spend = r#"action "spend" {
  label = "Spend"
  actor = being
  free  = true
  effect "change" {
    attribute = self.MOVES
    by        = -1
  }
}
action "wink" {"#;
    let mut game = game_with(
        &[
            ("  attribute \"DOWN\" {", budgets),
            ("action \"wink\" {", spend),
        ],
        1,
    );
    started(&mut game);
    let now = seat_in_turn(&game);
    let other = not_in_turn(&game);
    act(&mut game, now, "spend");
    let budget = |label: &str, left: i64, most: i64| charming_rpg_engine::TurnBudget {
        attribute: label.to_uppercase(),
        label: label.into(),
        left: charming_rpg_dsl::decimal::Decimal::from_int(left).unwrap(),
        most: charming_rpg_dsl::decimal::Decimal::from_int(most),
    };
    let left_of = |summary: charming_rpg_engine::Summary| summary.turns.unwrap().left;
    // Their own, whose turn it is: one move spent, the steps filled as it started
    let mine = left_of(game.summary_for(Some(now)));
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].entity, now);
    assert_eq!(
        mine[0].budgets,
        vec![budget("Moves", 1, 2), budget("Steps", 5, 5)]
    );
    // Another player is told their own, not yet filled by a turn of theirs
    let theirs = left_of(game.summary_for(Some(other)));
    assert_eq!(theirs.len(), 1);
    assert_eq!(theirs[0].entity, other);
    assert_eq!(
        theirs[0].budgets,
        vec![budget("Moves", 2, 2), budget("Steps", 0, 5)]
    );
    // The GM, whoever's turn it is
    let gm = left_of(game.summary_as(charming_rpg_engine::Viewer::gm(None)));
    assert_eq!(gm.len(), 1);
    assert_eq!(gm[0].entity, now);
}

/// A request for the round which ended with a fight does not outlast it: it
/// is answered as held by the engine, on the Timeline (see Turns and
/// Encounters in docs/engine/turns.md).
#[test]
fn the_request_for_a_round_goes_when_the_encounter_ends() {
    let mut game = game_with(&[MANUAL], 1);
    let ann = id(&game, "ann");
    act(&mut game, ann, "no_such_action");
    let mut guard = 0;
    while game.time_request().is_none() {
        let who = seat_in_turn(&game);
        act(&mut game, who, "poke");
        guard += 1;
        assert!(guard < 12, "the round never ended");
    }
    assert!(game.time_request().unwrap().round);
    accepted(game.set_encounter(false, None).unwrap());
    assert!(game.world().time.turns.is_none());
    assert!(game.time_request().is_none(), "the fight's request stays");
    let timeline = game.timeline().unwrap();
    let answer = timeline
        .iter()
        .rev()
        .find(|e| matches!(e.kind, EntryKind::TimeAnswered { .. }))
        .unwrap();
    assert_eq!(answer.actor, "engine");
    assert!(matches!(
        answer.kind,
        EntryKind::TimeAnswered {
            answer: charming_rpg_engine::timeline::TimeAnswer::Held,
            amount: 1
        }
    ));
}

/// A name ending in `s` has the apostrophe alone, as the Log says whose turn
/// it is: "Temple guards' turn.", not "Temple guards's turn."
#[test]
fn the_log_says_whose_turn_with_a_plural_name_taking_the_apostrophe_alone() {
    let mut game = game_with(
        &[(
            "entity \"rat\" {\n",
            "entity \"rat\" {\n  name     = \"Temple guards\"\n",
        )],
        1,
    );
    started(&mut game);
    let rat = id(&game, "rat");
    for _ in 0..6 {
        if game.turn_of() == [rat] {
            break;
        }
        game.end_turn(None, Answerer::Gm).unwrap();
    }
    let log = game.event_log();
    assert!(log.iter().any(|l| l == "Temple guards' turn."), "{log:?}");
    assert!(!log.iter().any(|l| l.contains("guards's")), "{log:?}");
}

/// Turns ordered by the roll's outcome, as a save under a score is, not by
/// its total (see What orders the slots in docs/engine/turns.md): those who
/// pass go before those who fail, and the totals order each.
fn ranked(seed: u64, says: bool) -> Game<MemoryStorage> {
    ranked_from(GAME, seed, says)
}

fn ranked_from(text: &str, seed: u64, says: bool) -> Game<MemoryStorage> {
    let roll = "    roll \"initiative\" {\n      dice = \"1d20\"\n    }\n";
    let by_save = format!(
        "    roll \"initiative\" {{\n      dice     = \"1d20\"\n      succeeds = this.total <= self.DEX\n    }}\n    rank     = [this.succeeded, this.total]\n{}",
        if says {
            "    rank_says = \"${this.succeeded ? \"passed\" : \"failed\"} the save, ${self.SIDE}\"\n"
        } else {
            ""
        }
    );
    let text = text
        .replace(roll, &by_save)
        .replace(
            "entity_type \"being\" {\n",
            "entity_type \"being\" {\n  attribute \"DEX\" {\n    type    = number\n    default = 10\n  }\n",
        );
    world(&text, seed)
}

fn passed(game: &Game<MemoryStorage>) -> Vec<bool> {
    let turns = (*game.world().time.turns).clone().unwrap();
    turns
        .slots
        .iter()
        .map(|s| s.rank[0] == charming_rpg_dsl::decimal::Decimal::from_int(1).unwrap())
        .collect()
}

#[test]
fn turns_ordered_by_a_rank_put_those_who_passed_first_whatever_they_rolled() {
    let mut differs = false;
    for seed in 0..60 {
        let mut game = ranked(seed, true);
        started(&mut game);
        let turns = (*game.world().time.turns).clone().unwrap();
        // Highest rank first, as the Timeline says
        assert!(turns.slots.windows(2).all(|w| w[0].key() >= w[1].key()));
        let flags = passed(&game);
        assert!(flags.windows(2).all(|w| w[0] >= w[1]), "{flags:?}");
        // Whether a total alone would have put someone else first
        differs |= turns.slots.windows(2).any(|w| w[0].total < w[1].total);
        // Why each is there, on the slot and the Timeline
        for slot in &turns.slots {
            let says = slot.ranked.clone().unwrap();
            assert!(says.contains("the save"), "{says}");
            assert!(game.timeline().unwrap().iter().any(|e| matches!(
                &e.kind,
                EntryKind::Turn { what: TurnEntry::Ranked { who, rank, says: Some(s) } }
                    if *who == slot.rolled_by && *rank == slot.rank && *s == says
            )));
        }
    }
    assert!(
        differs,
        "no seed had a failure with a higher total than a pass"
    );
}

#[test]
fn the_event_log_says_why_each_is_where_they_are() {
    let mut text = GAME.replace(ENCOUNTER.0, ENCOUNTER.1);
    text.push_str(WOLF);
    let mut game = ranked_from(&text, 3, true);
    game.set_encounter(true, None).unwrap();
    let log = game.event_log().join("\n");
    assert!(log.contains("Initiative: "), "{log}");
    assert!(
        log.contains("the save, heroes") && log.contains("the save, vermin"),
        "{log}"
    );
}

#[test]
fn someone_joining_goes_in_by_rank_and_with_no_reason_none_is_said() {
    let mut differs = false;
    for seed in 0..40 {
        // In an encounter, with the wolf to join
        let mut text = GAME.replace(ENCOUNTER.0, ENCOUNTER.1);
        text.push_str(WOLF);
        let mut game = ranked_from(&text, seed, false);
        game.set_encounter(true, None).unwrap();
        let wolf = id(&game, "wolf");
        accepted(game.join_encounter(wolf).unwrap());
        let turns = (*game.world().time.turns).clone().unwrap();
        assert_eq!(turns.slots.len(), 4);
        assert!(turns.slots.iter().all(|s| s.ranked.is_none()));
        assert!(turns.slots.windows(2).all(|w| w[0].key() >= w[1].key()));
        differs |= turns.slots.windows(2).any(|w| w[0].total < w[1].total);
    }
    assert!(differs);
}

#[test]
fn a_rank_which_is_not_numbers_halts_and_says_so() {
    let mut game = game_with(
        &[(
            "    roll \"initiative\" {\n      dice = \"1d20\"\n    }\n",
            "    roll \"initiative\" {\n      dice = \"1d20\"\n    }\n    rank = [\"first\"]\n",
        )],
        1,
    );
    let ann = id(&game, "ann");
    let outcome = act(&mut game, ann, "no_such_action");
    let Outcome::Halted { reason } = outcome else {
        panic!("{outcome:?}");
    };
    assert!(
        reason.contains("`rank` must be a list of numbers"),
        "{reason}"
    );
}

/// A turns' roll with a `when` is made by those it holds for alone: the rat
/// does not roll, has no roll on the Timeline or in the Log, and is placed by
/// its rank, between those who passed and those who failed (see What orders
/// the slots in docs/engine/turns.md).
fn rolled_by_some(seed: u64) -> Game<MemoryStorage> {
    let roll = "    roll \"initiative\" {\n      dice = \"1d20\"\n    }\n";
    let some = "    roll \"initiative\" {\n      dice     = \"1d20\"\n      when     = self.SIDE != \"vermin\"\n      succeeds = this.total <= self.DEX\n    }\n    rank     = [self.SIDE == \"vermin\" ? 1 : (this.succeeded ? 2 : 0), this.total]\n    rank_says = self.SIDE == \"vermin\" ? \"a foe, which does not roll\" : \"rolled ${this.total}\"\n";
    let text = GAME
        .replace(ENCOUNTER.0, ENCOUNTER.1)
        .replace(roll, some)
        .replace(
            "entity_type \"being\" {\n",
            "entity_type \"being\" {\n  attribute \"DEX\" {\n    type    = number\n    default = 10\n  }\n",
        );
    world(&text, seed)
}

#[test]
fn one_the_roll_leaves_out_has_no_roll_and_keeps_its_place() {
    for seed in 0..30 {
        let mut game = rolled_by_some(seed);
        let rat = id(&game, "rat");
        game.set_encounter(true, None).unwrap();
        let turns = (*game.world().time.turns).clone().unwrap();
        assert_eq!(turns.slots.len(), 3, "seed {seed}");
        // Two rolls, neither the rat's
        let rolls: Vec<_> = game
            .timeline()
            .unwrap()
            .iter()
            .filter_map(|e| match &e.kind {
                EntryKind::Roll { name, .. } if name == "initiative" => Some(e.actor.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(rolls.len(), 2, "seed {seed}: {rolls:?}");
        // Between the two who passed and the two who failed, and said so
        let slot = turns.slots.iter().find(|s| s.rolled_by == rat).unwrap();
        assert!(!slot.rolled);
        assert_eq!(slot.ranked.as_deref(), Some("a foe, which does not roll"));
        assert!(turns.slots.windows(2).all(|w| w[0].key() >= w[1].key()));
        let at = turns.slots.iter().position(|s| s.rolled_by == rat).unwrap();
        assert!(turns.slots[..at].iter().all(|s| s.rank[0] == dec(2)));
        assert!(turns.slots[at + 1..].iter().all(|s| s.rank[0] == dec(0)));
        // The Log gives the rat no number
        let log = game.event_log().join("\n");
        assert!(log.contains("Initiative: "), "{log}");
        assert!(
            log.contains("Rat (a foe, which does not roll)")
                || log.contains("rat (a foe, which does not roll)"),
            "{log}"
        );
    }
}

#[test]
fn one_the_roll_leaves_out_who_joins_rolls_nothing_either() {
    let mut text = GAME.replace(ENCOUNTER.0, ENCOUNTER.1);
    text.push_str(WOLF);
    let roll = "    roll \"initiative\" {\n      dice = \"1d20\"\n    }\n";
    let some = "    roll \"initiative\" {\n      dice = \"1d20\"\n      when = self.SIDE != \"wolves\"\n    }\n    rank = [self.SIDE == \"wolves\" ? 0 : 1, this.total]\n";
    let mut game = world(&text.replace(roll, some), 4);
    game.set_encounter(true, None).unwrap();
    let before = game.timeline().unwrap().len();
    let wolf = id(&game, "wolf");
    accepted(game.join_encounter(wolf).unwrap());
    let turns = (*game.world().time.turns).clone().unwrap();
    let slot = turns.slots.iter().find(|s| s.rolled_by == wolf).unwrap();
    assert!(!slot.rolled);
    assert_eq!(turns.slots.last().unwrap().rolled_by, wolf);
    let rolled = game.timeline().unwrap()[before..]
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::Roll { .. }))
        .count();
    assert_eq!(rolled, 0);
}

fn dec(n: i64) -> charming_rpg_dsl::decimal::Decimal {
    charming_rpg_dsl::decimal::Decimal::from_int(n).unwrap()
}
