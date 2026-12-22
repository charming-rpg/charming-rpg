//! Worlds sent out as archives and taken in.

use super::*;

/// A world played a few steps, with a picture, and downloaded as its GM.
async fn played_table(stack: &Stack) -> (String, String, String) {
    let (gina, bob, cy) = stack.manual_table().await;
    stack.wake_up("table", &gina).await;
    let (status, _, said) = stack
        .send_bytes(
            "POST",
            "/api/v1/worlds/table/assets?label=The%20mill",
            &gina,
            a_png(7),
        )
        .await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "{}",
        String::from_utf8_lossy(&said)
    );
    (gina, bob, cy)
}

/// A world file as layout 12 kept it, for a world of an older layout.
fn as_layout_12(path: &std::path::Path) {
    use std::io::Read;
    let conn = rusqlite::Connection::open(path).unwrap();
    let kept: Vec<(String, String)> = {
        let mut query = conn
            .prepare(
                "SELECT w.key, s.data FROM world w JOIN definition_sets s ON s.hash = w.value
                 WHERE w.key = 'definitions' OR w.key LIKE 'definitions.%'",
            )
            .unwrap();
        let rows = query
            .query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))
            })
            .unwrap();
        rows.map(|row| {
            let (key, data) = row.unwrap();
            let mut json = String::new();
            flate2::read::DeflateDecoder::new(data.as_slice())
                .read_to_string(&mut json)
                .unwrap();
            (key, json)
        })
        .collect()
    };
    conn.execute_batch(
        "CREATE TABLE definitions (
            id INTEGER PRIMARY KEY,
            kind TEXT NOT NULL,
            name TEXT,
            source_file TEXT,
            source_line INTEGER,
            definition TEXT NOT NULL
        )",
    )
    .unwrap();
    for (key, json) in kept {
        let definitions: Value = serde_json::from_str(&json).unwrap();
        if key == "definitions" {
            for (kind, value) in definitions.as_object().unwrap() {
                let items = match value {
                    Value::Array(items) => items.iter().map(|i| (format!("{kind}[]"), i)).collect(),
                    single => vec![(kind.clone(), single)],
                };
                for (kind, item) in items {
                    conn.execute(
                        "INSERT INTO definitions (kind, definition) VALUES (?1, ?2)",
                        rusqlite::params![kind, item.to_string()],
                    )
                    .unwrap();
                }
            }
            conn.execute("DELETE FROM world WHERE key = 'definitions'", [])
                .unwrap();
        } else {
            conn.execute(
                "UPDATE world SET value = ?1 WHERE key = ?2",
                rusqlite::params![json, key],
            )
            .unwrap();
        }
    }
    conn.execute_batch("DROP TABLE definition_sets; VACUUM")
        .unwrap();
    conn.pragma_update(None, "user_version", 12).unwrap();
}

/// Every file in the worlds folder, with those in folders inside it.
fn files_under(dir: &std::path::Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(next) = todo.pop() {
        for entry in std::fs::read_dir(&next).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                todo.push(path);
            } else {
                found.push(path.strip_prefix(dir).unwrap().display().to_string());
            }
        }
    }
    found.sort();
    found
}

