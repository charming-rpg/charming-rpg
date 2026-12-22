//! A game stored in SQLite can be resumed and finished.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see Worlds in docs/engine/worlds.md, Engine Behaviour)

use std::path::PathBuf;

use charming_rpg_engine::storage::{FixedClock, Storage, Undo};
use charming_rpg_engine::world::{Edit, Instance, Location, Made, ZoneGiven, ZoneSpent};
use charming_rpg_engine::{Game, Outcome};
use charming_rpg_storage::SqliteStorage;

fn content(dir: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(dir)
}

fn take(game: &mut Game<SqliteStorage>, label: &str) {
    let option = game
        .actions()
        .into_iter()
        .find(|o| o.label == label || o.label.starts_with(&format!("{label} (")))
        .unwrap_or_else(|| panic!("no action {label}"));
    let outcome = game.submit(&option.action, &option.inputs).unwrap();
    assert!(
        matches!(outcome, Outcome::Accepted { .. }),
        "{label}: {outcome:?}"
    );
}

#[test]
fn a_game_quit_part_way_can_be_resumed_and_finished() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let path = dir.join("world.db");

    let defs =
        charming_rpg_dsl::load_game(&content("systems/uugh"), &content("scenarios/morning_bonk"))
            .unwrap();
    let mut game = Game::create(
        defs.clone(),
        SqliteStorage::create_file(&path).unwrap(),
        Box::new(FixedClock(0)),
    )
    .unwrap();
    take(&mut game, "Wake up");
    take(&mut game, "Pick up Tree branch");
    let hit = game
        .actions()
        .into_iter()
        .find(|o| o.action == "go_to")
        .unwrap();
    game.submit(&hit.action, &hit.inputs).unwrap();
    let timeline_before = game.timeline().unwrap().to_vec();
    drop(game);

    assert!(
        SqliteStorage::create_file(&path).is_err(),
        "an existing world file is never overwritten"
    );
    // Opening never makes a file, so a world removed as it is opened stays
    // gone.
    let missing = dir.join("missing.db");
    let refused = SqliteStorage::open_file(&missing).err().unwrap();
    assert!(refused.0.contains("does not exist"), "{refused:?}");
    assert!(!missing.exists());

    let mut resumed = Game::resume(
        SqliteStorage::open_file(&path).unwrap(),
        Box::new(FixedClock(0)),
    )
    .unwrap();
    assert_eq!(
        resumed.definition(),
        &defs,
        "the stored definitions are used, unchanged"
    );
    assert_eq!(
        &resumed.timeline().unwrap()[..timeline_before.len()],
        timeline_before.as_slice()
    );
    let branch = resumed.by_key("branch").unwrap();
    assert_eq!(
        resumed
            .world()
            .entity(branch)
            .unwrap()
            .location
            .as_ref()
            .unwrap()
            .holder(),
        Some("hand")
    );
    take(&mut resumed, "Pick up Stone");
    take(&mut resumed, "Hold Stone");
    take(&mut resumed, "Throw Stone at Rabbit");
    assert_eq!(resumed.ended().as_deref(), Some("Uugh eat tonight!"));
    drop(resumed);

    let finished = Game::resume(
        SqliteStorage::open_file(&path).unwrap(),
        Box::new(FixedClock(0)),
    )
    .unwrap();
    assert_eq!(finished.ended().as_deref(), Some("Uugh eat tonight!"));
}

#[test]
fn a_world_file_keeps_its_maps_positions_and_numbers() {
    let text = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {
  is_map = true
}
entity_type "being" {
  token {
    stops = ["move"]
  }
}
map "cave" {
  type    = place
  grid    = "hex"
  columns = 6
  rows    = 6
  scale   = 5
  orientation = "flat"
  layer "notes" {
    mark {
      at   = point(1, 1)
      text = "Here"
    }
  }
  wall {
    points = [[1, 1, 2]]
  }
}
entity "uugh" {
  type     = being
  name     = "Uugh"
  location = cave
  at       = point(2, 1)
  facing   = 120
}
entity "uugh_too" {
  type     = being
  name     = "Uugh"
  location = cave
  at       = point(3, 1)
}
scenario "t" {
  name   = "T"
  system = "s"
  player = uugh
}
"#;
    let defs = charming_rpg_dsl::load_sources(&[("game.charmrpg", text)], true)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("world.db");
    let storage = SqliteStorage::create_file(&path).unwrap();
    let game = Game::create_seeded(defs, storage, Box::new(FixedClock(0)), 1).unwrap();
    let before = game.world().clone();
    drop(game);

    let storage = SqliteStorage::open_file(&path).unwrap();
    let game = Game::resume(storage, Box::new(FixedClock(0))).unwrap();
    assert_eq!(game.world(), &before);
    assert_eq!(game.world().maps.len(), 1);
    // And the number which tells two of one name apart
    let second = game.world().by_key("uugh_too").unwrap().id;
    assert_eq!(game.name(second), "Uugh 2");
    drop(game);
}

