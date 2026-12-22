//! Who may do what: tokens, seats, and what a player is not told.

use super::*;

#[tokio::test]
async fn tokens_decide_what_a_request_may_do() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    server.create("other", "morning_bonk", 0).await;
    let player = server.token("bonk", false).unwrap();
    let gm = server.token("bonk", true).unwrap();
    let elsewhere = server.token("other", true).unwrap();
    assert_ne!(player, gm);
    assert_eq!(player.len(), 64);

    let summary = "/api/v1/worlds/bonk";
    let (status, value) = server.send_with(None, "GET", summary, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        value["error"],
        "this needs one of world `bonk`'s tokens, as `Authorization: Bearer <token>`; they were given when the world was created"
    );
    for token in ["not-a-token", &elsewhere] {
        let (status, value) = server.send_with(Some(token), "GET", summary, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(
            value["error"],
            "that token is not one of world `bonk`'s tokens"
        );
    }
    for token in [&player, &gm] {
        let (status, _) = server.send_with(Some(token), "GET", summary, None).await;
        assert_eq!(status, StatusCode::OK);
    }

    // The GM's commands refuse the player's token.
    let gm_only = [
        ("DELETE", "/api/v1/worlds/bonk/prompt?prompt=1", None),
        ("GET", "/api/v1/worlds/bonk/time", None),
        (
            "POST",
            "/api/v1/worlds/bonk/time",
            Some(json!({ "kind": "hold" })),
        ),
        ("POST", "/api/v1/worlds/bonk/restart", None),
        ("GET", "/api/v1/worlds/bonk/timeline", None),
        ("GET", "/api/v1/worlds/bonk/entities/uugh", None),
    ];
    for (method, uri, body) in gm_only {
        let (status, value) = server
            .send_with(Some(&player), method, uri, body.clone())
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method} {uri}");
        assert_eq!(
            value["error"],
            "only the GM can do this; send the GM's token"
        );
        let (status, value) = server.send_with(Some(&gm), method, uri, body).await;
        assert_ne!(status, StatusCode::FORBIDDEN, "{method} {uri}: {value}");
        assert_ne!(status, StatusCode::UNAUTHORIZED, "{method} {uri}: {value}");
    }
}

#[tokio::test]
async fn a_request_with_no_token_is_refused_before_what_it_asks_is_read() {
    // Each route says who may ask before it reads what was asked, so a
    // request with no token is always 401, whatever else is wrong with it.
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    let asked = [
        ("GET", "/api/v1/worlds/bonk/timeline?limit=many", None),
        (
            "GET",
            "/api/v1/worlds/bonk/maps/1/measure?from=nowhere",
            None,
        ),
        ("GET", "/api/v1/worlds/bonk/forms/nowhere", None),
        ("GET", "/api/v1/worlds/bonk/views?looking_as=many", None),
        (
            "POST",
            "/api/v1/worlds/bonk/maps/1/pings",
            Some(json!({ "nothing": "here" })),
        ),
    ];
    for (method, uri, body) in asked {
        let (status, value) = server.send_with(None, method, uri, body.clone()).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}: {value}");
        let gm = server.token("bonk", true).unwrap();
        let (status, value) = server.send_with(Some(&gm), method, uri, body).await;
        let refused = status.is_client_error() && status != StatusCode::UNAUTHORIZED;
        assert!(
            refused,
            "{method} {uri} is wrong otherwise: {status} {value}"
        );
    }
    // Nor is its body read: a picture too big to take is refused for having
    // no token, not for its size, which only reading it would find
    let too_big = vec![0_u8; 17 * 1024 * 1024];
    for uri in [
        "/api/v1/worlds/bonk/assets",
        "/api/v1/worlds/nowhere/assets",
    ] {
        let request = Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "image/png")
            .header("content-length", too_big.len())
            .body(Body::from(too_big.clone()))
            .unwrap();
        let response = server.router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{uri}");
    }
}