#[tokio::test]
async fn a_world_goes_out_as_an_archive_and_comes_back_in_as_a_new_one() {
    let stack = stack().await;
    let (gina, bob, _) = played_table(&stack).await;
    // Bob plays a seat
    assert_eq!(stack.claim(&bob, "table", "uugh").await, StatusCode::OK);
    // Its tokens as they are now, which the new world must not honour
    let (_, old) = stack
        .send(
            "POST",
            "/api/v1/worlds/table/tokens?keep_members=true",
            Some(&gina),
            None,
        )
        .await;
    let old_gm = old["gm"].as_str().unwrap().to_string();
    let (_, before) = stack
        .send("GET", "/api/v1/worlds/table/timeline", Some(&gina), None)
        .await;

    // Its GM alone, and the same bytes each time
    let (status, _, _) = stack
        .send_bytes("GET", "/api/v1/worlds/table/download", &bob, Vec::new())
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, kind, archive) = stack
        .send_bytes("GET", "/api/v1/worlds/table/download", &gina, Vec::new())
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(kind, "application/zip");
    let (_, _, again) = stack
        .send_bytes("GET", "/api/v1/worlds/table/download", &gina, Vec::new())
        .await;
    assert_eq!(archive, again);

    // What it holds: the world, its seats, and its picture with its label
    let held =
        charming_rpg_storage::archive::read(&archive, &charming_rpg_storage::archive::ANY).unwrap();
    let manifest = &held.manifest;
    assert_eq!(
        (manifest.kind, manifest.id.as_str()),
        (charming_rpg_storage::archive::Kind::World, "table")
    );
    assert_eq!(manifest.needs.system.as_ref().unwrap().id, "uugh");
    assert!(manifest.needs.scenario.is_some());
    assert_eq!(manifest.authors, vec!["gina".to_string()]);
    let paths: Vec<&str> = manifest.files.iter().map(|e| e.path.as_str()).collect();
    assert!(paths.contains(&"world/world.db"), "{paths:?}");
    assert!(paths.contains(&"world/seats.json"), "{paths:?}");
    let picture = manifest
        .files
        .iter()
        .find(|e| e.path.starts_with("assets/"))
        .unwrap();
    assert_eq!(picture.label.as_deref(), Some("The mill"));
    let seats: Value = serde_json::from_slice(&held.files["world/seats.json"]).unwrap();
    assert_eq!(seats[0]["key"], "uugh", "{seats}");
    // Its members and tokens are not carried
    let text = String::from_utf8_lossy(&archive);
    assert!(!text.contains(&old_gm));
    assert!(!text.contains("bob@example.org"));

    // Another GM looks, and takes it as a new world, whose id is free
    let hal = stack.sign_in("hal", "hal@example.org").await;
    let look = |bytes: Vec<u8>| stack.send_bytes("POST", "/api/v1/archives/look", &hal, bytes);
    let (status, _, said) = look(archive.clone()).await;
    let seen: Value = serde_json::from_slice(&said).unwrap();
    assert_eq!(status, StatusCode::OK, "{seen}");
    assert_eq!(seen["manifest"]["kind"], "world");
    // It says who played which seat, for hal to invite them again
    assert_eq!(
        seen["becomes"],
        json!({"world": "a new world, which you run", "id": "table-2", "seats": seats}),
        "{seen}"
    );
    assert!(
        seats
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["played_by"].is_string()),
        "someone played a seat: {seats}"
    );
    assert_eq!(seen["takes"], true);
    let take = |id: &'static str| {
        let (stack, hal, archive) = (&stack, &hal, archive.clone());
        async move {
            let path = format!("/api/v1/archives?as=world&id={id}");
            stack.send_bytes("POST", &path, hal, archive).await
        }
    };
    let (status, _, said) = take("table-2").await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "{}",
        String::from_utf8_lossy(&said)
    );
    // Imported beside its own world, it takes the name with the lowest free
    // number, as its id takes `-2`
    let first: Value = serde_json::from_slice(&said).unwrap();
    let kept = stack
        .send("GET", "/api/v1/worlds/table", Some(&gina), None)
        .await
        .1["name"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(first["name"], format!("{kept} (2)"), "{first}");
    // The id is taken now, so it is offered the next, and not taken again
    let (_, _, said) = look(archive.clone()).await;
    let seen: Value = serde_json::from_slice(&said).unwrap();
    assert_eq!(seen["becomes"]["id"], "table-3", "{seen}");
    let (status, _, _) = take("table-2").await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _, said) = take("table-3").await;
    let made: Value = serde_json::from_slice(&said).unwrap();
    assert_eq!(status, StatusCode::CREATED, "{made}");
    assert_eq!(made["id"], "table-3");
    // Imported twice, the third of the name
    assert_eq!(made["name"], format!("{kept} (3)"), "{made}");
    assert_eq!(made["summary"]["system"], "uugh");
    assert_eq!(
        made["seats"], seats,
        "the import says who played which seat"
    );

    // Its tokens are new, and it is hal's: the old ones open nothing of it
    let new_gm = made["tokens"]["gm"].as_str().unwrap().to_string();
    assert_ne!(new_gm, old_gm);
    let at = "/api/v1/worlds/table-3";
    let (status, _) = stack.send("GET", at, Some(&new_gm), None).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = stack.send("GET", at, Some(&old_gm), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = stack.send("GET", at, Some(&gina), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "gina is no member of it");
    let (_, me) = stack.send("GET", "/api/v1/me", Some(&hal), None).await;
    assert!(
        me["worlds"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["id"] == "table-3" && w["role"] == "gm"),
        "{me}"
    );

    // The same Timeline, entry for entry, then its own opening; seats free
    let (_, after) = stack
        .send("GET", &format!("{at}/timeline"), Some(&hal), None)
        .await;
    let (was, now) = (
        before["entries"].as_array().unwrap(),
        after["entries"].as_array().unwrap(),
    );
    assert_eq!(&now[..was.len()], &was[..], "the Timeline is the same");
    let (_, seats) = stack
        .send("GET", &format!("{at}/seats"), Some(&hal), None)
        .await;
    assert!(
        seats
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["taken"] == false),
        "{seats}"
    );

    // Its picture is in the file store, and the world lists it
    let (_, listed) = stack
        .send("GET", &format!("{at}/assets"), Some(&hal), None)
        .await;
    assert_eq!(listed["assets"][0]["label"], "The mill", "{listed}");
    let hash = charming_rpg_storage::files::FileHash::parse(&picture.sha256).unwrap();
    assert!(stack.worlds.served().store().has(&hash).unwrap());

    // It is hal's to download in turn, and is the same world: its lineage
    let (status, _, theirs) = stack
        .send_bytes("GET", &format!("{at}/download"), &hal, Vec::new())
        .await;
    assert_eq!(status, StatusCode::OK);
    let theirs =
        charming_rpg_storage::archive::read(&theirs, &charming_rpg_storage::archive::ANY).unwrap();
    assert_eq!(theirs.manifest.lineage, manifest.lineage);
    assert_eq!(theirs.manifest.id, "table-3");
}

