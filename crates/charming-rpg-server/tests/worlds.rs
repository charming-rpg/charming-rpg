//! Worlds behind workers (see Each world in its own worker in docs/server/api-server.md),
//! without HTTP.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::{EntryKind, Lifecycle};
use charming_rpg_engine::{Game, Outcome};
use charming_rpg_server::{
    Config, MAX_WAITING, OidcConfig, Role, User, WorkerError, WorldError, Worlds,
};
use charming_rpg_storage::{MemoryUsers, UserStore};

mod support;
use support::content;

fn worlds(dir: &tempfile::TempDir, idle: Option<Duration>) -> Worlds {
    Worlds::new(Config {
        content: content(),
        worlds: dir.path().join("worlds"),
        idle,
        clock: Arc::new(|| Box::new(FixedClock(0))),
        server_token: None,
        oidc: None,
        tls: None,
        discord: charming_rpg_server::DiscordPosting::Off,
        files: charming_rpg_server::FilesConfig::default(),
        limits: Default::default(),
    })
    .unwrap()
}

/// A Morning Bonk world, woken up, so "Wait" is available.
fn awake(worlds: &Worlds, id: &str) {
    worlds.create(id, "uugh", "morning_bonk", Some(0)).unwrap();
    let outcome = worlds.call(id, |g| g.submit("wake_up", &BTreeMap::new()).unwrap());
    assert!(
        matches!(outcome, Ok(Outcome::Accepted { .. })),
        "{outcome:?}"
    );
}

fn wait(worlds: &Worlds, id: &str) -> Outcome {
    worlds
        .call(id, |g| g.submit("wait", &BTreeMap::new()).unwrap())
        .unwrap()
}

fn resumed(worlds: &Worlds, id: &str) -> usize {
    worlds
        .call(id, |g| {
            g.timeline()
                .unwrap()
                .iter()
                .filter(|e| {
                    matches!(
                        e.kind,
                        EntryKind::Lifecycle {
                            what: Lifecycle::GameResumed
                        }
                    )
                })
                .count()
        })
        .unwrap()
}

fn until(what: &str, done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(10), "{what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_world_through_its_worker_plays_as_the_engine_does() {
    let dir = tempfile::tempdir().unwrap();
    let worlds = worlds(&dir, None);
    worlds
        .create("bonk", "uugh", "morning_bonk", Some(0))
        .unwrap();
    assert!(dir.path().join("worlds/bonk.db").exists());

    let defs = charming_rpg_dsl::load_game(
        &content().join("systems/uugh"),
        &content().join("scenarios/morning_bonk"),
    )
    .unwrap();
    let mut direct =
        Game::create_seeded(defs, MemoryStorage::default(), Box::new(FixedClock(0)), 0).unwrap();
    for action in ["wake_up", "wait", "throw"] {
        let inputs = BTreeMap::new();
        let expected = direct.submit(action, &inputs).unwrap();
        let outcome = worlds
            .call("bonk", move |g| g.submit(action, &inputs).unwrap())
            .unwrap();
        assert_eq!(outcome, expected);
    }
    let timeline = worlds
        .call("bonk", |g| g.timeline().unwrap().to_vec())
        .unwrap();
    assert_eq!(timeline, &*direct.timeline().unwrap());
}

#[test]
fn names_are_checked_and_worlds_listed_in_order() {
    let dir = tempfile::tempdir().unwrap();
    let worlds = worlds(&dir, None);
    for bad in ["", "../escape", "Bonk", "a b", &"x".repeat(65)] {
        let e = worlds
            .create(bad, "uugh", "morning_bonk", None)
            .unwrap_err();
        assert!(
            matches!(e, WorldError::BadName { what: "world", .. }),
            "{e}"
        );
    }
    assert_eq!(
        worlds
            .create("w", "../content/systems/uugh", "morning_bonk", None)
            .unwrap_err()
            .to_string(),
        "`../content/systems/uugh` cannot be a game system name: use lower case letters, digits, `_` and `-`, up to 64 characters"
    );
    assert_eq!(
        worlds
            .create("w", "uugh", "dragons", None)
            .unwrap_err()
            .to_string(),
        "there is no scenario `dragons` in the content directory"
    );
    assert_eq!(
        worlds
            .call("w", |g| g.world().tick)
            .unwrap_err()
            .to_string(),
        "this world is not here any more: the GM may have removed it, or it was never made"
    );

    worlds
        .create("second", "uugh", "bunny_trouble", None)
        .unwrap();
    worlds
        .create("first", "uugh", "morning_bonk", None)
        .unwrap();
    assert_eq!(
        worlds
            .create("first", "uugh", "morning_bonk", None)
            .unwrap_err()
            .to_string(),
        "there is already a world `first`; choose another name"
    );
    assert_eq!(worlds.list().unwrap(), ["first", "second"]);
}

#[test]
fn a_world_of_another_layout_says_so_and_not_where_its_file_is() {
    // An old world is refused (see Old worlds in docs/engine/worlds.md), as the GM's
    // mistake to put right, not the server's, and without its path
    let dir = tempfile::tempdir().unwrap();
    worlds(&dir, None)
        .create("old", "uugh", "morning_bonk", Some(0))
        .unwrap();
    let file = dir.path().join("worlds/old.db");
    rusqlite::Connection::open(&file)
        .unwrap()
        .pragma_update(None, "user_version", 1)
        .unwrap();
    let e = worlds(&dir, None)
        .call("old", |g| g.world().tick)
        .unwrap_err();
    assert!(matches!(e, WorldError::OtherLayout(_)), "{e:?}");
    let said = e.to_string();
    assert_eq!(
        said,
        "world `old` was made by a different version of Charming, which this one cannot open; remove it and make it again"
    );
    assert!(!said.contains(&dir.path().display().to_string()), "{said}");
}

