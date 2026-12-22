//! Random walks through each test game (see Tests from generated input in
//! docs/DEVELOPERS.md): actions listed and not, Prompt answers, GM
//! overrides, undo and requests for time, chosen by a fixed seed. Whatever
//! the walk does:
//!
//! * nothing panics, and no tick halts which the content did not ask for
//! * the same walk twice gives the same world and the same Timeline
//! * undo puts the world back as it was before the tick, but for the
//!   counters which go on (see Undo in docs/engine/gm.md)
//! * no Timeline entry is changed or removed
//!
//! `CHARMING_FUZZ_CASES` and `CHARMING_FUZZ_SEED` make a longer run by hand.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

#[path = "../../charming-rpg-dsl/tests/support/mod.rs"]
mod fuzz;
mod support;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::{Answerer, Entry};
use charming_rpg_engine::world::{Edit, Value, World};
use charming_rpg_engine::{Game, Outcome, Viewer};

use fuzz::{Rng, cases, seed};
use support::content;

/// Every scenario in `content/`, with its game system's directory.
const GAMES: [(&str, &str); 20] = [
    ("uugh", "morning_bonk"),
    ("uugh", "bunny_trouble"),
    ("uugh", "two_bonk"),
    ("uugh", "gm_bonk"),
    ("uugh", "next_morning"),
    ("uugh", "bonk_field"),
    ("uugh", "woolly_morning"),
    ("uugh", "swap_bonk"),
    ("dicey", "dicey_start"),
    ("lanterns", "lanterns_quay"),
    ("Kinetic Campus", "campus_dash"),
    ("Kinetic Campus", "campus_rivals"),
    ("Kinetic Campus", "campus_enrol"),
    ("Kinetic Campus", "campus_crowd"),
    ("vigil", "vigil_night"),
    ("whiskers", "cheese_run"),
    ("pipsqueak", "pipsqueak_burrow"),
    ("pipsqueak", "pipsqueak_site"),
    ("pipsqueak", "pipsqueak_bell"),
    ("pipsqueak", "pipsqueak_cat"),
];

type Played = Game<MemoryStorage>;

