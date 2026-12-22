//! The "Morning Bonk" walkthrough from Worlds in docs/engine/worlds.md, played through the API.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see Worlds in docs/engine/worlds.md, Engine Behaviour)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::Value;
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{content, id, seeded};

fn new_game() -> Game<MemoryStorage> {
    let defs =
        charming_rpg_dsl::load_game(&content("systems/uugh"), &content("scenarios/morning_bonk"))
            .unwrap_or_else(|f| panic!("{}", f.render()));
    // Seed 0: the first throw rolls 36, which hits (see rng.rs).
    Game::create_seeded(defs, MemoryStorage::default(), Box::new(FixedClock(0)), 0).unwrap()
}

fn number(game: &Game<MemoryStorage>, key: &str, attr: &str) -> i64 {
    match game.attribute(id(game, key), attr).unwrap() {
        Value::Number(n) => n.to_int().unwrap(),
        other => panic!("{key}.{attr} is {other:?}"),
    }
}

fn location(game: &Game<MemoryStorage>, key: &str) -> (String, Option<String>) {
    let l = game
        .world()
        .entity(id(game, key))
        .unwrap()
        .location
        .clone()
        .unwrap();
    (game.name(l.parent()), l.holder().map(String::from))
}

/// Takes the action with this label, which must be available.
fn take(game: &mut Game<MemoryStorage>, label: &str) {
    let options = game.actions();
    // A label may end with a chance, e.g. "Throw Stone at Rabbit (40%)".
    let Some(option) = options
        .iter()
        .find(|o| o.label == label || o.label.starts_with(&format!("{label} (")))
    else {
        let labels: Vec<_> = options.iter().map(|o| o.label.clone()).collect();
        panic!("no action {label:?}; actions are {labels:?}");
    };
    assert!(option.unavailable.is_none(), "{label} is unavailable");
    let outcome = game
        .submit(&option.action.clone(), &option.inputs.clone())
        .unwrap();
    assert!(
        matches!(outcome, Outcome::Accepted { .. }),
        "{label}: {outcome:?}"
    );
}

fn labels(game: &Game<MemoryStorage>) -> Vec<String> {
    game.actions()
        .iter()
        .map(|o| match &o.unavailable {
            Some(reason) => format!("{} (unavailable: {reason})", o.label),
            None => o.label.clone(),
        })
        .collect()
}