#[test]
fn a_world_known_not_to_open_is_listed_as_one() {
    // Said in the lists of worlds without opening any (see Who you are in
    // docs/API.md): a layout this version cannot read is seen at once, a
    // world another program holds once a request has found it so, and one
    // which opens again is said to
    let dir = tempfile::tempdir().unwrap();
    let first = worlds(&dir, None);
    first
        .create("old", "uugh", "morning_bonk", Some(0))
        .unwrap();
    first
        .create("held", "uugh", "morning_bonk", Some(0))
        .unwrap();
    first
        .create("fine", "uugh", "morning_bonk", Some(0))
        .unwrap();
    drop(first);
    rusqlite::Connection::open(dir.path().join("worlds/old.db"))
        .unwrap()
        .pragma_update(None, "user_version", 1)
        .unwrap();
    let worlds = worlds(&dir, None);
    assert!(!worlds.opens("old"), "a layout it cannot read");
    assert!(worlds.opens("fine"));
    assert!(worlds.opens("held"), "not known until it is tried");
    let played =
        charming_rpg_storage::SqliteStorage::open_file(&dir.path().join("worlds/held.db")).unwrap();
    assert!(worlds.call("held", |g| g.world().tick).is_err());
    assert!(!worlds.opens("held"), "found so by a request");
    drop(played);
    assert!(worlds.call("held", |g| g.world().tick).is_ok());
    assert!(worlds.opens("held"), "opened since");
    worlds.remove("held").unwrap();
}

#[test]
fn a_world_is_glimpsed_without_opening_it() {
    // Its scenario's name, the character of a seat and when it was last
    // played, from its file (see Who you are in docs/API.md)
    let dir = tempfile::tempdir().unwrap();
    let worlds = worlds(&dir, None);
    awake(&worlds, "bonk");
    worlds.close_all();
    let worker = worlds.get("bonk").unwrap();
    until("the world closes", || !worker.is_running());
    let member = charming_rpg_storage::WorldRole {
        id: "bonk".into(),
        role: charming_rpg_storage::Role::Player,
        seat: Some("uugh".into()),
        creator: false,
    };
    let glimpse = worlds.glimpse(&member);
    assert!(glimpse.opens);
    assert_eq!(glimpse.scenario.as_deref(), Some("Morning Bonk"));
    assert_eq!(
        glimpse.name.as_deref(),
        Some("Morning Bonk"),
        "named for its scenario"
    );
    assert_eq!(glimpse.system.as_deref(), Some("uugh"));
    assert_eq!(glimpse.system_name.as_deref(), Some("Uugh!"));
    assert_eq!(glimpse.character.as_deref(), Some("Uugh"));
    assert_eq!(glimpse.last_played, Some(0), "by the test's clock");
    assert!(!worker.is_running(), "looking opened nothing");
    let gm = charming_rpg_storage::WorldRole {
        seat: None,
        ..member
    };
    assert_eq!(worlds.glimpse(&gm).character, None);
}

#[test]
fn a_world_another_program_has_open_says_so_and_is_left_alone() {
    // `charming-rpg play` on a world the server would open holds its file alone
    // (see Role of the Database in docs/engine/worlds.md)
    let dir = tempfile::tempdir().unwrap();
    worlds(&dir, None)
        .create("held", "uugh", "morning_bonk", Some(0))
        .unwrap();
    let file = dir.path().join("worlds/held.db");
    let played = charming_rpg_storage::SqliteStorage::open_file(&file).unwrap();
    let e = worlds(&dir, None)
        .call("held", |g| g.world().tick)
        .unwrap_err();
    assert!(matches!(e, WorldError::InUse(_)), "{e:?}");
    let said = e.to_string();
    assert_eq!(
        said,
        "world `held` is open in another program, such as `charming-rpg play` or another server; close it there, and try again"
    );
    assert!(!said.contains(&dir.path().display().to_string()), "{said}");
    drop(played);
    let tick = worlds(&dir, None).call("held", |g| g.world().tick).unwrap();
    assert_eq!(tick, 0);
}

#[test]
fn a_damaged_world_says_so_and_not_where_its_file_is() {
    let dir = tempfile::tempdir().unwrap();
    let first = worlds(&dir, None);
    first
        .create("broken", "uugh", "morning_bonk", Some(0))
        .unwrap();
    first
        .call("broken", |g| {
            let uugh = g.by_key("uugh").unwrap();
            for n in 0..30 {
                let edit = charming_rpg_engine::world::Edit::Set {
                    entity: uugh,
                    attribute: "LIF".into(),
                    value: charming_rpg_engine::world::Value::whole(n),
                };
                g.edit(edit, None).unwrap();
            }
        })
        .unwrap();
    first.shut_down();
    drop(first);
    // A page written over, as a broken disc would
    let file = dir.path().join("worlds/broken.db");
    let mut bytes = std::fs::read(&file).unwrap();
    bytes[4096 * 2..4096 * 3].fill(0xA5);
    std::fs::write(&file, bytes).unwrap();

    let e = worlds(&dir, None)
        .call("broken", |g| g.world().tick)
        .unwrap_err();
    assert!(matches!(e, WorldError::Damaged(_)), "{e:?}");
    let said = e.to_string();
    assert_eq!(
        said,
        "world `broken`'s file is damaged, so it is not opened, and nothing is written to it; the server's operator can restore it from a backup"
    );
    assert!(!said.contains(&dir.path().display().to_string()), "{said}");
}

#[test]
fn a_world_which_will_not_open_says_it_could_not_be_read() {
    let dir = tempfile::tempdir().unwrap();
    let worlds = worlds(&dir, None);
    worlds
        .create("kept", "uugh", "morning_bonk", Some(0))
        .unwrap();
    // Left as Charming leaves a world it stopped making
    std::fs::write(dir.path().join("worlds/half.db"), b"").unwrap();
    let e = worlds.call("half", |g| g.world().tick).unwrap_err();
    let WorldError::Worker(WorkerError::Open(said)) = e else {
        panic!("{e:?}");
    };
    assert!(said.starts_with("could not read the game: "), "{said}");
    assert!(said.contains("was never finished"), "{said}");
    assert!(!said.contains("save"), "{said}");
}

#[test]
fn content_errors_are_reported_as_charming_check_reports_them() {
    let dir = tempfile::tempdir().unwrap();
    let content = dir.path().join("content");
    std::fs::create_dir_all(content.join("systems/broken")).unwrap();
    std::fs::create_dir_all(content.join("scenarios/s")).unwrap();
    std::fs::write(content.join("systems/broken/system.charmrpg"), "system {\n").unwrap();
    let worlds = Worlds::new(Config {
        content,
        worlds: dir.path().join("worlds"),
        idle: None,
        clock: Arc::new(|| Box::new(FixedClock(0))),
        server_token: None,
        oidc: None,
        tls: None,
        discord: charming_rpg_server::DiscordPosting::Off,
        files: charming_rpg_server::FilesConfig::default(),
        limits: Default::default(),
    })
    .unwrap();
    let e = worlds.create("w", "broken", "s", None).unwrap_err();
    let WorldError::Content(report) = &e else {
        panic!("{e:?}");
    };
    assert!(report.contains("system.charmrpg"), "{report}");
    assert!(worlds.list().unwrap().is_empty(), "no world file is left");
}

