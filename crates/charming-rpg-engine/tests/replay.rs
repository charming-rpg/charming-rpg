//! A world rebuilt from its Timeline (see A world rebuilt from its Timeline
//! in BACKLOG.md). Each test game is played from a seed, then played again
//! in a new world with the same seed, from nothing but the inputs its
//! Timeline recorded, and the two must be the same: the same Timeline and
//! the same world. It proves the engine is deterministic, and that what
//! starts a tick is recorded in full.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

mod support;

use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::{Answerer, Entry, EntryKind, Lifecycle, TimeAnswer};
use charming_rpg_engine::world::{Edit, SeatChange, TickStart, Value};
use charming_rpg_engine::{Game, GameError, Outcome, Viewer};

use support::content;

/// A world of `scenario` with `system`, from `seed`.
fn new_world(system: &str, scenario: &str, seed: u64) -> Game<MemoryStorage> {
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

/// Plays `steps` inputs, as a table might: answering Prompts, the GM
/// answering time, editing, undoing and restarting, and each seat in turn
/// taking an action chosen from those offered, refused ones too, by a fixed
/// pattern so a run is the same each time.
fn play(game: &mut Game<MemoryStorage>, steps: usize) {
    turns(game, steps);
    // A tick waiting at a Prompt is not yet on the Timeline: its action is
    // recorded as it completes. So what waits is answered, by the
    // generator's dice for a throw.
    while let Some(prompt) = game.prompt().cloned() {
        let id = game.prompt_id().unwrap();
        if prompt.gm {
            game.answer(true, Answerer::Gm).unwrap();
        } else if prompt.dice.is_empty() {
            game.answer(true, Answerer::Player).unwrap();
        } else {
            game.roll_by_generator(id, Answerer::Player).unwrap();
        }
    }
}

fn turns(game: &mut Game<MemoryStorage>, steps: usize) {
    let mut restarted = false;
    for step in 0..steps {
        // Now and then while a Prompt waits, which abandons its tick.
        if step >= steps / 2 && game.world().tick > 0 && !restarted {
            game.restart().unwrap();
            restarted = true;
            continue;
        }
        if game.world().ended.is_some() {
            return;
        }
        if step % 11 == 10 {
            // The GM undoes the last two ticks they can.
            let undoable = game.undoable().unwrap();
            if let Some(last) = undoable.get(1).or(undoable.first()) {
                game.undo(last.tick).unwrap();
                continue;
            }
        }
        if step % 13 == 12 && game.waiting().is_none() {
            edit(game, step);
            continue;
        }
        if step % 7 == 3 && game.waiting().is_none() {
            own_dice(game, step);
            continue;
        }
        if let Some(dice) = game
            .prompt()
            .map(|p| p.dice.clone())
            .filter(|d| !d.is_empty())
        {
            // A throw by hand: its faces, or now and then the generator.
            let prompt = game.prompt_id().unwrap();
            if step % 4 == 0 {
                game.roll_by_generator(prompt, Answerer::Player).unwrap();
            } else {
                let faces: Vec<u32> = (0..dice.len())
                    .map(|i| u32::try_from(step + i).unwrap() % dice[i].sides + 1)
                    .collect();
                game.enter_faces(prompt, &faces, Answerer::Player).unwrap();
            }
            continue;
        }
        if let Some(prompt) = game.prompt() {
            // The GM's, accepting a throw, or a player's reaction.
            let by = if prompt.gm {
                Answerer::Gm
            } else {
                Answerer::Player
            };
            game.answer(step % 3 != 0, by).unwrap();
            continue;
        }
        if game.time_request().is_some() {
            if step % 5 == 0 {
                game.hold_time().unwrap();
            } else {
                game.approve_time().unwrap();
            }
            continue;
        }
        let seats = game.played();
        let Some(seat) = seats.get(step % seats.len().max(1)).copied() else {
            return;
        };
        let options: Vec<_> = game
            .actions_for(seat)
            .into_iter()
            .filter(|o| o.wants.is_empty())
            .collect();
        let Some(option) = options.get((step * 7) % options.len().max(1)) else {
            continue;
        };
        game.submit_as(Some(seat), &option.action, &option.inputs, Answerer::Player)
            .unwrap();
    }
}

/// The GM edits a seat's character: renames it, or sets the first number it
/// stores.
fn edit(game: &mut Game<MemoryStorage>, step: usize) {
    let seats = game.played();
    let Some(seat) = seats.get(step % seats.len().max(1)).copied() else {
        return;
    };
    // Now and then a seat is set aside, and brought back at the next edit
    // (see A seat set aside in docs/engine/seats.md)
    let reason = Some(format!("step {step}"));
    if let Some(back) = game
        .all_seats()
        .into_iter()
        .find(|s| game.world().aside(*s))
    {
        let change = SeatChange::Back;
        game.edit(
            Edit::Seat {
                entity: back,
                change,
            },
            reason,
        )
        .unwrap();
        return;
    }
    if step == 64 && seats.len() > 1 {
        let change = SeatChange::Aside;
        game.edit(
            Edit::Seat {
                entity: seat,
                change,
            },
            reason,
        )
        .unwrap();
        return;
    }
    let number = game.world().entity(seat).and_then(|e| {
        e.stored
            .iter()
            .find(|(_, v)| matches!(v, Value::Number(_)))
            .map(|(k, _)| k.clone())
    });
    let edit = match number {
        _ if step % 3 == 1 => Edit::AcceptDice {
            on: !game.world().accept_dice,
        },
        Some(attribute) if step.is_multiple_of(2) => Edit::Set {
            entity: seat,
            attribute,
            value: Value::whole(i64::try_from(step % 5).unwrap()),
        },
        _ => Edit::Rename {
            entity: seat,
            name: format!("Renamed at {step}"),
        },
    };
    game.edit(edit, Some(format!("step {step}"))).unwrap();
}

/// A seat's player, or the GM, turns its own dice on or off.
fn own_dice(game: &mut Game<MemoryStorage>, step: usize) {
    let seats = game.seats();
    let Some(seat) = seats.get(step % seats.len().max(1)).copied() else {
        return;
    };
    let on = !game.world().own_dice.contains(&seat);
    let viewer = if step.is_multiple_of(2) {
        Viewer::player(game.world().playing(seat))
    } else {
        Viewer::gm(None)
    };
    game.set_own_dice(seat, on, viewer).unwrap();
}

/// Plays into `game` every input `played` recorded, in order.
///
/// An action which stopped at a Prompt is recorded once its tick completes,
/// after the Prompt and its answers (see How a stopped tick is kept: replay
/// in docs/engine/rolls.md), or as `Abandoned` if a restart or an undo abandons it.
/// Such a Prompt has no cause, so on reaching one, the next action with no
/// cause, or the next abandoned tick, is what stopped, and is started first.
fn replay(played: &[Entry], game: &mut Game<MemoryStorage>) {
    let mut early = None;
    for (at, entry) in played.iter().enumerate() {
        let outcome = match &entry.kind {
            EntryKind::Prompted { .. } if entry.cause.is_none() && early.is_none() => {
                let (later, action) = played[at..]
                    .iter()
                    .enumerate()
                    .find(|(_, e)| started(e) || matches!(e.kind, EntryKind::Abandoned { .. }))
                    .unwrap_or_else(|| panic!("nothing stopped at {entry:?}"));
                early = Some(at + later);
                submit(game, action)
            }
            _ if Some(at) == early => {
                early = None;
                continue;
            }
            _ if started(entry) => submit(game, entry),
            // Made by the restart or undo which follows it.
            EntryKind::Abandoned { .. } => continue,
            // Answers are caused by what they answer, and are inputs.
            EntryKind::Answered {
                generator: true,
                by,
                ..
            } => game.roll_by_generator(game.prompt_id().unwrap(), *by),
            EntryKind::Answered { faces, by, .. } if !faces.is_empty() => {
                game.enter_faces(game.prompt_id().unwrap(), faces, *by)
            }
            EntryKind::Answered {
                yes, by, inputs, ..
            } => game.answer_with(*yes, inputs, *by),
            EntryKind::Undone { from, .. } => game.undo(*from),
            EntryKind::Edited {
                edit: Some(edit),
                reason,
                by: None,
                ..
            } => game.edit((**edit).clone(), reason.clone()),
            // A player's own dice, which the player set.
            EntryKind::Edited {
                edit: Some(edit),
                by: Some(seat),
                ..
            } => match **edit {
                Edit::OwnDice { seat: of, on } => {
                    let viewer = Viewer::player(game.world().playing(*seat));
                    game.set_own_dice(of, on, viewer)
                }
                _ => panic!("a player's edit which cannot be made again: {entry:?}"),
            },
            EntryKind::Edited { .. } => panic!("an edit which cannot be made again: {entry:?}"),
            EntryKind::Lifecycle {
                what: Lifecycle::Restarted,
            } => game.restart().map(|()| Outcome::Accepted { tick: 0 }),
            // The engine's own answer, as an encounter ended, was part of a tick
            EntryKind::TimeAnswered { .. } if entry.actor == "engine" => continue,
            // A request taken back by an `unschedule`, in a tick the replay makes
            EntryKind::TimeAnswered {
                answer: TimeAnswer::Withdrawn,
                ..
            } => continue,
            EntryKind::TimeAnswered { answer, amount } => match answer {
                TimeAnswer::Approved => game.approve_time_sure(),
                TimeAnswer::Held => game.hold_time(),
                TimeAnswer::Advanced => game.advance_time_sure(*amount),
                TimeAnswer::Withdrawn => continue,
            },
            _ => continue,
        };
        outcome.unwrap_or_else(|e| panic!("{e} replaying {entry:?}"));
    }
}

/// Whether `entry` is an action a player took, as an input. One which was
/// caused, e.g. a held action fired, the engine worked out.
fn started(entry: &Entry) -> bool {
    entry.cause.is_none()
        && matches!(
            entry.kind,
            EntryKind::Action { .. } | EntryKind::RejectedAction { .. }
        )
}

fn submit(game: &mut Game<MemoryStorage>, entry: &Entry) -> Result<Outcome, GameError> {
    match &entry.kind {
        EntryKind::Action { action, inputs } | EntryKind::RejectedAction { action, inputs, .. } => {
            game.submit_as(entry.target, action, inputs, Answerer::Player)
        }
        EntryKind::Abandoned { start, .. } => match &**start {
            TickStart::Action {
                action,
                actor,
                by,
                recorded,
                ..
            } => game.submit_as(*actor, action, recorded, by.unwrap_or(Answerer::Player)),
            other => panic!("an abandoned tick the driver does not start: {other:?}"),
        },
        _ => panic!("not an action: {entry:?}"),
    }
}

/// The Timeline as JSON, for comparing.
fn timeline(game: &Game<MemoryStorage>) -> Vec<serde_json::Value> {
    game.timeline()
        .unwrap()
        .iter()
        .map(|e| serde_json::to_value(e).unwrap())
        .collect()
}

/// Plays a game, plays it again from its Timeline, and compares. Gives the
/// first.
fn same_again(system: &str, scenario: &str, seed: u64, steps: usize) -> Game<MemoryStorage> {
    let mut first = new_world(system, scenario, seed);
    play(&mut first, steps);
    let mut again = new_world(system, scenario, seed);
    replay(&first.timeline().unwrap(), &mut again);
    let (a, b) = (timeline(&first), timeline(&again));
    for (i, (x, y)) in a.iter().zip(&b).enumerate() {
        assert_eq!(x, y, "{scenario}: entry {i} differs");
    }
    assert_eq!(
        a.len(),
        b.len(),
        "{scenario}: Timelines of different lengths"
    );
    let (x, y) = (
        serde_json::to_value(first.world()).unwrap(),
        serde_json::to_value(again.world()).unwrap(),
    );
    assert_eq!(x, y, "{scenario}: the worlds differ");
    first
}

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

#[test]
fn every_game_is_the_same_again_from_its_timeline() {
    let (mut undone, mut restarted, mut answered, mut edited, mut thrown) = (0, 0, 0, 0, 0);
    let (mut accepting, mut abandoned, mut seated) = (0, 0, 0);
    for (system, scenario) in GAMES {
        for seed in [1, 7] {
            let game = same_again(system, scenario, seed, 80);
            for entry in game.timeline().unwrap().iter() {
                match entry.kind {
                    EntryKind::Undone { .. } => undone += 1,
                    EntryKind::Lifecycle {
                        what: Lifecycle::Restarted,
                    } => restarted += 1,
                    EntryKind::Answered { ref faces, .. } if !faces.is_empty() => thrown += 1,
                    EntryKind::Answered { ref reaction, .. }
                        if reaction == "engine.accept_dice" =>
                    {
                        accepting += 1;
                    }
                    EntryKind::Answered { .. } | EntryKind::TimeAnswered { .. } => answered += 1,
                    EntryKind::Edited { .. } => edited += 1,
                    EntryKind::Abandoned { .. } => abandoned += 1,
                    EntryKind::SeatChanged { .. } => seated += 1,
                    _ => {}
                }
            }
        }
    }
    // What the driver did, so the test cannot pass by doing nothing.
    assert!(
        undone > 20
            && restarted > 10
            && answered > 100
            && edited > 50
            && thrown > 50
            && accepting > 10
            && abandoned > 3
            && seated > 5,
        "{undone} {restarted} {answered} {edited} {thrown} {accepting} {abandoned} {seated}"
    );
}
