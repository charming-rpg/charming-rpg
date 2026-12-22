//! The Timeline in memory (see The Timeline in memory in docs/engine/timeline.md): a world
//! opened again holds only its newest entries, and reads the rest from
//! where it is stored as each reader asks. Random walks through every test
//! game, with sessions and commands run secretly among their steps, are
//! opened again holding all of their entries and holding only a few, and
//! every reader of the Timeline gives the same from each; then both play
//! on alike, and store the same.
//!
//! `CHARMING_FUZZ_CASES` and `CHARMING_FUZZ_SEED` make a longer run by hand.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

#[path = "../../charming-rpg-dsl/tests/support/mod.rs"]
mod fuzz;
mod support;
#[path = "support/walk.rs"]
mod walk;

use std::collections::BTreeMap;
use std::fmt::Write;

use charming_rpg_engine::storage::FixedClock;
use charming_rpg_engine::world::EntityId;
use charming_rpg_engine::{Game, Viewer};

use fuzz::{Rng, cases, seed};
use walk::{GAMES, Played, new_world, step};

/// The world opened again from what `game` stored, holding `hold` of its
/// newest entries.
fn opened(game: &Played, hold: usize) -> Played {
    Game::resume_holding(game.storage().clone(), Box::new(FixedClock(0)), hold).unwrap()
}

/// A step a walk through pages does not take: a session started or ended,
/// or a command of the game's run by the GM, secretly or not.
fn other_step(game: &mut Played, rng: &mut Rng) -> String {
    if game.prompt().is_some() {
        return "waiting".into();
    }
    match rng.below(3) {
        0 => match game.session().is_some_and(|s| s.open) {
            true => {
                let played = game.played();
                game.end_session(&played).unwrap();
                "session ended".into()
            }
            false => {
                game.start_session().unwrap();
                "session started".into()
            }
        },
        _ => {
            let commands: Vec<String> = game
                .definition()
                .commands
                .iter()
                .map(|c| c.name.clone())
                .collect();
            let things: Vec<EntityId> = game.world().things().map(|e| e.id).collect();
            if commands.is_empty() || things.is_empty() {
                return "no commands".into();
            }
            let command = rng.pick(&commands).clone();
            let on = [*rng.pick(&things)];
            let done = if rng.chance(2) {
                game.run_command_secretly(&command, &on, BTreeMap::new())
            } else {
                game.run_command(&command, &on, BTreeMap::new())
            };
            format!("command {command}: {:?}", done.is_ok())
        }
    }
}

/// What every reader of the Timeline gives: for the GM and each seat, and
/// for every entity, value and entry they are asked of.
fn readings(game: &mut Played) -> String {
    let mut out = String::new();
    let timeline = game.timeline().unwrap().into_owned();
    let last = timeline.last().map_or(0, |e| e.id);
    writeln!(out, "timeline {timeline:?}").unwrap();
    writeln!(out, "log {:?}", game.event_log()).unwrap();
    writeln!(out, "undoable {:?}", game.undoable().unwrap()).unwrap();
    writeln!(out, "refused {:?}", game.refused_out_of_turn()).unwrap();
    writeln!(out, "session {:?}", game.session_players()).unwrap();
    writeln!(out, "prompt {:?}", game.prompt_id()).unwrap();
    for after in [0, 1, last / 3, last / 2, last.saturating_sub(2)] {
        writeln!(
            out,
            "page {after} {:?}",
            game.timeline_page(after, 5).unwrap()
        )
        .unwrap();
        writeln!(
            out,
            "after {after} {:?}",
            game.timeline_after(after).unwrap()
        )
        .unwrap();
    }
    for e in &timeline {
        writeln!(out, "found {:?}", game.find_entry(e.id).unwrap()).unwrap();
        writeln!(out, "text {}", game.entry_text(e, true)).unwrap();
    }
    let maps: Vec<EntityId> = game.world().maps.keys().copied().collect();
    for map in maps {
        writeln!(out, "map {:?}", game.map_hcl(map)).unwrap();
    }
    let ids: Vec<EntityId> = game.world().things().map(|e| e.id).collect();
    let viewers = std::iter::once(Viewer::gm(None))
        .chain(game.played().into_iter().map(|c| Viewer::player(Some(c))));
    for viewer in viewers.collect::<Vec<_>>() {
        writeln!(out, "as {viewer:?}").unwrap();
        writeln!(
            out,
            "  since {:?}",
            game.event_log_since_restart_for(viewer)
        )
        .unwrap();
        writeln!(out, "  rules {:?}", game.rules_did(viewer).unwrap()).unwrap();
        writeln!(out, "  summary {:?}", game.summary_as(viewer)).unwrap();
        for after in [0, last / 2] {
            for newest in [false, true] {
                let page = game.event_log_page_for(after, viewer, 3, newest);
                writeln!(out, "  log page {after} {newest} {page:?}").unwrap();
            }
        }
        for e in &timeline {
            let seen = game.seen_entry(e.id, viewer);
            writeln!(
                out,
                "  entry {} {seen} {} {}",
                e.id,
                game.entry_seen_as(seen, viewer),
                game.seen_tick(e.tick, viewer)
            )
            .unwrap();
        }
        for id in &ids {
            writeln!(
                out,
                "  journal {id:?} {:?}",
                game.journal(*id, viewer, Some(4))
            )
            .unwrap();
            let stored: Vec<String> = game
                .world()
                .entity(*id)
                .map(|e| e.stored.keys().cloned().collect())
                .unwrap_or_default();
            for attr in stored {
                let history = game.history(*id, &attr, viewer, None);
                let explained = game.explain(*id, &attr, viewer);
                writeln!(out, "  {id:?} {attr} {history:?} {explained:?}").unwrap();
            }
        }
    }
    out
}