#[test]
fn an_idle_world_closes_and_the_next_request_resumes_it() {
    let dir = tempfile::tempdir().unwrap();
    let worlds = worlds(&dir, Some(Duration::from_millis(20)));
    awake(&worlds, "bonk");
    let tick = worlds.call("bonk", |g| g.world().tick).unwrap();
    let worker = worlds.get("bonk").unwrap();
    until("the world closes", || !worker.is_running());

    // Opened again from its file, where it left off.
    assert_eq!(worlds.call("bonk", |g| g.world().tick).unwrap(), tick);
    assert!(worker.is_running());
    assert_eq!(resumed(&worlds, "bonk"), 1);
    assert!(matches!(wait(&worlds, "bonk"), Outcome::Accepted { .. }));
}

#[test]
fn a_request_which_panics_stops_only_its_worker() {
    let dir = tempfile::tempdir().unwrap();
    let worlds = worlds(&dir, None);
    awake(&worlds, "bonk");
    worlds
        .create("other", "uugh", "morning_bonk", Some(0))
        .unwrap();
    let tick = worlds.call("bonk", |g| g.world().tick).unwrap();

    let result = worlds.call("bonk", |_| -> u64 { panic!("a broken request") });
    assert_eq!(result, Err(WorldError::Worker(WorkerError::Stopped)));
    // Resumed from what was committed, and other worlds are not affected.
    assert_eq!(worlds.call("bonk", |g| g.world().tick).unwrap(), tick);
    assert_eq!(resumed(&worlds, "bonk"), 1);
    assert_eq!(resumed(&worlds, "other"), 0);
}

/// A request's place in its world's queue is given back before its answer,
/// so whoever has the answer reads the queue without it (as the metric of
/// requests waiting does, and the test below).
#[test]
fn a_request_answered_has_left_its_worlds_queue() {
    let dir = tempfile::tempdir().unwrap();
    let worlds = worlds(&dir, None);
    awake(&worlds, "bonk");
    for _ in 0..2_000 {
        assert!(worlds.call("bonk", |g| g.world().tick).is_ok());
        assert_eq!(worlds.waiting(), [("bonk".to_string(), 0)]);
    }
}

/// One slow world cannot take every thread the server has: past
/// `MAX_WAITING` requests waiting for it, it refuses more at once, and other
/// worlds carry on (see Each world in its own worker in docs/server/api-server.md).
#[test]
fn a_world_with_too_many_requests_waiting_refuses_more() {
    let dir = tempfile::tempdir().unwrap();
    let worlds = worlds(&dir, None);
    awake(&worlds, "bonk");
    worlds
        .create("other", "uugh", "morning_bonk", Some(0))
        .unwrap();

    // The world is held up, and the rest of its places are taken.
    let (release, held) = mpsc::channel::<()>();
    let _working = worlds
        .call_async("bonk", move |_| held.recv().unwrap())
        .unwrap();
    let waiting: Vec<_> = (1..MAX_WAITING)
        .map(|_| worlds.call_async("bonk", |g| g.world().tick).unwrap())
        .collect();
    let refused = worlds.call_async("bonk", |g| g.world().tick).err();
    assert_eq!(refused, Some(WorldError::Worker(WorkerError::Busy)));
    assert_eq!(
        worlds.call("bonk", |g| g.world().tick),
        Err(WorldError::Worker(WorkerError::Busy))
    );
    assert!(worlds.call("other", |g| g.world().tick).is_ok());
    // Its queue is full, as its metric says, and the other world's empty
    assert_eq!(
        worlds.waiting(),
        [("bonk".to_string(), MAX_WAITING), ("other".to_string(), 0)]
    );

    // Once it goes on, there is room again, though nobody waited for those
    // answers.
    drop(waiting);
    release.send(()).unwrap();
    until("the queue empties", || {
        worlds.call("bonk", |g| g.world().tick).is_ok()
    });
    assert_eq!(
        worlds.waiting(),
        [("bonk".to_string(), 0), ("other".to_string(), 0)]
    );
}

/// A player sending slow requests holds only a share of a world's places,
/// and the players together leave the GM's own: the GM is answered when
/// every place a player may have is taken (see Each world in its own worker
/// in docs/server/api-server.md).
#[test]
fn players_cannot_crowd_the_gm_out_of_a_world() {
    use charming_rpg_server::{Asker, GM_PLACES, PLAYER_PLACES};
    let dir = tempfile::tempdir().unwrap();
    let worlds = worlds(&dir, None);
    awake(&worlds, "bonk");
    let player = |n: usize| Asker {
        key: format!("player {n}"),
        gm: false,
    };
    let gm = Asker {
        key: "the gm".into(),
        gm: true,
    };

    // The world is held up by one slow request
    let (release, held) = mpsc::channel::<()>();
    let _working = worlds
        .call_async_for("bonk", Some(&player(0)), move |_| held.recv().unwrap())
        .unwrap();
    // One player sends as many as they may, and no more
    let mut waiting: Vec<_> = (1..PLAYER_PLACES)
        .map(|_| {
            worlds
                .call_async_for("bonk", Some(&player(0)), |g| g.world().tick)
                .unwrap()
        })
        .collect();
    let crowded = worlds
        .call_async_for("bonk", Some(&player(0)), |g| g.world().tick)
        .err();
    assert_eq!(crowded, Some(WorldError::Worker(WorkerError::Crowded)));
    // Another player is still answered
    waiting.push(
        worlds
            .call_async_for("bonk", Some(&player(1)), |g| g.world().tick)
            .unwrap(),
    );
    // Players, a few at a time, take every place but the GM's
    let mut n = 2;
    while waiting.len() + 1 < MAX_WAITING - GM_PLACES {
        let sent = (0..PLAYER_PLACES.min(MAX_WAITING - GM_PLACES - 1 - waiting.len())).map(|_| {
            worlds
                .call_async_for("bonk", Some(&player(n)), |g| g.world().tick)
                .unwrap()
        });
        waiting.extend(sent.collect::<Vec<_>>());
        n += 1;
    }
    let refused = worlds
        .call_async_for("bonk", Some(&player(n)), |g| g.world().tick)
        .err();
    assert_eq!(refused, Some(WorldError::Worker(WorkerError::Busy)));
    // The GM has places of their own, as many as are kept, and no share
    let gms: Vec<_> = (0..GM_PLACES)
        .map(|_| {
            worlds
                .call_async_for("bonk", Some(&gm), |g| g.world().tick)
                .unwrap()
        })
        .collect();
    assert_eq!(
        worlds
            .call_async_for("bonk", Some(&gm), |g| g.world().tick)
            .err(),
        Some(WorldError::Worker(WorkerError::Busy)),
        "the world's own limit still holds"
    );

    // Once it goes on, they are answered, and every place is given back
    release.send(()).unwrap();
    for answer in gms {
        assert!(answer.blocking_recv().is_ok());
    }
    drop(waiting);
    until("the queue empties", || {
        worlds
            .call_async_for("bonk", Some(&player(0)), |g| g.world().tick)
            .is_ok()
            && worlds.waiting() == [("bonk".to_string(), 0)]
    });
}