#[test]
fn the_gms_choice_of_free_move_and_notes_for_them_are_kept() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let path = dir.join("world.db");
    let defs =
        charming_rpg_dsl::load_game(&content("systems/uugh"), &content("scenarios/morning_bonk"))
            .unwrap();
    let mut game = Game::create(
        defs,
        SqliteStorage::create_file(&path).unwrap(),
        Box::new(FixedClock(0)),
    )
    .unwrap();
    game.edit(Edit::FreeMove { on: Some(false) }, None).unwrap();
    drop(game);
    let game = Game::resume(
        SqliteStorage::open_file(&path).unwrap(),
        Box::new(FixedClock(0)),
    )
    .unwrap();
    assert_eq!(game.world().free_move, Some(false));
    assert_eq!(game.free_move_is().set_by, "gm");
    drop(game);
}

#[test]
fn instances_are_stored_with_the_world() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let path = dir.join("world.db");

    let defs =
        charming_rpg_dsl::load_game(&content("systems/uugh"), &content("scenarios/morning_bonk"))
            .unwrap();
    let storage = SqliteStorage::create_file(&path).unwrap();
    let game = Game::create_seeded(defs, storage, Box::new(FixedClock(0)), 1).unwrap();
    let mut world = game.world().clone();
    assert!(world.instances.is_empty());
    world.instances.push(Instance {
        id: charming_rpg_engine::world::EntityId(99),
        status: "sheep".to_string(),
        target: game.player().unwrap(),
        source: None,
        source_name: String::new(),
        use_id: 1,
        started: 0,
        due: Some(12),
        bonuses: Vec::new(),
        sustain: None,
        waits: vec![0],
        ends: Vec::new(),
    });
    let wanted = world.instances.clone();
    drop(game);
    let mut storage = SqliteStorage::open_file(&path).unwrap();
    storage.commit(&world, &[]).unwrap();
    drop(storage);

    let storage = SqliteStorage::open_file(&path).unwrap();
    let game = Game::resume(storage, Box::new(FixedClock(0))).unwrap();
    assert_eq!(game.world().instances, wanted);
}

#[test]
fn what_is_kept_up_and_what_zones_have_fired_for_are_stored_with_the_world() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let path = dir.join("world.db");

    let defs =
        charming_rpg_dsl::load_game(&content("systems/uugh"), &content("scenarios/morning_bonk"))
            .unwrap();
    let storage = SqliteStorage::create_file(&path).unwrap();
    let game = Game::create_seeded(defs, storage, Box::new(FixedClock(0)), 1).unwrap();
    let mut world = game.world().clone();
    assert!(world.made.is_empty());
    world.made.push(Made {
        id: charming_rpg_engine::world::EntityId(99),
        use_id: 3,
        source: game.player(),
        source_name: "Uugh".to_string(),
        sustain: Some("concentration".to_string()),
        started: 2,
        due: Some(12),
    });
    world.zone_spent.push(ZoneSpent {
        carrier: charming_rpg_engine::world::EntityId(99),
        trigger: "burn".to_string(),
        repeat: charming_rpg_dsl::model::TriggerRepeat::EachTurn,
        spent: charming_rpg_engine::maps::Spent {
            all: false,
            entities: [game.player().unwrap()].into(),
            seeing: Default::default(),
        },
    });
    let spent = world.zone_spent.clone();
    world.zone_given.push(ZoneGiven {
        carrier: charming_rpg_engine::world::EntityId(99),
        entity: game.player().unwrap(),
        instance: Some(charming_rpg_engine::world::EntityId(100)),
    });
    let given = world.zone_given.clone();
    let wanted = world.made.clone();
    drop(game);
    let mut storage = SqliteStorage::open_file(&path).unwrap();
    storage.commit(&world, &[]).unwrap();
    drop(storage);

    let storage = SqliteStorage::open_file(&path).unwrap();
    let game = Game::resume(storage, Box::new(FixedClock(0))).unwrap();
    assert_eq!(game.world().made, wanted);
    assert_eq!(game.world().zone_spent, spent);
    assert_eq!(game.world().zone_given, given);
}

