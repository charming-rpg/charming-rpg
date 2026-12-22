//! Pages kept (see Pages kept in docs/engine/ticks.md): a seat's page is built again
//! only once something it read has changed, and is then the same as a page
//! built afresh. Random walks through every test game, by actions, turns,
//! time, statuses, swaps, the GM's edits and moves, undo and restarts, ask
//! for every page each seat and the GM have after each step, and compare
//! each with the same page built afresh. A debug build also builds every
//! page it keeps again, and compares them, wherever a test asks for one.
//!
//! `CHARMING_FUZZ_CASES` and `CHARMING_FUZZ_SEED` make a longer run by hand.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

#[path = "../../charming-rpg-dsl/tests/support/mod.rs"]
mod fuzz;
mod support;
#[path = "support/walk.rs"]
mod walk;

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::Answerer;
use charming_rpg_engine::world::{Edit, EntityId, Value};
use charming_rpg_engine::{Game, Viewer};

use fuzz::{Rng, cases, seed};
use support::pages::compare;
use walk::{GAMES, new_world, step};

type Played = Game<MemoryStorage>;

#[test]
fn every_page_kept_is_the_page_built_afresh() {
    let walks = cases(1);
    let mut kept = 0;
    for (system, scenario) in GAMES {
        for case in 0..walks {
            let seed = seed().wrapping_add(case as u64);
            let mut game = new_world(system, scenario, seed);
            let mut rng = Rng::new(seed);
            compare(&game, "starting", scenario);
            let mut last = Vec::new();
            for _ in 0..30 {
                let did = step(&mut game, &mut rng);
                last.push(did);
                compare(&game, &format!("{last:?}"), scenario);
                if last.len() > 4 {
                    last.remove(0);
                }
            }
            kept += game.page_counts().kept;
        }
    }
    // Pages were kept, so what is compared is what keeping gives
    assert!(kept > 0, "no page was kept");
}

/// What a seat's page is, and whether it was kept or built.
fn sheet_of(game: &Played, id: EntityId) -> (String, bool) {
    let before = game.page_counts();
    let viewer = Viewer::player(Some(id));
    let sheet = game.sheet_for("runner", id, None, viewer).unwrap();
    let kept = game.page_counts().kept > before.kept;
    (format!("{sheet:?}"), kept)
}

#[test]
fn a_seat_whose_page_cannot_have_changed_keeps_it() {
    let mut game = new_world("Kinetic Campus", "campus_rivals", 1);
    let seats = game.seats();
    let (ren, sam) = (seats[0], seats[1]);
    let (ren_was, _) = sheet_of(&game, ren);
    let (sam_was, _) = sheet_of(&game, sam);
    // The GM changes one runner: the other's page is kept, hers is not
    let set = Edit::Set {
        entity: ren,
        attribute: "MOXIE".into(),
        value: Value::whole(9),
    };
    game.edit(set, None).unwrap();
    let (ren_now, ren_kept) = sheet_of(&game, ren);
    let (sam_now, sam_kept) = sheet_of(&game, sam);
    assert!(
        !ren_kept && ren_now != ren_was,
        "the sheet changed is built again"
    );
    assert!(sam_kept && sam_now == sam_was, "the other is kept");
    // And asked for again, with nothing changed, both are kept
    assert!(sheet_of(&game, ren).1 && sheet_of(&game, sam).1);
}

const TURNS: &str = r#"
system "s" {
  name    = "S"
  version = "1"

  turns {
    mode    = "encounter"
    from    = hero
    actions = 0
    roll "initiative" {
      dice = "1d20"
    }
  }
}
entity_type "place" {}
entity_type "hero" {
  attribute "AC" {
    type    = number
    default = 12
  }
}
status "shielded" {
  applies_to = hero
  label      = "Shielded"
  bonus {
    AC = 2
  }
}
sheet "hero" {
  subject_type = hero
  page "main" {
    label = "Main"
    group "g" {
      row "ac" {
        value = subject.AC
      }
      row "up" {
        value = has_turn(subject) ? "up" : "waiting"
      }
      row "fighting" {
        value = in_encounter(subject) ? "fighting" : "at peace"
      }
    }
  }
}
scenario "t" {
  name    = "T"
  system  = s
  players = [ann, bel, cai]
}
entity "hall" {
  type = place
}
entity "ann" {
  type     = hero
  name     = "Ann"
  location = hall
}
entity "bel" {
  type     = hero
  name     = "Bel"
  location = hall
}
entity "cai" {
  type     = hero
  name     = "Cai"
  location = hall
}
"#;