#[test]
fn a_request_racing_the_removal_of_its_world_is_refused_and_opens_nothing() {
    // A request got the world's worker, and the world was removed before it
    // sent: it is told there is no world, and never opens the file again,
    // nor touches a new world of the same name.
    let dir = tempfile::tempdir().unwrap();
    let worlds = worlds(&dir, None);
    worlds
        .create("bonk", "uugh", "morning_bonk", Some(0))
        .unwrap();
    let held = worlds.get("bonk").unwrap();
    worlds.remove("bonk").unwrap();
    let file = dir.path().join("worlds/bonk.db");
    assert_eq!(held.call(|g| g.world().tick), Err(WorkerError::Removed));
    assert!(!file.exists());
    assert!(!dir.path().join("worlds/bonk.db-lock").exists());
    assert!(!held.is_running());

    worlds
        .create("bonk", "uugh", "morning_bonk", Some(0))
        .unwrap();
    let timeline = worlds
        .call("bonk", |g| g.timeline().unwrap().len())
        .unwrap();
    assert!(held.call_async(|g| g.world().tick).is_err());
    assert_eq!(held.call(|g| g.restart()).err(), Some(WorkerError::Removed));
    assert_eq!(
        worlds
            .call("bonk", |g| g.timeline().unwrap().len())
            .unwrap(),
        timeline,
        "the new world is untouched"
    );
}

#[test]
fn requests_sent_at_once_are_taken_one_at_a_time() {
    let dir = tempfile::tempdir().unwrap();
    let worlds = Arc::new(worlds(&dir, None));
    awake(&worlds, "bonk");
    let start = worlds.call("bonk", |g| g.world().tick).unwrap();
    let senders: Vec<_> = (0..8)
        .map(|_| {
            let worlds = Arc::clone(&worlds);
            std::thread::spawn(move || (0..5).map(|_| wait(&worlds, "bonk")).collect::<Vec<_>>())
        })
        .collect();
    let mut ticks: Vec<u64> = senders
        .into_iter()
        .flat_map(|s| s.join().unwrap())
        .map(|o| match o {
            Outcome::Accepted { tick } => tick,
            other => panic!("{other:?}"),
        })
        .collect();
    ticks.sort();
    // Each Wait is a tick for the action, then one for the round it takes.
    let expected: Vec<u64> = (0..40).map(|i| start + 2 * i + 1).collect();
    assert_eq!(ticks, expected);
    let waits = worlds
        .call("bonk", |g| {
            g.timeline()
                .unwrap()
                .iter()
                .filter(|e| matches!(&e.kind, EntryKind::Action { action, .. } if action == "wait"))
                .count()
        })
        .unwrap();
    assert_eq!(waits, 40);
}