#[tokio::test]
async fn the_gms_answer_is_recorded_as_the_gms() {
    let server = server();
    server.create("bunny", "bunny_trouble", 1).await;
    for label in ["Wake up", "Pick up Tree branch", "Go to Outside"] {
        server.take("bunny", label).await;
    }
    server.take("bunny", "Hit Vorpal Bunny").await;
    let id = server.get("/api/v1/worlds/bunny/prompt").await["prompt"]["id"].clone();
    let gm = server.token("bunny", true);
    let (status, _) = server
        .send_with(
            gm.as_deref(),
            "POST",
            "/api/v1/worlds/bunny/prompt",
            Some(json!({ "prompt": id, "yes": true })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let log = server.get("/api/v1/worlds/bunny/log").await;
    assert!(
        log["lines"]
            .as_array()
            .unwrap()
            .contains(&json!("(GM answered yes for Uugh: duck)")),
        "{log}"
    );
}

#[tokio::test]
async fn a_view_shows_a_player_only_what_they_could_look_at() {
    let server = server();
    server.create("bunny", "bunny_trouble", 0).await;
    let player = server.token("bunny", false).unwrap();
    let rabbit = server.get("/api/v1/worlds/bunny/entities/rabbit").await["id"].clone();
    let branch = server.get("/api/v1/worlds/bunny/entities/branch").await["id"].clone();

    let away = format!("/api/v1/worlds/bunny/views/creature?subject={rabbit}");
    let (status, value) = server.send_with(Some(&player), "GET", &away, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{value}");
    assert_eq!(
        value["error"],
        format!("there is no entity {rabbit} here to show; `nearby` lists what there is")
    );

    let near = format!("/api/v1/worlds/bunny/views/item?subject={branch}");
    let (status, value) = server.send_with(Some(&player), "GET", &near, None).await;
    assert_eq!(status, StatusCode::OK, "{value}");

    // The GM sees everything, as `look` lets them.
    let gm = server.token("bunny", true).unwrap();
    let (status, value) = server.send_with(Some(&gm), "GET", &away, None).await;
    assert_eq!(status, StatusCode::OK, "{value}");
    assert_eq!(value["panels"][0]["title"], "Rabbit");
}

#[tokio::test]
async fn a_token_names_the_character_it_plays() {
    let server = server();
    server.create("two", "two_bonk", 0).await;
    let player = server.token("two", false).unwrap();
    let act = |seat: Option<&'static str>| {
        let mut request = Request::builder()
            .method("POST")
            .uri("/api/v1/worlds/two/actions")
            .header("authorization", format!("Bearer {player}"))
            .header("content-type", "application/json");
        if let Some(seat) = seat {
            request = request.header("charming-character", seat);
        }
        request
            .body(Body::from(json!({"action": "wake_up"}).to_string()))
            .unwrap()
    };
    let answer = server.router.clone().oneshot(act(None)).await.unwrap();
    assert_eq!(answer.status(), StatusCode::OK);
    let answer = server
        .router
        .clone()
        .oneshot(act(Some("ugga")))
        .await
        .unwrap();
    assert_eq!(answer.status(), StatusCode::OK);

    let gm = server.token("two", true).unwrap();
    let (_, page) = server
        .send_with(
            Some(&gm),
            "GET",
            "/api/v1/worlds/two/timeline?limit=1000",
            None,
        )
        .await;
    let actors: Vec<&Value> = page["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["kind"] == "action")
        .map(|e| &e["actor"])
        .collect();
    assert_eq!(actors, ["uugh", "ugga"]);

    // Nobody but the GM is told which seat a world token played, as the
    // token has no account to list it by; the GM's People says it
    let (_, seats) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/two/seats", None)
        .await;
    let seat = |key: &str| {
        seats
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["character"] == key)
            .unwrap()
            .clone()
    };
    // A token which names none plays the first free seat, and is listed
    // there too
    assert!(seat("uugh")["token_last"].is_u64(), "{seats}");
    assert!(seat("ugga")["token_last"].is_u64(), "{seats}");
    let (_, theirs) = server
        .send_with(Some(&player), "GET", "/api/v1/worlds/two/seats", None)
        .await;
    assert!(theirs[0].get("token_last").is_none(), "{theirs}");
}

/// A request as a world token's holder, who tells themselves from another
/// holder of the same token by `Charming-Holder`, naming a seat or not.
async fn as_holder(
    server: &Server,
    token: &str,
    holder: &str,
    seat: Option<&str>,
    uri: &str,
) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .uri(uri)
        .header("authorization", format!("Bearer {token}"))
        .header("charming-holder", holder);
    if let Some(seat) = seat {
        request = request.header("charming-character", seat);
    }
    let response = server
        .router
        .clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// Two holders of one world token never play one seat unawares: the second
/// is told who has it, is not offered it, plays the first free one if they
/// name none, and may take it once the GM has freed it.
#[tokio::test]
async fn two_token_holders_cannot_play_one_seat_unawares() {
    let server = server();
    server.create("two", "two_bonk", 0).await;
    let player = server.token("two", false).unwrap();
    let gm = server.token("two", true).unwrap();
    let seats = "/api/v1/worlds/two/seats";
    let actions = "/api/v1/worlds/two/actions";
    let taken = |list: &Value, key: &str| {
        list.as_array()
            .unwrap()
            .iter()
            .find(|s| s["character"] == key)
            .unwrap()["taken"]
            .as_bool()
            .unwrap()
    };

    let (status, _) = as_holder(&server, &player, "ann", Some("ugga"), actions).await;
    assert_eq!(status, StatusCode::OK);
    // The second is refused, and told why
    let (status, said) = as_holder(&server, &player, "ben", Some("ugga"), actions).await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    let words = said["error"].as_str().unwrap();
    assert!(
        words.contains("ugga") && words.contains("GM to free it"),
        "{words}"
    );
    // It is shown taken to them, and not to the one who plays it
    let (_, list) = as_holder(&server, &player, "ben", None, seats).await;
    assert!(taken(&list, "ugga"), "{list}");
    assert!(!taken(&list, "uugh"), "{list}");
    let (_, list) = as_holder(&server, &player, "ann", None, seats).await;
    assert!(!taken(&list, "ugga"), "{list}");
    // Naming none plays the first free seat, not theirs
    let (status, _) = as_holder(&server, &player, "ben", None, actions).await;
    assert_eq!(status, StatusCode::OK);
    let (_, list) = server.send_with(Some(&gm), "GET", seats, None).await;
    for key in ["uugh", "ugga"] {
        let seat = list
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["character"] == key)
            .unwrap();
        assert!(seat["token_last"].is_u64(), "{key}: {list}");
    }
    // The first holder keeps theirs, and the second is not given a third
    let (status, _) = as_holder(&server, &player, "ann", Some("ugga"), actions).await;
    assert_eq!(status, StatusCode::OK);
    // The GM frees it, and the second may take it
    let (status, said) = server
        .send_with(Some(&gm), "DELETE", "/api/v1/worlds/two/seats/ugga", None)
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    // Not the one it was freed from, unawares: they are told so
    let (status, said) = as_holder(&server, &player, "ann", Some("ugga"), actions).await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    assert!(said["error"].as_str().unwrap().contains("freed"), "{said}");
    let (_, list) = server.send_with(Some(&gm), "GET", seats, None).await;
    let ugga = list
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["character"] == "ugga")
        .unwrap();
    assert!(ugga.get("token_last").is_none(), "{list}");
    let (status, said) = as_holder(&server, &player, "ben", Some("ugga"), actions).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (status, _) = as_holder(&server, &player, "ann", Some("ugga"), actions).await;
    assert_eq!(status, StatusCode::CONFLICT);
}

