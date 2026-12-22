//! Pictures shown to players, and portraits (see Assets in a
//! world in docs/server/api-server.md): GM edits on the Timeline, told by the Log to
//! those shown alone, and a portrait never sent for what a viewer cannot
//! see.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::{Edit, ShownTo};
use charming_rpg_engine::{Outcome, Viewer};

mod support;
use support::{accepted, id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}

entity_type "being" {}

entity_type "lurker" {
  visible = false
}

scenario "hall" {
  name    = "Hall"
  version = "1"
  system  = s
  players = [ann, bob]
  gm      = "manual"
}

entity "ann" {
  type = being
  name = "Ann"
}

entity "bob" {
  type = being
  name = "Bob"
}

entity "villain" {
  type = lurker
  name = "The villain"
}
"#;

/// Why an edit was refused, as it was applied.
fn refused(outcome: Outcome) -> String {
    match outcome {
        Outcome::Rejected { reason } | Outcome::Halted { reason } => reason,
        other => panic!("{other:?}"),
    }
}

fn show(asset: u64, label: &str, to: Option<Vec<charming_rpg_engine::world::EntityId>>) -> Edit {
    Edit::Show {
        asset,
        label: label.into(),
        to,
    }
}

#[test]
fn a_picture_shown_to_one_seat_is_theirs_alone_until_everyone_is_shown() {
    let mut game = world(GAME, 1);
    let (ann, bob) = (id(&game, "ann"), id(&game, "bob"));
    let (as_ann, as_bob) = (Viewer::player(Some(ann)), Viewer::player(Some(bob)));
    let before = game.timeline().unwrap().last().unwrap().id;
    accepted(
        game.edit(show(9, "The letter", Some(vec![ann])), None)
            .unwrap(),
    );

    let shown: Vec<u64> = game.shown_to(as_ann).iter().map(|(a, _)| *a).collect();
    assert_eq!(shown, [9]);
    assert!(game.shown_to(as_bob).is_empty());
    assert!(game.may_have_asset(9, as_ann));
    assert!(!game.may_have_asset(9, as_bob));
    assert_eq!(
        game.event_log_after_for(before, as_ann),
        ["The GM shows a picture: The letter."]
    );
    assert_eq!(
        game.event_log_after_for(before, as_bob),
        Vec::<String>::new()
    );
    // Bob is not told it was done
    let entries: Vec<u64> = game
        .timeline_after(before)
        .unwrap()
        .iter()
        .map(|e| e.id)
        .collect();
    assert!(entries.iter().all(|e| game.secret_entry(*e)));

    // Shown to Bob too, then everyone, it is newest first
    accepted(
        game.edit(show(9, "The letter", Some(vec![bob])), None)
            .unwrap(),
    );
    assert_eq!(game.world().shown[&9].to, ShownTo::Seats([ann, bob].into()));
    accepted(game.edit(show(4, "The fen", None), None).unwrap());
    let shown: Vec<u64> = game.shown_to(as_bob).iter().map(|(a, _)| *a).collect();
    assert_eq!(shown, [4, 9]);

    // Taken back from Ann, the letter is Bob's; from everyone, nobody's
    accepted(
        game.edit(
            Edit::Hide {
                asset: 9,
                from: Some(vec![ann]),
            },
            None,
        )
        .unwrap(),
    );
    assert_eq!(game.shown_to(as_ann).len(), 1);
    accepted(
        game.edit(
            Edit::Hide {
                asset: 4,
                from: None,
            },
            None,
        )
        .unwrap(),
    );
    assert!(game.shown_to(as_ann).is_empty());
    let said = refused(
        game.edit(
            Edit::Hide {
                asset: 4,
                from: None,
            },
            None,
        )
        .unwrap(),
    );
    assert!(said.contains("not shown to anyone"), "{said}");

    // Only to a seat
    let villain = id(&game, "villain");
    let said = refused(
        game.edit(show(9, "The letter", Some(vec![villain])), None)
            .unwrap(),
    );
    assert!(said.contains("is not a seat"), "{said}");
}

#[test]
fn a_portrait_is_seen_with_what_it_is_of() {
    let mut game = world(GAME, 1);
    let (ann, bob, villain) = (id(&game, "ann"), id(&game, "bob"), id(&game, "villain"));
    let as_ann = Viewer::player(Some(ann));
    let portrait = |entity, asset| Edit::Portrait {
        entity,
        asset,
        label: "A face".into(),
    };
    accepted(game.edit(portrait(villain, Some(5)), None).unwrap());
    accepted(game.edit(portrait(bob, Some(6)), None).unwrap());
    assert_eq!(game.portrait_of(villain, Viewer::gm(None)), Some(5));
    assert_eq!(
        game.portrait_of(villain, as_ann),
        None,
        "she cannot see the villain"
    );
    assert!(!game.may_have_asset(5, as_ann));
    assert_eq!(game.portrait_of(bob, as_ann), Some(6));
    assert_eq!(game.portraits_seen(as_ann), [(bob, 6)]);

    // A player chooses their own character's, and nobody else's
    let before = game.timeline().unwrap().last().unwrap().id;
    accepted(
        game.set_portrait(ann, Some(7), "Ann by the fire".into(), as_ann)
            .unwrap(),
    );
    assert_eq!(game.portrait_of(ann, as_ann), Some(7));
    let by_ann = game
        .timeline_after(before)
        .unwrap()
        .iter()
        .any(|e| matches!(e.kind, EntryKind::Edited { by: Some(by), .. } if by == ann));
    assert!(by_ann, "on the Timeline as hers");
    let set_by_ann = game
        .timeline_after(before)
        .unwrap()
        .iter()
        .any(|e| matches!(e.kind, EntryKind::PortraitSet { .. }) && e.actor == "Ann");
    assert!(set_by_ann, "its portrait, by her too");
    let theirs = game
        .set_portrait(bob, Some(7), "Mine".into(), as_ann)
        .unwrap();
    assert!(matches!(theirs, Outcome::Rejected { .. }), "{theirs:?}");

    // Undone as any edit is
    let tick = game.world().tick;
    accepted(game.undo(*tick).unwrap());
    assert_eq!(game.portrait_of(ann, as_ann), None);
    accepted(game.edit(portrait(bob, None), None).unwrap());
    let said = refused(game.edit(portrait(bob, None), None).unwrap());
    assert!(said.contains("has no portrait"), "{said}");
}