#[test]
fn closing_while_requests_wait_never_opens_the_world_twice() {
    let dir = tempfile::tempdir().unwrap();
    let worlds = Arc::new(worlds(&dir, None));
    awake(&worlds, "bonk");
    let start = worlds.call("bonk", |g| g.world().tick).unwrap();
    // Slow requests from several senders, so some are waiting whenever the
    // world is closed, and its thread is still busy with them when the next
    // request opens it again.
    let senders: Vec<_> = (0..4)
        .map(|_| {
            let worlds = Arc::clone(&worlds);
            std::thread::spawn(move || {
                (0..10)
                    .map(|_| {
                        worlds.call("bonk", |g| {
                            std::thread::sleep(Duration::from_millis(2));
                            g.submit("wait", &BTreeMap::new())
                        })
                    })
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    while !senders.iter().all(std::thread::JoinHandle::is_finished) {
        worlds.close_all();
        std::thread::sleep(Duration::from_millis(1));
    }
    let outcomes: Vec<_> = senders
        .into_iter()
        .flat_map(|s| s.join().unwrap())
        .collect();
    assert!(
        outcomes
            .iter()
            .all(|o| matches!(o, Ok(Ok(Outcome::Accepted { .. })))),
        "{outcomes:?}"
    );
    // Had two threads had the world open at once, one would have worked on
    // an old copy of it, and the file would hold fewer ticks than were
    // accepted.
    worlds.close_all();
    let (tick, waits) = worlds
        .call("bonk", |g| {
            let waits = g
                .timeline()
                .unwrap()
                .iter()
                .filter(|e| matches!(&e.kind, EntryKind::Action { action, .. } if action == "wait"))
                .count();
            (g.world().tick, waits)
        })
        .unwrap();
    assert_eq!(waits, 40);
    assert_eq!(tick, start + 80);
}

/// A server with sign-in, which alone has members. Nothing here reaches the
/// identity provider.
fn with_members(dir: &tempfile::TempDir, users: &Arc<MemoryUsers>) -> Arc<Worlds> {
    Arc::new(
        Worlds::new(Config {
            content: content(),
            worlds: dir.path().join("worlds"),
            idle: None,
            clock: Arc::new(|| Box::new(FixedClock(0))),
            server_token: None,
            oidc: Some(OidcConfig {
                issuer: "http://localhost:1/dex".into(),
                client_id: "charming".into(),
                client_secret: "the client secret".into(),
                ca: None,
                session_secret: "a session secret of 32 characters or more".into(),
                admins: Default::default(),
                gms: Default::default(),
                allowed: Default::default(),
                ways: Default::default(),
                world_tokens: true,
                users: Arc::clone(users) as Arc<dyn UserStore>,
            }),
            tls: None,
            discord: charming_rpg_server::DiscordPosting::Off,
            files: charming_rpg_server::FilesConfig::default(),
            limits: Default::default(),
        })
        .unwrap(),
    )
}

fn bob() -> User {
    User {
        id: "bob".into(),
        email: None,
        name: None,
        admin: false,
        gm: false,
        named_gm: false,
    }
}

/// Keeps joining with invitations on another thread until they stop working,
/// and says once the first has been accepted, so what comes next overlaps.
fn keep_joining(worlds: &Arc<Worlds>, id: &str) -> std::thread::JoinHandle<()> {
    let (worlds, id) = (Arc::clone(worlds), id.to_string());
    let codes: Vec<String> = (0..200)
        .map(|_| worlds.invite(&id, Role::Player, None).unwrap().1)
        .collect();
    let (joined, first) = mpsc::channel();
    let joiner = std::thread::spawn(move || {
        for code in codes {
            if !matches!(worlds.join(&id, &bob(), &code), Ok(Some(_))) {
                return;
            }
            let _ = joined.send(());
        }
    });
    first.recv().unwrap();
    joiner
}

#[test]
fn joining_as_tokens_are_replaced_leaves_nobody_inside() {
    let dir = tempfile::tempdir().unwrap();
    let worlds = with_members(&dir, &Arc::new(MemoryUsers::new()));
    worlds
        .create("bonk", "uugh", "morning_bonk", Some(0))
        .unwrap();
    for _ in 0..30 {
        let joiner = keep_joining(&worlds, "bonk");
        worlds.reset_tokens("bonk", false).unwrap();
        joiner.join().unwrap();
        assert_eq!(worlds.member_role("bonk", &bob()).unwrap(), None);
    }
}

#[test]
fn joining_as_a_world_is_removed_leaves_no_members_behind() {
    let dir = tempfile::tempdir().unwrap();
    let users = Arc::new(MemoryUsers::new());
    let worlds = with_members(&dir, &users);
    for _ in 0..100 {
        worlds
            .create("bonk", "uugh", "morning_bonk", Some(0))
            .unwrap();
        let joiner = keep_joining(&worlds, "bonk");
        worlds.remove("bonk").unwrap();
        joiner.join().unwrap();
        assert_eq!(users.members("bonk").unwrap(), []);
    }
}

#[test]
fn a_new_world_gets_nothing_of_one_removed_by_hand() {
    let dir = tempfile::tempdir().unwrap();
    let users = Arc::new(MemoryUsers::new());
    let worlds = with_members(&dir, &users);
    worlds
        .create("bonk", "uugh", "morning_bonk", Some(0))
        .unwrap();
    let code = worlds.invite("bonk", Role::Player, None).unwrap().1;
    worlds.join("bonk", &bob(), &code).unwrap();

    std::fs::remove_file(dir.path().join("worlds/bonk.db")).unwrap();
    assert_eq!(worlds.worlds_of(&bob()).unwrap(), []);
    std::fs::remove_file(dir.path().join("worlds/bonk.tokens.json")).unwrap();
    worlds
        .create("bonk", "uugh", "morning_bonk", Some(0))
        .unwrap();
    assert_eq!(worlds.member_role("bonk", &bob()).unwrap(), None);
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &to.join(entry.file_name()));
        } else {
            std::fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

#[test]
fn removing_a_busy_world_holds_up_no_other_world() {
    let dir = tempfile::tempdir().unwrap();
    let worlds = Arc::new(worlds(&dir, None));
    for id in ["busy", "other"] {
        worlds.create(id, "uugh", "morning_bonk", Some(0)).unwrap();
    }
    let (started, wait) = mpsc::channel();
    let (finish, finished) = mpsc::channel::<()>();
    let slow = {
        let worlds = Arc::clone(&worlds);
        std::thread::spawn(move || {
            worlds.call("busy", move |_| {
                started.send(()).unwrap();
                finished.recv().unwrap();
            })
        })
    };
    wait.recv().unwrap();
    // Waits for the slow request, which waits for this test.
    let removal = {
        let worlds = Arc::clone(&worlds);
        std::thread::spawn(move || worlds.remove("busy"))
    };
    until("the removal to start waiting", || {
        worlds.list().is_ok() && !removal.is_finished()
    });
    std::thread::sleep(Duration::from_millis(100));

    let (answer, answered) = mpsc::channel();
    {
        let worlds = Arc::clone(&worlds);
        std::thread::spawn(move || answer.send(worlds.call("other", |_| ()).is_ok()));
    }
    let meanwhile = answered.recv_timeout(Duration::from_secs(2));
    finish.send(()).unwrap();
    slow.join().unwrap().unwrap();
    removal.join().unwrap().unwrap();
    assert_eq!(meanwhile, Ok(true), "the other world waited");
    assert_eq!(worlds.list().unwrap(), ["other"]);
}

#[test]
fn a_world_which_cannot_start_leaves_nothing_behind() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    copy_dir(&content().join("systems/uugh"), &root.join("systems/uugh"));
    copy_dir(
        &content().join("scenarios/morning_bonk"),
        &root.join("scenarios/morning_bonk"),
    );
    // `charming-rpg check` cannot know this divides by 0 until there is a world.
    let rules = root.join("systems/uugh/rules.charmrpg");
    let good = std::fs::read_to_string(&rules).unwrap();
    let bad = good.replace(
        "becomes    = underlying(self).LIF <= 0",
        "becomes    = 10 / (self.LIF - self.LIF) <= 0",
    );
    assert_ne!(good, bad);
    std::fs::write(&rules, bad).unwrap();

    let worlds = Worlds::new(Config {
        content: root,
        worlds: dir.path().join("worlds"),
        idle: None,
        clock: Arc::new(|| Box::new(FixedClock(0))),
        server_token: None,
        oidc: None,
        tls: None,
        discord: charming_rpg_server::DiscordPosting::Off,
        files: charming_rpg_server::FilesConfig::default(),
        limits: Default::default(),
    })
    .unwrap();
    let failed = worlds.create("w", "uugh", "morning_bonk", Some(0));
    assert!(matches!(failed, Err(WorldError::Worker(_))), "{failed:?}");
    assert_eq!(worlds.list().unwrap(), Vec::<String>::new());
    assert!(!dir.path().join("worlds/w.db").exists());
    assert!(!dir.path().join("worlds/w.tokens.json").exists());

    // Once its content is mended, the name can be used.
    std::fs::write(&rules, good).unwrap();
    worlds.create("w", "uugh", "morning_bonk", Some(0)).unwrap();
    assert_eq!(worlds.list().unwrap(), ["w"]);
}

#[test]
fn a_server_needs_a_systems_directory_to_match_its_id() {
    let dir = tempfile::tempdir().unwrap();
    let copied = dir.path().join("content");
    copy_dir(
        &content().join("systems/uugh"),
        &copied.join("systems/renamed"),
    );
    copy_dir(
        &content().join("systems/uugh"),
        &copied.join("systems/uugh"),
    );
    copy_dir(
        &content().join("scenarios/morning_bonk"),
        &copied.join("scenarios/morning_bonk"),
    );
    let worlds = Worlds::new(Config {
        content: copied,
        worlds: dir.path().join("worlds"),
        idle: None,
        clock: Arc::new(|| Box::new(FixedClock(0))),
        server_token: None,
        oidc: None,
        tls: None,
        discord: charming_rpg_server::DiscordPosting::Off,
        files: charming_rpg_server::FilesConfig::default(),
        limits: Default::default(),
    })
    .unwrap();

    let e = worlds
        .create("w", "renamed", "morning_bonk", None)
        .unwrap_err();
    assert!(
        matches!(&e, WorldError::Content(said) if said.contains("says its id is `uugh`")),
        "{e:?}"
    );
    assert!(worlds.system("renamed").is_err());
    assert!(!worlds.check("renamed", "morning_bonk").unwrap().ok);
    let systems = worlds.content().systems;
    assert!(systems[0].errors.is_some(), "{systems:?}");
    assert!(systems[1].errors.is_none(), "{systems:?}");
    assert!(worlds.create("w", "uugh", "morning_bonk", None).is_ok());
}

/// The list of content, and a game system found by its id in a directory
/// with another name, are read again only when a file has changed.
#[test]
fn content_is_read_again_only_when_a_file_changes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    copy_dir(&content().join("systems/uugh"), &root.join("systems/uugh"));
    copy_dir(
        &content().join("systems/Kinetic Campus"),
        &root.join("systems/Kinetic Campus"),
    );
    copy_dir(
        &content().join("scenarios/morning_bonk"),
        &root.join("scenarios/morning_bonk"),
    );
    let worlds = Worlds::new(Config {
        content: root.clone(),
        worlds: dir.path().join("worlds"),
        idle: None,
        clock: Arc::new(|| Box::new(FixedClock(0))),
        server_token: None,
        oidc: None,
        tls: None,
        discord: charming_rpg_server::DiscordPosting::Off,
        files: charming_rpg_server::FilesConfig::default(),
        limits: Default::default(),
    })
    .unwrap();

    let first = worlds.content();
    let loads = worlds.content_loads();
    assert!(loads > 0);
    assert_eq!(worlds.content(), first);
    assert_eq!(worlds.content_loads(), loads, "the list was read again");

    // A game system whose directory is not its id is found by its id
    assert!(worlds.art("kinetic_campus", "leap.webp").is_ok());
    let loads = worlds.content_loads();
    assert!(worlds.art("kinetic_campus", "leap.webp").is_ok());
    assert!(worlds.art("kinetic_campus", "leap.webp").is_ok());
    assert_eq!(
        worlds.content_loads(),
        loads,
        "the directories were read again"
    );

    // A changed file is picked up
    let file = root.join("systems/uugh/system.charmrpg");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace("Uugh!", "Uugh! Again")).unwrap();
    let changed = worlds.content();
    assert_ne!(changed, first);
    let name = |c: &charming_rpg_server::Content| {
        c.systems
            .iter()
            .find(|s| s.id == "uugh")
            .and_then(|s| s.name.clone())
    };
    assert_eq!(name(&changed).as_deref(), Some("Uugh! Again"));
    // And a new directory is listed
    copy_dir(
        &content().join("scenarios/morning_bonk"),
        &root.join("scenarios/another"),
    );
    assert_eq!(worlds.content().scenarios.len(), first.scenarios.len() + 1);
    let file = root.join("systems/Kinetic Campus/system.charmrpg");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, format!("{text}\n# changed\n")).unwrap();
    let loads = worlds.content_loads();
    assert!(worlds.art("kinetic_campus", "leap.webp").is_ok());
    assert!(worlds.content_loads() > loads, "a changed file was missed");
}