#[test]
fn morning_bonk_walkthrough() {
    let mut game = new_game();
    assert_eq!(labels(&game), ["Wake up"]);

    // 1. Wake up in the Cave.
    take(&mut game, "Wake up");
    assert_eq!(location(&game, "uugh"), ("Cave".into(), None));
    assert_eq!(
        labels(&game),
        [
            "Go to Outside",
            "Pick up Tree branch",
            "Pick up Shiny shell",
            "Wait"
        ]
    );

    // 2. Pick up the Tree branch: Hit Bonk 3 -> 5.
    assert_eq!(number(&game, "uugh", "HIT_BONK"), 3);
    take(&mut game, "Pick up Tree branch");
    assert_eq!(
        location(&game, "branch"),
        ("Uugh".into(), Some("hand".into()))
    );
    assert_eq!(number(&game, "uugh", "HIT_BONK"), 5);

    // 3. Go Outside; the Rabbit is too far to hit.
    take(&mut game, "Go to Outside");
    assert_eq!(
        labels(&game),
        [
            "Go to Cave",
            "Pick up Stone",
            "Drop Tree branch",
            "Hit Rabbit (50%) (unavailable: Rabbit too far to hit)",
            "Throw Tree branch at Rabbit (30%) (unavailable: Tree branch not good for throw)",
            "Sneak up on Rabbit (30%)",
            "Wait",
        ]
    );

    // 4. Pick up the Stone: the hand is full, so it goes to the inventory;
    // holding it puts the branch there instead.
    take(&mut game, "Pick up Stone");
    assert_eq!(
        location(&game, "stone"),
        ("Uugh".into(), Some("inventory".into()))
    );
    take(&mut game, "Hold Stone");
    assert_eq!(
        location(&game, "branch"),
        ("Uugh".into(), Some("inventory".into()))
    );
    assert_eq!(
        location(&game, "stone"),
        ("Uugh".into(), Some("hand".into()))
    );
    assert_eq!(number(&game, "uugh", "HIT_BONK"), 3);
    assert_eq!(number(&game, "uugh", "THROW_BONK"), 3);

    // 5. Throw the Stone: from far away it bonks half as hard, rounded up
    // (3 / 2 = 1.5, so 2), LIF 2 -> 0; the Rabbit is Bonked, and the Stone
    // lands Outside.
    take(&mut game, "Throw Stone at Rabbit");
    assert_eq!(number(&game, "rabbit", "LIF"), 0);
    assert_eq!(
        game.attribute(id(&game, "rabbit"), "BONKED").unwrap(),
        Value::Bool(true)
    );
    assert_eq!(location(&game, "stone"), ("Outside".into(), None));
    assert_eq!(
        game.attribute(id(&game, "rabbit"), "description").unwrap(),
        Value::String("Small. Fluffy. Not move.".into())
    );

    // 6. The scenario ends.
    assert_eq!(game.ended().as_deref(), Some("Uugh eat tonight!"));
    assert!(game.actions().is_empty());
    // The hit also improves the Throw skill (see The Skill Rule in content/systems/uugh/GAME.md).
    assert_eq!(
        game.attribute(id(&game, "uugh"), "THROW").unwrap(),
        Value::Number(charming_rpg_dsl::decimal::Decimal::parse("40.1").unwrap())
    );
    let log = game.event_log();
    assert_eq!(
        &log[log.len() - 5..],
        [
            "Uugh throw Stone at Rabbit: rolled 36, needed 40 or less (Throw 40, Stone 10, distance -10). Bonk!",
            // The skill check, with its improvement, comes before the bonk.
            "Uugh's throw went from 40 to 40.1.",
            "Rabbit's life went from 2 to 0.",
            "Rabbit is Bonked!",
            "Uugh eat tonight!"
        ]
    );
}

#[test]
fn timeline_records_rejections_rules_values_and_causes() {
    let mut game = new_game();
    take(&mut game, "Wake up");
    take(&mut game, "Pick up Tree branch");
    take(&mut game, "Go to Outside");

    // A rejected action, with its reason.
    let hit = game
        .actions()
        .into_iter()
        .find(|o| o.action == "hit")
        .unwrap();
    let outcome = game.submit("hit", &hit.inputs).unwrap();
    assert_eq!(
        outcome,
        Outcome::Rejected {
            reason: "Rabbit too far to hit".into()
        }
    );
    let timeline = game.timeline().unwrap();
    let rejected = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::RejectedAction { .. }))
        .unwrap();
    let EntryKind::RejectedAction { reason, .. } = &rejected.kind else {
        unreachable!()
    };
    assert_eq!(game.render(reason), "Rabbit too far to hit");

    take(&mut game, "Pick up Stone");
    take(&mut game, "Hold Stone");
    take(&mut game, "Throw Stone at Rabbit");
    let timeline = game.timeline().unwrap();
    let rabbit = id(&game, "rabbit");

    // The before and after values of the Rabbit's LIF.
    let lif = timeline
        .iter()
        .find(|e| matches!(&e.kind, EntryKind::AttributeChanged { attribute, .. } if attribute == "LIF"))
        .unwrap();
    assert_eq!(lif.target, Some(rabbit));
    let EntryKind::AttributeChanged { before, after, .. } = &lif.kind else {
        unreachable!()
    };
    assert_eq!((before, after), (&Value::whole(2), &Value::whole(0)));

    // The rule execution, and the cause chain from "Rabbit is Bonked" back
    // to the Throw action.
    assert!(
        timeline
            .iter()
            .any(|e| matches!(&e.kind, EntryKind::RuleRun { rule, .. } if rule == "become_bonked"))
    );
    let bonked = timeline
        .iter()
        .find(|e| matches!(&e.kind, EntryKind::Event { event, .. } if event == "bonked"))
        .unwrap();
    let mut chain = Vec::new();
    let mut current = Some(bonked);
    while let Some(e) = current {
        chain.push(e.kind.name());
        current = e.cause.and_then(|c| timeline.iter().find(|x| x.id == c));
    }
    // The changes come from procedures, so each call is in the chain.
    assert_eq!(
        chain,
        [
            "event",
            "call",
            "rule",
            "became true",
            "attribute changed",
            "call",
            "action"
        ]
    );
    let call = timeline
        .iter()
        .find(|e| e.id == lif.cause.unwrap())
        .unwrap();
    assert!(matches!(&call.kind, EntryKind::Call { procedure, .. } if procedure == "bonk"));
    let action = timeline.iter().find(|e| Some(e.id) == call.cause).unwrap();
    assert!(matches!(&action.kind, EntryKind::Action { action, .. } if action == "throw"));
}