/// Which heroes' sheets were kept, of all three asked for.
fn kept_sheets(game: &Played) -> Vec<bool> {
    game.seats()
        .into_iter()
        .map(|id| {
            let before = game.page_counts().kept;
            game.sheet_for("hero", id, None, Viewer::player(Some(id)))
                .unwrap();
            game.page_counts().kept > before
        })
        .collect()
}

#[test]
fn a_turn_or_a_status_builds_again_only_the_sheets_it_changes() {
    let mut game = support::world(TURNS, 1);
    kept_sheets(&game);
    // An encounter starting changes what every sheet says
    game.set_encounter(true, None).unwrap();
    assert_eq!(kept_sheets(&game), [false, false, false]);
    compare(&game, "the encounter starting", "t");
    let order: Vec<EntityId> = game
        .world()
        .time
        .turns
        .as_ref()
        .unwrap()
        .slots
        .iter()
        .map(|s| s.rolled_by)
        .collect();
    // A turn ending changes the sheets of whose turn it was and is, and the
    // turn order changing nothing else, the third is kept
    kept_sheets(&game);
    game.end_turn(None, Answerer::Gm).unwrap();
    let seats = game.seats();
    let kept = kept_sheets(&game);
    for (seat, kept) in seats.iter().zip(kept) {
        let moved = *seat == order[0] || *seat == order[1];
        assert_eq!(kept, !moved, "{seat:?} in the order {order:?}");
    }
    compare(&game, "a turn ending", "t");
    // A status on one changes that one's sheet alone
    kept_sheets(&game);
    let shield = Edit::StartStatus {
        until: None,
        entity: seats[1],
        status: "shielded".into(),
        lasts: None,
        anyway: false,
        source: None,
    };
    game.edit(shield, None).unwrap();
    assert_eq!(kept_sheets(&game), [true, false, true]);
    compare(&game, "a status starting", "t");
}

/// A server counts the pages of each kind once: what was built and what was
/// kept since it last asked, and nothing to say once it has.
#[test]
fn pages_are_counted_by_kind_once() {
    let mut game = new_world("Kinetic Campus", "campus_rivals", 1);
    let ren = game.seats()[0];
    let viewer = Viewer::player(Some(ren));
    assert!(game.take_page_counts().is_empty());
    game.sheet_for("runner", ren, None, viewer).unwrap();
    game.sheet_for("runner", ren, None, viewer).unwrap();
    game.actions_for(ren);
    let said = game.take_page_counts();
    let of = |kind: &str| said.iter().find(|(k, _)| *k == kind).map(|(_, c)| *c);
    let sheets = of("sheet").expect("sheets");
    assert_eq!((sheets.built, sheets.kept), (1, 1));
    assert_eq!(of("actions").map(|c| c.built), Some(1));
    assert!(
        said.windows(2).all(|w| w[0].0 < w[1].0),
        "in order of kind: {said:?}"
    );
    // Counted once: the totals go on, and nothing is left to say
    assert!(game.take_page_counts().is_empty());
    assert_eq!(game.page_counts().kept, 1);
    // A change is built again, and said as it is
    let set = Edit::Set {
        entity: ren,
        attribute: "MOXIE".into(),
        value: Value::whole(9),
    };
    game.edit(set, None).unwrap();
    game.sheet_for("runner", ren, None, viewer).unwrap();
    let again = game.take_page_counts();
    assert_eq!(
        again
            .iter()
            .find(|(k, _)| *k == "sheet")
            .map(|(_, c)| (c.built, c.kept)),
        Some((1, 0))
    );
}