#[test]
fn a_scenario_directory_which_could_not_be_an_id_is_listed_with_why() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    copy_dir(&content().join("systems/uugh"), &root.join("systems/uugh"));
    copy_dir(
        &content().join("scenarios/morning_bonk"),
        &root.join("scenarios/Morning Bonk"),
    );
    copy_dir(
        &content().join("scenarios/morning_bonk"),
        &root.join("scenarios/morning_bonk"),
    );

    let worlds = Worlds::new(Config {
        content: root,
        worlds: dir.path().join("worlds"),
        idle: None,
        clock: Arc::new(|| Box::new(FixedClock(0))),
        server_token: None,
        oidc: None,
        tls: None,
        discord: charming_rpg_server::DiscordPosting::Off,
        files: charming_rpg_server::FilesConfig::default(),
        limits: Default::default(),
    })
    .unwrap();

    let scenarios = worlds.content().scenarios;
    assert_eq!(scenarios.len(), 2, "{scenarios:?}");
    assert_eq!(scenarios[0].id, "Morning Bonk");
    assert_eq!(scenarios[0].system, None);
    let said = scenarios[0].errors.as_deref().unwrap_or_default();
    assert!(said.contains("rename the directory"), "{said}");
    assert_eq!(scenarios[1].errors, None);
}