#[test]
fn unknown_and_ended_actions_are_rejected() {
    let mut game = new_game();
    let outcome = game.submit("throw", &BTreeMap::new()).unwrap();
    assert_eq!(
        outcome,
        Outcome::Rejected {
            reason: "That action is not available.".into()
        }
    );
}

#[test]
fn restart_resets_the_world_and_keeps_the_timeline() {
    let mut game = new_game();
    take(&mut game, "Wake up");
    take(&mut game, "Pick up Tree branch");
    let entries = game.timeline().unwrap().len();
    game.restart().unwrap();
    assert_eq!(game.world().tick, 0);
    assert_eq!(location(&game, "branch"), ("Cave".into(), None));
    assert_eq!(labels(&game), ["Wake up"]);
    // The restart, and its seed.
    assert_eq!(game.timeline().unwrap().len(), entries + 2);
}

#[test]
fn resuming_continues_where_the_game_stopped() {
    let mut game = new_game();
    take(&mut game, "Wake up");
    take(&mut game, "Pick up Tree branch");
    let storage = game.storage().clone();
    let mut resumed = Game::resume(storage, Box::new(FixedClock(0))).unwrap();
    assert_eq!(
        location(&resumed, "branch"),
        ("Uugh".into(), Some("hand".into()))
    );
    take(&mut resumed, "Go to Outside");
    take(&mut resumed, "Pick up Stone");
    take(&mut resumed, "Hold Stone");
    take(&mut resumed, "Throw Stone at Rabbit");
    assert_eq!(resumed.ended().as_deref(), Some("Uugh eat tonight!"));
}

/// Whether `entry` was caused, directly or through others, by `ancestor`.
fn caused_by(timeline: &[charming_rpg_engine::timeline::Entry], entry: u64, ancestor: u64) -> bool {
    let mut current = timeline.iter().find(|e| e.id == entry);
    while let Some(e) = current {
        if e.cause == Some(ancestor) {
            return true;
        }
        current = e.cause.and_then(|c| timeline.iter().find(|x| x.id == c));
    }
    false
}

