//! Vigil, the third game to use statuses: weapon masteries which end by
//! themselves, and concentration on several targets (see Sustaining in
//! DSL.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::{Answerer, EntryKind, StatusEnd};
use charming_rpg_engine::world::{Edit, EntityId, Value};
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::id;

fn night(seed: u64) -> Game<MemoryStorage> {
    let defs = charming_rpg_dsl::load_game(
        &support::content("systems/vigil"),
        &support::content("scenarios/vigil_night"),
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    let mut game = Game::create_seeded(
        defs,
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        seed,
    )
    .unwrap();
    // Everyone lasts the whole test.
    for key in ["ash", "bryn", "ghoul"] {
        let set = Edit::Set {
            entity: id(&game, key),
            attribute: "LIF".into(),
            value: Value::whole(500),
        };
        game.edit(set, None).unwrap();
    }
    // Turns start as anyone asks to act.
    let ash = id(&game, "ash");
    game.submit_as(
        Some(ash),
        "no_such_action",
        &Default::default(),
        Answerer::Player,
    )
    .unwrap();
    assert!(!game.turn_of().is_empty());
    game
}

fn take(game: &mut Game<MemoryStorage>, who: EntityId, action: &str) -> Outcome {
    let option = game
        .actions_for(who)
        .into_iter()
        .find(|o| o.action == action)
        .unwrap_or_else(|| panic!("no action {action}"));
    game.submit_as(Some(who), action, &option.inputs, Answerer::Player)
        .unwrap()
}

/// Whoever's turn it is strikes the ghoul, once.
fn strike(game: &mut Game<MemoryStorage>) -> EntityId {
    let who = game.turn_of()[0];
    take(game, who, "strike");
    who
}

/// The turns go on, everyone striking, until `done`, or 80 actions.
fn until(game: &mut Game<MemoryStorage>, done: impl Fn(&Game<MemoryStorage>) -> bool) {
    for _ in 0..80 {
        if done(game) {
            return;
        }
        strike(game);
    }
    panic!("it never happened");
}

fn on(
    game: &Game<MemoryStorage>,
    who: EntityId,
    status: &str,
) -> Option<charming_rpg_engine::world::Instance> {
    game.world()
        .instances
        .iter()
        .find(|i| i.target == who && i.status == status)
        .cloned()
}

fn ended(game: &Game<MemoryStorage>, status: &str, how: StatusEnd) -> usize {
    game.timeline()
        .unwrap()
        .iter()
        .filter(|e| {
            matches!(&e.kind, EntryKind::StatusEnded { status: s, how: h, .. }
                if s == status && *h == how)
        })
        .count()
}

#[test]
fn a_blessing_on_the_whole_watch_is_one_use_and_shielding_ends_it() {
    let mut game = night(1);
    let (ash, bryn) = (id(&game, "ash"), id(&game, "bryn"));
    let first = game.turn_of()[0];
    take(&mut game, first, "bless");
    let (a, b) = (
        on(&game, ash, "blessed").unwrap(),
        on(&game, bryn, "blessed").unwrap(),
    );
    assert_eq!(a.use_id, b.use_id);
    assert_eq!(a.source, Some(first));

    until(&mut game, |g| g.turn_of().contains(&first));
    let shield = game
        .actions_for(first)
        .into_iter()
        .find(|o| o.action == "shield")
        .unwrap();
    assert!(shield.label.ends_with("(ends Blessed)"), "{}", shield.label);
    take(&mut game, first, "shield");
    // The limit is one: the blessing ends on both, wherever they are.
    assert!(game.world().instances.iter().all(|i| i.status != "blessed"));
    assert_eq!(ended(&game, "blessed", StatusEnd::Sustain), 2);
}

#[test]
fn vex_lasts_to_the_end_of_the_next_turn_or_one_attack() {
    let mut game = night(2);
    let (ash, ghoul) = (id(&game, "ash"), id(&game, "ghoul"));
    until(&mut game, |g| on(g, ghoul, "vexed").is_some());
    let vexed = on(&game, ghoul, "vexed").unwrap();
    assert_eq!(vexed.source, Some(ash));
    // Ash's turn has ended since, and it waits for the next.
    assert!(!game.turn_of().contains(&ash));
    // Nobody else's attack uses it, so it is there for Ash's next turn.
    until(&mut game, |g| g.turn_of().contains(&ash));
    assert_eq!(on(&game, ghoul, "vexed").map(|i| i.id), Some(vexed.id));
    // Ash's next attack has advantage, and uses it up. A hit may vex again.
    take(&mut game, ash, "strike");
    assert_ne!(on(&game, ghoul, "vexed").map(|i| i.id), Some(vexed.id));
    assert_eq!(ended(&game, "vexed", StatusEnd::Used), 1);
}

#[test]
fn sap_ends_as_the_attackers_next_turn_starts() {
    let mut game = night(3);
    until(&mut game, |g| {
        ended(g, "sapped", StatusEnd::EndsOn) + ended(g, "sapped", StatusEnd::Used) > 0
    });
}

#[test]
fn cuts_stack_and_bleed_as_the_turn_starts() {
    let mut game = night(4);
    let bleeds = |g: &Game<MemoryStorage>| -> Vec<u64> {
        g.timeline()
            .unwrap()
            .iter()
            .filter(
                |e| matches!(&e.kind, EntryKind::RuleRun { rule, .. } if rule == "bleeding.bleed"),
            )
            .map(|e| e.id)
            .collect()
    };
    let ghoul = id(&game, "ghoul");
    until(&mut game, |g| {
        on(g, ghoul, "bleeding")
            .is_some_and(|i| g.attribute(i.id, "stacks").unwrap() == Value::whole(2))
    });
    let bled = bleeds(&game).len();
    until(&mut game, |g| bleeds(g).len() > bled);
    // Bleeding is damage: it hurts, as a hit does, so concentration is
    // tested against it.
    let bleeds = bleeds(&game);
    let timeline = game.timeline().unwrap();
    let caused_by_a_bleed = |e: &charming_rpg_engine::timeline::Entry| {
        let mut cause = e.cause;
        while let Some(c) = cause {
            if bleeds.contains(&c) {
                return true;
            }
            cause = timeline.iter().find(|x| x.id == c).and_then(|x| x.cause);
        }
        false
    };
    let hurt_by_bleeding = timeline.iter().any(|e| {
        matches!(&e.kind, EntryKind::Event { event, .. } if event == "hurt") && caused_by_a_bleed(e)
    });
    assert!(hurt_by_bleeding);
}

#[test]
fn being_hurt_while_concentrating_calls_for_a_save() {
    // The dark attacks the first of the watch: Ash.
    let mut game = night(5);
    let ash = id(&game, "ash");
    until(&mut game, |g| g.turn_of().contains(&ash));
    take(&mut game, ash, "bless");
    until(&mut game, |g| {
        g.timeline().unwrap().iter().any(
            |e| matches!(&e.kind, EntryKind::RuleRun { rule, .. } if rule == "hold_concentration"),
        )
    });
}

/// The game asks the GM, from the second session, whether a night has passed
/// since last time, and its answer is a command for the watch, run on those
/// ticked alone (see Session questions in docs/dsl/session-questions.md).
#[test]
fn a_second_session_asks_whether_a_night_passed_and_dawn_runs_for_those_ticked() {
    let mut game = night(1);
    let (ash, bryn) = (id(&game, "ash"), id(&game, "bryn"));
    // Asked of the first, never: "since last time" means nothing yet
    assert!(game.session_questions().is_empty());
    assert!(matches!(
        game.start_session().unwrap(),
        Outcome::Accepted { .. }
    ));
    assert!(matches!(
        game.end_session(&[ash, bryn]).unwrap(),
        Outcome::Accepted { .. }
    ));

    let asked = game.session_questions();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(
        asked[0].text,
        "Did the watchers rest a night since last time?"
    );
    assert_eq!(asked[0].answers[0].command, "dawn");
    assert_eq!(asked[0].answers[0].command_label, "Dawn breaks");

    // Both spent their resolve; the GM ticks Bryn alone, and answers Dawn
    for who in [ash, bryn] {
        let spent = Edit::Set {
            entity: who,
            attribute: "RESOLVE".into(),
            value: Value::whole(0),
        };
        game.edit(spent, None).unwrap();
    }
    assert!(matches!(
        game.start_session().unwrap(),
        Outcome::Accepted { .. }
    ));
    let resolve = |game: &Game<MemoryStorage>, who| game.attribute(who, "RESOLVE").unwrap();
    // Nothing ran unasked
    assert_eq!(resolve(&game, ash), Value::whole(0));
    assert_eq!(resolve(&game, bryn), Value::whole(0));
    let ran = game
        .run_command("dawn", &[bryn], Default::default())
        .unwrap();
    assert!(matches!(ran, Outcome::Accepted { .. }), "{ran:?}");
    assert_eq!(resolve(&game, ash), Value::whole(0));
    assert_eq!(resolve(&game, bryn), Value::whole(3));
}

/// A status whose last charge a roll spends is over by the time the roll's
/// steps are written, and still names itself there: not "on ERROR".
#[test]
fn a_roll_names_the_charged_status_which_it_used_up() {
    let mut game = night(3);
    until(&mut game, |g| ended(g, "sapped", StatusEnd::Used) > 0);
    let sources: Vec<String> = game
        .timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Roll { record, .. } => Some(record.steps.clone()),
            _ => None,
        })
        .flatten()
        .map(|s| s.source)
        .collect();
    let sapped: Vec<&String> = sources
        .iter()
        .filter(|s| s.starts_with("roll modifier sapped on"))
        .collect();
    assert!(!sapped.is_empty(), "{sources:?}");
    assert!(sources.iter().all(|s| !s.contains("ERROR")), "{sources:?}");
}