#[test]
fn the_order_of_a_deck_is_stored_with_the_world() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let path = dir.join("world.db");

    let defs =
        charming_rpg_dsl::load_game(&content("systems/uugh"), &content("scenarios/morning_bonk"))
            .unwrap();
    let storage = SqliteStorage::create_file(&path).unwrap();
    let game = Game::create_seeded(defs, storage, Box::new(FixedClock(0)), 1).unwrap();
    let mut world = game.world().clone();
    assert!(world.places.is_empty());
    world.places.insert(game.player().unwrap(), 7);
    let wanted = world.places.clone();
    drop(game);
    let mut storage = SqliteStorage::open_file(&path).unwrap();
    storage.commit(&world, &[]).unwrap();
    drop(storage);

    let storage = SqliteStorage::open_file(&path).unwrap();
    let game = Game::resume(storage, Box::new(FixedClock(0))).unwrap();
    assert_eq!(game.world().places, wanted);
}

#[test]
fn a_field_emptied_is_stored_empty() {
    // A field left out of the world's JSON when empty must not keep what
    // was stored before
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let path = dir.join("world.db");

    let defs =
        charming_rpg_dsl::load_game(&content("systems/uugh"), &content("scenarios/morning_bonk"))
            .unwrap();
    let storage = SqliteStorage::create_file(&path).unwrap();
    let game = Game::create_seeded(defs, storage, Box::new(FixedClock(0)), 1).unwrap();
    let mut world = game.world().clone();
    world.places.insert(game.player().unwrap(), 7);
    drop(game);
    let mut storage = SqliteStorage::open_file(&path).unwrap();
    storage.commit(&world, &[]).unwrap();
    world.places.clear();
    storage.commit(&world, &[]).unwrap();
    drop(storage);

    let storage = SqliteStorage::open_file(&path).unwrap();
    let game = Game::resume(storage, Box::new(FixedClock(0))).unwrap();
    assert!(game.world().places.is_empty());
    assert_eq!(game.world(), &world);
}

#[test]
fn the_world_before_the_last_few_ticks_is_kept_for_undo() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let path = dir.join("world.db");

    let defs =
        charming_rpg_dsl::load_game(&content("systems/uugh"), &content("scenarios/morning_bonk"))
            .unwrap();
    let storage = SqliteStorage::create_file(&path).unwrap();
    let mut game = Game::create_seeded(defs, storage, Box::new(FixedClock(0)), 1).unwrap();
    let uugh = game.by_key("uugh").unwrap();
    let limit = charming_rpg_engine::storage::UNDO_LIMIT;
    for n in 0..(limit + 3) {
        let edit = Edit::Set {
            entity: uugh,
            attribute: "LIF".into(),
            value: charming_rpg_engine::world::Value::whole(i64::try_from(n).unwrap()),
        };
        assert!(matches!(
            game.edit(edit, None).unwrap(),
            Outcome::Accepted { .. }
        ));
    }
    let latest = *game.world().tick;
    drop(game);

    // Read back as a new server would.
    let mut storage = SqliteStorage::open_file(&path).unwrap();
    let kept = storage.kept_ticks().unwrap();
    assert_eq!(kept.len(), limit);
    assert_eq!(kept.last(), Some(&latest));
    let before = storage.kept_before(latest).unwrap().unwrap();
    assert_eq!(before.tick, latest - 1);
    let (_, world, _) = storage.load().unwrap();
    storage
        .commit_tick(&world, &[], Undo::ForgetFrom(latest - 1))
        .unwrap();
    assert_eq!(storage.kept_ticks().unwrap().len(), limit - 2);
    drop(storage);
    let storage = SqliteStorage::open_file(&path).unwrap();
    let mut game = Game::resume(storage, Box::new(FixedClock(0))).unwrap();
    let undo = game.undoable().unwrap()[0].tick;
    assert_eq!(undo, latest - 2);
    assert!(matches!(game.undo(undo).unwrap(), Outcome::Accepted { .. }));
}

