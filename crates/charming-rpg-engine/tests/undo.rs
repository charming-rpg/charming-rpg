//! Undo: the GM puts the world back as it was before the last few ticks
//! (see Undo in docs/engine/gm.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use charming_rpg_engine::storage::{FixedClock, MemoryStorage, UNDO_LIMIT};
use charming_rpg_engine::timeline::{Answerer, EntryKind};
use charming_rpg_engine::world::{Edit, Value, World};
use charming_rpg_engine::{Game, Outcome, Viewer};

mod support;
use support::{accepted, act, id, seeded};

/// The world, leaving out what goes on counting through an undo, and a
/// request for time, which the GM answers between ticks, so a world kept
/// before a unit of time has it answered.
fn as_it_was(world: &World) -> World {
    let mut w = world.clone();
    *w.tick = 0;
    *w.time.next_entity = 0;
    *w.time.request = None;
    w
}

/// Every game system in `content`, by name, with its directory.
fn systems(content: &Path) -> BTreeMap<String, PathBuf> {
    let mut out = BTreeMap::new();
    for dir in std::fs::read_dir(content.join("systems")).unwrap() {
        let dir = dir.unwrap().path();
        let text = std::fs::read_to_string(dir.join("system.charmrpg")).unwrap();
        let name = text
            .lines()
            .find_map(|l| l.strip_prefix("system \""))
            .and_then(|l| l.split('"').next())
            .unwrap()
            .to_string();
        out.insert(name, dir);
    }
    out
}

/// Plays a few steps: the first action someone whose turn it is can take,
/// answering yes to Prompts, and moving time on for a GM who must.
fn play(game: &mut Game<MemoryStorage>, worlds: &mut BTreeMap<u64, World>, steps: usize) {
    for _ in 0..steps {
        if game.prompt().is_some() {
            game.answer(true, Answerer::Gm).unwrap();
        } else if game.time_request().is_some() {
            game.approve_time().unwrap();
        } else {
            let actor = game.turn_of().first().copied().or_else(|| game.player());
            let Some(actor) = actor else { break };
            let chosen = game
                .actions_for(actor)
                .into_iter()
                .find(|o| o.unavailable.is_none() && o.wants.is_empty());
            match chosen {
                Some(o) => {
                    game.submit_as(Some(actor), &o.action, &o.inputs, Answerer::Gm)
                        .unwrap();
                }
                None if !game.turn_of().is_empty() => {
                    game.rules_take_turn().unwrap();
                }
                None => break,
            }
        }
        // A tick stopped at a question has the number of the world before it: that world is kept
        if game.prompt().is_none() {
            worlds.insert(*game.world().tick, game.world().clone());
        }
    }
}

#[test]
fn undoing_each_tick_gives_back_the_world_before_it_in_every_scenario() {
    let content = support::content("");
    let systems = systems(&content);
    let mut scenarios: Vec<PathBuf> = std::fs::read_dir(content.join("scenarios"))
        .unwrap()
        .map(|d| d.unwrap().path())
        .collect();
    scenarios.sort();
    let mut undone = 0;
    for scenario in scenarios {
        let text = std::fs::read_to_string(scenario.join("scenario.charmrpg")).unwrap();
        let name = text
            .lines()
            .find_map(|l| l.trim().strip_prefix("system"))
            .and_then(|l| l.split('=').nth(1))
            .map(|l| l.trim().trim_matches('"').to_string())
            .unwrap();
        let defs = charming_rpg_dsl::load_game(&systems[&name], &scenario)
            .unwrap_or_else(|f| panic!("{}", f.render()));
        let mut game =
            Game::create_seeded(defs, MemoryStorage::default(), Box::new(FixedClock(0)), 1)
                .unwrap();
        let mut worlds = BTreeMap::from([(*game.world().tick, game.world().clone())]);
        play(&mut game, &mut worlds, 8);
        // One tick at a time, newest first, each to the world before it.
        for undoable in game.undoable().unwrap() {
            let Some(before) = worlds.get(&(undoable.tick - 1)) else {
                continue;
            };
            let before = as_it_was(before);
            accepted(game.undo(undoable.tick).unwrap());
            assert_eq!(
                as_it_was(game.world()),
                before,
                "undoing tick {} ({}) in {}",
                undoable.tick,
                undoable.what,
                scenario.display()
            );
            undone += 1;
        }
    }
    assert!(undone > 30, "{undone}");
}

const DICE: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "LUCK" {
    type    = number
    default = 0
  }
}
action "try_luck" {
  label = "Try your luck"
  actor = being
  roll "luck" {
    dice = "1d1000"
  }
  effect "set" {
    attribute = self.LUCK
    value     = roll.luck.total
  }
}
scenario "t" {
  name   = "T"
  system = s
  player = hero
}
entity "hero" {
  type = being
}
"#;