#[tokio::test]
async fn a_world_of_an_older_layout_in_an_archive_is_upgraded_on_the_way_in() {
    let stack = stack().await;
    let (gina, _, _) = played_table(&stack).await;
    let (_, _, archive) = stack
        .send_bytes("GET", "/api/v1/worlds/table/download", &gina, Vec::new())
        .await;
    let mut held =
        charming_rpg_storage::archive::read(&archive, &charming_rpg_storage::archive::ANY).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let old = scratch.path().join("world.db");
    std::fs::write(&old, &held.files["world/world.db"]).unwrap();
    as_layout_12(&old);
    held.files
        .insert("world/world.db".into(), std::fs::read(&old).unwrap());
    let older =
        charming_rpg_storage::archive::write(held.manifest, &held.files, &BTreeMap::new()).unwrap();

    let (status, _, said) = stack
        .send_bytes("POST", "/api/v1/archives?as=world&id=old", &gina, older)
        .await;
    let made: Value = serde_json::from_slice(&said).unwrap();
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let file = stack.dir.path().join("worlds/old.db");
    let conn = rusqlite::Connection::open(&file).unwrap();
    let layout: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(layout, charming_rpg_storage::SCHEMA_VERSION);
    let (status, summary) = stack
        .send("GET", "/api/v1/worlds/old", Some(&gina), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{summary}");
}

#[tokio::test]
async fn a_world_file_which_is_broken_is_refused_and_leaves_nothing() {
    let stack = stack().await;
    let (gina, _, _) = played_table(&stack).await;
    let (_, _, archive) = stack
        .send_bytes("GET", "/api/v1/worlds/table/download", &gina, Vec::new())
        .await;
    let mut held =
        charming_rpg_storage::archive::read(&archive, &charming_rpg_storage::archive::ANY).unwrap();
    // Its header is gone, so it is no database
    let file = held.files.get_mut("world/world.db").unwrap();
    file[..16].fill(0);
    let broken =
        charming_rpg_storage::archive::write(held.manifest, &held.files, &BTreeMap::new()).unwrap();

    let folder = stack.dir.path().join("worlds");
    let before = files_under(&folder);
    let (status, _, said) = stack
        .send_bytes("POST", "/api/v1/archives?as=world&id=broken", &gina, broken)
        .await;
    let said = String::from_utf8(said).unwrap();
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{said}");
    assert!(
        said.contains("world file") && said.contains("damaged"),
        "{said}"
    );
    assert_eq!(files_under(&folder), before, "nothing was left behind");
    let (status, _) = stack
        .send("GET", "/api/v1/worlds/broken", Some(&gina), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_scenario_is_not_taken_in_as_a_world() {
    let (stack, gm) = designing().await;
    let at = playable(&stack, &gm).await;
    let (_, _, scenario) = stack
        .send_bytes("GET", &format!("{at}/download"), &gm, Vec::new())
        .await;
    let (status, _, said) = stack
        .send_bytes("POST", "/api/v1/archives?as=world", &gm, scenario)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(String::from_utf8(said).unwrap().contains("not a world"));
}

/// A game system's archive is the operator's to install: Import, looking
/// and taking, refuses it, saying so.
#[tokio::test]
async fn a_game_system_is_not_taken_in_by_a_gm() {
    use charming_rpg_storage::archive::{Kind, Made, Manifest, Needs};
    let (stack, gm) = designing().await;
    let manifest = Manifest {
        format: charming_rpg_storage::archive::FORMAT,
        kind: Kind::System,
        id: "mysystem".into(),
        name: "My System".into(),
        version: Some("0.1.0".into()),
        lineage: "6f1c0e8a9d2b47e3a5c4f0b1d2e3a4b5".into(),
        needs: Needs::default(),
        made: Made {
            at: 1,
            by: "Charming 0.31.0, API 1.177.0".into(),
            revision: None,
        },
        authors: Vec::new(),
        licence: Some("CC-BY-4.0".into()),
        attribution: None,
        files: Vec::new(),
    };
    let files = BTreeMap::from([(
        "system/system.charmrpg".to_string(),
        b"system \"mysystem\" {}\n".to_vec(),
    )]);
    let archive = charming_rpg_storage::archive::write(manifest, &files, &BTreeMap::new()).unwrap();
    for path in [
        "/api/v1/archives/look",
        "/api/v1/archives?as=new",
        "/api/v1/archives?as=world",
    ] {
        let (status, _, said) = stack.send_bytes("POST", path, &gm, archive.clone()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}");
        let said = String::from_utf8(said).unwrap();
        assert!(
            said.contains("My System is a game system, which is the operator's to install")
                && said.contains("charming-rpg install"),
            "{path}: {said}"
        );
    }
}

/// A scenario's archive says which shared tile sets and themes it needs, and
/// Import, looking and taking, refuses it with words naming each this server
/// lacks, as it does a game system it lacks.
#[tokio::test]
async fn a_scenario_needing_a_tile_set_this_server_lacks_is_refused_naming_it() {
    use charming_rpg_storage::archive::{Kind, Made, Manifest, Need, Needs};
    let (stack, gm) = designing().await;
    let archive = |tilesets: &[&str], themes: &[&str]| {
        let manifest = Manifest {
            format: charming_rpg_storage::archive::FORMAT,
            kind: Kind::Scenario,
            id: "the_old_mill".into(),
            name: "The Old Mill".into(),
            version: Some("1.0.0".into()),
            lineage: "6f1c0e8a9d2b47e3a5c4f0b1d2e3a4b5".into(),
            needs: Needs {
                system: Some(Need {
                    id: "uugh".into(),
                    version: None,
                }),
                tilesets: tilesets.iter().map(|n| n.to_string()).collect(),
                themes: themes.iter().map(|n| n.to_string()).collect(),
                ..Needs::default()
            },
            made: Made {
                at: 1,
                by: "Charming 0.31.0, API 1.177.0".into(),
                revision: None,
            },
            authors: Vec::new(),
            licence: Some("CC-BY-4.0".into()),
            attribution: None,
            files: Vec::new(),
        };
        let files = BTreeMap::from([(
            "scenario/scenario.charmrpg".to_string(),
            b"scenario \"the_old_mill\" {\n  system = \"uugh\"\n}\n".to_vec(),
        )]);
        charming_rpg_storage::archive::write(manifest, &files, &BTreeMap::new()).unwrap()
    };
    let missing = archive(&["atlantis", "swamp-of-sorrow"], &["gilded"]);
    let (status, _, said) = stack
        .send_bytes("POST", "/api/v1/archives/look", &gm, missing.clone())
        .await;
    let seen: Value = serde_json::from_slice(&said).unwrap();
    assert_eq!(status, StatusCode::OK, "{seen}");
    assert_eq!(seen["takes"], false, "{seen}");
    let said: Vec<&str> = seen["needs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["found"] == false)
        .map(|n| n["said"].as_str().unwrap())
        .collect();
    assert_eq!(said.len(), 3, "{seen}");
    assert!(said.iter().any(|s| s.contains("the tile set atlantis")));
    for path in ["/api/v1/archives?as=new", "/api/v1/archives?as=publish"] {
        let (status, _, said) = stack.send_bytes("POST", path, &gm, missing.clone()).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{path}");
        let said = String::from_utf8(said).unwrap();
        assert!(
            said.contains("the tile sets atlantis, swamp-of-sorrow and the theme gilded")
                && said.contains("content/tilesets/"),
            "{path}: {said}"
        );
    }
    // Which the server has, it takes: the shared themes it ships
    let (status, _, said) = stack
        .send_bytes(
            "POST",
            "/api/v1/archives/look",
            &gm,
            archive(&[], &["parchment"]),
        )
        .await;
    let seen: Value = serde_json::from_slice(&said).unwrap();
    assert_eq!(status, StatusCode::OK, "{seen}");
    assert_eq!(seen["takes"], true, "{seen}");
}

/// A world's archive names no member of the server: each id for a person
/// is a hash salted for that archive, the same all through it and not the
/// same in another; and the world taken in again counts who came by those
/// hashes, names none of them, and goes on being played and archived (see
/// What an archive carries in SERVER.md).
#[tokio::test]
async fn a_worlds_archive_names_no_member_and_agrees_with_itself() {
    let stack = stack().await;
    // Ids as long as a provider's own, so a search for one finds nothing else
    let ann = stack
        .sign_in("ann-2f6b81c4d9e0a357", "ann@example.org")
        .await;
    let tokens = stack.create_for_two(&ann, "table", 1).await;
    let gina = stack
        .sign_in("gina-5c1e7a90b3d24f68", "gina@example.org")
        .await;
    stack.invited(&gina, "table", &tokens, "gm").await;
    let bob = stack
        .sign_in("bob-91d0a4e7c2f3856b", "bob@example.org")
        .await;
    let cy = stack.sign_in("cy-e3a8f15b70c9d264", "cy@example.org").await;
    stack.invited(&bob, "table", &tokens, "player").await;
    stack.invited(&cy, "table", &tokens, "player").await;
    stack.claim(&bob, "table", "ugga").await;
    stack.claim(&cy, "table", "uugh").await;
    let uri = "/api/v1/worlds/table/session";
    let (_, members) = stack
        .send("GET", "/api/v1/worlds/table/members", Some(&gina), None)
        .await;
    let ids: Vec<String> = members
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap().to_string())
        .collect();
    assert!(ids.len() >= 4, "{members}");
    let (_, read) = stack.send("GET", uri, Some(&gina), None).await;
    let id_of = |who: &str| {
        read["members"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["name"].as_str().unwrap().contains(who))
            .unwrap()["member"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let (bob_id, cy_id) = (id_of("bob"), id_of("cy"));
    // Bob came, Cy was away and Bob played for them; the GM ran it; and the
    // GM keeps a layout of the page, kept for their id
    let start = json!({"kind": "start", "attendance": [
        {"member": bob_id, "here": "present"},
        {"member": cy_id, "here": "away", "covered": {"kind": "member", "member": bob_id}},
    ]});
    let (_, outcome) = stack.send("POST", uri, Some(&gina), Some(start)).await;
    assert_eq!(outcome["kind"], "accepted", "{outcome}");
    let again = json!({"kind": "attendance", "session": 1, "attendance": [
        {"member": bob_id, "here": "late"},
        {"member": cy_id, "here": "away", "covered": {"kind": "member", "member": bob_id}},
    ]});
    let (_, outcome) = stack.send("POST", uri, Some(&gina), Some(again)).await;
    assert_eq!(outcome["kind"], "accepted", "{outcome}");
    let layout = json!({"windows": [{"columns": [["people"]]}]});
    let (status, _) = stack
        .send(
            "PUT",
            "/api/v1/worlds/table/layout",
            Some(&gina),
            Some(layout),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (_, read) = stack.send("GET", uri, Some(&gina), None).await;
    let ran = read["attendance"]["ran"][0]["member"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(ids.contains(&ran), "the GM who ran it is a member: {read}");

    let download = |who: &String| {
        let who = who.clone();
        let stack = &stack;
        async move {
            let (status, _, bytes) = stack
                .send_bytes("GET", "/api/v1/worlds/table/download", &who, Vec::new())
                .await;
            assert_eq!(status, StatusCode::OK);
            bytes
        }
    };
    let (first, second) = (download(&gina).await, download(&gina).await);
    // Two archives of one world are not the same, as each has its own salt
    assert_ne!(first, second);

    // What each holds, read back from the world's file in it: no id of a
    // member anywhere, not even in a page of the file which was freed
    let read_world = |archive: &[u8]| {
        let held =
            charming_rpg_storage::archive::read(archive, &charming_rpg_storage::archive::ANY)
                .unwrap();
        for id in &ids {
            let found = held.files["world/world.db"]
                .windows(id.len())
                .any(|w| w == id.as_bytes());
            assert!(!found, "the world's file holds the id {id}");
        }
        // The seats say who played them by name, which is the GM's to see,
        // and carry no id: a name here is what the provider called them
        let seats: Value = serde_json::from_slice(&held.files["world/seats.json"]).unwrap();
        for seat in seats.as_array().unwrap() {
            let keys: Vec<&String> = seat.as_object().unwrap().keys().collect();
            assert!(
                keys.iter()
                    .all(|k| ["key", "name", "played_by"].contains(&k.as_str()))
            );
        }
        let scratch = tempfile::tempdir().unwrap();
        let file = scratch.path().join("world.db");
        std::fs::write(&file, &held.files["world/world.db"]).unwrap();
        let conn = rusqlite::Connection::open(&file).unwrap();
        let attendance: String = conn
            .query_row(
                "SELECT value FROM world WHERE key = 'attendance'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let started: String = conn
            .query_row(
                "SELECT payload FROM timeline WHERE kind = 'session started'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let owner: String = conn
            .query_row("SELECT owner FROM layouts", [], |r| r.get(0))
            .unwrap();
        (
            serde_json::from_str::<Value>(&attendance).unwrap(),
            serde_json::from_str::<Value>(&started).unwrap(),
            owner,
        )
    };
    let hashes = |attendance: &Value| -> Vec<String> {
        let mut found = Vec::new();
        for session in attendance.as_array().unwrap() {
            for p in session["people"].as_array().unwrap() {
                found.push(p["member"].as_str().unwrap().to_string());
            }
            for r in session["ran"].as_array().unwrap() {
                found.push(r.as_str().unwrap().to_string());
            }
        }
        found
    };
    let (kept, started, owner) = read_world(&first);
    let (kept_again, _, owner_again) = read_world(&second);
    let ours = hashes(&kept);
    assert!(ours.len() >= 3, "{kept}");
    assert!(ours.iter().all(|h| h.starts_with("hidden-")), "{kept}");
    // The same person is one hash through the attendance, the cover and the
    // `session started` entry of the Timeline
    let said = serde_json::to_string(&started).unwrap();
    assert!(ours.iter().all(|h| said.contains(h.as_str())), "{started}");
    assert_eq!(
        kept[0]["people"][1]["covered"]["member"]["member"], kept[0]["people"][0]["member"],
        "{kept}"
    );
    assert_eq!(
        kept[0]["people"][0]["here"], "late",
        "the edit is the one kept"
    );
    // No two archives share a hash
    let theirs = hashes(&kept_again);
    assert!(
        ours.iter().all(|h| !theirs.contains(h)),
        "{ours:?} {theirs:?}"
    );
    assert!(owner.starts_with("user hidden-"), "{owner}");
    assert_ne!(owner, owner_again);

    // The live world is not changed: it still counts them by their ids
    let (_, rows) = stack
        .send("GET", "/api/v1/worlds/table/attendance", Some(&gina), None)
        .await;
    assert!(
        rows.as_array()
            .unwrap()
            .iter()
            .any(|r| r["member"] == bob_id.as_str()),
        "{rows}"
    );

    // Taken in by another GM: who came is counted by the hashes, none a name
    let hal = stack
        .sign_in("hal-0b7d3e9a41c6f582", "hal@example.org")
        .await;
    let (status, _, said) = stack
        .send_bytes(
            "POST",
            "/api/v1/archives?as=world&id=table-2",
            &hal,
            first.clone(),
        )
        .await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "{}",
        String::from_utf8_lossy(&said)
    );
    let at = "/api/v1/worlds/table-2";
    let (_, rows) = stack
        .send("GET", &format!("{at}/attendance"), Some(&hal), None)
        .await;
    let rows = rows.as_array().unwrap();
    let came: Vec<u64> = rows.iter().map(|r| r["came"].as_u64().unwrap()).collect();
    assert_eq!(came.iter().sum::<u64>(), 1, "only Bob came: {rows:?}");
    for row in rows {
        assert_eq!(row["name"], "Someone no longer here", "{row}");
        assert!(
            row["member"].as_str().unwrap().starts_with("hidden-"),
            "{row}"
        );
    }
    // Played on: a second session, then archived again, naming no member
    // of the server, hal among them
    let (_, who) = stack
        .send("GET", &format!("{at}/members"), Some(&hal), None)
        .await;
    let hal_id = who[0]["id"].as_str().unwrap().to_string();
    for body in [
        json!({"kind": "end"}),
        json!({"kind": "start", "attendance": []}),
    ] {
        let (_, outcome) = stack
            .send("POST", &format!("{at}/session"), Some(&hal), Some(body))
            .await;
        assert_eq!(outcome["kind"], "accepted", "{outcome}");
    }
    let (_, _, third) = stack
        .send_bytes("GET", &format!("{at}/download"), &hal, Vec::new())
        .await;
    let held =
        charming_rpg_storage::archive::read(&third, &charming_rpg_storage::archive::ANY).unwrap();
    let file = &held.files["world/world.db"];
    for id in ids.iter().chain([&hal_id]) {
        assert!(
            !file.windows(id.len()).any(|w| w == id.as_bytes()),
            "the archive of the imported world holds {id}"
        );
    }
    let (_, rows) = stack
        .send(
            "GET",
            &format!("{at}/attendance?gms=true"),
            Some(&hal),
            None,
        )
        .await;
    assert!(
        rows.as_array().unwrap().iter().any(|r| r["gm"] == true),
        "hal ran the second session: {rows}"
    );
}