#[test]
fn a_world_file_keeps_its_layers_and_what_they_set() {
    let layers = charming_rpg_dsl::Layers {
        under: vec![content("layers/house_rules")],
        over: vec![content("layers/fierce_rabbit")],
    };
    let defs = charming_rpg_dsl::load_game_with(
        &content("systems/uugh"),
        &content("scenarios/morning_bonk"),
        &layers,
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let path = dir.join("world.db");
    let game = Game::create(
        defs,
        SqliteStorage::create_file(&path).unwrap(),
        Box::new(FixedClock(0)),
    )
    .unwrap();
    drop(game);

    let game = Game::resume(
        SqliteStorage::open_file(&path).unwrap(),
        Box::new(FixedClock(0)),
    )
    .unwrap();
    let layers: Vec<&str> = game
        .definition()
        .layers
        .iter()
        .map(|l| l.id.as_str())
        .collect();
    assert_eq!(layers, ["house_rules", "fierce_rabbit"]);
    let stone = game
        .world()
        .entities
        .iter()
        .find(|e| e.key.as_deref() == Some("stone"))
        .unwrap()
        .id;
    let why = game
        .explain(stone, "BONK", charming_rpg_engine::Viewer::gm(None))
        .unwrap();
    let by = why.set_by.unwrap();
    assert_eq!(
        (by.layer.as_deref(), by.patch.as_deref()),
        (Some("House Rules"), Some("harder_stones"))
    );
    // And says where the patch wrote it, from the file as written
    let at = game
        .definition()
        .patched
        .iter()
        .find(|p| p.patch == "harder_stones")
        .unwrap();
    let location = game.definition().sources.location(at.at.unwrap()).unwrap();
    assert!(
        location.path.ends_with("layers/house_rules/layer.charmrpg"),
        "{}",
        location.path
    );
}

#[test]
fn a_tick_writes_only_what_it_changed_and_the_file_is_still_the_world() {
    // Each commit is compared with what the file holds read back by a
    // connection of its own: entities changed, taken out and put back, and a
    // field emptied, whatever the connection last wrote.
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("world.db");
    let copy = tmp.path().join("copy.db");
    let defs =
        charming_rpg_dsl::load_game(&content("systems/uugh"), &content("scenarios/morning_bonk"))
            .unwrap();
    let storage = SqliteStorage::create_file(&path).unwrap();
    let game = Game::create_seeded(defs, storage, Box::new(FixedClock(0)), 1).unwrap();
    let uugh = game.player().unwrap();
    let start = game.world().clone();
    drop(game);
    let mut storage = SqliteStorage::open_file(&path).unwrap();

    let mut changed = start.clone();
    changed.tick += 1;
    changed.places.insert(uugh, 7);
    let mut missing = changed.clone();
    let taken = missing.entities.remove(uugh).unwrap();
    let mut first = start.clone();
    first.tick += 2;
    first.entities.insert(taken);
    let worlds = [start.clone(), changed, missing, first, start];
    for (n, world) in worlds.iter().enumerate() {
        storage.commit(world, &[]).unwrap();
        let _ = std::fs::remove_file(&copy);
        storage.copy_to(&copy).unwrap();
        let mut read = SqliteStorage::open_file(&copy).unwrap();
        let (_, stored, _) = read.load().unwrap();
        assert_eq!(&stored, world, "after commit {n}");
    }
}

/// A world opened again and again with nothing between does not grow its
/// Timeline: one `GameResumed` need not follow another.
#[test]
fn a_world_reopened_with_nothing_between_adds_one_resume() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("world.db");
    let defs =
        charming_rpg_dsl::load_game(&content("systems/uugh"), &content("scenarios/morning_bonk"))
            .unwrap();
    let mut game = Game::create(
        defs,
        SqliteStorage::create_file(&path).unwrap(),
        Box::new(FixedClock(0)),
    )
    .unwrap();
    take(&mut game, "Wake up");
    let before = game.timeline().unwrap().len();
    drop(game);
    let open = || {
        Game::resume(
            SqliteStorage::open_file(&path).unwrap(),
            Box::new(FixedClock(0)),
        )
        .unwrap()
    };
    let first = open();
    assert_eq!(
        first.timeline().unwrap().len(),
        before + 1,
        "the first resume"
    );
    drop(first);
    for _ in 0..3 {
        let again = open();
        assert_eq!(
            again.timeline().unwrap().len(),
            before + 1,
            "no resume after one"
        );
        drop(again);
    }
    // Played, and then reopened, it is told again
    let mut played = open();
    take(&mut played, "Wait");
    let length = played.timeline().unwrap().len();
    drop(played);
    assert!(
        open().timeline().unwrap().len() > length,
        "a resume after play"
    );
}

