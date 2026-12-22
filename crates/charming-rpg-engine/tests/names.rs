//! Names told apart: the second of a name made to stand on a map is
//! numbered as it is made, and the GM renames anything (see Names told
//! apart in docs/engine/worlds.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::{Edit, EntityId};
use charming_rpg_engine::{Game, NumberedName, Outcome, Viewer};

mod support;
use support::{id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}

entity_type "place" {
  is_map = true
}

entity_type "creature" {
  token {
    stops = ["move"]
  }
}

entity_type "coin" {}

entity_type "lurker" {
  visible = false
  token {
    stops = ["move"]
  }
}

definition "goblin" {
  type = creature
  name = "Goblin"
}

definition "copper" {
  type = coin
  name = "Copper"
}

scenario "t" {
  name   = "T"
  system = s
  player = hero
}

map "cave" {
  type    = place
  name    = "Cave"
  grid    = "square"
  columns = 8
  rows    = 3
  scale   = 5
}

entity "hero" {
  type     = creature
  name     = "Hero"
  location = cave
  at       = point(0, 0)
}

entity "goblin_a" {
  definition = goblin
  location   = cave
  at         = point(1, 0)
}

entity "goblin_b" {
  definition = goblin
  location   = cave
  at         = point(2, 0)
}

entity "shade_a" {
  type     = lurker
  name     = "Shade"
  location = cave
  at       = point(5, 0)
}

entity "shade_b" {
  type     = lurker
  name     = "Shade"
  location = cave
  at       = point(6, 0)
}

entity "copper_a" {
  definition = copper
  location   = cave
}

entity "copper_b" {
  definition = copper
  location   = cave
}
"#;

fn game() -> Game<MemoryStorage> {
    world(GAME, 1)
}

fn goblin(game: &mut Game<MemoryStorage>) -> EntityId {
    let outcome = game
        .edit(
            Edit::Create {
                description: None,
                key: None,
                name: "Goblin".into(),
                entity_type: None,
                definition: Some("goblin".into()),
                location: Some(id(game, "cave")),
                holder: None,
                values: BTreeMap::new(),
            },
            None,
        )
        .unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    game.world().entities.iter().map(|e| e.id).max().unwrap()
}

fn rename(game: &mut Game<MemoryStorage>, entity: EntityId, name: &str) -> Outcome {
    game.edit(
        Edit::Rename {
            entity,
            name: name.into(),
        },
        None,
    )
    .unwrap()
}

fn refused(outcome: &Outcome) -> &str {
    match outcome {
        Outcome::Halted { reason } | Outcome::Rejected { reason } => reason,
        other => panic!("it was not refused: {other:?}"),
    }
}

#[test]
fn the_second_of_a_name_on_a_map_is_numbered_as_the_world_is_made() {
    let game = game();
    assert_eq!(game.name(id(&game, "goblin_a")), "Goblin");
    assert_eq!(game.name(id(&game, "goblin_b")), "Goblin 2");
    // What stands on no map, such as coins, keeps its name
    assert_eq!(game.name(id(&game, "copper_a")), "Copper");
    assert_eq!(game.name(id(&game, "copper_b")), "Copper");
}

#[test]
fn one_made_later_goes_on_counting_and_no_number_is_given_twice() {
    let mut game = game();
    let third = goblin(&mut game);
    assert_eq!(game.name(third), "Goblin 3");
    assert!(game.timeline().unwrap().iter().any(|e| matches!(
        &e.kind,
        EntryKind::EntityCreated { name, .. } if name == "Goblin 3"
    )));
    game.edit(Edit::Remove { entity: third }, None).unwrap();
    let fourth = goblin(&mut game);
    assert_eq!(game.name(fourth), "Goblin 4");
}

/// The page's Add with a number is a batch of creates: one tick, each made
/// and numbered as one is, and one Undo takes them all back.
#[test]
fn several_made_in_one_edit_are_numbered_and_come_back_together() {
    let mut game = game();
    let before = *game.world().tick;
    let cave = id(&game, "cave");
    let made = |key: &str| Edit::Create {
        description: None,
        key: Some(key.into()),
        name: "Goblin".into(),
        entity_type: None,
        definition: Some("goblin".into()),
        location: Some(cave),
        holder: None,
        values: BTreeMap::new(),
    };
    let outcome = game
        .edit(
            Edit::Batch {
                edits: vec![made("pack"), made("pack_2"), made("pack_3")],
            },
            None,
        )
        .unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(*game.world().tick, before + 1);
    let names: Vec<_> = ["pack", "pack_2", "pack_3"]
        .iter()
        .map(|k| game.name(id(&game, k)))
        .collect();
    assert_eq!(names, ["Goblin 3", "Goblin 4", "Goblin 5"]);

    // One of them taken by a key already used refuses the whole batch
    let again = game
        .edit(
            Edit::Batch {
                edits: vec![made("fresh"), made("pack")],
            },
            None,
        )
        .unwrap();
    assert!(!matches!(again, Outcome::Accepted { .. }), "{again:?}");
    assert!(game.world().by_key("fresh").is_none());

    game.undo(before + 1).unwrap();
    assert!(game.world().by_key("pack").is_none());
    assert!(game.world().by_key("pack_3").is_none());
}

