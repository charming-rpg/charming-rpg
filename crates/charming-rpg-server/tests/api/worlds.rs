//! Worlds made, listed, gone on with a chapter at a time, and removed.

use super::*;

#[tokio::test]
async fn worlds_are_created_and_listed() {
    let server = server();
    let (status, created) = server
        .send(
            "POST",
            "/api/v1/worlds",
            Some(json!({ "id": "bonk", "system": "uugh", "scenario": "morning_bonk", "seed": "18446744073709551615" })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    server.remember(&created);
    assert_eq!(created["id"], "bonk");
    assert_eq!(created["summary"]["tick"], 0);
    assert_eq!(created["summary"]["gm"], "auto");
    // The seed is too large for a JSON number in JavaScript, so it is text.
    let timeline = server.timeline("bonk").await;
    assert_eq!(timeline[1]["seed"], "18446744073709551615");
    for label in [
        "Wake up",
        "Go to Outside",
        "Pick up Stone",
        "Throw Stone at Rabbit",
    ] {
        server.take("bonk", label).await;
    }
    let roll = server
        .timeline("bonk")
        .await
        .into_iter()
        .find(|e| e["kind"] == "roll")
        .unwrap();
    assert!(roll["rng_before"].is_string(), "{roll}");
    assert!(roll["rng_after"].is_string(), "{roll}");

    server.create("another", "bunny_trouble", 1).await;
    assert_eq!(
        server.get("/api/v1/worlds").await,
        json!({
            "worlds": ["another", "bonk"],
            "names": { "another": "Bunny Trouble", "bonk": "Morning Bonk" }
        })
    );

    let cases = [
        (
            json!({ "id": "bonk", "system": "uugh", "scenario": "morning_bonk" }),
            StatusCode::CONFLICT,
            "there is already a world `bonk`; choose another name",
        ),
        (
            json!({ "id": "Big Bonk", "system": "uugh", "scenario": "morning_bonk" }),
            StatusCode::BAD_REQUEST,
            "`Big Bonk` cannot be a world name: use lower case letters, digits, `_` and `-`, up to 64 characters",
        ),
        (
            json!({ "id": "w", "system": "uugh", "scenario": "dragons" }),
            StatusCode::NOT_FOUND,
            "there is no scenario `dragons` in the content directory",
        ),
        (
            json!({ "id": "w", "system": "uugh", "scenario": "morning_bonk", "seed": "lucky" }),
            StatusCode::BAD_REQUEST,
            "the seed `lucky` must be a whole number from 0 to 18446744073709551615, e.g. \"42\"",
        ),
    ];
    for (body, status, error) in cases {
        let (s, value) = server.send("POST", "/api/v1/worlds", Some(body)).await;
        assert_eq!((s, value["error"].as_str().unwrap()), (status, error));
    }
}

#[tokio::test]
async fn the_gm_starts_the_next_chapter() {
    let server = server();
    server.create("bonk", "morning_bonk", 1).await;
    let uri = "/api/v1/worlds/bonk/chapters";
    let next = json!({ "scenario": "next_morning" });

    let listed = server.get("/api/v1/worlds/bonk/scenarios").await;
    let listed = listed["scenarios"].as_array().unwrap();
    assert!(listed.iter().any(|s| s["id"] == "next_morning"));

    let report = server.post(&format!("{uri}/check"), next.clone()).await;
    assert_eq!(report["chapter"], 2);
    assert_eq!(report["new"], json!(["second_rabbit"]));
    assert_eq!(server.get("/api/v1/worlds/bonk").await["chapter"], 1);

    let report = server.post(uri, next).await;
    assert_eq!(report["event_ran"]["kind"], "accepted");
    let summary = server.get("/api/v1/worlds/bonk").await;
    assert_eq!(summary["chapter"], 2);
    assert_eq!(summary["scenario"], "next_morning");
    assert_eq!(summary["system"], "uugh");
    assert_eq!(summary["chapter_event"], false);
    assert_eq!(summary["time"]["now"], 8, "the night passed");
    server.take("bonk", "Wake up").await;
}

#[tokio::test]
async fn only_a_keeper_starts_a_chapter() {
    let server = server();
    server.create("bonk", "morning_bonk", 1).await;
    let player = server.token("bonk", false);
    for (method, path) in [
        ("GET", "scenarios"),
        ("POST", "chapters/check"),
        ("POST", "chapters"),
        ("POST", "chapters/current/begin"),
    ] {
        let uri = format!("/api/v1/worlds/bonk/{path}");
        let body = Some(json!({ "scenario": "next_morning" }));
        let body = if method == "POST" { body } else { None };
        let (status, _) = server
            .send_with(player.as_deref(), method, &uri, body)
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{path}");
    }
    assert_eq!(server.get("/api/v1/worlds/bonk").await["chapter"], 1);
}

#[tokio::test]
async fn a_scenario_which_is_not_there_is_not_found() {
    let server = server();
    server.create("bonk", "morning_bonk", 1).await;
    let (status, _) = server
        .send(
            "POST",
            "/api/v1/worlds/bonk/chapters",
            Some(json!({ "scenario": "no_such_scenario" })),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_chapter_which_cannot_start_says_why() {
    let server = manual_server();
    server.create("bonk", "manual_bonk", 0).await;
    server.take("bonk", "Wake up").await;
    let next = json!({ "scenario": "manual_morning" });
    let report = server
        .post("/api/v1/worlds/bonk/chapters/check", next.clone())
        .await;
    assert_eq!(
        report["problems"],
        json!(["A request for time is waiting. Answer it first."])
    );
    let (status, error) = server
        .send("POST", "/api/v1/worlds/bonk/chapters", Some(next))
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(error.to_string().contains("request for time"), "{error}");
    assert_eq!(server.get("/api/v1/worlds/bonk").await["chapter"], 1);
}

#[tokio::test]
async fn the_gm_chooses_when_a_chapter_begins() {
    let server = manual_server();
    server.create("bonk", "manual_bonk", 0).await;
    let report = server
        .post(
            "/api/v1/worlds/bonk/chapters",
            json!({ "scenario": "manual_morning" }),
        )
        .await;
    assert_eq!(report["event_waits"], true);
    assert_eq!(report["event_ran"], Value::Null);
    assert_eq!(
        server.get("/api/v1/worlds/bonk").await["chapter_event"],
        true
    );

    let uri = "/api/v1/worlds/bonk/chapters/current/begin";
    let ran = server.post(uri, json!({})).await;
    assert_eq!(ran["kind"], "accepted");
    let summary = server.get("/api/v1/worlds/bonk").await;
    assert_eq!(summary["chapter_event"], false);
    assert_eq!(summary["time_request"]["amount"], 8);
    assert_eq!(server.post(uri, json!({})).await["kind"], "rejected");
}

#[tokio::test]
async fn a_world_is_removed_by_its_gm_or_the_servers_operator() {
    let server = server_with_token(content(), tempfile::tempdir().unwrap(), Some(SERVER_TOKEN));
    server.create("bonk", "morning_bonk", 0).await;
    server.take("bonk", "Wake up").await;
    let player = server.token("bonk", false).unwrap();
    let gm = server.token("bonk", true).unwrap();
    let remove = |token: Option<String>| {
        let server = &server;
        async move {
            server
                .send_with(token.as_deref(), "DELETE", "/api/v1/worlds/bonk", None)
                .await
        }
    };

    let (status, value) = remove(Some(player)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(
        value["error"],
        "only the GM can do this; send the GM's token"
    );
    assert_eq!(remove(None).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(
        remove(Some("wrong".into())).await.0,
        StatusCode::UNAUTHORIZED
    );

    let mut events = server.subscribe("bonk", None).await;
    events.next().await;
    let (status, value) = remove(Some(gm.clone())).await;
    assert_eq!(status, StatusCode::OK, "{value}");
    assert_eq!(value, json!({ "removed": "bonk" }));
    // The subscriber's stream ends, rather than waiting for a change.
    let started = std::time::Instant::now();
    assert!(events.next_within(Duration::from_secs(5)).await.is_none());
    assert!(
        started.elapsed() < Duration::from_secs(4),
        "the stream ended"
    );

    let worlds = server.dir.path().join("worlds");
    assert!(!worlds.join("bonk.db").exists());
    assert!(!worlds.join("bonk.tokens.json").exists());
    let (status, value) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/bonk", None)
        .await;
    // A token of a world which is gone is as wrong as any other
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        value["error"],
        "that token is not one of world `bonk`'s tokens"
    );
    assert_eq!(remove(Some(gm.clone())).await.0, StatusCode::UNAUTHORIZED);
    // The operator, who is told of every world, is told there is none
    assert_eq!(
        remove(Some(SERVER_TOKEN.into())).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(server.get("/api/v1/worlds").await, json!({ "worlds": [] }));

    // The id can be used again, and the old tokens do not open the new world.
    server.create("bonk", "morning_bonk", 0).await;
    let (status, _) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/bonk", None)
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = remove(Some(SERVER_TOKEN.into())).await;
    assert_eq!(status, StatusCode::OK, "the server's operator can");
}

#[tokio::test]
async fn without_a_server_token_the_gm_removes_a_world() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    let (status, _) = server
        .send_with(None, "DELETE", "/api/v1/worlds/bonk", None)
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "no token is not enough");
    let gm = server.token("bonk", true);
    let (status, _) = server
        .send_with(gm.as_deref(), "DELETE", "/api/v1/worlds/bonk", None)
        .await;
    assert_eq!(status, StatusCode::OK);
}