/// A status's instance is an entity on what it affects, and stays so when
/// the world is read again: a world file keeps it as held, so reading it must
/// put it back, or `instance.status` finds no attribute and every rule which
/// looks at a creature's statuses is refused.
#[test]
fn a_statuss_instance_is_on_its_target_again_when_a_world_is_resumed() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("world.db");
    let defs = charming_rpg_dsl::load_game(
        &content("systems/uugh"),
        &content("scenarios/woolly_morning"),
    )
    .unwrap();
    let storage = SqliteStorage::create_file(&path).unwrap();
    let mut game = Game::create_seeded(defs, storage, Box::new(FixedClock(0)), 1).unwrap();
    take(&mut game, "Wake up");
    take(&mut game, "Touch Bone Totem");
    let instance = game.world().instances[0].clone();
    let on = Some(Location::On {
        target: instance.target,
    });
    assert_eq!(game.world().entity(instance.id).unwrap().location, on);
    drop(game);

    let storage = SqliteStorage::open_file(&path).unwrap();
    let game = Game::resume(storage, Box::new(FixedClock(0))).unwrap();
    let entity = game.world().entity(instance.id).unwrap();
    assert!(entity.is_instance());
    assert_eq!(entity.location, on);
    // Nothing which walks the world's things meets it
    assert!(game.world().things().all(|e| e.id != instance.id));
}

/// A session and the sessions counted for each character are kept in the
/// world file, and a world which never starts one stores neither (see
/// Sessions in docs/engine/seats.md).
#[test]
fn sessions_are_kept_in_the_world_file() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("world.db");
    let defs =
        charming_rpg_dsl::load_game(&content("systems/uugh"), &content("scenarios/morning_bonk"))
            .unwrap();
    let mut game = Game::create(
        defs,
        SqliteStorage::create_file(&path).unwrap(),
        Box::new(FixedClock(0)),
    )
    .unwrap();
    let uugh = game.by_key("uugh").unwrap();
    assert!(matches!(
        game.start_session().unwrap(),
        Outcome::Accepted { .. }
    ));
    assert!(matches!(
        game.end_session(&[uugh]).unwrap(),
        Outcome::Accepted { .. }
    ));
    let session = game.session();
    drop(game);

    let resumed = Game::resume(
        SqliteStorage::open_file(&path).unwrap(),
        Box::new(FixedClock(0)),
    )
    .unwrap();
    assert_eq!(resumed.session(), session);
    assert_eq!(resumed.world().entity(uugh).unwrap().sessions, 1);
}

/// The morning played to its end: Uugh wakes, goes out and bonks the
/// Rabbit.
fn play_the_morning(game: &mut Game<SqliteStorage>) {
    take(game, "Wake up");
    take(game, "Pick up Tree branch");
    let out = game
        .actions()
        .into_iter()
        .find(|o| o.action == "go_to")
        .unwrap();
    game.submit(&out.action, &out.inputs).unwrap();
    for label in ["Pick up Stone", "Hold Stone", "Throw Stone at Rabbit"] {
        take(game, label);
    }
}