#[test]
fn the_gm_renames_anything_and_its_number_goes() {
    let mut game = game();
    let second = id(&game, "goblin_b");
    let outcome = rename(&mut game, second, " Snaggle ");
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(game.name(second), "Snaggle");
    assert!(game.timeline().unwrap().iter().any(|e| matches!(
        &e.kind,
        EntryKind::Renamed { before, after } if before == "Goblin 2" && after == "Snaggle"
    )));
    // A name the GM gives is not numbered, even one already had, and the
    // count goes on from where it was
    rename(&mut game, second, "Goblin");
    assert_eq!(game.name(second), "Goblin");
    let third = goblin(&mut game);
    assert_eq!(game.name(third), "Goblin 3");

    let copper = id(&game, "copper_a");
    rename(&mut game, copper, "Lucky penny");
    assert_eq!(game.name(copper), "Lucky penny");
}

#[test]
fn a_rename_to_nothing_or_to_the_same_name_is_refused() {
    let mut game = game();
    let first = id(&game, "goblin_a");
    assert_eq!(
        refused(&rename(&mut game, first, "  ")),
        "a name cannot be empty"
    );
    assert_eq!(
        refused(&rename(&mut game, first, "Goblin")),
        "It is already called Goblin."
    );
    assert_eq!(game.name(first), "Goblin");
}

/// The summary lists the numbered names a viewer can see, each with its
/// plain form, for a page which hides the numbers; a token's label carries
/// the number, so two goblins on a map are "Go" and "Go2".
#[test]
fn a_viewer_is_told_the_numbered_names_they_can_see_and_tokens_carry_them() {
    let game = game();
    let goblin = NumberedName {
        name: "Goblin 2".into(),
        plain: "Goblin".into(),
    };
    let shade = NumberedName {
        name: "Shade 2".into(),
        plain: "Shade".into(),
    };
    let hero = Viewer::player(Some(id(&game, "hero")));
    assert_eq!(
        game.summary_as(hero).numbered,
        std::slice::from_ref(&goblin)
    );
    assert_eq!(game.summary_as(Viewer::gm(None)).numbered, [goblin, shade]);

    let map = game
        .map_for(id(&game, "cave"), Viewer::gm(None))
        .unwrap()
        .unwrap();
    let label = |key: &str| {
        let token = map.tokens.iter().find(|t| t.id == id(&game, key)).unwrap();
        token.label.clone()
    };
    assert_eq!(label("goblin_a"), "Go");
    assert_eq!(label("goblin_b"), "Go2");
}

/// Tokens which would read alike, "Br" for Brannoc and Bramble, are given
/// more letters of their names, by a rule which reads only the names; those
/// told apart already are left as they are.
#[test]
fn tokens_with_the_same_initials_are_told_apart_by_more_letters() {
    let extra = r#"
entity "brannoc" {
  type     = creature
  name     = "Brannoc"
  location = cave
  at       = point(3, 1)
}

entity "bramble" {
  type     = creature
  name     = "Bramble"
  location = cave
  at       = point(4, 1)
}

entity "bronwen" {
  type     = creature
  name     = "Bronwen"
  location = cave
  at       = point(5, 1)
}
"#;
    let game = world(&format!("{GAME}{extra}"), 1);
    let map = game
        .map_for(id(&game, "cave"), Viewer::gm(None))
        .unwrap()
        .unwrap();
    let label = |key: &str| {
        let token = map.tokens.iter().find(|t| t.id == id(&game, key)).unwrap();
        token.label.clone()
    };
    assert_eq!(label("brannoc"), "Bran");
    assert_eq!(label("bramble"), "Bram");
    assert_eq!(label("bronwen"), "Bron");
    // Already apart, so as they were
    assert_eq!(label("hero"), "He");
    assert_eq!(label("goblin_a"), "Go");
    assert_eq!(label("goblin_b"), "Go2");
}

/// Labels which differ only by case, "BA" for Bryn Ashford and "Ba" for a
/// Bandit, read alike, so are told apart as those which are the same are.
#[test]
fn tokens_whose_initials_differ_only_by_case_are_told_apart() {
    let extra = r#"
entity "bryn" {
  type     = creature
  name     = "Bryn Ashford"
  location = cave
  at       = point(3, 1)
}

entity "bandit" {
  type     = creature
  name     = "Bandit"
  location = cave
  at       = point(4, 1)
}
"#;
    let game = world(&format!("{GAME}{extra}"), 1);
    let map = game
        .map_for(id(&game, "cave"), Viewer::gm(None))
        .unwrap()
        .unwrap();
    let label = |key: &str| {
        let token = map.tokens.iter().find(|t| t.id == id(&game, key)).unwrap();
        token.label.clone()
    };
    assert_eq!(label("bryn"), "Bry");
    assert_eq!(label("bandit"), "Ban");
}