#[test]
fn the_creator_of_a_world_with_a_manual_gm_is_its_gm() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    copy_dir(&content().join("systems/uugh"), &root.join("systems/uugh"));
    let scenario = root.join("scenarios/manual");
    copy_dir(&content().join("scenarios/morning_bonk"), &scenario);
    let file = scenario.join("scenario.charmrpg");
    let text = std::fs::read_to_string(&file).unwrap();
    let text = text.replace(
        "player             = uugh",
        "player = uugh\n  gm = \"manual\"",
    );
    std::fs::write(&file, text).unwrap();

    let users = Arc::new(MemoryUsers::new());
    let worlds = Worlds::new(Config {
        content: root,
        worlds: dir.path().join("worlds"),
        idle: None,
        clock: Arc::new(|| Box::new(FixedClock(0))),
        server_token: None,
        oidc: Some(OidcConfig {
            issuer: "http://localhost:1/dex".into(),
            client_id: "charming".into(),
            client_secret: "the client secret".into(),
            ca: None,
            session_secret: "a session secret of 32 characters or more".into(),
            admins: Default::default(),
            gms: Default::default(),
            allowed: Default::default(),
            ways: Default::default(),
            world_tokens: true,
            users: Arc::clone(&users) as Arc<dyn UserStore>,
        }),
        tls: None,
        discord: charming_rpg_server::DiscordPosting::Off,
        files: charming_rpg_server::FilesConfig::default(),
        limits: Default::default(),
    })
    .unwrap();
    worlds
        .create_for("w", "uugh", "manual", Some(0), Some(&bob()), None)
        .unwrap();
    assert_eq!(worlds.member_role("w", &bob()).unwrap(), Some(Role::Gm));
}

/// A game system for drafts is read and checked once, and kept: asked for
/// again, the same one comes back, until one of its files changes, when it
/// is read again.
#[test]
fn a_game_system_is_kept_until_its_files_change() {
    let dir = tempfile::tempdir().unwrap();
    let mine = dir.path().join("content");
    copy_dir(
        &content().join("systems/dicey"),
        &mine.join("systems/dicey"),
    );
    let worlds = Worlds::new(Config {
        content: mine.clone(),
        worlds: dir.path().join("worlds"),
        idle: None,
        clock: Arc::new(|| Box::new(FixedClock(0))),
        server_token: None,
        oidc: None,
        tls: None,
        discord: charming_rpg_server::DiscordPosting::Off,
        files: charming_rpg_server::FilesConfig::default(),
        limits: Default::default(),
    })
    .unwrap();
    let first = worlds.system_definitions("dicey").unwrap();
    let again = worlds.system_definitions("dicey").unwrap();
    assert!(Arc::ptr_eq(&first, &again));

    let file = mine.join("systems/dicey/system.charmrpg");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replacen("= \"Dicey\"", "= \"Dicey, again\"", 1)).unwrap();
    let changed = worlds.system_definitions("dicey").unwrap();
    assert!(!Arc::ptr_eq(&first, &changed));
    assert_eq!(changed.system.name, "Dicey, again");
}

/// Worlds over a copy of the content's `systems` and `scenarios` named.
fn worlds_over(dir: &tempfile::TempDir, systems: &[&str], scenarios: &[&str]) -> Worlds {
    let mine = dir.path().join("content");
    for system in systems {
        let from = content().join("systems").join(system);
        copy_dir(&from, &mine.join("systems").join(system));
    }
    for scenario in scenarios {
        let from = content().join("scenarios").join(scenario);
        copy_dir(&from, &mine.join("scenarios").join(scenario));
    }
    Worlds::new(Config {
        content: mine,
        worlds: dir.path().join("worlds"),
        idle: None,
        clock: Arc::new(|| Box::new(FixedClock(0))),
        server_token: None,
        oidc: None,
        tls: None,
        discord: charming_rpg_server::DiscordPosting::Off,
        files: charming_rpg_server::FilesConfig::default(),
        limits: Default::default(),
    })
    .unwrap()
}

/// A game system's name, which a library's list of characters and the
/// workshop's list of designs ask for each of, is kept with the game
/// system: a fifth edition game was read and checked again, half a second, on every list.
#[test]
fn a_game_systems_name_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let worlds = worlds_over(&dir, &["dicey"], &[]);
    let name = worlds.system("dicey").unwrap().name;
    let loads = worlds.definitions_loads();
    assert_eq!(loads, 1);
    assert_eq!(worlds.system("dicey").unwrap().name, name);
    worlds.system_definitions("dicey").unwrap();
    assert_eq!(worlds.definitions_loads(), loads, "read again");
}

/// The list of content keeps each game system it loads, so a draft or a
/// library's list after it does not load it again; and it loads each
/// scenario only with the game system the scenario names. It tried each
/// game system in turn, so every scenario of one after a fifth edition game read a fifth edition game.
#[test]
fn the_content_list_loads_each_game_once() {
    let dir = tempfile::tempdir().unwrap();
    // Dicey comes before Uugh!, whose scenario this is
    let worlds = worlds_over(&dir, &["dicey", "uugh"], &["morning_bonk"]);
    let content = worlds.content();
    let bonk = content.scenarios.iter().find(|s| s.id == "morning_bonk");
    assert_eq!(bonk.and_then(|s| s.system.as_deref()), Some("uugh"));
    // Each game system, and the scenario with its own
    assert_eq!(worlds.definitions_loads(), 3);
    worlds.system_definitions("uugh").unwrap();
    worlds.system("dicey").unwrap();
    assert_eq!(worlds.definitions_loads(), 3, "a game system read again");
}

/// Requests which need the list of content, or a game system, at once, as
/// a page's first requests after a restart do, wait for the one load
/// rather than each loading it: a fifth edition game was loaded three times at once.
#[test]
fn requests_at_once_wait_for_one_load() {
    let dir = tempfile::tempdir().unwrap();
    let worlds = Arc::new(worlds_over(
        &dir,
        &["Kinetic Campus", "dicey", "uugh"],
        &["campus_dash", "morning_bonk", "bonk_field"],
    ));
    let at_once = |ask: fn(&Worlds)| {
        let start = Arc::new(std::sync::Barrier::new(4));
        let asking: Vec<_> = (0..4)
            .map(|_| {
                let (worlds, start) = (Arc::clone(&worlds), Arc::clone(&start));
                std::thread::spawn(move || {
                    start.wait();
                    ask(&worlds);
                })
            })
            .collect();
        for one in asking {
            one.join().unwrap();
        }
    };
    at_once(|w| {
        w.system_definitions("dicey").unwrap();
    });
    assert_eq!(worlds.definitions_loads(), 1, "loaded more than once");
    at_once(|w| {
        w.content();
    });
    assert_eq!(worlds.content_loads(), 1, "listed more than once");
}

