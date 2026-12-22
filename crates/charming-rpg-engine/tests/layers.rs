//! A world made with Content Layers: what it records of them, and Explain
//! naming the patch which gave a value (see Content Layers in docs/dsl/content-layers.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::Layers;
use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_engine::Game;
use charming_rpg_engine::Viewer;
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::{Edit, Value};

mod support;
use support::{content, id};

fn layered(under: &[&str], over: &[&str]) -> charming_rpg_dsl::model::GameDefinition {
    let layers = Layers {
        under: under.iter().map(|l| content(l)).collect(),
        over: over.iter().map(|l| content(l)).collect(),
    };
    charming_rpg_dsl::load_game_with(
        &content("systems/uugh"),
        &content("scenarios/morning_bonk"),
        &layers,
    )
    .unwrap_or_else(|f| panic!("{}", f.render()))
}

fn number(game: &Game<MemoryStorage>, key: &str, attr: &str) -> String {
    match game.attribute(id(game, key), attr).unwrap() {
        Value::Number(n) => n.to_string(),
        other => panic!("{other:?}"),
    }
}

fn bonk(under: &[&str], over: &[&str]) -> Game<MemoryStorage> {
    let layers = Layers {
        under: under.iter().map(|l| content(l)).collect(),
        over: over.iter().map(|l| content(l)).collect(),
    };
    let defs = charming_rpg_dsl::load_game_with(
        &content("systems/uugh"),
        &content("scenarios/morning_bonk"),
        &layers,
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    Game::create_seeded(defs, MemoryStorage::default(), Box::new(FixedClock(0)), 1).unwrap()
}

#[test]
fn a_world_records_the_layers_it_is_made_with() {
    let game = bonk(&["layers/house_rules"], &["layers/fierce_rabbit"]);
    let layers = game
        .timeline()
        .unwrap()
        .iter()
        .find_map(|e| match &e.kind {
            EntryKind::LayersChanged { layers } => Some(layers.clone()),
            _ => None,
        })
        .unwrap();
    let named: Vec<(&str, &str, bool)> = layers
        .iter()
        .map(|l| (l.id.as_str(), l.version.as_str(), l.over))
        .collect();
    assert_eq!(
        named,
        [
            ("house_rules", "0.1.0", false),
            ("fierce_rabbit", "0.1.0", true)
        ]
    );
    assert!(layers.iter().all(|l| l.hash.len() == 64));

    // A world with none says nothing of them
    let plain = bonk(&[], &[]);
    assert!(
        !plain
            .timeline()
            .unwrap()
            .iter()
            .any(|e| matches!(e.kind, EntryKind::LayersChanged { .. }))
    );
}

#[test]
fn the_house_rules_play() {
    let game = bonk(&["layers/house_rules"], &["layers/fierce_rabbit"]);
    let stone = id(&game, "stone");
    let rabbit = id(&game, "rabbit");
    let number = |id, attr| match game.attribute(id, attr).unwrap() {
        Value::Number(n) => n.to_string(),
        other => panic!("{other:?}"),
    };
    assert_eq!(number(stone, "BONK"), "2");
    assert_eq!(number(rabbit, "STR"), "2");
    assert!(game.definition().definition("big_bone").is_some());
}

/// A row a layer adds to a game's table, a homebrew item, is known by the
/// layer, value by value, as Explain names it (see Content Layers in
/// DSL.md).
#[test]
fn what_a_layer_adds_to_a_table_is_known_by_the_layer() {
    let game = bonk(&["layers/house_rules"], &[]);
    let defs = game.definition();
    let bone = defs.definition("big_bone").unwrap();
    let (_, bonk) = bone.values.iter().find(|(n, _)| n == "BONK").unwrap();
    let added = defs.added_by(bonk.span.unwrap()).unwrap();
    assert_eq!(added.name, "House Rules");
    // The game's own rows are no layer's
    let club = defs.definition("tree_branch").unwrap();
    let (_, bonk) = club.values.iter().find(|(n, _)| n == "BONK").unwrap();
    assert!(defs.added_by(bonk.span.unwrap()).is_none());
}

#[test]
fn explain_names_the_patch_which_gave_a_value() {
    let game = bonk(&["layers/house_rules"], &["layers/fierce_rabbit"]);
    let stone = game
        .explain(id(&game, "stone"), "BONK", Viewer::gm(None))
        .unwrap();
    let by = stone.set_by.unwrap();
    assert_eq!(by.layer.as_deref(), Some("House Rules"));
    assert_eq!(by.patch.as_deref(), Some("harder_stones"));
    assert_eq!(by.was.as_deref(), Some("1"));

    let rabbit = game
        .explain(id(&game, "rabbit"), "STR", Viewer::gm(None))
        .unwrap();
    let by = rabbit.set_by.unwrap();
    assert_eq!(by.layer.as_deref(), Some("Fierce Rabbit"));
    assert_eq!(by.patch.as_deref(), Some("stronger_rabbit"));
    assert_eq!(by.was.as_deref(), Some("0"));

    // What no patch gave says nothing of one
    let uugh = game
        .explain(id(&game, "uugh"), "STR", Viewer::gm(None))
        .unwrap();
    assert!(uugh.set_by.is_none());
}

#[test]
fn layers_change_in_play_and_untouched_values_follow_them() {
    let mut game = bonk(&[], &[]);
    // The GM had set the rabbit's Strength, which play keeps
    let set = Edit::Set {
        entity: id(&game, "rabbit"),
        attribute: "STR".into(),
        value: Value::Number(Decimal::from_thousandths(1000)),
    };
    game.edit(set, None).unwrap();

    let next = layered(&["layers/house_rules"], &["layers/fierce_rabbit"]);
    let preview = game.check_layers(next.clone());
    assert!(preview.problems.is_empty(), "{:?}", preview.problems);
    assert_eq!(
        preview.changed,
        [
            "Shiny shell's TAGS goes from lucky to lucky, throwable",
            "Stone's BONK goes from 1 to 2"
        ]
    );
    // Nothing changed by looking
    assert_eq!(number(&game, "stone", "BONK"), "1");

    let done = game.change_layers(next).unwrap();
    assert_eq!(done.changed, preview.changed);
    assert_eq!(number(&game, "stone", "BONK"), "2");
    assert_eq!(number(&game, "rabbit", "STR"), "1");
    assert!(game.definition().definition("big_bone").is_some());
    assert_eq!(game.world().chapter, 1);
    let last = game
        .timeline()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            EntryKind::LayersChanged { layers } => Some(layers.len()),
            _ => None,
        });
    assert_eq!(last, Some(2));
    let why = game
        .explain(id(&game, "stone"), "BONK", Viewer::gm(None))
        .unwrap();
    assert_eq!(why.set_by.unwrap().patch.as_deref(), Some("harder_stones"));

    // And back again, with none
    let plain = game.check_layers(layered(&[], &[]));
    assert_eq!(
        plain.changed,
        [
            "Shiny shell's TAGS goes from lucky, throwable to lucky",
            "Stone's BONK goes from 2 to 1"
        ]
    );
}

#[test]
fn changing_layers_keeps_the_scenario() {
    let game = bonk(&[], &[]);
    let other =
        charming_rpg_dsl::load_game(&content("systems/uugh"), &content("scenarios/next_morning"))
            .unwrap_or_else(|f| panic!("{}", f.render()));
    let report = game.check_layers(other);
    assert!(
        report
            .problems
            .iter()
            .any(|p| p.contains("Changing the house rules keeps the scenario")),
        "{:?}",
        report.problems
    );
}