#[test]
fn a_throw_can_be_explained_from_the_timeline_alone() {
    let mut game = new_game();
    for label in [
        "Wake up",
        "Pick up Tree branch",
        "Go to Outside",
        "Pick up Stone",
        "Hold Stone",
        "Throw Stone at Rabbit",
    ] {
        take(&mut game, label);
    }
    let timeline = game.timeline().unwrap();
    let throw = timeline
        .iter()
        .find(|e| matches!(&e.kind, EntryKind::Action { action, .. } if action == "throw"))
        .unwrap()
        .id;
    let caused: Vec<_> = timeline
        .iter()
        .filter(|e| caused_by(&timeline, e.id, throw))
        .collect();

    // Each call, with its arguments and what they were worked out from.
    let call = |procedure: &str| {
        caused
            .iter()
            .find_map(|e| match &e.kind {
                EntryKind::Call {
                    procedure: p, args, ..
                } if p == procedure => Some((e.id, args.clone())),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no call to {procedure}"))
    };
    let (skill_check, args) = call("skill_check");
    assert_eq!(
        &args[..2],
        [
            "skill = THROW of Uugh = 40",
            "modifier = 0 from item_mod = 10, difficulty = -10"
        ]
    );
    let (check, args) = call("check");
    assert_eq!(
        args[0],
        "chance = 40 from param.skill = 40, param.modifier = 0"
    );
    assert!(caused_by(&timeline, check, skill_check));

    // The roll, made inside `check`, with its tags from `skill_check`.
    let roll = caused
        .iter()
        .find_map(|e| match &e.kind {
            EntryKind::Roll {
                record,
                rng_before,
                rng_after,
                outcome_reads,
                ..
            } if e.cause == Some(check) => Some((record, rng_before, rng_after, outcome_reads)),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        (roll.0.notation.as_str(), roll.0.total.to_string()),
        ("1d100", "36".into())
    );
    assert_eq!(roll.0.tags, ["skill", "throw"]);
    assert_ne!(
        roll.1, roll.2,
        "the generator's state before and after is recorded"
    );
    assert_eq!(roll.0.succeeded, Some(true));
    // What the grades read: success, and special (see Outcomes in docs/dsl/rolls.md)
    assert_eq!(
        *roll.3,
        [
            "this.total = 36",
            "chance = 40",
            "this.natural = 36",
            "param.skill = 40"
        ]
    );
    let grade = roll.0.grade.as_ref().unwrap();
    assert_eq!(
        (grade.outcome.as_str(), grade.grade.as_str()),
        ("skill", "success")
    );
    assert_eq!(roll.0.extras.get("improves"), Some(&Value::Bool(true)));

    let values: Vec<(String, Vec<String>)> = caused
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Value { name, reads, .. } => Some((name.clone(), reads.clone())),
            _ => None,
        })
        .collect();
    let reads = |name: &str| {
        values
            .iter()
            .find(|v| v.0 == name)
            .map(|v| v.1.clone())
            .unwrap_or_else(|| panic!("no value {name}: {values:?}"))
    };
    assert_eq!(reads("item_mod"), ["THROW_MOD of Stone = 10"]);
    assert_eq!(reads("difficulty"), ["DISTANCE of Rabbit = \"far\""]);
    assert_eq!(
        reads("bonk"),
        ["DISTANCE of Rabbit = \"far\"", "THROW_BONK of Uugh = 3"]
    );
    assert_eq!(reads("chance"), ["param.chance = 40"]);
    assert_eq!(reads("result success"), ["roll check succeeded = true"]);

    // The two effects which happened record their conditions: the skill's
    // improvement, and the bonk.
    let conditions: Vec<String> = caused
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Condition {
                effect,
                value: true,
            } => Some(effect.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(conditions, ["effect 2 (change)", "effect 2 (bonk)"]);
}

fn text(game: &Game<MemoryStorage>, key: &str, attr: &str) -> String {
    match game.attribute(id(game, key), attr).unwrap() {
        Value::String(s) => s,
        other => panic!("{key}.{attr} is {other:?}"),
    }
}

#[test]
fn a_miss_brings_the_rabbit_close_enough_to_hit() {
    // Seed 4: the throw rolls 79, a miss; the startled Rabbit is watchful,
    // so the hit has disadvantage, and hits with 5 and 48, keeping 48.
    let mut game = seeded(4);
    for label in [
        "Wake up",
        "Pick up Tree branch",
        "Go to Outside",
        "Pick up Stone",
        "Hold Stone",
        "Throw Stone at Rabbit",
    ] {
        take(&mut game, label);
    }
    assert_eq!(text(&game, "rabbit", "DISTANCE"), "near");
    assert_eq!(number(&game, "rabbit", "STARTLED"), 1);
    assert!(
        game.event_log()
            .iter()
            .any(|l| l.ends_with("Miss! Rabbit hop closer, curious."))
    );
    take(&mut game, "Hold Tree branch");
    assert!(
        labels(&game).contains(&"Hit Rabbit (50%, disadvantage, miss and Rabbit run)".to_string()),
        "{:?}",
        labels(&game)
    );
    assert_eq!(
        text(&game, "rabbit", "MOOD"),
        "nervous: one more scare and it runs!"
    );
    take(&mut game, "Hit Rabbit");
    assert!(game.event_log().iter().any(|l| l.starts_with(
        "Uugh hit Rabbit with Tree branch: rolled 5 and 48, keep 48, needed 50 or less"
    )));
    assert_eq!(number(&game, "rabbit", "LIF"), -3);
    assert_eq!(game.ended().as_deref(), Some("Uugh eat tonight!"));
}

#[test]
fn two_misses_and_the_rabbit_runs_away() {
    // Seed 3: the throws roll 54 (a miss from far away) and 62 (a miss from close by).
    let mut game = seeded(3);
    for label in [
        "Wake up",
        "Go to Outside",
        "Pick up Stone",
        "Throw Stone at Rabbit",
        "Pick up Stone",
        "Throw Stone at Rabbit",
    ] {
        take(&mut game, label);
    }
    assert_eq!(number(&game, "rabbit", "STARTLED"), 2);
    let log = game.event_log();
    assert!(
        log.iter()
            .any(|l| l.ends_with("Miss! Rabbit very startled.")),
        "{log:?}"
    );
    assert!(log.contains(&"Rabbit run away!".to_string()), "{log:?}");
    assert_eq!(game.ended().as_deref(), Some("Uugh hungry tonight."));
    assert!(game.actions().is_empty());
}

#[test]
fn sneaking_up_uses_a_second_skill() {
    // Seed 2: the sneak rolls 11, a success, which also improves Sneak.
    let mut game = seeded(2);
    for label in ["Wake up", "Go to Outside", "Sneak up on Rabbit"] {
        take(&mut game, label);
    }
    assert_eq!(text(&game, "rabbit", "DISTANCE"), "near");
    assert_eq!(
        game.attribute(id(&game, "uugh"), "SNEAK").unwrap(),
        Value::Number(charming_rpg_dsl::decimal::Decimal::parse("30.1").unwrap())
    );
    assert!(
        !labels(&game).iter().any(|l| l.starts_with("Sneak up")),
        "a near rabbit cannot be sneaked up on"
    );

    // Seed 1: the sneak rolls 66, a failure, which startles the Rabbit.
    let mut game = seeded(1);
    for label in ["Wake up", "Go to Outside", "Sneak up on Rabbit"] {
        take(&mut game, label);
    }
    assert_eq!(text(&game, "rabbit", "DISTANCE"), "far");
    assert_eq!(number(&game, "rabbit", "STARTLED"), 1);
}

#[test]
fn throw_says_why_it_cannot_be_used() {
    let mut game = seeded(1);
    take(&mut game, "Wake up");
    take(&mut game, "Go to Outside");
    assert!(labels(&game).contains(
        &"Throw something at Rabbit (30%) (unavailable: Nothing in hand to throw)".to_string()
    ));
    take(&mut game, "Go to Cave");
    take(&mut game, "Pick up Tree branch");
    take(&mut game, "Go to Outside");
    assert!(
        labels(&game).contains(
            &"Throw Tree branch at Rabbit (30%) (unavailable: Tree branch not good for throw)"
                .to_string()
        )
    );
}

#[test]
fn views_and_outcomes_have_named_fields_in_json() {
    let mut game = new_game();
    take(&mut game, "Wake up");
    let play = serde_json::to_value(game.view("play", None).unwrap()).unwrap();
    assert_eq!(
        play["panels"][0],
        serde_json::json!({
            "kind": "summary",
            "title": "Cave",
            "text": "Dark. Smell of old fire. Light come from outside.",
            "lists": [
                {
                    "label": "Here",
                    "names": ["Tree branch", "Shiny shell"],
                    "details": ["Long stick. Good for bonk. Bonk 2.", "Pretty. Lucky. Uugh like."]
                },
                {
                    "label": "Exits",
                    "names": ["Outside"],
                    "details": [play["panels"][0]["lists"][1]["details"][0].clone()]
                }
            ]
        })
    );
    assert_eq!(
        play["panels"][2]["actions"][0],
        serde_json::json!({
            "action": "go_to",
            "inputs": { "target": id(&game, "outside").0 },
            "label": "Go to Outside"
        })
    );
    assert_eq!(play["panels"][3]["kind"], "log");

    let sheet = serde_json::to_value(game.view("character_sheet", None).unwrap()).unwrap();
    assert_eq!(sheet["panels"][0]["kind"], "attributes");
    assert_eq!(
        sheet["panels"][0]["rows"][0],
        serde_json::json!({ "attribute": "STR", "label": "Strength", "value": "3", "derived": false })
    );
    assert_eq!(sheet["panels"][1]["kind"], "entity_list");

    // The reason an action cannot be taken is in words, not a message.
    take(&mut game, "Pick up Tree branch");
    take(&mut game, "Go to Outside");
    let throw = game
        .actions()
        .into_iter()
        .find(|o| o.action == "throw")
        .unwrap();
    assert_eq!(
        serde_json::to_value(&throw).unwrap()["unavailable"],
        "Tree branch not good for throw"
    );

    let outcome = game.submit("wait", &BTreeMap::new()).unwrap();
    let Outcome::Accepted { tick } = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(
        serde_json::to_value(&outcome).unwrap(),
        serde_json::json!({ "kind": "accepted", "tick": tick })
    );
    assert_eq!(
        serde_json::to_value(Outcome::Rejected {
            reason: "No.".into()
        })
        .unwrap(),
        serde_json::json!({ "kind": "rejected", "reason": "No." })
    );
}

#[test]
fn the_timeline_and_log_can_be_read_from_an_entry_onwards() {
    let mut game = new_game();
    take(&mut game, "Wake up");
    assert_eq!(game.timeline_after(0).unwrap(), game.timeline().unwrap());
    let seen = game.summary().last_entry;
    let log_before = game.event_log().len();

    take(&mut game, "Pick up Tree branch");
    let after = game.timeline_after(seen).unwrap();
    assert!(!after.is_empty());
    assert_eq!(after.first().unwrap().id, seen + 1);
    assert_eq!(after.last(), game.timeline().unwrap().last());
    assert_eq!(game.event_log_after(seen), game.event_log()[log_before..]);
    assert!(
        game.timeline_after(game.summary().last_entry)
            .unwrap()
            .is_empty()
    );
    assert!(game.timeline_after(u64::MAX).unwrap().is_empty());
}

#[test]
fn the_summary_shows_the_end_of_the_scenario() {
    let mut game = new_game();
    let summary = game.summary();
    assert_eq!(summary.player, Some(id(&game, "uugh")));
    assert_eq!(summary.gm, "auto");
    assert_eq!(summary.ended, None);
    for label in [
        "Wake up",
        "Go to Outside",
        "Pick up Stone",
        "Throw Stone at Rabbit",
    ] {
        take(&mut game, label);
    }
    assert_eq!(game.summary().ended.as_deref(), Some("Uugh eat tonight!"));
}