/// Where two readings first differ, with a little of each.
fn differ(a: &str, b: &str) -> Option<String> {
    let at = a.lines().zip(b.lines()).position(|(x, y)| x != y);
    match at {
        Some(at) => Some(format!(
            "line {at}:\n  held whole: {}\n  held few:   {}",
            a.lines().nth(at).unwrap_or_default(),
            b.lines().nth(at).unwrap_or_default()
        )),
        None => (a.len() != b.len()).then(|| "one reading is longer".into()),
    }
}

#[test]
fn a_world_holding_few_entries_reads_as_one_holding_all() {
    let walks = cases(1);
    let mut read = 0;
    for (system, scenario) in GAMES {
        for case in 0..walks {
            let seed = seed().wrapping_add(case as u64);
            let mut game = new_world(system, scenario, seed);
            let mut rng = Rng::new(seed);
            let mut did = Vec::new();
            for _ in 0..40 {
                did.push(match rng.chance(4) {
                    true => other_step(&mut game, &mut rng),
                    false => step(&mut game, &mut rng),
                });
            }
            let mut whole = opened(&game, usize::MAX);
            let expected = readings(&mut whole);
            for hold in [1, 3, 17] {
                let mut few = opened(&game, hold);
                if few.held_timeline().len() < few.timeline().unwrap().len() {
                    read += 1;
                }
                let got = readings(&mut few);
                if let Some(at) = differ(&expected, &got) {
                    panic!("{scenario}, seed {seed}, holding {hold}, after {did:?}: {at}");
                }
                // Both play on alike, and store the same
                let mut whole = opened(&game, usize::MAX);
                let (mut a, mut b) = (Rng::new(seed + 1), Rng::new(seed + 1));
                for _ in 0..10 {
                    step(&mut whole, &mut a);
                    step(&mut few, &mut b);
                }
                assert!(whole.world() == few.world(), "{scenario}, seed {seed}");
                assert_eq!(
                    whole.storage().entries,
                    few.storage().entries,
                    "{scenario}, seed {seed}, holding {hold}"
                );
                if let Some(at) = differ(&readings(&mut whole), &readings(&mut few)) {
                    panic!("{scenario}, seed {seed}, holding {hold}, played on: {at}");
                }
            }
        }
    }
    // Entries were read from storage, so what is compared is what reading
    // them as needed gives
    assert!(read > 0, "nothing was read from storage");
}

/// A world just made holds all of its Timeline, and one opened again its
/// newest entries, but every entry recorded while it is open.
#[test]
fn a_world_opened_again_holds_its_newest_entries() {
    let (system, scenario) = GAMES[0];
    let mut game = new_world(system, scenario, 7);
    let mut rng = Rng::new(7);
    for _ in 0..40 {
        step(&mut game, &mut rng);
    }
    let all = game.timeline().unwrap().len();
    assert_eq!(game.held_timeline().len(), all);
    let mut few = opened(&game, 3);
    // The resume, and the three before it
    assert_eq!(few.held_timeline().len(), 4);
    assert_eq!(few.timeline().unwrap().len(), all + 1);
    for _ in 0..10 {
        step(&mut few, &mut rng);
    }
    let since = few.timeline().unwrap().len() - all - 1;
    assert_eq!(few.held_timeline().len(), 4 + since);
}