/// A world opened again holds only its newest entries, and reads the rest
/// from its file as each reader asks (see The Timeline in memory in
/// docs/engine/timeline.md): what each reads is what it reads holding them all.
#[test]
fn a_world_holding_few_entries_reads_the_rest_from_its_file() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("world.db");
    let defs =
        charming_rpg_dsl::load_game(&content("systems/uugh"), &content("scenarios/morning_bonk"))
            .unwrap();
    let mut game = Game::create(
        defs,
        SqliteStorage::create_file(&path).unwrap(),
        Box::new(FixedClock(0)),
    )
    .unwrap();
    play_the_morning(&mut game);
    drop(game);
    let readings = |hold: usize| {
        let storage = SqliteStorage::open_file(&path).unwrap();
        let game = Game::resume_holding(storage, Box::new(FixedClock(0)), hold).unwrap();
        let gm = charming_rpg_engine::Viewer::gm(None);
        let uugh = game.by_key("uugh").unwrap();
        let rabbit = game.by_key("rabbit").unwrap();
        let timeline = game.timeline().unwrap().into_owned();
        let pages: Vec<_> = (0..timeline.len() as u64)
            .step_by(3)
            .map(|after| game.timeline_page(after, 4).unwrap())
            .collect();
        let found: Vec<_> = timeline
            .iter()
            .map(|e| game.find_entry(e.id).unwrap())
            .collect();
        let texts: Vec<_> = timeline.iter().map(|e| game.entry_text(e, true)).collect();
        (
            format!("{timeline:?} {pages:?} {found:?} {texts:?}"),
            game.event_log(),
            format!("{:?}", game.event_log_page_for(0, gm, 2, true)),
            format!("{:?}", game.history(rabbit, "LIF", gm, None)),
            game.journal(uugh, gm, Some(3)),
            game.journal(rabbit, gm, None),
            game.held_timeline().len(),
        )
    };
    let whole = readings(usize::MAX);
    let few = readings(2);
    assert_eq!(few.6, 2, "it holds only two entries");
    assert!(whole.6 > 20, "and the whole holds them all");
    assert_eq!((&few.0, &few.1, &few.2), (&whole.0, &whole.1, &whole.2));
    assert_eq!((&few.3, &few.4, &few.5), (&whole.3, &whole.4, &whole.5));
}

/// The file gives a range of entries, and the entries about some entities,
/// or of a kind, newest first, as the whole Timeline has them.
#[test]
fn the_file_reads_the_entries_asked_for() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("world.db");
    let defs =
        charming_rpg_dsl::load_game(&content("systems/uugh"), &content("scenarios/morning_bonk"))
            .unwrap();
    let mut game = Game::create(
        defs,
        SqliteStorage::create_file(&path).unwrap(),
        Box::new(FixedClock(0)),
    )
    .unwrap();
    play_the_morning(&mut game);
    let all = game.timeline().unwrap().into_owned();
    let uugh = game.by_key("uugh").unwrap();
    let rabbit = game.by_key("rabbit").unwrap();
    let storage = game.storage();
    let last = all.last().unwrap().id;
    assert_eq!(storage.entries(1, last).unwrap(), all);
    assert_eq!(storage.entries(3, 5).unwrap(), all[2..5]);
    assert_eq!(storage.entries(last + 1, last + 9).unwrap(), []);
    let mut each = Vec::new();
    storage.each_entry(&mut |e| each.push(e)).unwrap();
    assert_eq!(each, all);
    for (targets, kind) in [
        (Some(vec![uugh]), None),
        (Some(vec![uugh, rabbit]), Some("attribute changed")),
        (None, Some("time passed")),
        (None, None),
    ] {
        for before in [1, 5, last, last + 1] {
            let expected: Vec<_> = all
                .iter()
                .rev()
                .filter(|e| e.id < before)
                .filter(|e| {
                    targets
                        .as_ref()
                        .is_none_or(|t| e.target.is_some_and(|x| t.contains(&x)))
                })
                .filter(|e| kind.is_none_or(|k| e.kind.name() == k))
                .take(3)
                .cloned()
                .collect();
            let read = storage
                .entries_of(targets.as_deref(), kind, before, 3)
                .unwrap();
            assert_eq!(read, expected, "{targets:?} {kind:?} before {before}");
        }
    }
}