/// A token's event stream names its seat, as its requests do, so it takes
/// it, and another holder cannot.
#[tokio::test]
async fn an_event_stream_is_told_the_seat_a_token_chose() {
    let server = server();
    server.create("two", "two_bonk", 0).await;
    let player = server.token("two", false).unwrap();
    let request = Request::builder()
        .uri("/api/v1/worlds/two/events")
        .header("authorization", format!("Bearer {player}"))
        .header("charming-holder", "ann")
        .header("charming-character", "ugga")
        .body(Body::empty())
        .unwrap();
    let stream = server.router.clone().oneshot(request).await.unwrap();
    assert_eq!(stream.status(), StatusCode::OK);
    let (status, _) = as_holder(
        &server,
        &player,
        "ben",
        Some("ugga"),
        "/api/v1/worlds/two/actions",
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    // Another holder's stream for it is refused too
    let request = Request::builder()
        .uri("/api/v1/worlds/two/events")
        .header("authorization", format!("Bearer {player}"))
        .header("charming-holder", "ben")
        .header("charming-character", "ugga")
        .body(Body::empty())
        .unwrap();
    let refused = server.router.clone().oneshot(request).await.unwrap();
    assert_eq!(refused.status(), StatusCode::CONFLICT);
    drop(stream);
}

#[tokio::test]
async fn a_secret_is_not_sent_to_a_player() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    std::fs::create_dir_all(root.join("systems/s")).unwrap();
    std::fs::create_dir_all(root.join("scenarios/sc")).unwrap();
    std::fs::write(root.join("systems/s/system.charmrpg"), SECRETS).unwrap();
    std::fs::write(root.join("scenarios/sc/scenario.charmrpg"), SECRET_SCENARIO).unwrap();
    let server = server_with_token(root, dir, None);
    let (status, made) = server
        .send_with(
            None,
            "POST",
            "/api/v1/worlds",
            Some(json!({"id": "w", "system": "s", "scenario": "sc", "seed": 0})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let player = made["tokens"]["player"].as_str().unwrap();
    let gm = made["tokens"]["gm"].as_str().unwrap();

    let (status, play) = server
        .send_with(Some(player), "GET", "/api/v1/worlds/w/views/play", None)
        .await;
    assert_eq!(status, StatusCode::OK, "{play}");
    let sent = play.to_string();
    assert!(sent.contains("LUCK"), "{sent}");
    assert!(!sent.contains("PIN"), "{sent}");
    assert!(!sent.contains("1234"), "{sent}");
    assert!(!sent.contains("The Vault"), "{sent}");

    let (_, near) = server
        .send_with(Some(player), "GET", "/api/v1/worlds/w/nearby", None)
        .await;
    assert!(!near.to_string().contains("The Vault"), "{near}");

    // A view kept from a player looks like one which is not there.
    let (status, hidden) = server
        .send_with(Some(player), "GET", "/api/v1/worlds/w/views/plans", None)
        .await;
    let (other, missing) = server
        .send_with(Some(player), "GET", "/api/v1/worlds/w/views/nothing", None)
        .await;
    assert_eq!(
        (status, other),
        (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND)
    );
    assert!(!missing.to_string().contains("plans"), "{missing}");
    assert_eq!(
        hidden["error"]
            .as_str()
            .unwrap()
            .replace("plans", "nothing"),
        missing["error"].as_str().unwrap()
    );
    let (status, _) = server
        .send_with(Some(gm), "GET", "/api/v1/worlds/w/views/plans", None)
        .await;
    assert_eq!(status, StatusCode::OK);

    // Nor can it be reached by its id.
    let (_, safe) = server
        .send_with(Some(gm), "GET", "/api/v1/worlds/w/entities/safe", None)
        .await;
    let id = &safe["id"];
    for path in [
        format!("/api/v1/worlds/w/look/{id}"),
        format!("/api/v1/worlds/w/views/vault?subject={id}"),
    ] {
        let (status, value) = server.send_with(Some(player), "GET", &path, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}: {value}");
    }

    let (_, seen) = server
        .send_with(Some(gm), "GET", "/api/v1/worlds/w/views/play", None)
        .await;
    let seen = seen.to_string();
    assert!(
        seen.contains("1234") && seen.contains("The Vault"),
        "{seen}"
    );
}

#[tokio::test]
async fn tokens_are_kept_only_as_hashes_outside_the_world_file() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    let player = server.token("bonk", false).unwrap();
    let gm = server.token("bonk", true).unwrap();
    let worlds = server.dir.path().join("worlds");
    let world_file = std::fs::read(worlds.join("bonk.db")).unwrap();
    let records = std::fs::read_to_string(worlds.join("bonk.tokens.json")).unwrap();
    for token in [&player, &gm] {
        assert!(!records.contains(token.as_str()));
        assert!(
            !world_file
                .windows(token.len())
                .any(|w| w == token.as_bytes())
        );
    }
    assert_eq!(
        server.get("/api/v1/worlds").await["worlds"],
        json!(["bonk"])
    );
}

#[tokio::test]
async fn a_server_token_guards_creating_and_listing_worlds() {
    let server = server_with_token(content(), tempfile::tempdir().unwrap(), Some(SERVER_TOKEN));
    let create = json!({ "id": "bonk", "system": "uugh", "scenario": "morning_bonk" });
    let refused = [
        ("GET", "/api/v1/worlds", None),
        ("POST", "/api/v1/worlds", Some(create.clone())),
        ("GET", "/api/v1/content", None),
        (
            "POST",
            "/api/v1/content/check",
            Some(json!({ "system": "uugh", "scenario": "morning_bonk" })),
        ),
    ];
    for (method, uri, body) in refused {
        for token in [None, Some("wrong")] {
            let (status, value) = server.send_with(token, method, uri, body.clone()).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
            assert_eq!(
                value["error"],
                "this needs the server's token, as `Authorization: Bearer <token>`; it was set when the server was started"
            );
        }
    }
    server.create("bonk", "morning_bonk", 0).await;
    assert_eq!(
        server.get("/api/v1/worlds").await["worlds"],
        json!(["bonk"])
    );
    // The server's token is not one of the world's.
    let (status, _) = server
        .send_with(Some(SERVER_TOKEN), "GET", "/api/v1/worlds/bonk", None)
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn lost_tokens_are_replaced_by_the_gm_or_the_servers_operator() {
    let open = server();
    let server = server_with_token(content(), tempfile::tempdir().unwrap(), Some(SERVER_TOKEN));
    server.create("bonk", "morning_bonk", 0).await;
    let old = server.token("bonk", false).unwrap();
    let (status, _) = server
        .send_with(Some(&old), "POST", "/api/v1/worlds/bonk/tokens", None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "the player's token cannot");

    let new = server.post("/api/v1/worlds/bonk/tokens", json!({})).await;
    let player = new["player"].as_str().unwrap();
    assert_ne!(player, old);
    let (status, _) = server
        .send_with(Some(&old), "GET", "/api/v1/worlds/bonk", None)
        .await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "the old tokens stop working"
    );
    let (status, _) = server
        .send_with(Some(player), "GET", "/api/v1/worlds/bonk", None)
        .await;
    assert_eq!(status, StatusCode::OK);

    // The GM needs nobody's help, on a server with no token of its own too.
    open.create("bonk", "morning_bonk", 0).await;
    let (status, _) = open
        .send_with(None, "POST", "/api/v1/worlds/bonk/tokens", None)
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let gm = open.token("bonk", true).unwrap();
    let (status, new) = open
        .send_with(Some(&gm), "POST", "/api/v1/worlds/bonk/tokens", None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = open
        .send_with(new["gm"].as_str(), "GET", "/api/v1/worlds/bonk", None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = open
        .send_with(Some(&gm), "GET", "/api/v1/worlds/bonk", None)
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_world_without_tokens_waits_for_new_ones() {
    let server = server_with_token(content(), tempfile::tempdir().unwrap(), Some(SERVER_TOKEN));
    server.create("bonk", "morning_bonk", 0).await;
    let gm = server.token("bonk", true).unwrap();
    std::fs::remove_file(server.dir.path().join("worlds/bonk.tokens.json")).unwrap();
    let (status, value) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/bonk", None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(
        value["error"],
        "world `bonk` has no tokens, so it cannot be played through the server; the server's operator can make them with `POST /api/v1/worlds/bonk/tokens`"
    );
    let new = server.post("/api/v1/worlds/bonk/tokens", json!({})).await;
    let (status, _) = server
        .send_with(new["gm"].as_str(), "GET", "/api/v1/worlds/bonk", None)
        .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn explain_tells_a_player_only_what_they_may_see() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    std::fs::create_dir_all(root.join("systems/s")).unwrap();
    std::fs::create_dir_all(root.join("scenarios/sc")).unwrap();
    let system = SECRETS.replace(
        "entity_type \"vault\" {",
        "entity_type \"vault\" {}\nentity_type \"unused\" {",
    );
    let system = system.replace(
        "  attribute \"LUCK\" {",
        "  derived \"FORTUNE\" {\n    label = \"Fortune\"\n    value = self.LUCK + self.PIN\n  }\n  attribute \"LUCK\" {",
    );
    std::fs::write(root.join("systems/s/system.charmrpg"), system).unwrap();
    std::fs::write(root.join("scenarios/sc/scenario.charmrpg"), SECRET_SCENARIO).unwrap();
    let server = server_with_token(root, dir, None);
    let (status, made) = server
        .send_with(
            None,
            "POST",
            "/api/v1/worlds",
            Some(json!({"id": "w", "system": "s", "scenario": "sc", "seed": 0})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let player = made["tokens"]["player"].as_str().unwrap();
    let gm = made["tokens"]["gm"].as_str().unwrap();
    let path = |what: &str| format!("/api/v1/worlds/w/entities/hero/explain/{what}");

    // The player sees the value and Luck, and that something else counts
    let (status, theirs) = server
        .send_with(Some(player), "GET", &path("FORTUNE"), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{theirs}");
    assert_eq!(theirs["value"], "1241");
    assert_eq!(theirs["start"]["kind"], "derived");
    assert_eq!(theirs["start"]["reads"][0]["label"], "LUCK");
    assert_eq!(theirs["start"]["reads"][1], json!({"hidden": true}));
    let sent = theirs.to_string();
    assert!(!sent.contains("PIN") && !sent.contains("1234"), "{sent}");
    assert!(theirs["start"].get("formula").is_none(), "{sent}");

    // What they cannot see is not there to ask about
    let (status, _) = server
        .send_with(Some(player), "GET", &path("PIN"), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // The GM sees it all, with the formula
    let (status, all) = server
        .send_with(Some(gm), "GET", &path("FORTUNE"), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{all}");
    assert_eq!(all["start"]["formula"], "self.LUCK + self.PIN");
    assert_eq!(all["start"]["reads"][1]["value"], "1234");

    // A stored value's history, newest first
    let (status, history) = server
        .send_with(
            Some(player),
            "GET",
            "/api/v1/worlds/w/entities/hero/explain/LUCK/history",
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{history}");
    assert_eq!(history, json!({"changes": [], "more": false}));
}

/// `Charming-Character` names a seat by its key or its character's id.
#[tokio::test]
async fn a_seat_is_named_by_its_key_or_its_id() {
    let server = server();
    server.create("two", "two_bonk", 0).await;
    let player = server.token("two", false).unwrap();
    let entities = server.get("/api/v1/worlds/two/entities").await;
    let ugga = entities["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["key"] == "ugga")
        .unwrap()["id"]
        .to_string();
    let actions = |seat: String| {
        Request::builder()
            .uri("/api/v1/worlds/two/actions")
            .header("authorization", format!("Bearer {player}"))
            .header("charming-character", seat)
            .body(Body::empty())
            .unwrap()
    };
    let mut answers = Vec::new();
    for seat in ["ugga".to_string(), ugga] {
        let answer = server.router.clone().oneshot(actions(seat)).await.unwrap();
        assert_eq!(answer.status(), StatusCode::OK);
        answers.push(answer.into_body().collect().await.unwrap().to_bytes());
    }
    assert_eq!(answers[0], answers[1]);
}

/// A request with no token, or one which is wrong, is answered the same for
/// a world which exists and one which does not, so a name which is not
/// known cannot be found out (see Tokens on the server in docs/server/api-server.md).
#[tokio::test]
async fn a_world_which_is_there_is_not_told_from_one_which_is_not_without_a_token() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    for token in [None, Some("not a token of any world")] {
        let (there, there_said) = server
            .send_with(token, "GET", "/api/v1/worlds/bonk", None)
            .await;
        let (gone, gone_said) = server
            .send_with(token, "GET", "/api/v1/worlds/nope", None)
            .await;
        assert_eq!(there, StatusCode::UNAUTHORIZED, "{there_said}");
        assert_eq!(gone, there, "{gone_said}");
        let words = |said: &Value, name: &str| said["error"].as_str().unwrap().replace(name, "_");
        assert_eq!(words(&there_said, "bonk"), words(&gone_said, "nope"));
    }
}