#[test]
fn the_same_action_after_an_undo_rolls_the_same() {
    let mut game = support::world(DICE, 9);
    let hero = id(&game, "hero");
    let luck = |g: &Game<MemoryStorage>| g.attribute(hero, "LUCK").unwrap();
    accepted(act(&mut game, "try_luck"));
    let tick = game.world().tick + 1;
    accepted(act(&mut game, "try_luck"));
    let rolled = luck(&game);
    accepted(game.undo(tick).unwrap());
    assert_ne!(luck(&game), rolled);
    accepted(act(&mut game, "try_luck"));
    assert_eq!(luck(&game), rolled, "undo is not a way to roll again");
}

#[test]
fn an_undo_is_recorded_and_nothing_leaves_the_timeline() {
    let mut game = seeded(1);
    act(&mut game, "wake_up");
    let uugh = id(&game, "uugh");
    let tick = game.world().tick + 1;
    let edit = Edit::Set {
        entity: uugh,
        attribute: "LIF".into(),
        value: Value::whole(1),
    };
    accepted(game.edit(edit, Some("ouch".into())).unwrap());
    let length = game.timeline().unwrap().len();
    let undoable = game.undoable().unwrap();
    assert_eq!(undoable[0].tick, tick);
    assert_eq!(undoable[0].what, "an edit by the GM: ouch");
    accepted(game.undo(tick).unwrap());
    assert_eq!(game.timeline().unwrap().len(), length + 1);
    let timeline = game.timeline().unwrap();
    let last = timeline.last().unwrap();
    assert_eq!(last.actor, "GM");
    let EntryKind::Undone { from, to, .. } = last.kind else {
        panic!("{:?}", last.kind);
    };
    assert_eq!((from, to), (tick, tick));
    assert_ne!(game.attribute(uugh, "LIF").unwrap(), Value::whole(1));
    // Ticks go on counting, so none is used twice.
    assert_eq!(game.world().tick, tick + 1);

    // An undo cannot be undone, and an undone tick is gone.
    let reason = match game.undo(tick).unwrap() {
        Outcome::Rejected { reason } => reason,
        other => panic!("{other:?}"),
    };
    assert!(
        reason.starts_with(&format!("Tick {tick} can no longer be undone.")),
        "{reason}"
    );
    assert!(game.undoable().unwrap().iter().all(|u| u.tick < tick));

    // The Event Log says so.
    let log = game.event_log();
    assert_eq!(log.last().unwrap(), "(The GM undid an edit by the GM.)");
}

#[test]
fn explain_leaves_out_what_was_undone() {
    let mut game = seeded(1);
    act(&mut game, "wake_up");
    let uugh = id(&game, "uugh");
    let tick = game.world().tick + 1;
    let edit = Edit::Set {
        entity: uugh,
        attribute: "LIF".into(),
        value: Value::whole(1),
    };
    accepted(game.edit(edit, None).unwrap());
    let gm = Viewer::gm(None);
    let history = |g: &Game<MemoryStorage>| g.history(uugh, "LIF", gm, None).unwrap().changes;
    assert_eq!(history(&game).len(), 1);
    accepted(game.undo(tick).unwrap());
    assert!(history(&game).is_empty());
}

#[test]
fn undo_goes_back_so_far_and_no_further_than_a_restart() {
    let mut game = seeded(1);
    act(&mut game, "wake_up");
    let uugh = id(&game, "uugh");
    for n in 0..(UNDO_LIMIT + 5) {
        let edit = Edit::Set {
            entity: uugh,
            attribute: "LIF".into(),
            value: Value::whole(i64::try_from(n).unwrap()),
        };
        accepted(game.edit(edit, None).unwrap());
    }
    assert_eq!(game.undoable().unwrap().len(), UNDO_LIMIT);
    game.restart().unwrap();
    assert!(game.undoable().unwrap().is_empty());
}

#[test]
fn undo_abandons_a_tick_stopped_at_a_prompt() {
    let asking = r#"
roll_tag "chance" {}
action "take_a_chance" {
  label = "Take a chance"
  actor = being
  roll "chance" {
    dice    = "1d6"
    tags    = [chance]
    against = self
  }
}
reaction "brace" {
  actor = being
  on    = engine.roll_made
  rolls = [chance]
  when  = trigger.roll.against == self
  label = "Brace?"
}
"#;
    let mut game = support::world(&format!("{DICE}{asking}"), 1);
    accepted(act(&mut game, "try_luck"));
    let tick = game.world().tick;
    act(&mut game, "take_a_chance");
    assert!(game.prompt().is_some(), "no Prompt came");
    accepted(game.undo(*tick).unwrap());
    assert!(game.prompt().is_none());
    assert!(game.world().stopped.is_none());
    assert!(game.stopped_run().is_empty());
}
