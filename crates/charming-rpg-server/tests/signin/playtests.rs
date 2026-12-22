//! A design tried in test worlds, published, weighed, and its maps taken back.

use super::*;

/// A design becomes a world in one press, with its designer as GM, and
/// editing the design changes no world made from it (see Play-testing in
/// MVP44.md).
#[tokio::test]
async fn a_gm_play_tests_a_design() {
    let (stack, gm) = designing().await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "The Old Mill", "system": "uugh"})),
        )
        .await;
    let id = made["id"].as_str().unwrap().to_string();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");

    // With no characters it has errors, and cannot be played.
    let (status, refused) = stack
        .send("POST", &at("/play"), Some(&gm), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
    assert!(
        refused["error"]
            .as_str()
            .unwrap()
            .starts_with("The Old Mill cannot be played until it has no errors:"),
        "{refused}"
    );

    let scenario = made["files"]["scenario.charmrpg"].as_str().unwrap();
    let fixed = scenario.replace("system = uugh", "system = uugh\n  player = grok");
    stack
        .send(
            "PUT",
            &at("/files/scenario.charmrpg"),
            Some(&gm),
            Some(json!({"text": fixed, "revision": 1})),
        )
        .await;
    let folk = |life: u32| {
        format!(
            "entity \"cave\" {{\n  type = place\n}}\n\nentity \"grok\" {{\n  type     = character\n  location = cave\n  STR      = 3\n  INT      = 1\n  BNK      = 2\n  LIF      = {life}\n}}\n"
        )
    };
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/folk.charmrpg"),
            Some(&gm),
            Some(json!({"text": folk(5), "revision": 2})),
        )
        .await;
    assert_eq!(saved["check"]["ok"], true, "{saved}");

    let (status, played) = stack
        .send("POST", &at("/play"), Some(&gm), Some(json!({"seed": "3"})))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{played}");
    assert_eq!(played["id"], "the-old-mill-test-1");
    assert_eq!(played["summary"]["scenario"], "the_old_mill", "{played}");
    // The designer is its GM, by their session.
    let (status, grok) = stack
        .send(
            "GET",
            "/api/v1/worlds/the-old-mill-test-1/entities/grok",
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{grok}");
    assert_eq!(
        grok["attributes"]["LIF"],
        json!({"kind": "number", "value": "5"})
    );

    // Editing the design changes no world made from it.
    stack
        .send(
            "PUT",
            &at("/files/folk.charmrpg"),
            Some(&gm),
            Some(json!({"text": folk(9), "revision": 3})),
        )
        .await;
    let (_, grok) = stack
        .send(
            "GET",
            "/api/v1/worlds/the-old-mill-test-1/entities/grok",
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(
        grok["attributes"]["LIF"],
        json!({"kind": "number", "value": "5"})
    );

    // Played again, it is a new world, as the design is now.
    let (_, again) = stack
        .send("POST", &at("/play"), Some(&gm), Some(json!({})))
        .await;
    assert_eq!(again["id"], "the-old-mill-test-2", "{again}");
    let (_, grok) = stack
        .send(
            "GET",
            "/api/v1/worlds/the-old-mill-test-2/entities/grok",
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(
        grok["attributes"]["LIF"],
        json!({"kind": "number", "value": "9"})
    );

    // Listed with its design, and among the designer's worlds.
    let (_, read) = stack.send("GET", &at(""), Some(&gm), None).await;
    let tests: Vec<&str> = read["worlds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["world"].as_str().unwrap())
        .collect();
    assert_eq!(tests, ["the-old-mill-test-1", "the-old-mill-test-2"]);
    let (_, me) = stack.send("GET", "/api/v1/me", Some(&gm), None).await;
    let first = me["worlds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["id"] == "the-old-mill-test-1")
        .unwrap();
    assert_eq!(first["design"], json!({"id": id, "name": "The Old Mill"}));
    assert_eq!(first["role"], "gm");

    // The first removed, the design lists the second alone.
    let (status, _) = stack
        .send(
            "DELETE",
            "/api/v1/worlds/the-old-mill-test-1",
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (_, read) = stack.send("GET", &at(""), Some(&gm), None).await;
    assert_eq!(read["worlds"].as_array().unwrap().len(), 1);

    // Nobody else can play it.
    let other = stack.sign_in("other", "other@example.org").await;
    let (status, _) = stack
        .send("POST", &at("/play"), Some(&other), Some(json!({})))
        .await;
    assert_ne!(status, StatusCode::CREATED);
}

/// A design's revision as it is now.
async fn revision_of(stack: &Stack, gm: &str, at: &str) -> Value {
    let (_, read) = stack.send("GET", at, Some(gm), None).await;
    read["revision"].clone()
}

/// Test worlds kept few (see Test worlds in docs/server/api-server.md): Play again replaces the newest
/// play test, but not one someone else is in, one open, or one made to
/// draw the maps in; a design has ten at most; and removing a design can
/// remove its tests with it.
#[tokio::test]
async fn a_designs_test_worlds_are_replaced_and_go_with_it() {
    let (stack, gm) = designing().await;
    let at = playable(&stack, &gm).await;
    let to_play = format!("{at}/play");
    // Each a second after the last, as a GM's clicks are
    let play = |body: Value| {
        stack.pass_time(1);
        stack.send("POST", &to_play, Some(&gm), Some(body))
    };
    let tests = || async {
        let (_, read) = stack.send("GET", &at, Some(&gm), None).await;
        read["worlds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| {
                (
                    w["world"].as_str().unwrap().to_string(),
                    w["kind"].as_str().unwrap().to_string(),
                )
            })
            .collect::<Vec<_>>()
    };

    let (status, first) = play(json!({})).await;
    assert_eq!(status, StatusCode::CREATED, "{first}");
    let (_, drawn) = play(json!({"draw": true})).await;
    assert_eq!(drawn["id"], "the-old-mill-test-2", "{drawn}");
    // Replaces the play test, never the world drawn in
    let (status, again) = play(json!({"replace": true})).await;
    assert_eq!(status, StatusCode::CREATED, "{again}");
    assert_eq!(again["replaced"], "the-old-mill-test-1", "{again}");
    let pair = |w: &str, k: &str| (w.to_string(), k.to_string());
    assert_eq!(
        tests().await,
        [
            pair("the-old-mill-test-2", "draw"),
            pair("the-old-mill-test-3", "play")
        ]
    );

    // One open is kept, and the answer says why
    let open = stack.stream("the-old-mill-test-3", &gm).await;
    let (_, kept) = play(json!({"replace": true})).await;
    assert_eq!(kept["kept"]["world"], "the-old-mill-test-3", "{kept}");
    assert!(
        kept["kept"]["why"].as_str().unwrap().contains("is open"),
        "{kept}"
    );
    assert!(kept.get("replaced").is_none(), "{kept}");
    drop(open);

    // One someone else has joined is kept, and listed as joined
    let newest = kept["id"].as_str().unwrap().to_string();
    let player = stack.sign_in("player", "player@example.org").await;
    let (status, _) = stack
        .invited(&player, &newest, &kept["tokens"], "player")
        .await;
    assert_eq!(status, StatusCode::OK);
    let (_, read) = stack.send("GET", &at, Some(&gm), None).await;
    let listed = read["worlds"].as_array().unwrap();
    assert_eq!(listed.last().unwrap()["joined"], true, "{read}");
    assert!(listed[0].get("joined").is_none(), "{read}");
    let (_, kept) = play(json!({"replace": true})).await;
    assert!(
        kept["kept"]["why"]
            .as_str()
            .unwrap()
            .contains("someone else is in"),
        "{kept}"
    );

    // Ten at most, unless one is replaced
    let mut count = tests().await.len();
    while count < 10 {
        let (status, made) = play(json!({})).await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        count += 1;
    }
    let (status, refused) = play(json!({})).await;
    assert_eq!(status, StatusCode::CONFLICT, "{refused}");
    assert_eq!(
        refused["error"],
        "The Old Mill has 10 test worlds, the most a design has: remove one first"
    );
    let (status, replaced) = play(json!({"replace": true})).await;
    assert_eq!(status, StatusCode::CREATED, "{replaced}");
    assert_eq!(tests().await.len(), 10);

    // Removed with its design, but for the one someone else is in
    let (status, removed) = stack
        .send("DELETE", &format!("{at}?worlds=remove"), Some(&gm), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{removed}");
    assert_eq!(
        removed["worlds_removed"].as_array().unwrap().len(),
        9,
        "{removed}"
    );
    assert_eq!(
        removed["worlds_kept"][0]["world"],
        newest.as_str(),
        "{removed}"
    );
    let (_, me) = stack.send("GET", "/api/v1/me", Some(&gm), None).await;
    let left: Vec<&str> = me["worlds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["id"].as_str().unwrap())
        .collect();
    assert_eq!(left, [newest.as_str()]);
    let (status, _) = stack
        .send("DELETE", "/api/v1/designs/none?worlds=all", Some(&gm), None)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// A design published as a scenario New world offers its owner (see Published scenarios in docs/server/api-server.md): a world made from it, its next
/// chapter, an id another has refused, and unpublished, its worlds going on.
#[tokio::test]
async fn a_gm_publishes_a_design_and_plays_it_for_real() {
    let stack = stack_naming(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        content(),
        &["gm@example.org", "other@example.org"],
    )
    .await;
    let gm = stack.sign_in("gm", "gm@example.org").await;
    let other = stack.sign_in("other", "other@example.org").await;
    let at = playable(&stack, &gm).await;
    let listed = |content: &Value| {
        content["scenarios"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == "the_old_mill")
            .cloned()
    };

    // Not offered until it is published
    let (_, content) = stack.send("GET", "/api/v1/content", Some(&gm), None).await;
    assert_eq!(listed(&content), None);
    // A revision the design has moved on from is refused, and publishes nothing
    let (status, refused) = stack
        .send(
            "POST",
            &format!("{at}/publish"),
            Some(&gm),
            Some(json!({"revision": 2})),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{refused}");
    assert!(
        refused["error"]
            .as_str()
            .unwrap()
            .contains("has changed since you read it: it is at revision 3"),
        "{refused}"
    );
    let (_, content) = stack.send("GET", "/api/v1/content", Some(&gm), None).await;
    assert_eq!(listed(&content), None);
    let (_, read) = stack.send("GET", &at, Some(&gm), None).await;
    assert!(read.get("published").is_none(), "{read}");
    // A publish which names no revision is not one
    let (status, _) = stack
        .send("POST", &format!("{at}/publish"), Some(&gm), None)
        .await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    let (status, published) = stack
        .send(
            "POST",
            &format!("{at}/publish"),
            Some(&gm),
            Some(json!({"revision": 3})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{published}");
    assert_eq!(
        published,
        json!({"revision": 3, "scenario": "the_old_mill"})
    );
    let (_, read) = stack.send("GET", &at, Some(&gm), None).await;
    assert_eq!(
        read["published"],
        json!({"revision": 3, "scenario": "the_old_mill"})
    );

    // Offered to its owner alone, as theirs
    let (_, content) = stack.send("GET", "/api/v1/content", Some(&gm), None).await;
    let offered = listed(&content).unwrap();
    assert_eq!(offered["name"], "The Old Mill", "{offered}");
    assert_eq!(offered["system"], "uugh");
    assert_eq!(offered["design"], read["id"]);
    let (_, theirs) = stack
        .send("GET", "/api/v1/content", Some(&other), None)
        .await;
    assert_eq!(listed(&theirs), None);

    // A world from it, as from one of the server's; not for another GM
    let new_world = |id: &str| json!({"id": id, "system": "uugh", "scenario": "the_old_mill"});
    let (status, made) = stack
        .send("POST", "/api/v1/worlds", Some(&gm), Some(new_world("mill")))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    assert_eq!(made["summary"]["scenario"], "the_old_mill");
    let (status, refused) = stack
        .send(
            "POST",
            "/api/v1/worlds",
            Some(&other),
            Some(new_world("theft")),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{refused}");

    // Changed since, it says so, and changes no world until published again
    let (_, read) = stack.send("GET", &at, Some(&gm), None).await;
    let folk = read["files"]["folk.charmrpg"]
        .as_str()
        .unwrap()
        .replace("LIF      = 5", "LIF      = 7")
        + "\nentity \"yard\" {\n  type = place\n}\n";
    let (status, _) = stack
        .send(
            "PUT",
            &format!("{at}/files/folk.charmrpg"),
            Some(&gm),
            Some(json!({"text": folk, "revision": 3})),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (_, read) = stack.send("GET", &at, Some(&gm), None).await;
    assert_eq!(read["published"]["changed"], true, "{read}");
    let grok_lif = |world: &'static str| {
        let gm = gm.clone();
        let stack = &stack;
        async move {
            let (_, grok) = stack
                .send(
                    "GET",
                    &format!("/api/v1/worlds/{world}/entities/grok"),
                    Some(&gm),
                    None,
                )
                .await;
            grok["attributes"]["LIF"]["value"].clone()
        }
    };
    let (status, _) = stack
        .send(
            "POST",
            "/api/v1/worlds",
            Some(&gm),
            Some(new_world("mill-two")),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(grok_lif("mill-two").await, "5");
    let (_, again) = stack
        .send(
            "POST",
            &format!("{at}/publish"),
            Some(&gm),
            Some(json!({"revision": 4})),
        )
        .await;
    assert_eq!(again["revision"], 4, "{again}");
    let (_, read) = stack.send("GET", &at, Some(&gm), None).await;
    assert!(read["published"].get("changed").is_none(), "{read}");

    // The next chapter is offered it, and goes on in it, as it is now:
    // the characters go on as they were, and the yard is new
    let yard = |world: &'static str| {
        let gm = gm.clone();
        let stack = &stack;
        async move {
            let path = format!("/api/v1/worlds/{world}/entities/yard");
            stack.send("GET", &path, Some(&gm), None).await.0
        }
    };
    assert_eq!(yard("mill").await, StatusCode::NOT_FOUND);
    let (_, next) = stack
        .send("GET", "/api/v1/worlds/mill/scenarios", Some(&gm), None)
        .await;
    assert!(
        next["scenarios"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["id"] == "the_old_mill"),
        "{next}"
    );
    let (status, chapter) = stack
        .send(
            "POST",
            "/api/v1/worlds/mill/chapters",
            Some(&gm),
            Some(json!({"scenario": "the_old_mill"})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{chapter}");
    assert_eq!(yard("mill").await, StatusCode::OK);
    assert_eq!(grok_lif("mill").await, "5");

    // Its folder, lost, is written again from the users' store
    let kept = stack.dir.path().join("worlds/scenarios/the_old_mill");
    assert!(kept.join("folk.charmrpg").is_file());
    std::fs::remove_dir_all(&kept).unwrap();
    let (status, made) = stack
        .send(
            "POST",
            "/api/v1/worlds",
            Some(&gm),
            Some(new_world("mill-three")),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    assert!(kept.join("folk.charmrpg").is_file());

    // Another GM's design of the same id, or one of the server's, is refused
    let theirs = playable(&stack, &other).await;
    let theirs_at = revision_of(&stack, &other, &theirs).await;
    let (status, refused) = stack
        .send(
            "POST",
            &format!("{theirs}/publish"),
            Some(&other),
            Some(json!({"revision": theirs_at})),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{refused}");
    assert!(
        refused["error"]
            .as_str()
            .unwrap()
            .starts_with("The Old Mill cannot be published as `the_old_mill`: another scenario on this server goes by that id"),
        "{refused}"
    );

    // Unpublished, it is no longer offered, and its worlds go on
    let (status, _) = stack
        .send("DELETE", &format!("{at}/publish"), Some(&gm), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let (_, content) = stack.send("GET", "/api/v1/content", Some(&gm), None).await;
    assert_eq!(listed(&content), None);
    let (status, _) = stack
        .send(
            "POST",
            "/api/v1/worlds",
            Some(&gm),
            Some(new_world("mill-four")),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(yard("mill").await, StatusCode::OK);
    let (_, read) = stack.send("GET", &at, Some(&gm), None).await;
    assert!(read.get("published").is_none(), "{read}");
    // Still kept for its worlds, so another design cannot take its id
    let (status, _) = stack
        .send(
            "POST",
            &format!("{theirs}/publish"),
            Some(&other),
            Some(json!({"revision": theirs_at})),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = stack
        .send("DELETE", &format!("{at}/publish"), Some(&gm), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Imported and published by another GM, it is given a free id, as a
    // copy is, where it would have been refused in the language's words
    let (_, _, archive) = stack
        .send_bytes("GET", &format!("{at}/download"), &gm, Vec::new())
        .await;
    let (status, _, body) = stack
        .send_bytes("POST", "/api/v1/archives?as=publish", &other, archive)
        .await;
    let taken: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, StatusCode::CREATED, "{taken}");
    assert_eq!(
        taken["renamed"],
        json!({"from": "the_old_mill", "to": "the_old_mill_2"})
    );
    assert_eq!(taken["published"]["scenario"], "the_old_mill_2", "{taken}");
}

/// A next chapter from a published scenario, with the users' store in
/// PostgreSQL where the tests have one: its client blocks, so asking it
/// outside a blocking thread brought the whole server down (a play-test,
/// 2026-11-30: "Cannot start a runtime from within a runtime").
#[tokio::test]
async fn a_next_chapter_from_a_published_design_asks_the_store_safely() {
    // Opened, and dropped at the end, in a blocking thread, as the server
    // does: its client blocks as it connects and as it closes
    let users: Arc<dyn UserStore> = match std::env::var("CHARMING_TEST_DATABASE_URL") {
        Ok(url) => tokio::task::spawn_blocking(move || {
            Arc::new(charming_rpg_storage::PostgresUsers::open(&url).unwrap()) as Arc<dyn UserStore>
        })
        .await
        .unwrap(),
        Err(_) => Arc::new(MemoryUsers::new()),
    };
    let kept = Arc::clone(&users);
    let stack = stack_naming(users, &[], &[], content(), &["gm@example.org"]).await;
    let gm = stack.sign_in("gm", "gm@example.org").await;
    // Its own id, as the database may outlive one run of the tests
    let name = format!("The Mill {}", std::process::id());
    let id = name.to_lowercase().replace(' ', "_");
    let at = playable_named(&stack, &gm, &name).await;
    let revision = revision_of(&stack, &gm, &at).await;
    let (status, published) = stack
        .send(
            "POST",
            &format!("{at}/publish"),
            Some(&gm),
            Some(json!({"revision": revision})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{published}");
    let (status, made) = stack
        .send(
            "POST",
            "/api/v1/worlds",
            Some(&gm),
            Some(json!({"id": "chaptered", "system": "uugh", "scenario": id})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    // Its folder lost, so the store is asked to write it again
    std::fs::remove_dir_all(stack.dir.path().join("worlds/scenarios").join(&id)).unwrap();
    for path in [
        "/api/v1/worlds/chaptered/chapters/check",
        "/api/v1/worlds/chaptered/chapters",
    ] {
        let (status, report) = stack
            .send("POST", path, Some(&gm), Some(json!({"scenario": id})))
            .await;
        assert_eq!(status, StatusCode::OK, "{path}: {report}");
    }
    drop(stack);
    tokio::task::spawn_blocking(move || drop(kept))
        .await
        .unwrap();
}

/// An encounter's treasure read back by the builder as rewards chosen, as
/// an ending's are, with what the game offers to give (see The builder's
/// treasure in docs/page/gm-screen.md).
#[tokio::test]
async fn the_builder_reads_an_encounters_treasure_as_rewards_chosen() {
    let users = Arc::new(MemoryUsers::new());
    let stack = stack_naming(users.clone(), &[], &[], web_content(), &["gm@example.org"]).await;
    let gm = stack.sign_in("gm", "gm@example.org").await;
    let (status, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "Ambush Again", "system": "duel", "from": "duel_ambush"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let id = made["id"].as_str().unwrap().to_string();
    let (status, read) = stack
        .send(
            "GET",
            &format!("/api/v1/designs/{id}/encounters"),
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{read}");
    let ambush = read["encounters"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "ambush")
        .unwrap();
    assert_eq!(
        ambush["chosen"],
        json!([
            {
                "procedure": "pay_purse",
                "to": {"param": "to", "whom": {"kind": "entity", "value": "prize"}},
                "values": [{"name": "amount", "value": {"kind": "number", "value": "40"}}],
            },
            {
                "procedure": "give_charm",
                "to": {"param": "to", "whom": {"kind": "entity", "value": "prize"}},
                "values": [{"name": "charm", "value": {"kind": "definition", "value": "lucky_charm"}}],
            },
        ]),
        "{read}"
    );
    assert_eq!(ambush["why"], Value::Null);
    let offered: Vec<&str> = read["rewards"]["offers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["label"].as_str().unwrap())
        .collect();
    assert!(
        offered.contains(&"Gold") && offered.contains(&"A charm"),
        "{read}"
    );
    assert!(
        read["rewards"]["to"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["entity_type"] == "purse"
                && t["own"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|o| o["key"] == "prize")),
        "{read}"
    );
}

/// The encounter builder's side (see The builder in MVP44.md): what a
/// design's encounters may hold, how hard a fight would be against each
/// party, the party kept, and an encounter started as it is played.
#[tokio::test]
async fn a_gm_weighs_a_designs_fight_and_plays_it() {
    let users = Arc::new(MemoryUsers::new());
    let stack = stack_naming(users.clone(), &[], &[], web_content(), &["gm@example.org"]).await;
    let gm = stack.sign_in("gm", "gm@example.org").await;
    let (status, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "Night Again", "system": "duel", "from": "duel_night"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let id = made["id"].as_str().unwrap().to_string();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");

    // Red holds a school, which makes Red no place
    let (status, saved) = stack
        .send(
            "PUT",
            &at("/files/kit.charmrpg"),
            Some(&gm),
            Some(json!({
                "text": "entity \"red_school\" {\n  type     = school\n  location = red\n  holder   = \"schools\"\n}\n",
                "revision": made["revision"],
            })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["check"]["ok"], true, "{saved}");

    let (status, read) = stack.send("GET", &at("/encounters"), Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{read}");
    assert_eq!(read["from"], "fighter");
    assert_eq!(read["difficulty"], true);
    assert!(
        read["kinds"]
            .as_array()
            .unwrap()
            .iter()
            .all(|k| k["entity_type"] == "fighter" || k["entity_type"] == "monster"),
        "{read}"
    );
    let names = |v: &Value| -> Vec<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|e| e["name"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(names(&read["characters"]), ["Red", "Blue"]);
    assert_eq!(names(&read["entities"]), ["Ogre"]);
    // The arena, and not Red, who holds things
    assert_eq!(names(&read["places"]), ["Arena"], "{read}");
    assert_eq!(read["encounters"][0]["name"], "goblin_rush");
    assert_eq!(read["encounters"][0]["place"], "arena");
    assert_eq!(read["encounters"][0]["started_by"], json!([]));
    assert_eq!(read["stand_in"]["vary"], json!(["BULK"]));
    assert_eq!(read["party"], Value::Null);
    // What a monster is worth, by its attributes' labels (see What a
    // creature is worth in MVP44.md)
    assert_eq!(
        read["worth"],
        json!({
            "value": "BOUNTY",
            "label": "Bounty",
            "rating": "DREAD",
            "rating_label": "Dread",
            "budget": true,
            "tiers": ["Fair", "Hard"],
        })
    );
    // And each monster's in the catalogue, as written or by default
    let (_, monsters) = stack
        .send("GET", &at("/kinds/monster"), Some(&gm), None)
        .await;
    let worths: Vec<(&str, &str, &str)> = monsters["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["key"].as_str().unwrap(),
                e["worth"].as_str().unwrap(),
                e["rating"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        worths,
        [("goblin", "10", "Minor"), ("troll", "50", "Grave")],
        "{monsters}"
    );

    // Two goblins and the ogre, against Red and Blue
    let fight = json!([{"definition": "goblin", "count": 2}, {"entity": "ogre"}]);
    let weigh = |party: Value| json!({"creatures": fight, "party": party});
    let (status, weighed) = stack
        .send(
            "POST",
            &at("/difficulty"),
            Some(&gm),
            Some(json!({"creatures": fight})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{weighed}");
    assert_eq!(weighed["difficulty"], "2 against 3");
    assert_eq!(weighed["party"], json!(["Red", "Blue"]));
    // Two goblins of 10 and the ogre of none, against a budget of 20 and
    // 40 for each of Red's and Blue's BULK of 1
    assert_eq!(
        weighed["worth"],
        json!({"label": "Bounty", "total": "20", "budget": [{"label": "Fair", "value": "40"}, {"label": "Hard", "value": "80"}]}),
    );
    // Against four stood in for, and a table across what they vary
    let (_, weighed) = stack
        .send(
            "POST",
            &at("/difficulty"),
            Some(&gm),
            Some(weigh(json!({"kind": "stand_in", "count": 4}))),
        )
        .await;
    assert_eq!(weighed["difficulty"], "4 against 3", "{weighed}");
    assert_eq!(weighed["worth"]["budget"][0]["value"], "80", "{weighed}");
    let across = json!({"kind": "stand_in", "count": 1, "across": {"attribute": "BULK", "from": 1, "to": 3}});
    let (_, table) = stack
        .send("POST", &at("/difficulty"), Some(&gm), Some(weigh(across)))
        .await;
    let values: Vec<_> = table["table"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["value"].as_i64().unwrap(),
                r["difficulty"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        values,
        [(1, "1 against 3"), (2, "1 against 3"), (3, "1 against 3")]
    );
    // The total once, and each value's budget
    assert_eq!(
        table["worth"],
        json!({"label": "Bounty", "total": "20", "budget": []})
    );
    let fair: Vec<&str> = table["table"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["budget"][0]["value"].as_str().unwrap())
        .collect();
    assert_eq!(fair, ["20", "40", "60"]);

    // What cannot be weighed is refused, saying why
    for (body, why) in [
        (
            json!({"creatures": [{"definition": "feint"}]}),
            "`feint` is a trick, which takes no part in Encounters",
        ),
        (
            json!({"creatures": [{"definition": "goblin", "count": 201}]}),
            "at most 200 creatures",
        ),
        (
            json!({"creatures": [{"entity": "nobody"}]}),
            "the scenario has no entity `nobody`",
        ),
        (
            weigh(json!({"kind": "stand_in", "count": 2, "set": {"TORCH": 1}})),
            "the party stood in for varies BULK, not `TORCH`",
        ),
        (
            weigh(json!({"kind": "stand_in", "count": 11})),
            "a party stood in for has 1 to 10, not 11",
        ),
    ] {
        let (status, refused) = stack
            .send("POST", &at("/difficulty"), Some(&gm), Some(body))
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{refused}");
        assert!(
            refused["error"].as_str().unwrap().contains(why),
            "{refused}"
        );
    }

    // The party is kept with the design, and measured against unless
    // another is given
    let (status, kept) = stack
        .send(
            "PUT",
            &at("/party"),
            Some(&gm),
            Some(json!({"kind": "stand_in", "count": 3, "set": {"BULK": 2}})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{kept}");
    assert_eq!(kept["party"]["kind"], "stand_in", "{kept}");
    // kept as it always was, tagged by `of`, so what is stored needs no
    // change (see Types of its own in docs/API.md)
    assert_eq!(
        users.design_party("gm", &id).unwrap(),
        Some(json!({"of": "stand_in", "count": 3, "set": {"BULK": 2}}))
    );
    let (_, read) = stack.send("GET", &at("/encounters"), Some(&gm), None).await;
    assert_eq!(read["party"]["kind"], "stand_in", "{read}");
    assert_eq!(read["party"]["count"], 3, "{read}");
    let (_, weighed) = stack
        .send(
            "POST",
            &at("/difficulty"),
            Some(&gm),
            Some(json!({"creatures": fight})),
        )
        .await;
    assert_eq!(weighed["difficulty"], "3 against 3", "{weighed}");

    // A character of the library takes a seat, in a world in memory
    let vale = stack.made_fighter(&gm).await;
    let vale = vale["id"].as_str().unwrap();
    let (_, read) = stack.send("GET", &at("/encounters"), Some(&gm), None).await;
    assert_eq!(names(&read["library"]), ["Vale"]);
    let (_, weighed) = stack
        .send(
            "POST",
            &at("/difficulty"),
            Some(&gm),
            Some(weigh(json!({"kind": "library", "characters": [vale]}))),
        )
        .await;
    assert_eq!(weighed["party"], json!(["Vale"]), "{weighed}");
    assert_eq!(weighed["difficulty"], "1 against 3");
    // Against nobody, it is not rated
    let (_, weighed) = stack
        .send(
            "POST",
            &at("/difficulty"),
            Some(&gm),
            Some(weigh(json!({"kind": "library", "characters": []}))),
        )
        .await;
    assert_eq!(weighed["difficulty"], Value::Null, "{weighed}");
    assert_eq!(
        weighed["why"],
        "The party is empty, so there is nobody to measure it against."
    );
    // but what its creatures are worth is still said, with no budget
    assert_eq!(
        weighed["worth"],
        json!({"label": "Bounty", "total": "20", "budget": []})
    );

    // Play it: a test world with the encounter started
    let (status, played) = stack
        .send(
            "POST",
            &at("/play"),
            Some(&gm),
            Some(json!({"encounter": "goblin_rush"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{played}");
    assert_eq!(played["refused"], Value::Null);
    let world = played["id"].as_str().unwrap();
    let (_, listed) = stack
        .send(
            "GET",
            &format!("/api/v1/worlds/{world}/encounters"),
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(listed["encounters"][0]["started"], true, "{listed}");
    // The party is in the fight, as Start's Also taking part has it, on the
    // encounter's map (a fight is tried with the party in it)
    let (_, summary) = stack
        .send("GET", &format!("/api/v1/worlds/{world}"), Some(&gm), None)
        .await;
    let order = summary["turns"]["order"].to_string();
    assert!(order.contains("Red") && order.contains("Blue"), "{order}");

    // Nobody else reaches it
    let other = stack.sign_in("other", "other@example.org").await;
    let (status, _) = stack
        .send("GET", &at("/encounters"), Some(&other), None)
        .await;
    assert!(status == StatusCode::NOT_FOUND || status == StatusCode::FORBIDDEN);
}

/// A design's maps, for the workshop's pictures of them beside the blocks
/// (see A design's maps in docs/API.md): each map by its key and name, as
/// the GM sees it in a world, with the design's party still to come; none
/// while the design has other errors, and nobody else's.
#[tokio::test]
async fn a_gm_reads_a_designs_maps_to_draw_them() {
    let (stack, gm, _kept) = designing_on("").await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "The Yard", "system": "uugh"})),
        )
        .await;
    let id = made["id"].as_str().unwrap().to_string();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let yard = "map \"yard\" {\n  type    = place\n  name    = \"The yard\"\n  grid    = \"square\"\n  columns = 8\n  rows    = 6\n  scale   = 1\n\n  wall {\n    points = [point(4, 0), point(4, 6)]\n  }\n}\n";
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/yard.charmrpg"),
            Some(&gm),
            Some(json!({"text": yard, "revision": made["revision"]})),
        )
        .await;
    // With its party still to come, as a design just made has, its maps are
    // given all the same (see A party still to come in docs/API.md)
    assert_eq!(saved["check"]["ok"], false, "{saved}");

    let (status, read) = stack.send("GET", &at("/maps"), Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{read}");
    assert_eq!(read["revision"], saved["revision"], "{read}");
    let maps = read["maps"].as_array().unwrap();
    assert_eq!(maps.len(), 1, "{read}");
    assert_eq!(maps[0]["key"], "yard");
    assert_eq!(maps[0]["name"], "The yard");
    // As `GET /maps/{map}` gives it, so the page draws it as it draws any
    assert_eq!(maps[0]["map"]["grid"]["kind"], "square", "{read}");
    assert_eq!(
        maps[0]["map"]["walls"].as_array().unwrap().len(),
        1,
        "{read}"
    );

    // A design with errors has no maps to give, and says why
    let (_, broken) = stack
        .send(
            "PUT",
            &at("/files/yard.charmrpg"),
            Some(&gm),
            Some(json!({"text": format!("{yard}\nentity \"x\" {{\n  type = nothing_at_all\n}}\n"), "revision": saved["revision"]})),
        )
        .await;
    assert_eq!(broken["check"]["ok"], false, "{broken}");
    let (status, read) = stack.send("GET", &at("/maps"), Some(&gm), None).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{read}");

    // Nobody else reaches it
    let other = stack.sign_in("other", "other@example.org").await;
    let (status, _) = stack.send("GET", &at("/maps"), Some(&other), None).await;
    assert!(status == StatusCode::NOT_FOUND || status == StatusCode::FORBIDDEN);
}

/// A design's map is drawn on in the workshop with no world, and no party:
/// each edit is made as a GM's edit of a world is, in a world made in memory,
/// and comes back as the design's files for the page to save (see Drawing a
/// design's maps in docs/page/gm-screen.md).
#[tokio::test]
async fn a_gm_draws_on_a_designs_map_with_no_party() {
    let (stack, gm, _kept) = designing_on("").await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "The Yard", "system": "uugh"})),
        )
        .await;
    let id = made["id"].as_str().unwrap().to_string();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let yard = "map \"yard\" {\n  type    = place\n  name    = \"The yard\"\n  grid    = \"square\"\n  columns = 8\n  rows    = 6\n  scale   = 1\n\n  wall {\n    points = [point(4, 0), point(4, 6)]\n  }\n}\n";
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/yard.charmrpg"),
            Some(&gm),
            Some(json!({"text": yard, "revision": made["revision"]})),
        )
        .await;
    let revision = saved["revision"].clone();
    // No party: a world could not be made of it
    assert_eq!(saved["check"]["ok"], false, "{saved}");
    let (_, read) = stack.send("GET", &at("/maps"), Some(&gm), None).await;
    let map = read["maps"][0]["map"]["id"].clone();
    let wall = read["maps"][0]["map"]["walls"][0]["id"].clone();

    // A wall drawn: the file comes back with it, and the design is as it was
    let (status, drawn) = stack
        .send(
            "POST",
            &at("/maps/edit"),
            Some(&gm),
            Some(json!({
                "revision": revision,
                "map": "yard",
                "edit": {"kind": "wall", "map": map, "add": {"points": [{"x": "1", "y": "1"}, {"x": "3", "y": "1"}]}},
            })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{drawn}");
    assert_eq!(drawn["outcome"]["kind"], "accepted", "{drawn}");
    let text = drawn["files"]["yard.charmrpg"].as_str().unwrap();
    assert!(text.contains("point(4, 0), point(4, 6)"), "{text}");
    assert!(text.contains("point(1, 1), point(3, 1)"), "{text}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    assert_eq!(design["revision"], revision, "{design}");
    assert_eq!(design["files"]["yard.charmrpg"], yard);

    // The wall of the design taken away, by its number
    let (_, drawn) = stack
        .send(
            "POST",
            &at("/maps/edit"),
            Some(&gm),
            Some(json!({
                "revision": revision,
                "map": "yard",
                "edit": {"kind": "wall", "map": map, "remove": wall},
            })),
        )
        .await;
    let text = drawn["files"]["yard.charmrpg"].as_str().unwrap();
    assert!(!text.contains("wall {"), "{text}");

    // Land and an area, as the Land and Areas tools paint them
    let (_, drawn) = stack
        .send(
            "POST",
            &at("/maps/edit"),
            Some(&gm),
            Some(json!({
                "revision": revision,
                "map": "yard",
                "edit": {"kind": "paint", "map": map, "terrain": "mud", "label": "Mud", "color": "#6b5a3a", "cells": [{"x": "2", "y": "2"}, {"x": "3", "y": "2"}], "on": true},
            })),
        )
        .await;
    let text = drawn["files"]["yard.charmrpg"].as_str().unwrap();
    assert!(text.contains("terrain \"mud\""), "{text}");
    let (_, drawn) = stack
        .send(
            "POST",
            &at("/maps/edit"),
            Some(&gm),
            Some(json!({
                "revision": revision,
                "map": "yard",
                "edit": {"kind": "region", "map": map, "name": "gate", "label": "The gate", "cells": [{"x": "0", "y": "0"}], "remove": false},
            })),
        )
        .await;
    let text = drawn["files"]["yard.charmrpg"].as_str().unwrap();
    assert!(text.contains("region \"gate\""), "{text}");

    // An edit which is not of the map's drawing is for a world
    let (status, refused) = stack
        .send(
            "POST",
            &at("/maps/edit"),
            Some(&gm),
            Some(json!({"revision": revision, "map": "yard", "edit": {"kind": "time_runs", "on": true}})),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{refused}");
    // As is a map the design has not, and a design changed since
    let (status, _) = stack
        .send(
            "POST",
            &at("/maps/edit"),
            Some(&gm),
            Some(json!({"revision": revision, "map": "nowhere", "edit": {"kind": "wall", "map": map, "remove": wall}})),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = stack
        .send(
            "POST",
            &at("/maps/edit"),
            Some(&gm),
            Some(json!({"revision": 99, "map": "yard", "edit": {"kind": "wall", "map": map, "remove": wall}})),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let other = stack.sign_in("other", "other@example.org").await;
    let (status, _) = stack
        .send(
            "POST",
            &at("/maps/edit"),
            Some(&other),
            Some(json!({"revision": revision, "map": "yard", "edit": {"kind": "wall", "map": map, "remove": wall}})),
        )
        .await;
    assert!(status == StatusCode::NOT_FOUND || status == StatusCode::FORBIDDEN);
}

/// A door is put along a design's map with no world and no party, and taken up
/// again, each as the files it changes (see Drawing on a design's maps in
/// docs/API.md).
#[tokio::test]
async fn a_gm_puts_a_door_on_a_designs_map_and_takes_it_up_with_no_party() {
    let types = "entity_type \"gate\" {\n  attribute \"OPEN\" {\n    type    = bool\n    default = false\n  }\n  barrier {\n    stops = self.OPEN ? [] : [\"move\", \"senses\"]\n  }\n}\n";
    let (stack, gm, _kept) = designing_on(types).await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "The Gatehouse", "system": "uugh"})),
        )
        .await;
    let id = made["id"].as_str().unwrap().to_string();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let yard = "map \"yard\" {\n  type    = place\n  name    = \"The yard\"\n  grid    = \"square\"\n  columns = 8\n  rows    = 6\n  scale   = 1\n\n  wall {\n    points = [point(4, 0), point(4, 6)]\n  }\n}\n";
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/yard.charmrpg"),
            Some(&gm),
            Some(json!({"text": yard, "revision": made["revision"]})),
        )
        .await;
    let revision = saved["revision"].clone();
    let (status, kinds) = stack.send("GET", &at("/maps/doors"), Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{kinds}");
    assert_eq!(kinds["barriers"][0]["type"], "gate", "{kinds}");
    let (_, read) = stack.send("GET", &at("/maps"), Some(&gm), None).await;
    let map = read["maps"][0]["map"]["id"].clone();
    // A gate along the wall: it is written, and the wall is cut either side of it
    let (status, drawn) = stack
        .send(
            "POST",
            &at("/maps/edit"),
            Some(&gm),
            Some(json!({
                "revision": revision,
                "map": "yard",
                "edit": {
                    "kind": "barrier",
                    "new": {"name": "Yard gate", "entity_type": "gate"},
                    "map": map,
                    "points": [{"x": "4", "y": "2"}, {"x": "4", "y": "3"}],
                    "clear_walls": true,
                },
            })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{drawn}");
    assert_eq!(drawn["outcome"]["kind"], "accepted", "{drawn}");
    let text = drawn["files"]["yard.charmrpg"].as_str().unwrap();
    assert!(
        text.contains("points = [point(4, 0), point(4, 2)]"),
        "{text}"
    );
    assert!(
        text.contains("points = [point(4, 3), point(4, 6)]"),
        "{text}"
    );
    assert!(text.contains("entity \"yard_gate\" {"), "{text}");
    assert!(
        text.contains("at       = [point(4, 2), point(4, 3)]"),
        "{text}"
    );

    // Saved, it is read back as a door of the map, which a click takes up: its block goes
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/yard.charmrpg"),
            Some(&gm),
            Some(json!({"text": text, "revision": revision})),
        )
        .await;
    let revision = saved["revision"].clone();
    let (_, read) = stack.send("GET", &at("/maps"), Some(&gm), None).await;
    let door = read["maps"][0]["map"]["barriers"][0]["id"].clone();
    assert!(door.is_number(), "{read}");
    let (_, drawn) = stack
        .send(
            "POST",
            &at("/maps/edit"),
            Some(&gm),
            Some(json!({"revision": revision, "map": "yard", "edit": {"kind": "unplace", "entity": door}})),
        )
        .await;
    assert_eq!(drawn["outcome"]["kind"], "accepted", "{drawn}");
    let text = drawn["files"]["yard.charmrpg"].as_str().unwrap();
    assert!(!text.contains("yard_gate"), "{text}");
}

/// A trigger is made on a design's map with no world and no party, with its
/// offers worked out from the design alone, and comes back written into the
/// map's block (see Drawing on a design's maps in docs/API.md).
#[tokio::test]
async fn a_gm_makes_a_trigger_on_a_designs_map_with_no_party() {
    let (stack, gm, _kept) = designing_on("").await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "The Yard", "system": "uugh"})),
        )
        .await;
    let id = made["id"].as_str().unwrap().to_string();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let yard = "map \"yard\" {\n  type    = place\n  name    = \"The yard\"\n  grid    = \"square\"\n  columns = 8\n  rows    = 6\n  scale   = 1\n}\n";
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/yard.charmrpg"),
            Some(&gm),
            Some(json!({"text": yard, "revision": made["revision"]})),
        )
        .await;
    let revision = saved["revision"].clone();
    assert_eq!(saved["check"]["ok"], false, "{saved}");
    let (_, read) = stack.send("GET", &at("/maps"), Some(&gm), None).await;
    let map = read["maps"][0]["map"]["id"].clone();

    // What the form offers, from the design alone
    let (status, offers) = stack
        .send("GET", &at("/maps/yard/triggers"), Some(&gm), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{offers}");
    assert_eq!(offers["revision"], revision, "{offers}");
    assert!(offers["offers"]["events"].is_array(), "{offers}");
    assert!(offers["offers"]["kinds"].is_array(), "{offers}");
    assert_eq!(offers["triggers"], json!([]), "{offers}");
    let (status, _) = stack
        .send("GET", &at("/maps/nowhere/triggers"), Some(&gm), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // A reminder on two cells is written as a trigger on a hidden area
    let (status, drawn) = stack
        .send(
            "POST",
            &at("/maps/edit"),
            Some(&gm),
            Some(json!({
                "revision": revision,
                "map": "yard",
                "edit": {
                    "kind": "trigger",
                    "map": map,
                    "add": {
                        "on": "enter",
                        "label": "the spot at 2, 2",
                        "cells": [{"x": "2", "y": "2"}, {"x": "3", "y": "2"}],
                        "who": {"kind": "seats"},
                        "repeat": "once",
                        "remind": "Mind the gap",
                        "stop": false,
                    },
                },
            })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{drawn}");
    assert_eq!(drawn["outcome"]["kind"], "accepted", "{drawn}");
    let text = drawn["files"]["yard.charmrpg"].as_str().unwrap();
    assert!(text.contains("trigger \"the_spot_at_2_2\""), "{text}");
    assert!(text.contains("Mind the gap"), "{text}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    assert_eq!(design["files"]["yard.charmrpg"], yard, "{design}");

    // One around a token is for a world: a `map` block cannot say it
    let (status, refused) = stack
        .send(
            "POST",
            &at("/maps/edit"),
            Some(&gm),
            Some(json!({
                "revision": revision,
                "map": "yard",
                "edit": {
                    "kind": "trigger",
                    "map": map,
                    "add": {"on": "sees", "target": map, "remind": "x"},
                },
            })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{refused}");
}

/// Where an ending is reached, as the loaded design has it, for Remove to say
/// (see Endings in the workshop in docs/page/gm-screen.md): the files whose
/// `end_scenario` names it, in a rule or anywhere else, and not a comment.
#[tokio::test]
async fn a_designs_endings_say_which_files_end_the_scenario_with_them() {
    let stack = stack_naming(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        web_content(),
        &["gm@example.org"],
    )
    .await;
    let gm = stack.sign_in("gm", "gm@example.org").await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "Prizes", "system": "duel", "from": "duel_prizes"})),
        )
        .await;
    let id = made["id"].as_str().unwrap().to_string();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let (_, read) = stack.send("GET", &at("/endings"), Some(&gm), None).await;
    for e in read["endings"].as_array().unwrap() {
        assert_eq!(e["reached_in"], json!([]), "{e}");
    }
    // A comment naming an ending reaches nothing; a rule in a file of its own does
    let (_, now) = stack.send("GET", &at(""), Some(&gm), None).await;
    let text = "# effect \"end_scenario\" { ending = ending.grudge }\nrule \"wrap_up\" {\n  on = round_passes\n\n  effect \"end_scenario\" {\n    ending = ending.crowd_pleased\n  }\n}\n";
    let (status, saved) = stack
        .send(
            "PUT",
            &at("/files/wrap.charmrpg"),
            Some(&gm),
            Some(json!({"text": text, "revision": now["revision"]})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["check"]["ok"], true, "{saved}");
    let (_, read) = stack.send("GET", &at("/endings"), Some(&gm), None).await;
    let reached = |name: &str| {
        read["endings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["name"] == name)
            .unwrap()["reached_in"]
            .clone()
    };
    assert_eq!(reached("crowd_pleased"), json!(["wrap.charmrpg"]), "{read}");
    assert_eq!(reached("grudge"), json!([]), "{read}");
}

/// The Endings tab's side (see The Endings tab in docs/API.md): the rewards the game
/// offers and whom they may be given to, each ending read back as chosen
/// rewards or with why not, and rewards put into words.
#[tokio::test]
async fn a_gm_reads_a_designs_endings_and_its_rewards_in_words() {
    let stack = stack_naming(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        web_content(),
        &["gm@example.org"],
    )
    .await;
    let gm = stack.sign_in("gm", "gm@example.org").await;
    let (status, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "Prizes", "system": "duel", "from": "duel_prizes"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let id = made["id"].as_str().unwrap().to_string();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");

    let (status, read) = stack.send("GET", &at("/endings"), Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{read}");
    // Those with a label are offered, and the game's own business is not
    let offers = read["offers"].as_array().unwrap();
    let names: Vec<&str> = offers.iter().map(|o| o["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["award_fame", "pay_purse", "give_charm"], "{read}");
    // A choice of definitions says of what, and what may be made of it
    let charm = offers[2]["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "charm")
        .unwrap();
    assert_eq!(charm["definition_of"], "charm", "{charm}");
    assert_eq!(
        read["definitions"],
        json!([{"definition_of": "charm", "new": [{"entity_type": "charm", "label": "Charm", "fields": [
            {"name": "WORTH", "label": "Worth (gp)", "default": "0"},
            {"name": "WEIGHT", "label": "Weight", "default": "0"},
        ]}]}]),
        "{read}"
    );
    // What a condition may say: each own entity, and what the seats share
    let conditions = &read["conditions"];
    let red = conditions["who"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["key"] == "red")
        .unwrap();
    assert_eq!(red["name"], "Red");
    assert!(
        red["attributes"]
            .as_array()
            .unwrap()
            .contains(&json!({"name": "LIF", "label": "Life", "kind": "number"})),
        "{red}"
    );
    assert!(
        red["statuses"]
            .as_array()
            .unwrap()
            .contains(&json!({"name": "guarded", "label": "Guarded"})),
        "{red}"
    );
    assert!(
        conditions["seated"]["attributes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["name"] == "LIF"),
        "{conditions}"
    );
    assert_eq!(offers[0]["label"], "Fame");
    let who = &offers[0]["params"][0];
    assert_eq!(who["kind"], "entity", "{who}");
    assert_eq!(who["entity_type"], "fighter");
    let amount = &offers[0]["params"][1];
    assert_eq!(amount["kind"], "number");
    assert_eq!(amount["label"], "Fame");
    assert_eq!(amount["default"], json!({"kind": "number", "value": "1"}));
    assert_eq!(
        amount["options"],
        json!([{"kind": "number", "value": "1"}, {"kind": "number", "value": "2"}, {"kind": "number", "value": "3"}])
    );
    // Whom each type may be given to: the seats' fighters, and the purse
    let to = read["to"].as_array().unwrap();
    let of = |t: &str| to.iter().find(|x| x["entity_type"] == t).unwrap().clone();
    assert_eq!(of("fighter")["seated"], true);
    assert_eq!(of("fighter")["own"], json!([]));
    assert_eq!(of("purse")["seated"], false);
    assert_eq!(
        of("purse")["own"],
        json!([{"key": "prize", "name": "The prize purse"}])
    );
    assert_eq!(
        of("purse")["new"],
        json!([{"entity_type": "hoard", "label": "Hoard"}])
    );

    // An ending the form could have made reads back; one it could not says why
    let endings = read["endings"].as_array().unwrap();
    assert_eq!(endings.len(), 2, "{read}");
    let pleased = &endings[0];
    assert_eq!(pleased["name"], "crowd_pleased");
    assert_eq!(pleased["label"], "The crowd is pleased");
    assert_eq!(pleased["read_aloud"], "The crowd roars.");
    assert_eq!(pleased["notes"], "Pay the purse out at the gate.");
    assert_eq!(pleased["path"], "endings.charmrpg");
    assert_eq!(pleased["line"], 5, "{pleased}");
    assert_eq!(pleased["why"], Value::Null);
    assert_eq!(
        pleased["chosen"],
        json!([
            {
                "procedure": "award_fame",
                "to": {"param": "who", "whom": {"kind": "seated"}},
                "values": [{"name": "amount", "value": {"kind": "number", "value": "2"}}],
            },
            {
                "procedure": "pay_purse",
                "to": {"param": "to", "whom": {"kind": "entity", "value": "prize"}},
                "values": [{"name": "amount", "value": {"kind": "number", "value": "25"}}],
            },
        ])
    );
    let grudge = &endings[1];
    assert_eq!(grudge["name"], "grudge");
    assert_eq!(grudge["chosen"], Value::Null);
    assert!(
        grudge["why"]
            .as_str()
            .unwrap()
            .contains("not a call to one of the game's procedures"),
        "{grudge}"
    );

    // Rewards in words, from what was read
    let (status, said) = stack
        .send(
            "POST",
            &at("/endings/words"),
            Some(&gm),
            Some(json!({"rewards": pleased["chosen"]})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(
        said["words"],
        "2 fame each, 25 gold pieces to the prize purse"
    );
    let (_, none) = stack
        .send(
            "POST",
            &at("/endings/words"),
            Some(&gm),
            Some(json!({"rewards": []})),
        )
        .await;
    assert_eq!(none["words"], "");
    // One the game does not offer, one missing a value, and one with no one to give to
    let refused = |rewards: Value| {
        let stack = &stack;
        let gm = &gm;
        let url = at("/endings/words");
        async move {
            let (status, said) = stack
                .send("POST", &url, Some(gm), Some(json!({"rewards": rewards})))
                .await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
            said["error"].as_str().unwrap_or_default().to_string()
        }
    };
    assert!(
        refused(json!([{"procedure": "bump_fame", "values": []}]))
            .await
            .contains("not a reward the game offers")
    );
    assert!(
        refused(json!([{
            "procedure": "pay_purse",
            "to": {"param": "to", "whom": {"kind": "entity", "value": "prize"}},
            "values": [],
        }]))
        .await
        .contains("needs a value")
    );
    assert!(
        refused(json!([{
            "procedure": "pay_purse",
            "values": [{"name": "amount", "value": {"kind": "number", "value": "5"}}],
        }]))
        .await
        .contains("needs to say who")
    );

    // A design with errors is `422`, with what is wrong
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/endings.charmrpg"),
            Some(&gm),
            Some(json!({"text": "ending \"x\" {\n}\n", "revision": made["revision"]})),
        )
        .await;
    assert_eq!(saved["check"]["ok"], false, "{saved}");
    let (status, broken) = stack.send("GET", &at("/endings"), Some(&gm), None).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{broken}");
    assert!(
        broken["error"].as_str().unwrap().contains("endings"),
        "{broken}"
    );

    // Nobody else's
    let other = stack.sign_in("other", "other@example.org").await;
    let (status, _) = stack.send("GET", &at("/endings"), Some(&other), None).await;
    assert!(status == StatusCode::NOT_FOUND || status == StatusCode::FORBIDDEN);
}

/// A door made in a play-test world with the map's Doors tool, along a
/// cell's side in a wall, is offered by the world's catalogue, cuts the
/// wall, and is taken back into its design, with its line, as a block the
/// design had none of (see Doors are entities and Exporting a map in
/// docs/engine/maps.md).
#[tokio::test]
async fn a_door_made_in_a_play_test_is_taken_back_into_its_design() {
    // The game system has the types, and a recipe which makes a gate along a
    // line: so the catalogue offers the gate alone, not the fire wall a rule
    // makes
    let types = "entity_type \"gate\" {\n  attribute \"OPEN\" {\n    type    = bool\n    default = false\n  }\n  attribute \"BARRED\" {\n    type    = bool\n    default = false\n    label   = \"Barred\"\n  }\n  attribute \"HEIGHT\" {\n    type    = number\n    default = 2\n    label   = \"Height\"\n  }\n  attribute \"KEYS\" {\n    type    = list(gate)\n    default = []\n    label   = \"Its keys\"\n  }\n  barrier {\n    stops = self.OPEN ? [] : [\"move\", \"senses\"]\n  }\n}\n\nentity_type \"fire_wall\" {\n  barrier {\n    stops = [\"senses\"]\n  }\n}\n\nrecipe \"gate\" {\n  label = \"A gate\"\n  ask \"name\" {\n    type  = string\n    label = \"What it is\"\n  }\n  ask \"line\" {\n    type  = line\n    label = \"Where it runs\"\n  }\n  make \"entity\" {\n    type     = gate\n    name     = ask.name\n    location = ask.line.map\n    at       = ask.line\n  }\n}\n";
    let (stack, gm, _kept) = designing_on(types).await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "The Gatehouse", "system": "uugh"})),
        )
        .await;
    let id = made["id"].as_str().unwrap().to_string();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let scenario = made["files"]["scenario.charmrpg"].as_str().unwrap();
    let fixed = scenario.replace("system = uugh", "system = uugh\n  player = grok");
    stack
        .send(
            "PUT",
            &at("/files/scenario.charmrpg"),
            Some(&gm),
            Some(json!({"text": fixed, "revision": 1})),
        )
        .await;
    // A gate, put along a wall by a recipe, and a wall a rule might make,
    // which the recipe does not
    let yard = "map \"yard\" {\n  type    = place\n  name    = \"The yard\"\n  grid    = \"square\"\n  columns = 8\n  rows    = 6\n  scale   = 1\n\n  wall {\n    points = [point(4, 0), point(4, 6)]\n  }\n}\n\nentity \"grok\" {\n  type     = character\n  location = yard\n  at       = point(1, 1)\n  STR      = 3\n  INT      = 1\n  BNK      = 2\n  LIF      = 5\n}\n";
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/yard.charmrpg"),
            Some(&gm),
            Some(json!({"text": yard, "revision": 2})),
        )
        .await;
    assert_eq!(saved["check"]["ok"], true, "{saved}");
    let (status, played) = stack
        .send("POST", &at("/play"), Some(&gm), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{played}");
    let world = played["id"].as_str().unwrap().to_string();

    // The catalogue offers what can be made along a line, by its label
    let (_, catalogue) = stack
        .send(
            "GET",
            &format!("/api/v1/worlds/{world}/catalogue"),
            Some(&gm),
            None,
        )
        .await;
    // with what is asked of one made: what a GM sets on it, by its label,
    // but not OPEN, which has none
    assert_eq!(
        catalogue["barriers"],
        json!([{"type": "gate", "label": "Gate", "asks": [
            {"name": "BARRED", "label": "Barred", "kind": "bool", "default": false},
            {"name": "HEIGHT", "label": "Height", "kind": "number", "default": "2"},
            {"name": "KEYS", "label": "Its keys", "kind": "entities", "of": "gate"},
        ]}]),
        "{catalogue}"
    );

    let (_, maps) = stack
        .send(
            "GET",
            &format!("/api/v1/worlds/{world}/maps"),
            Some(&gm),
            None,
        )
        .await;
    let map = maps["maps"][0]["id"].clone();
    let door = json!({
        "kind": "barrier",
        "new": {
            "name": "Yard gate",
            "entity_type": "gate",
            "values": {"BARRED": {"kind": "bool", "value": true}},
        },
        "map": map,
        "points": [{"x": "4", "y": "2"}, {"x": "4", "y": "3"}],
        "clear_walls": true,
    });
    let (status, edited) = stack
        .send(
            "POST",
            &format!("/api/v1/worlds/{world}/edits"),
            Some(&gm),
            Some(door),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{edited}");
    assert_eq!(edited["kind"], "accepted", "{edited}");

    let take = json!({"world": world, "revision": 3});
    let (status, taken) = stack
        .send("POST", &at("/maps/take"), Some(&gm), Some(take))
        .await;
    assert_eq!(status, StatusCode::OK, "{taken}");
    assert_eq!(taken["check"]["ok"], true, "{taken}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let text = design["files"]["yard.charmrpg"].as_str().unwrap();
    // The wall is cut either side of the gate, and the gate is written
    assert!(
        text.contains("points = [point(4, 0), point(4, 2)]"),
        "{text}"
    );
    assert!(
        text.contains("points = [point(4, 3), point(4, 6)]"),
        "{text}"
    );
    assert!(!text.contains("point(4, 0), point(4, 6)"), "{text}");
    assert!(
        text.contains("entity \"yard_gate\" {\n  type     = gate\n  name     = \"Yard gate\"\n  location = yard\n  at       = [point(4, 2), point(4, 3)]\n  BARRED   = true\n}"),
        "{text}"
    );
}

/// A door taken up with the Doors tool and a layer taken off in a play-test
/// world are taken out of the design with the map, the door's `entity` block
/// and the layer's (see Exporting a map in docs/engine/maps.md).
#[tokio::test]
async fn a_door_and_a_layer_removed_in_a_play_test_are_removed_from_its_design() {
    let types = "entity_type \"gate\" {\n  attribute \"OPEN\" {\n    type    = bool\n    default = false\n  }\n  attribute \"BARRED\" {\n    type    = bool\n    default = false\n    label   = \"Barred\"\n  }\n  attribute \"HEIGHT\" {\n    type    = number\n    default = 2\n    label   = \"Height\"\n  }\n  attribute \"KEYS\" {\n    type    = list(gate)\n    default = []\n    label   = \"Its keys\"\n  }\n  barrier {\n    stops = self.OPEN ? [] : [\"move\", \"senses\"]\n  }\n}\n\nentity_type \"fire_wall\" {\n  barrier {\n    stops = [\"senses\"]\n  }\n}\n\nrecipe \"gate\" {\n  label = \"A gate\"\n  ask \"name\" {\n    type  = string\n    label = \"What it is\"\n  }\n  ask \"line\" {\n    type  = line\n    label = \"Where it runs\"\n  }\n  make \"entity\" {\n    type     = gate\n    name     = ask.name\n    location = ask.line.map\n    at       = ask.line\n  }\n}\n";
    let (stack, gm, _kept) = designing_on(types).await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "The Gatehouse", "system": "uugh"})),
        )
        .await;
    let id = made["id"].as_str().unwrap().to_string();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let scenario = made["files"]["scenario.charmrpg"].as_str().unwrap();
    let fixed = scenario.replace("system = uugh", "system = uugh\n  player = grok");
    stack
        .send(
            "PUT",
            &at("/files/scenario.charmrpg"),
            Some(&gm),
            Some(json!({"text": fixed, "revision": 1})),
        )
        .await;
    let yard = "map \"yard\" {\n  type    = place\n  name    = \"The yard\"\n  grid    = \"square\"\n  columns = 8\n  rows    = 6\n  scale   = 1\n\n  layer \"mist\" {\n    label = \"Mist\"\n  }\n\n  wall {\n    points = [point(4, 0), point(4, 6)]\n  }\n}\n\nentity \"yard_gate\" {\n  type     = gate\n  name     = \"Yard gate\"\n  location = yard\n  at       = [point(4, 2), point(4, 3)]\n}\n\nentity \"grok\" {\n  type     = character\n  location = yard\n  at       = point(1, 1)\n  STR      = 3\n  INT      = 1\n  BNK      = 2\n  LIF      = 5\n}\n";
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/yard.charmrpg"),
            Some(&gm),
            Some(json!({"text": yard, "revision": 2})),
        )
        .await;
    assert_eq!(saved["check"]["ok"], true, "{saved}");
    let (_, played) = stack
        .send("POST", &at("/play"), Some(&gm), Some(json!({})))
        .await;
    let world = played["id"].as_str().unwrap().to_string();
    let (_, maps) = stack
        .send(
            "GET",
            &format!("/api/v1/worlds/{world}/maps"),
            Some(&gm),
            None,
        )
        .await;
    let map = maps["maps"][0]["id"].clone();
    let (_, seen) = stack
        .send(
            "GET",
            &format!("/api/v1/worlds/{world}/maps/{map}"),
            Some(&gm),
            None,
        )
        .await;
    let gate = seen["barriers"][0]["id"].clone();
    let edits = format!("/api/v1/worlds/{world}/edits");
    for edit in [
        json!({"kind": "unplace", "entity": gate}),
        json!({"kind": "layer", "map": map, "name": "mist", "remove": true}),
    ] {
        let (status, edited) = stack.send("POST", &edits, Some(&gm), Some(edit)).await;
        assert_eq!(status, StatusCode::OK, "{edited}");
        assert_eq!(edited["kind"], "accepted", "{edited}");
    }
    let take = json!({"world": world, "revision": 3});
    let (status, taken) = stack
        .send("POST", &at("/maps/take"), Some(&gm), Some(take))
        .await;
    assert_eq!(status, StatusCode::OK, "{taken}");
    assert_eq!(taken["check"]["ok"], true, "{taken}");
    assert_eq!(taken["maps"], json!(["yard"]), "{taken}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let text = design["files"]["yard.charmrpg"].as_str().unwrap();
    assert!(!text.contains("yard_gate"), "{text}");
    assert!(!text.contains("layer \"mist\""), "{text}");
    assert!(text.contains("entity \"grok\""), "{text}");
}

/// A hidden area whose only trigger the GM took out in a play-test goes
/// from the design with it, but one the design still names elsewhere, here
/// an entity's value, is kept, so the design never names what is gone.
#[tokio::test]
async fn a_hidden_area_another_part_of_the_design_names_is_kept_as_its_trigger_goes() {
    let types = "entity_type \"marker\" {\n  attribute \"SPOT\" {\n    type    = region\n    default = null\n  }\n}\n";
    let (stack, gm, _kept) = designing_on(types).await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "The Pits", "system": "uugh"})),
        )
        .await;
    let id = made["id"].as_str().unwrap().to_string();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let scenario = made["files"]["scenario.charmrpg"].as_str().unwrap();
    let fixed = scenario.replace("system = uugh", "system = uugh\n  player = grok");
    stack
        .send(
            "PUT",
            &at("/files/scenario.charmrpg"),
            Some(&gm),
            Some(json!({"text": fixed, "revision": 1})),
        )
        .await;
    let yard = "map \"yard\" {\n  type    = place\n  name    = \"The yard\"\n  grid    = \"square\"\n  columns = 8\n  rows    = 6\n  scale   = 1\n\n  region \"pit\" {\n    cells   = [point(5, 1)]\n    visible = false\n  }\n\n  region \"den\" {\n    cells   = [point(6, 4)]\n    visible = false\n  }\n\n  trigger \"into_pit\" {\n    where  = region.pit\n    on     = \"enter\"\n    remind = \"The pit\"\n  }\n\n  trigger \"into_den\" {\n    where  = region.den\n    on     = \"enter\"\n    remind = \"The den\"\n  }\n}\n\nentity \"stone\" {\n  type     = marker\n  location = yard\n  at       = point(2, 2)\n  SPOT     = region.pit\n}\n\nentity \"grok\" {\n  type     = character\n  location = yard\n  at       = point(1, 1)\n  STR      = 3\n  INT      = 1\n  BNK      = 2\n  LIF      = 5\n}\n";
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/yard.charmrpg"),
            Some(&gm),
            Some(json!({"text": yard, "revision": 2})),
        )
        .await;
    assert_eq!(saved["check"]["ok"], true, "{saved}");
    let (_, played) = stack
        .send("POST", &at("/play"), Some(&gm), Some(json!({})))
        .await;
    let world = played["id"].as_str().unwrap().to_string();
    let (_, maps) = stack
        .send(
            "GET",
            &format!("/api/v1/worlds/{world}/maps"),
            Some(&gm),
            None,
        )
        .await;
    let map = maps["maps"][0]["id"].clone();
    let (_, listed) = stack
        .send(
            "GET",
            &format!("/api/v1/worlds/{world}/maps/{map}/triggers"),
            Some(&gm),
            None,
        )
        .await;
    for name in ["into_pit", "into_den"] {
        let trigger = listed["triggers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == name)
            .unwrap()["id"]
            .clone();
        let gone = json!({"kind": "trigger", "map": map, "id": trigger, "remove": true});
        let (status, edited) = stack
            .send(
                "POST",
                &format!("/api/v1/worlds/{world}/edits"),
                Some(&gm),
                Some(gone),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{edited}");
    }
    let take = json!({"world": world, "revision": 3});
    let (status, taken) = stack
        .send("POST", &at("/maps/take"), Some(&gm), Some(take))
        .await;
    assert_eq!(status, StatusCode::OK, "{taken}");
    assert_eq!(taken["check"]["ok"], true, "{taken}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let text = design["files"]["yard.charmrpg"].as_str().unwrap();
    assert!(!text.contains("trigger \"into_pit\""), "{text}");
    assert!(!text.contains("trigger \"into_den\""), "{text}");
    assert!(text.contains("region \"pit\""), "{text}");
    assert!(text.contains("SPOT     = region.pit"), "{text}");
}

/// A ping is limited by who sends it, so signing in again, or a session
/// renewed, does not start the limit again (see Limits in docs/server/api-server.md).
#[tokio::test]
async fn pings_are_limited_by_who_sends_them_not_by_session() {
    let (stack, gm) = designing().await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "The Gatehouse", "system": "uugh"})),
        )
        .await;
    let id = made["id"].as_str().unwrap().to_string();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let scenario = made["files"]["scenario.charmrpg"].as_str().unwrap();
    let fixed = scenario.replace("system = uugh", "system = uugh\n  player = grok");
    stack
        .send(
            "PUT",
            &at("/files/scenario.charmrpg"),
            Some(&gm),
            Some(json!({"text": fixed, "revision": 1})),
        )
        .await;
    // A gate, put along a wall by a recipe, and a wall a rule might make,
    // which the recipe does not
    let yard = "entity_type \"gate\" {\n  attribute \"OPEN\" {\n    type    = bool\n    default = false\n  }\n  attribute \"BARRED\" {\n    type    = bool\n    default = false\n    label   = \"Barred\"\n  }\n  attribute \"HEIGHT\" {\n    type    = number\n    default = 2\n    label   = \"Height\"\n  }\n  attribute \"KEYS\" {\n    type    = list(gate)\n    default = []\n    label   = \"Its keys\"\n  }\n  barrier {\n    stops = self.OPEN ? [] : [\"move\", \"senses\"]\n  }\n}\n\nentity_type \"fire_wall\" {\n  barrier {\n    stops = [\"senses\"]\n  }\n}\n\nmap \"yard\" {\n  type    = place\n  name    = \"The yard\"\n  grid    = \"square\"\n  columns = 8\n  rows    = 6\n  scale   = 1\n\n  wall {\n    points = [point(4, 0), point(4, 6)]\n  }\n}\n\nentity \"grok\" {\n  type     = character\n  location = yard\n  at       = point(1, 1)\n  STR      = 3\n  INT      = 1\n  BNK      = 2\n  LIF      = 5\n}\n";
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/yard.charmrpg"),
            Some(&gm),
            Some(json!({"text": yard, "revision": 2})),
        )
        .await;
    assert_eq!(saved["check"]["ok"], true, "{saved}");
    let (status, played) = stack
        .send("POST", &at("/play"), Some(&gm), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{played}");
    let world = played["id"].as_str().unwrap().to_string();

    let maps = stack
        .send(
            "GET",
            &format!("/api/v1/worlds/{world}/maps"),
            Some(&gm),
            None,
        )
        .await
        .1;
    let map = maps["maps"][0]["id"].clone();
    let ping = format!("/api/v1/worlds/{world}/maps/{map}/pings");
    let body = json!({"at": {"x": "3", "y": "3"}});
    // Three sessions of the one GM, which the server's limit counts as one
    let mut said = Vec::new();
    let mut sessions = vec![gm.clone()];
    for _ in 0..2 {
        // Signed in a second later, so it is another session, not the same
        stack.now_ms.fetch_add(1000, Ordering::SeqCst);
        sessions.push(stack.sign_in("gm", "gm@example.org").await);
    }
    assert_ne!(sessions[0], sessions[1]);
    for session in sessions {
        let (status, _) = stack
            .send("POST", &ping, Some(&session), Some(body.clone()))
            .await;
        said.push(status);
    }
    assert_eq!(
        said,
        [
            StatusCode::OK,
            StatusCode::OK,
            StatusCode::TOO_MANY_REQUESTS
        ]
    );
}

/// A trigger of the design's taken out in a play-test world is taken out
/// of the design with the maps, and one the world still has stays, so one
/// made again is not there twice (see Exporting a map in docs/engine/maps.md).
#[tokio::test]
async fn a_trigger_removed_in_a_play_test_is_removed_from_its_design() {
    let (stack, gm) = designing().await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "The Old Mill", "system": "uugh"})),
        )
        .await;
    let id = made["id"].as_str().unwrap().to_string();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let scenario = made["files"]["scenario.charmrpg"].as_str().unwrap();
    let fixed = scenario.replace("system = uugh", "system = uugh\n  player = grok");
    stack
        .send(
            "PUT",
            &at("/files/scenario.charmrpg"),
            Some(&gm),
            Some(json!({"text": fixed, "revision": 1})),
        )
        .await;
    let folk = "map \"yard\" {\n  type    = place\n  name    = \"The yard\"\n  grid    = \"square\"\n  columns = 8\n  rows    = 6\n  scale   = 1\n\n  region \"race\" {\n    cells = [point(7, 5)]\n  }\n\n  trigger \"pit\" {\n    where  = region.race\n    on     = \"enter\"\n    remind = \"The pit\"\n  }\n\n  trigger \"far_hall\" {\n    where  = region.race\n    on     = \"leave\"\n    remind = \"The far hall\"\n  }\n}\n\nentity \"grok\" {\n  type     = character\n  location = yard\n  at       = point(1, 1)\n  STR      = 3\n  INT      = 1\n  BNK      = 2\n  LIF      = 5\n}\n";
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/folk.charmrpg"),
            Some(&gm),
            Some(json!({"text": folk, "revision": 2})),
        )
        .await;
    assert_eq!(saved["check"]["ok"], true, "{saved}");
    let (_, played) = stack
        .send("POST", &at("/play"), Some(&gm), Some(json!({})))
        .await;
    let world = played["id"].as_str().unwrap().to_string();
    let (_, maps) = stack
        .send(
            "GET",
            &format!("/api/v1/worlds/{world}/maps"),
            Some(&gm),
            None,
        )
        .await;
    let map = maps["maps"][0]["id"].clone();
    let (_, listed) = stack
        .send(
            "GET",
            &format!("/api/v1/worlds/{world}/maps/{map}/triggers"),
            Some(&gm),
            None,
        )
        .await;
    let pit = listed["triggers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "pit")
        .unwrap()["id"]
        .clone();
    let gone = json!({"kind": "trigger", "map": map, "id": pit, "remove": true});
    let (status, edited) = stack
        .send(
            "POST",
            &format!("/api/v1/worlds/{world}/edits"),
            Some(&gm),
            Some(gone),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{edited}");
    let (status, taken) = stack
        .send(
            "POST",
            &at("/maps/take"),
            Some(&gm),
            Some(json!({"world": world, "revision": 3})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{taken}");
    assert_eq!(taken["maps"], json!(["yard"]), "{taken}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let text = design["files"]["folk.charmrpg"].as_str().unwrap();
    assert!(!text.contains("trigger \"pit\""), "{text}");
    assert!(text.contains("trigger \"far_hall\""), "{text}");
}

/// A map changed in a play-test world is taken back into its design: the
/// wall the GM drew is in the design's `map` block, and what else the
/// block says is kept (see Exporting a map in docs/engine/maps.md).
#[tokio::test]
async fn a_map_changed_in_a_play_test_is_taken_back_into_its_design() {
    let (stack, gm) = designing().await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "The Old Mill", "system": "uugh"})),
        )
        .await;
    let id = made["id"].as_str().unwrap().to_string();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let scenario = made["files"]["scenario.charmrpg"].as_str().unwrap();
    let fixed = scenario.replace("system = uugh", "system = uugh\n  player = grok");
    stack
        .send(
            "PUT",
            &at("/files/scenario.charmrpg"),
            Some(&gm),
            Some(json!({"text": fixed, "revision": 1})),
        )
        .await;
    let folk = "# The mill's yard\nmap \"yard\" {\n  type    = place\n  name    = \"The yard\"\n  grid    = \"square\"\n  columns = 8\n  rows    = 6\n  scale   = 1\n\n  # The mill race\n  region \"race\" {\n    cells = [point(7, 5)]\n  }\n}\n\nentity \"grok\" {\n  type     = character\n  location = yard\n  at       = point(1, 1)\n  STR      = 3\n  INT      = 1\n  BNK      = 2\n  LIF      = 5\n}\n";
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/folk.charmrpg"),
            Some(&gm),
            Some(json!({"text": folk, "revision": 2})),
        )
        .await;
    assert_eq!(saved["check"]["ok"], true, "{saved}");
    let (status, played) = stack
        .send("POST", &at("/play"), Some(&gm), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{played}");
    let world = played["id"].as_str().unwrap().to_string();
    let (_, maps) = stack
        .send(
            "GET",
            &format!("/api/v1/worlds/{world}/maps"),
            Some(&gm),
            None,
        )
        .await;
    let map = maps["maps"][0]["id"].clone();
    let take = |w: &str, revision: u64| json!({"world": w, "revision": revision});

    // Nothing drawn yet: nothing is taken, and no version is saved
    let (status, taken) = stack
        .send("POST", &at("/maps/take"), Some(&gm), Some(take(&world, 3)))
        .await;
    assert_eq!(status, StatusCode::OK, "{taken}");
    assert_eq!(taken["maps"], json!([]), "{taken}");
    assert_eq!(taken["revision"], 3, "{taken}");
    assert_eq!(taken["left_out"], json!([]), "{taken}");

    let wall = json!({"kind": "wall", "map": map, "add": {"points": [{"x": "4", "y": "0"}, {"x": "4", "y": "3"}], "stops": ["move"]}});
    let (status, edited) = stack
        .send(
            "POST",
            &format!("/api/v1/worlds/{world}/edits"),
            Some(&gm),
            Some(wall),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{edited}");

    let (status, taken) = stack
        .send("POST", &at("/maps/take"), Some(&gm), Some(take(&world, 3)))
        .await;
    assert_eq!(status, StatusCode::OK, "{taken}");
    assert_eq!(taken["check"]["ok"], true, "{taken}");
    assert_eq!(taken["maps"], json!(["yard"]));
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let text = design["files"]["folk.charmrpg"].as_str().unwrap();
    assert!(
        text.contains("points = [point(4, 0), point(4, 3)]"),
        "{text}"
    );
    assert!(
        text.contains("# The mill race\n  region \"race\""),
        "{text}"
    );
    assert!(
        text.starts_with("# The mill's yard\nmap \"yard\""),
        "{text}"
    );

    // A map made in the world, which the design has no block for, is
    // added in a file of its own, its key from its name
    let made = json!({"kind": "create", "name": "The Far Hall", "entity_type": "place"});
    let (_, created) = stack
        .send(
            "POST",
            &format!("/api/v1/worlds/{world}/edits"),
            Some(&gm),
            Some(made),
        )
        .await;
    let (_, maps) = stack
        .send(
            "GET",
            &format!("/api/v1/worlds/{world}/maps"),
            Some(&gm),
            None,
        )
        .await;
    let hall = maps["maps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "The Far Hall")
        .unwrap_or_else(|| panic!("{created} {maps}"))["id"]
        .clone();
    let grid = json!({"kind": "map", "map": hall, "set": {"grid": "square", "columns": 6, "rows": 4, "scale": "1"}});
    let (status, gridded) = stack
        .send(
            "POST",
            &format!("/api/v1/worlds/{world}/edits"),
            Some(&gm),
            Some(grid),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{gridded}");
    let (status, taken) = stack
        .send("POST", &at("/maps/take"), Some(&gm), Some(take(&world, 4)))
        .await;
    assert_eq!(status, StatusCode::OK, "{taken}");
    assert_eq!(taken["maps"], json!(["yard", "the_far_hall"]), "{taken}");
    assert_eq!(taken["check"]["ok"], true, "{taken}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let added = design["files"]["maps/the_far_hall.charmrpg"]
        .as_str()
        .unwrap();
    assert!(added.starts_with("map \"the_far_hall\" {"), "{added}");
    assert!(added.contains("name    = \"The Far Hall\""), "{added}");

    // Only from the design's own play-test worlds, into a map it has
    let (status, _) = stack
        .send(
            "POST",
            &at("/maps/take"),
            Some(&gm),
            Some(take("elsewhere", 5)),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let only = json!({"world": world, "revision": 5, "maps": ["grok"]});
    let (status, _) = stack
        .send("POST", &at("/maps/take"), Some(&gm), Some(only))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // A reminder made on the page on an area is taken as a `trigger`; one on
    // cells is taken on an area of its own
    for add in [
        json!({"region": "race", "on": "enter", "who": {"kind": "seats"}, "remind": "Mind the ${race}", "stop": true, "label": "The race", "repeat": "each"}),
        json!({"cells": [{"x": "2", "y": "2"}], "on": "leave", "who": {"kind": "seats"}, "remind": "Gone", "stop": false, "label": "The step"}),
    ] {
        let (status, edited) = stack
            .send(
                "POST",
                &format!("/api/v1/worlds/{world}/edits"),
                Some(&gm),
                Some(json!({"kind": "trigger", "map": map, "add": add})),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{edited}");
    }
    let (status, taken) = stack
        .send("POST", &at("/maps/take"), Some(&gm), Some(take(&world, 5)))
        .await;
    assert_eq!(status, StatusCode::OK, "{taken}");
    assert_eq!(taken["check"]["ok"], true, "{taken}");
    assert!(taken["left_out"].as_array().unwrap().is_empty(), "{taken}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let text = design["files"]["folk.charmrpg"].as_str().unwrap();
    assert!(
        text.contains(
            "  trigger \"the_race\" {\n    label  = \"The race\"\n    on     = \"enter\"\n    where  = region.race\n    repeat = \"each\"\n    remind = \"Mind the $${race}\"\n    stop   = true\n  }\n"
        ),
        "{text}"
    );
    assert!(text.contains("region \"the_step\" {"), "{text}");
    assert!(text.contains("where  = region.the_step"), "{text}");
    // Taken again, it is not written twice
    let (status, taken) = stack
        .send("POST", &at("/maps/take"), Some(&gm), Some(take(&world, 6)))
        .await;
    assert_eq!(status, StatusCode::OK, "{taken}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let again = design["files"]["folk.charmrpg"].as_str().unwrap();
    assert_eq!(again.matches("trigger \"the_race\"").count(), 1, "{again}");

    // Where the party stands is taken beside each character, and said
    let placed = json!({"kind": "place", "entity": "grok", "at": {"x": "3", "y": "3"}});
    let (status, edited) = stack
        .send(
            "POST",
            &format!("/api/v1/worlds/{world}/edits"),
            Some(&gm),
            Some(placed),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{edited}");
    let (status, taken) = stack
        .send("POST", &at("/maps/take"), Some(&gm), Some(take(&world, 6)))
        .await;
    assert_eq!(status, StatusCode::OK, "{taken}");
    assert_eq!(taken["placed"], json!(["grok"]), "{taken}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let text = design["files"]["folk.charmrpg"].as_str().unwrap();
    assert!(text.contains("at       = point(3, 3)"), "{text}");
}