/// What the browser's module is sent of a game system is made once, and
/// made again, with another tag, when a file of the game system changes.
#[test]
fn the_rules_for_the_module_are_kept_until_the_game_system_changes() {
    let dir = tempfile::tempdir().unwrap();
    let worlds = worlds_over(&dir, &["dicey"], &[]);
    let first = worlds.creation_rules("dicey", &[]).unwrap();
    let again = worlds.creation_rules("dicey", &[]).unwrap();
    assert!(Arc::ptr_eq(&first, &again));
    assert_eq!(worlds.definitions_loads(), 1);

    let file = dir.path().join("content/systems/dicey/system.charmrpg");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replacen("= \"Dicey\"", "= \"Dicey, again\"", 1)).unwrap();
    let changed = worlds.creation_rules("dicey", &[]).unwrap();
    assert_ne!(changed.tag, first.tag);
    assert!(String::from_utf8_lossy(&changed.json).contains("Dicey, again"));
}

/// Worlds of one scenario each hold a game of their own, and share what the
/// module is sent of it: one set of rules, written and gzipped once. The
/// least lately asked for is forgotten when more distinct games than the
/// most are asked about, and is made again if asked for again.
#[test]
fn the_rules_for_the_module_are_shared_by_worlds_with_the_same_game_and_few_are_kept() {
    use charming_rpg_server::MOST_CREATION_RULES;
    let dir = tempfile::tempdir().unwrap();
    let worlds = worlds_over(&dir, &["dicey"], &[]);
    let game = worlds.draft_definitions("dicey", &[]).unwrap();
    let first = worlds.creation_rules_of(Arc::clone(&game)).unwrap();
    // A hundred worlds, each with a game of its own which is the same
    let own: Vec<_> = (0..100).map(|_| Arc::new((*game).clone())).collect();
    for g in &own {
        let rules = worlds.creation_rules_of(Arc::clone(g)).unwrap();
        assert!(Arc::ptr_eq(&first, &rules));
    }
    assert_eq!(worlds.creation_rules_kept(), 1);
    // Asking again for one of them is not worked out again
    assert!(Arc::ptr_eq(
        &first,
        &worlds.creation_rules_of(Arc::clone(&own[7])).unwrap()
    ));

    // Games which differ in what is sent are each kept, up to the most
    let made = |n: usize| {
        let mut other = (*game).clone();
        other.system.name = format!("Dicey number {n}");
        worlds.creation_rules_of(Arc::new(other)).unwrap()
    };
    let rules: Vec<_> = (0..MOST_CREATION_RULES + 3).map(made).collect();
    assert_eq!(worlds.creation_rules_kept(), MOST_CREATION_RULES);
    let tags: std::collections::BTreeSet<_> = rules.iter().map(|r| r.tag.clone()).collect();
    assert_eq!(tags.len(), rules.len(), "each game sends its own tag");
    // The first, which is the least lately asked for, was forgotten: it is
    // made again, as it was, a set of its own
    let again = made(0);
    assert_eq!(again.tag, rules[0].tag);
    assert!(!Arc::ptr_eq(&again, &rules[0]));
    assert_eq!(worlds.creation_rules_kept(), MOST_CREATION_RULES);
    // The game of the first set, not asked about since, is forgotten too
    // and so is made again
    let plain = worlds.creation_rules_of(Arc::clone(&game)).unwrap();
    assert_eq!(plain.tag, first.tag);
    assert!(!Arc::ptr_eq(&plain, &first));
}

/// A server shut down has closed its worlds for good: whatever still holds
/// a world's worker, such as a Discord poster reading what to post, is
/// refused, rather than opening the world again and keeping its file from
/// the next server, which a busy machine made happen now and then.
#[test]
fn a_world_shut_down_is_not_opened_again() {
    let dir = tempfile::tempdir().unwrap();
    let first = worlds(&dir, None);
    awake(&first, "bonk");
    let held = first.get("bonk").unwrap();
    first.shut_down();
    assert!(first.is_stopping());
    let e = held.call(|g| g.world().tick).unwrap_err();
    assert!(matches!(e, WorkerError::ShutDown), "{e:?}");
    let e = first.call("bonk", |g| g.world().tick).unwrap_err();
    assert!(
        matches!(e, WorldError::Worker(WorkerError::ShutDown)),
        "{e:?}"
    );
    // So the next server opens it at once
    let tick = worlds(&dir, None).call("bonk", |g| g.world().tick).unwrap();
    assert!(tick > 0);
}

#[test]
fn a_designs_check_leaves_out_what_its_game_system_leaves_unsent() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    copy_dir(&content().join("systems/uugh"), &root.join("systems/uugh"));
    // A rule of the game's hears an event nothing in the game sends, as a
    // scenario may send it
    let events = root.join("systems/uugh/events.charmrpg");
    let mut text = std::fs::read_to_string(&events).unwrap();
    text.push_str("\nevent \"game_echo\" {}\nrule \"hear_game_echo\" {\n  on         = game_echo\n  applies_to = being\n  message    = \"Echo.\"\n}\n");
    std::fs::write(&events, text).unwrap();
    let worlds = Worlds::new(Config {
        content: root,
        worlds: dir.path().join("worlds"),
        idle: None,
        clock: Arc::new(|| Box::new(FixedClock(0))),
        server_token: None,
        oidc: None,
        tls: None,
        discord: charming_rpg_server::DiscordPosting::Off,
        files: charming_rpg_server::FilesConfig::default(),
        limits: Default::default(),
    })
    .unwrap();
    let scenario =
        std::fs::read_to_string(content().join("scenarios/morning_bonk/scenario.charmrpg"))
            .unwrap();
    let mut files = BTreeMap::new();
    files.insert("scenario.charmrpg".to_string(), scenario.clone());
    let report = worlds.check_design("uugh", &files).unwrap();
    assert!(report.ok, "{report:?}");
    assert_eq!(report.warnings, [], "the game's own finding is left out");

    // What the design writes is still found
    files.insert(
        "scenario.charmrpg".to_string(),
        format!("{scenario}\nevent \"own_echo\" {{}}\nrule \"hear_own_echo\" {{\n  on         = own_echo\n  applies_to = being\n  message    = \"Echo.\"\n}}\n"),
    );
    let report = worlds.check_design("uugh", &files).unwrap();
    let said: Vec<&str> = report.warnings.iter().map(|w| w.message.as_str()).collect();
    assert_eq!(said, ["event `own_echo` is heard, but nothing sends it"]);
}