fn new_world(system: &str, scenario: &str, seed: u64) -> Played {
    let defs = charming_rpg_dsl::load_game(
        &content(&format!("systems/{system}")),
        &content(&format!("scenarios/{scenario}")),
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    Game::create_seeded(
        defs,
        MemoryStorage::default(),
        Box::new(FixedClock(0)),
        seed,
    )
    .unwrap()
}

/// The world, as JSON, to compare.
fn world_json(game: &Played) -> serde_json::Value {
    serde_json::to_value(game.world()).unwrap()
}

fn timeline_json(game: &Played) -> Vec<String> {
    game.timeline()
        .unwrap()
        .iter()
        .map(|e| serde_json::to_string(e).unwrap())
        .collect()
}

/// What a walk did, as it went, for what it must not do and for comparing.
#[derive(Default, PartialEq, Debug)]
struct Walk {
    /// What each step did and what it gave, in words.
    steps: Vec<String>,
    undone: usize,
    halts: Vec<String>,
}

/// What each kept tick was, and the world before it, for undo to be checked.
struct Before {
    tick: u64,
    /// The step which began it, in words.
    step: String,
    world: World,
}

/// Takes `steps` steps of a random walk. `check` is whether to hold the
/// walk to what it must keep (it costs a comparison of the Timeline at each
/// step, which the second play of a walk need not repeat).
fn walk(game: &mut Played, rng: &mut Rng, steps: usize, check: bool) -> Walk {
    let mut out = Walk::default();
    let mut seen: Vec<Entry> = Vec::new();
    // The world before the last step which began a tick, for the ticks it
    // keeps for undo
    let mut kept: Vec<Before> = Vec::new();
    let mut began = game.world().clone();
    for step in 0..steps {
        if game.world().ended.is_some() && rng.chance(2) {
            break;
        }
        // A step which answers a Prompt goes on from a tick begun before it,
        // and may begin more, none from the world it began with
        let from_start = game.world().stopped.is_none();
        if from_start {
            began = game.world().clone();
        }
        let known: Vec<u64> = game.undoable().unwrap().iter().map(|u| u.tick).collect();
        let (what, outcome) = one_step(game, rng, &mut out, &mut kept, step);
        // An edit the GM may make which the rules cannot, e.g. moving
        // something into itself, is refused as a halted tick, as asked for
        if let Some(Outcome::Halted { reason }) = &outcome
            && !what.starts_with("edit ")
        {
            out.halts.push(format!("{what}: {reason}"));
        }
        out.steps.push(format!("{what} -> {outcome:?}"));
        // Ticks kept now which were not before began from `began`
        // (a step which passed time began several, of which only the first
        // began from this world)
        let new: Vec<u64> = game
            .undoable()
            .unwrap()
            .iter()
            .map(|u| u.tick)
            .filter(|t| !known.contains(t) && !kept.iter().any(|b| b.tick == *t))
            .collect();
        // (A restart begins a world of its own: undo goes back no further, and
        // `began` is the world it left)
        if let (true, [only], true) = (from_start, &new[..], what != "restart") {
            kept.push(Before {
                tick: *only,
                step: format!("{what} -> {outcome:?}"),
                world: began.clone(),
            });
        }
        if check {
            let now = game.timeline().unwrap().to_vec();
            assert!(
                now.len() >= seen.len(),
                "step {step} ({what}): the Timeline is shorter, {} entries of {}",
                now.len(),
                seen.len()
            );
            for (i, (a, b)) in seen.iter().zip(&now).enumerate() {
                assert!(a == b, "step {step} ({what}): entry {i} was changed");
            }
            seen = now;
        }
    }
    out
}

/// One step: what it was, and what it gave.
fn one_step(
    game: &mut Played,
    rng: &mut Rng,
    out: &mut Walk,
    kept: &mut Vec<Before>,
    step: usize,
) -> (String, Option<Outcome>) {
    if let Some(prompt) = game.prompt().cloned() {
        // Now and then something else is done while a Prompt waits
        if rng.chance(12) {
            return other(game, rng, out, kept, step);
        }
        let id = game.prompt_id().unwrap();
        let by = if prompt.gm || rng.chance(4) {
            Answerer::Gm
        } else {
            Answerer::Player
        };
        if !prompt.dice.is_empty() {
            return if rng.chance(2) {
                (
                    "generator".into(),
                    Some(game.roll_by_generator(id, by).unwrap()),
                )
            } else {
                // Faces, in range or not
                let faces: Vec<u32> = prompt
                    .dice
                    .iter()
                    .map(|d| u32::try_from(rng.below(d.sides as usize + 2)).unwrap())
                    .collect();
                (
                    format!("faces {faces:?}"),
                    Some(game.enter_faces(id, &faces, by).unwrap()),
                )
            };
        }
        let yes = !rng.chance(3);
        return (format!("answer {yes}"), Some(game.answer(yes, by).unwrap()));
    }
    if game.time_request().is_some() && rng.chance(2) {
        return if rng.chance(4) {
            ("hold time".into(), Some(game.hold_time().unwrap()))
        } else if rng.chance(4) {
            let n = rng.below(40) as u64;
            (format!("advance {n}"), Some(game.advance_time(n).unwrap()))
        } else {
            ("approve time".into(), Some(game.approve_time().unwrap()))
        };
    }
    match rng.below(20) {
        0..=11 => take_action(game, rng),
        12 => take_unlisted_action(game, rng),
        13..=16 => other(game, rng, out, kept, step),
        17 => undo_one(game, rng, out, kept),
        18 => ("approve time".into(), Some(game.approve_time().unwrap())),
        _ => take_action(game, rng),
    }
}

fn take_action(game: &mut Played, rng: &mut Rng) -> (String, Option<Outcome>) {
    let seats = game.played();
    if seats.is_empty() {
        return ("no seat".into(), None);
    }
    let seat = *rng.pick(&seats);
    let options: Vec<_> = game
        .actions_for(seat)
        .into_iter()
        .filter(|o| o.wants.is_empty())
        .collect();
    if options.is_empty() {
        return ("no actions".into(), None);
    }
    let option = rng.pick(&options).clone();
    let by = if rng.chance(5) {
        Answerer::Gm
    } else {
        Answerer::Player
    };
    (
        format!("{} by {seat:?}", option.label),
        Some(
            game.submit_as(Some(seat), &option.action, &option.inputs, by)
                .unwrap(),
        ),
    )
}

/// An action by name, with no inputs, whether or not it is listed.
fn take_unlisted_action(game: &mut Played, rng: &mut Rng) -> (String, Option<Outcome>) {
    let names: Vec<String> = game
        .definition()
        .actions
        .iter()
        .map(|a| a.name.clone())
        .collect();
    let seats = game.played();
    if names.is_empty() || seats.is_empty() {
        return ("none to take".into(), None);
    }
    let name = rng.pick(&names).clone();
    let seat = *rng.pick(&seats);
    (
        format!("unlisted {name}"),
        game.submit_as(Some(seat), &name, &Default::default(), Answerer::Player)
            .ok(),
    )
}

/// The GM's overrides, and a player's own dice, restarts and requests.
fn other(
    game: &mut Played,
    rng: &mut Rng,
    out: &mut Walk,
    kept: &mut Vec<Before>,
    _step: usize,
) -> (String, Option<Outcome>) {
    let ids: Vec<_> = game.world().entities.iter().map(|e| e.id).collect();
    let seats = game.seats();
    let edit = match rng.below(9) {
        0 | 1 => {
            // A number a character stores, set to a small one
            let id = *rng.pick(&ids);
            let numbers: Vec<String> = game.world().entity(id).map_or(Vec::new(), |e| {
                e.stored
                    .iter()
                    .filter(|(_, v)| matches!(v, Value::Number(_)))
                    .map(|(k, _)| k.clone())
                    .collect()
            });
            if numbers.is_empty() {
                return ("nothing to set".into(), None);
            }
            Edit::Set {
                entity: id,
                attribute: rng.pick(&numbers).clone(),
                value: Value::Number(Decimal::from_int(rng.below(30) as i64 - 3).unwrap()),
            }
        }
        2 => Edit::Rename {
            entity: *rng.pick(&ids),
            name: format!("Renamed {}", rng.below(100)),
        },
        3 => Edit::AcceptDice { on: rng.chance(2) },
        // (No `Move`: an entity put anywhere, as a Hall Monitor taken off her
        // map, halts the rules which walk her, as they should)
        4 => Edit::AcceptDice { on: rng.chance(2) },
        // Only what was made in play: what the scenario names, the rules
        // read by name, and removed they halt
        5 => {
            let others: Vec<_> = ids
                .iter()
                .filter(|i| game.world().entity(**i).is_some_and(|e| e.key.is_none()))
                .collect();
            if others.is_empty() {
                return ("nothing to remove".into(), None);
            }
            Edit::Remove {
                entity: **rng.pick(&others),
            }
        }
        6 => Edit::FreeMove {
            on: [None, Some(true), Some(false)][rng.below(3)],
        },
        7 if !seats.is_empty() => {
            let seat = *rng.pick(&seats);
            let on = rng.chance(2);
            let viewer = if rng.chance(2) {
                Viewer::gm(None)
            } else {
                Viewer::player(game.world().playing(seat))
            };
            return (
                format!("own dice {on} {seat:?}"),
                Some(game.set_own_dice(seat, on, viewer).unwrap()),
            );
        }
        _ if game.world().tick > 0 && rng.chance(6) => {
            game.restart().unwrap();
            kept.clear();
            out.undone += 0;
            return ("restart".into(), None);
        }
        _ => return ("nothing".into(), None),
    };
    (
        format!("edit {edit:?}"),
        game.edit(edit, Some("walk".into())).ok(),
    )
}

/// Undoes to a tick chosen from those which can be, and holds the world to
/// what it was before it.
fn undo_one(
    game: &mut Played,
    rng: &mut Rng,
    out: &mut Walk,
    kept: &mut Vec<Before>,
) -> (String, Option<Outcome>) {
    let undoable = game.undoable().unwrap();
    if undoable.is_empty() {
        return ("nothing to undo".into(), None);
    }
    let to = rng.pick(&undoable).tick;
    let outcome = game.undo(to).unwrap();
    if matches!(outcome, Outcome::Accepted { .. }) {
        out.undone += 1;
        if let Some(before) = kept.iter().find(|b| b.tick == to) {
            let mut now = world_json(game);
            let mut was = serde_json::to_value(&before.world).unwrap();
            // What goes on counting, so nothing is used twice (see Undo in docs/engine/gm.md)
            // Undoing time passing leaves no request for time waiting, as the
            // GM's answer is recorded between ticks (see Undo in docs/engine/gm.md)
            let answered_time = ["approve time", "hold time", "advance"]
                .iter()
                .any(|t| before.step.starts_with(t));
            for world in [&mut now, &mut was] {
                if let (true, Some(time)) = (answered_time, world.get_mut("time")) {
                    time.as_object_mut().map(|t| t.remove("request"));
                }
                if let Some(o) = world.as_object_mut() {
                    o.remove("tick");
                    o.remove("stopped");
                }
                if let Some(t) = world.get_mut("time").and_then(|t| t.as_object_mut()) {
                    t.remove("next_entity");
                }
            }
            assert!(
                now == was,
                "undo to tick {to} (begun by {}) did not put the world back as it was, first at {}; the last steps, newest first: {:#?}",
                before.step,
                fuzz::first_difference(&was, &now, ""),
                out.steps.iter().rev().take(8).collect::<Vec<_>>()
            );
        }
        kept.retain(|b| b.tick < to);
    }
    (format!("undo {to}"), Some(outcome))
}

/// The ticks a walk may halt, as the content asks. A `sustain` whose
/// `when_full` is `refuse` refuses what would make a use more than its limit,
/// which halts the tick (see Sustaining in docs/dsl/statuses.md); Dicey's stances, which
/// list each action whether or not it would fit, ask for it.
fn halts_the_content_asked_for(_game: &str, reason: &str) -> bool {
    reason.contains("already keeps up as many uses of")
}

fn play(system: &str, scenario: &str, world_seed: u64, walk_seed: u64, steps: usize) -> Walk {
    let mut first = new_world(system, scenario, world_seed);
    let one = walk(&mut first, &mut Rng::new(walk_seed), steps, true);
    for halt in &one.halts {
        assert!(
            halts_the_content_asked_for(scenario, halt),
            "{scenario}, seeds {world_seed} {walk_seed}: halted: {halt}"
        );
    }
    // Again, from the same seeds
    let mut again = new_world(system, scenario, world_seed);
    let two = walk(&mut again, &mut Rng::new(walk_seed), steps, false);
    assert_eq!(one, two, "{scenario}: the same walk went differently");
    let walked = one;
    assert_eq!(
        world_json(&first),
        world_json(&again),
        "{scenario}: the same walk gave other worlds"
    );
    assert_eq!(
        timeline_json(&first),
        timeline_json(&again),
        "{scenario}: the same walk gave other Timelines"
    );
    // A world stored and read back is the world, and the Timeline as it was
    // (resuming adds an entry to it)
    let resumed = Game::resume(first.storage().clone(), Box::new(FixedClock(0))).unwrap();
    assert_eq!(world_json(&first), world_json(&resumed), "{scenario}");
    let (a, b) = (timeline_json(&first), timeline_json(&resumed));
    let at = a.iter().zip(&b).position(|(x, y)| x != y);
    assert!(
        at.is_none() && b.len() >= a.len(),
        "{scenario}: stored and read back, the Timeline differs at {at:?} of {} and {}:\n{:?}\n{:?}",
        a.len(),
        b.len(),
        at.map(|i| &a[i]),
        at.map(|i| &b[i])
    );
    walked
}

#[test]
fn random_walks_through_each_game_keep_to_the_rules() {
    let base = seed();
    let mut total = Walk::default();
    for (i, (system, scenario)) in GAMES.iter().enumerate() {
        for case in 0..cases(2) {
            let walk_seed = base + (i * 1000 + case) as u64;
            let walked = play(system, scenario, 1 + case as u64, walk_seed, 70);
            total.undone += walked.undone;
            total.steps.extend(walked.steps);
        }
    }
    // What the walks did, so the test cannot pass by doing nothing
    let did = |word: &str| total.steps.iter().filter(|s| s.contains(word)).count();
    assert!(
        total.undone > 30 && did("Accepted") > 500 && did("Rejected") > 100 && did("Waiting") > 1,
        "{} undone; {} accepted; {} rejected; {} waiting",
        total.undone,
        did("Accepted"),
        did("Rejected"),
        did("Waiting")
    );
}
