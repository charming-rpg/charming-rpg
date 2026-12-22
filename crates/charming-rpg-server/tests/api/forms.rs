//! The form of a request and its answer: errors, keys sent again, and headers.

use super::*;

#[tokio::test]
async fn a_world_of_another_layout_is_a_conflict_not_a_failure() {
    let first = server();
    first.create("bonk", "morning_bonk", 0).await;
    let gm = first.token("bonk", true).unwrap();
    let Server { router, dir, .. } = first;
    drop(router);
    rusqlite::Connection::open(dir.path().join("worlds/bonk.db"))
        .unwrap()
        .pragma_update(None, "user_version", 1)
        .unwrap();
    let server = server_with(content(), dir);
    let (status, value) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/bonk", None)
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{value}");
    let said = value["error"].as_str().unwrap();
    assert!(said.contains("different version of Charming"), "{said}");
    assert!(!said.contains(".db"), "the file is not named: {said}");
}

#[tokio::test]
async fn requests_which_are_not_right_get_json_errors() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    let cases: [(&str, &str, Option<Value>, StatusCode, &str); 9] = [
        (
            "GET",
            "/nowhere",
            None,
            StatusCode::NOT_FOUND,
            "there is nothing at this path",
        ),
        (
            "PUT",
            "/api/v1/worlds",
            None,
            StatusCode::METHOD_NOT_ALLOWED,
            "this path does not take that method",
        ),
        (
            "GET",
            "/api/v1/worlds/nope",
            None,
            StatusCode::UNAUTHORIZED,
            "this needs one of world `nope`'s tokens",
        ),
        (
            "GET",
            "/api/v1/worlds/bonk/entities/dragon",
            None,
            StatusCode::NOT_FOUND,
            "there is no entity `dragon` in world `bonk`",
        ),
        (
            "POST",
            "/api/v1/worlds/bonk/actions",
            Some(json!({ "inputs": {} })),
            StatusCode::BAD_REQUEST,
            "the request's JSON is not right",
        ),
        (
            "POST",
            "/api/v1/worlds/bonk/time",
            Some(json!({ "kind": "later" })),
            StatusCode::BAD_REQUEST,
            "the request's JSON is not right",
        ),
        (
            "GET",
            "/api/v1/worlds/bonk/timeline?limit=0",
            None,
            StatusCode::BAD_REQUEST,
            "the limit must be from 1 to 1000",
        ),
        (
            "GET",
            "/api/v1/worlds/bonk/log?after=soon",
            None,
            StatusCode::BAD_REQUEST,
            "the request's query is not right",
        ),
        (
            "POST",
            "/api/v1/worlds/bonk/actions",
            Some(json!({ "action": "wait", "note": "z".repeat(3 << 20) })),
            StatusCode::PAYLOAD_TOO_LARGE,
            "the request is too large",
        ),
    ];
    for (method, uri, body, status, error) in cases {
        let (s, value) = server.send(method, uri, body).await;
        assert_eq!(s, status, "{method} {uri}: {value}");
        assert!(
            value["error"].as_str().unwrap().starts_with(error),
            "{method} {uri}: {value}"
        );
    }
    // An action the game refuses is a game outcome, not an HTTP error.
    let refused = server
        .post("/api/v1/worlds/bonk/actions", json!({ "action": "throw" }))
        .await;
    assert_eq!(
        refused,
        json!({ "kind": "rejected", "reason": "That action is not available." })
    );
}

#[tokio::test]
async fn a_stopping_server_refuses_new_requests_and_says_to_try_again() {
    let dir = tempfile::tempdir().unwrap();
    let worlds = Arc::new(
        Worlds::new(Config {
            content: content(),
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
        .unwrap(),
    );
    let app = router(Arc::clone(&worlds));
    let ask = || Request::get("/api/v1/version").body(Body::empty()).unwrap();
    let answer = app.clone().oneshot(ask()).await.unwrap();
    assert_eq!(answer.status(), StatusCode::OK);

    worlds.stop_serving();
    let answer = app.oneshot(ask()).await.unwrap();
    assert_eq!(answer.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(answer.headers()["connection"], "close");
    assert!(answer.headers().contains_key("retry-after"));
    let bytes = answer.into_body().collect().await.unwrap().to_bytes();
    let value: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        value["error"],
        "the server is stopping; try again in a moment"
    );
}

#[tokio::test]
async fn a_world_file_failing_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    std::fs::create_dir_all(root.join("systems/s")).unwrap();
    std::fs::create_dir_all(root.join("scenarios/sc")).unwrap();
    std::fs::write(root.join("systems/s/system.charmrpg"), IN_TURNS).unwrap();
    std::fs::write(
        root.join("scenarios/sc/scenario.charmrpg"),
        IN_TURNS_SCENARIO,
    )
    .unwrap();
    let file = dir.path().join("worlds/w.db");
    let server = server_with_token(root, dir, None);
    let body = json!({"id": "w", "system": "s", "scenario": "sc", "seed": 0});
    let (_, made) = server
        .send_with(None, "POST", "/api/v1/worlds", Some(body))
        .await;
    let gm = made["tokens"]["gm"].as_str().unwrap();
    // The world's file loses a table under it, as a broken file would.
    rusqlite::Connection::open(&file)
        .unwrap()
        .execute_batch("DROP TABLE layouts")
        .unwrap();
    let (status, said) = server
        .send_with(Some(gm), "GET", "/api/v1/worlds/w/layout", None)
        .await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{said}");
    // What SQLite said is in the server's log, not the answer
    let error = said["error"].as_str().unwrap();
    assert!(
        error.starts_with("the world's file failed; the server's log says more"),
        "{said}"
    );
    assert!(!error.contains("layouts"), "{said}");
}

#[tokio::test]
async fn the_version_needs_no_token_and_every_answer_carries_the_api_version() {
    let server = server_with_token(content(), tempfile::tempdir().unwrap(), Some(SERVER_TOKEN));
    let (status, version) = server.send_with(None, "GET", "/api/v1/version", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(version["api"], charming_rpg_server::API_VERSION);
    assert_eq!(version["version"], env!("CARGO_PKG_VERSION"));
    let commit = version["commit"].as_str().unwrap();
    assert_eq!(commit, charming_rpg_server::COMMIT);
    assert_eq!(version["dirty"], charming_rpg_server::DIRTY);
    assert!(
        commit == "unknown"
            || (commit.len() == 40 && commit.chars().all(|c| c.is_ascii_hexdigit())),
        "{commit}"
    );

    for uri in ["/api/v1/version", "/api/v1/worlds", "/nowhere"] {
        let request = Request::builder().uri(uri).body(Body::empty()).unwrap();
        let response = server.router.clone().oneshot(request).await.unwrap();
        assert_eq!(
            response.headers()["charming-api-version"],
            charming_rpg_server::API_VERSION,
            "{uri}"
        );
    }
}

/// A request sent again with the same `Idempotency-Key`, as one whose answer
/// was lost is, is given the first answer and not done twice; another key,
/// or another sender, is a request of its own (see Requests sent again in
/// docs/API.md).
#[tokio::test]
async fn a_request_sent_again_with_its_key_is_answered_and_not_done_twice() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    let uri = "/api/v1/worlds/bonk/actions";
    let actions = server.get(uri).await;
    let wake = actions["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["label"] == "Wake up")
        .unwrap()
        .clone();
    let body = json!({ "action": wake["action"], "inputs": wake["inputs"] });
    let token = server.token("bonk", false).unwrap();
    let send = |key: &str, token: &str| {
        let request = Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {token}"))
            .header("idempotency-key", key)
            .body(Body::from(body.to_string()))
            .unwrap();
        let router = server.router.clone();
        async move {
            let response = router.oneshot(request).await.unwrap();
            let replayed = response.headers().contains_key("idempotent-replayed");
            let status = response.status();
            let bytes = response.into_body().collect().await.unwrap().to_bytes();
            (
                status,
                serde_json::from_slice::<Value>(&bytes).unwrap(),
                replayed,
            )
        }
    };
    let last = || async { server.get("/api/v1/worlds/bonk").await["last_entry"].clone() };

    let key = "k3y-0f-the-first-wake-up";
    let (status, first, replayed) = send(key, &token).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["kind"], "accepted");
    assert!(!replayed);
    let after = last().await;
    let (status, again, replayed) = send(key, &token).await;
    assert_eq!((status, &again, replayed), (StatusCode::OK, &first, true));
    assert_eq!(last().await, after, "nothing more was done");

    // Another key is another request: Uugh is awake, so it is refused
    let (_, other, replayed) = send("another-key-for-waking", &token).await;
    assert!(!replayed);
    assert_eq!(other["kind"], "rejected", "{other}");
    // So is the same key from someone else
    let gm = server.token("bonk", true).unwrap();
    let (_, theirs, replayed) = send(key, &gm).await;
    assert!(!replayed, "{theirs}");

    let (status, said, _) = send("short", &token).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
}

/// The answers kept to requests sent again survive a restart: a send, the
/// server's state made again on the same worlds, and the retry is answered
/// from what was kept, with nothing done twice (see Requests sent again in
/// docs/API.md).
#[tokio::test]
async fn an_answer_kept_is_given_again_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let first = server_with(content(), dir);
    first.create("bonk", "morning_bonk", 0).await;
    let uri = "/api/v1/worlds/bonk/actions";
    let actions = first.get(uri).await;
    let wake = actions["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["label"] == "Wake up")
        .unwrap()
        .clone();
    let body = json!({ "action": wake["action"], "inputs": wake["inputs"] });
    let token = first.token("bonk", false).unwrap();
    let send = |server: &Server, key: &'static str| {
        let request = Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {token}"))
            .header("idempotency-key", key)
            .body(Body::from(body.to_string()))
            .unwrap();
        let router = server.router.clone();
        async move {
            let response = router.oneshot(request).await.unwrap();
            let replayed = response.headers().contains_key("idempotent-replayed");
            let status = response.status();
            let bytes = response.into_body().collect().await.unwrap().to_bytes();
            (
                status,
                serde_json::from_slice::<Value>(&bytes).unwrap(),
                replayed,
            )
        }
    };
    let key = "k3y-0f-a-wake-up-before-a-restart";
    let (status, said, replayed) = send(&first, key).await;
    assert_eq!((status, replayed), (StatusCode::OK, false), "{said}");
    assert_eq!(said["kind"], "accepted");

    // The server stops, and starts again on the same worlds
    let Server { router, dir, .. } = first;
    drop(router);
    let second = server_with(content(), dir);
    second
        .tokens
        .lock()
        .unwrap()
        .insert("bonk".into(), (token.clone(), "unused".into()));
    // (Opening the world again may say so on its Timeline)
    let after = second.get("/api/v1/worlds/bonk").await["last_entry"].clone();

    let (status, again, replayed) = send(&second, key).await;
    assert_eq!((status, &again, replayed), (StatusCode::OK, &said, true));
    assert_eq!(
        second.get("/api/v1/worlds/bonk").await["last_entry"],
        after,
        "nothing more was done"
    );
    // Another key is a request of its own: Uugh is awake, so it is refused
    let (_, other, replayed) = send(&second, "another-key-after-the-restart").await;
    assert!(!replayed);
    assert_eq!(other["kind"], "rejected", "{other}");
}

/// A shuffle's random generator state is 64 bits, as a roll's is, so it is
/// text on the Timeline (see Numbers in docs/API.md).
#[tokio::test]
async fn a_shuffles_generator_state_is_text() {
    let server = server();
    let body =
        json!({ "id": "dash", "system": "kinetic_campus", "scenario": "campus_dash", "seed": "7" });
    let (status, made) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    server.remember(&made);
    let actions = server.get("/api/v1/worlds/dash/actions").await;
    let draw = actions["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["label"] == "Ready for the run")
        .unwrap_or_else(|| panic!("{actions}"))
        .clone();
    let drawn = server
        .post(
            "/api/v1/worlds/dash/actions",
            json!({ "action": draw["action"], "inputs": draw["inputs"] }),
        )
        .await;
    assert_eq!(drawn["kind"], "accepted", "{drawn}");
    let timeline = server.get("/api/v1/worlds/dash/timeline?limit=1000").await;
    let shuffles: Vec<&Value> = timeline["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["kind"] == "shuffled")
        .collect();
    assert!(!shuffles.is_empty(), "{timeline}");
    for shuffle in shuffles {
        assert!(shuffle["rng_before"].is_string(), "{shuffle}");
        assert!(shuffle["rng_after"].is_string(), "{shuffle}");
    }
}

/// A request is held to one form (see Requests in docs/API.md): a body is a
/// JSON object, never an array of its fields; a query's unknown field is
/// refused, not ignored; and what is wrong is said by the field.
#[tokio::test]
async fn a_request_is_held_to_one_form_and_says_which_field_is_wrong() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    let gm = server.token("bonk", true).unwrap();

    // Its fields in order, as serde alone would take them
    let (status, said) = server
        .send_with(
            Some(&gm),
            "POST",
            "/api/v1/worlds/bonk/edits",
            Some(json!(["set", "uugh", "SNEAK"])),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(
        said["error"]
            .as_str()
            .unwrap()
            .contains("a body is a JSON object"),
        "{said}"
    );

    // A misspelt query
    let (status, said) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/bonk/actions?wiht=x", None)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(said["error"].as_str().unwrap().contains("wiht"), "{said}");

    // What is wrong, by the field, in the API's words
    let (status, said) = server
        .send_with(
            Some(&gm),
            "POST",
            "/api/v1/worlds/bonk/actions",
            Some(json!({"action": 5})),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(
        said["error"].as_str().unwrap().contains("`action`"),
        "{said}"
    );
    // A number as a float, which no game value is
    let (status, said) = server
        .send_with(
            Some(&gm),
            "POST",
            "/api/v1/worlds/bonk/edits",
            Some(json!({"kind": "set", "entity": "uugh", "attribute": "SNEAK", "value": {"kind": "number", "value": 2.5}})),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    let error = said["error"].as_str().unwrap();
    assert!(error.contains("a number as text"), "{error}");
    assert!(!error.contains("untagged"), "{error}");
}

/// One keyed request, as it is sent, with its status, body and whether it
/// was answered again.
async fn keyed(
    server: &Server,
    uri: &str,
    token: Option<&str>,
    key: &str,
    seat: Option<&str>,
    body: &Value,
) -> (StatusCode, Value, bool) {
    let mut request = Request::builder()
        .method("POST")
        .uri(uri)
        .header("content-type", "application/json")
        .header("idempotency-key", key);
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    if let Some(seat) = seat {
        request = request.header("charming-character", seat);
    }
    let request = request.body(Body::from(body.to_string())).unwrap();
    let response = server.router.clone().oneshot(request).await.unwrap();
    let replayed = response.headers().contains_key("idempotent-replayed");
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, support::answer(&bytes), replayed)
}

/// An id the GM names which is no entity is answered in the API's words, as
/// a key is, and not in the engine's, whichever edit it is in (see How answers
/// look in docs/API.md).
#[tokio::test]
async fn a_gm_edit_of_an_entity_which_is_not_there_is_not_found() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    let gm = server.token("bonk", true).unwrap();
    let path = "/api/v1/worlds/bonk/edits";
    let before = server.get("/api/v1/worlds/bonk").await["last_entry"].clone();
    for edit in [
        json!({"kind": "set", "entity": 99999, "attribute": "SNEAK",
               "value": {"kind": "number", "value": "7"}, "reason": "Sneakier"}),
        json!({"kind": "remove", "entity": 99999}),
        json!({"kind": "set", "entity": "nobody", "attribute": "SNEAK",
               "value": {"kind": "number", "value": "7"}}),
    ] {
        let (status, said) = server
            .send_with(Some(&gm), "POST", path, Some(edit.clone()))
            .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{edit}: {said}");
        let words = said["error"].as_str().unwrap_or_default();
        assert!(words.starts_with("there is no entity"), "{words}");
    }
    assert_eq!(
        server.get("/api/v1/worlds/bonk").await["last_entry"],
        before,
        "nothing was done"
    );
}

/// A key sent again with another body, or for another seat, is refused, and
/// not told it was done, as the IETF's draft has it (see Requests sent
/// again in docs/API.md).
#[tokio::test]
async fn a_key_sent_again_with_another_request_is_refused() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    let gm = server.token("bonk", true).unwrap();
    let uri = "/api/v1/worlds/bonk/edits";
    let set = |value: &str| {
        json!({
            "kind": "set", "entity": "uugh", "attribute": "SNEAK",
            "value": {"kind": "number", "value": value}, "reason": "Sneakier",
        })
    };
    let key = "the-key-for-sneak-seven";
    let (status, first, _) = keyed(&server, uri, Some(&gm), key, None, &set("7")).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    let after = server.get("/api/v1/worlds/bonk").await["last_entry"].clone();

    let (status, said, replayed) = keyed(&server, uri, Some(&gm), key, None, &set("8")).await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    assert!(!replayed);
    assert!(
        said["error"].as_str().unwrap().contains("another request"),
        "{said}"
    );
    let (status, said, _) = keyed(&server, uri, Some(&gm), key, Some("uugh"), &set("7")).await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    assert_eq!(
        server.get("/api/v1/worlds/bonk").await["last_entry"],
        after,
        "nothing more was done"
    );
    // The same request again is still answered as it was
    let (status, again, replayed) = keyed(&server, uri, Some(&gm), key, None, &set("7")).await;
    assert_eq!((status, &again, replayed), (StatusCode::OK, &first, true));
}

/// A keyed request with no token, or one whose token lets nobody in, is not
/// kept, so nobody can push others' answers out of what is kept.
#[tokio::test]
async fn a_key_is_kept_only_for_someone_let_in() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    let body = json!({ "action": "wake_up" });
    let uri = "/api/v1/worlds/bonk/actions";
    for token in [None, Some("not a token of anything")] {
        for _ in 0..2 {
            let (status, said, replayed) =
                keyed(&server, uri, token, "a-key-of-nobodys-own", None, &body).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{said}");
            assert!(!replayed, "{token:?} was kept");
        }
    }
    // On a server nothing guards, a request with no token is done, and not kept
    let content =
        json!({ "id": "free", "system": "uugh", "scenario": "morning_bonk", "seed": "0" });
    let (status, said, _) = keyed(
        &server,
        "/api/v1/worlds",
        None,
        "a-key-for-a-new-world",
        None,
        &content,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{said}");
    let (status, _, replayed) = keyed(
        &server,
        "/api/v1/worlds",
        None,
        "a-key-for-a-new-world",
        None,
        &content,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::CONFLICT,
        "made again, not answered again"
    );
    assert!(!replayed);
}

/// A body is refused before it is read when its token lets nobody in, so
/// any `Bearer x` cannot have the server take in 2 MB, or 16 to a world's
/// pictures. A body which never ends shows it is not read.
#[tokio::test]
async fn a_body_is_not_read_for_a_token_which_lets_nobody_in() {
    let server = server_with_token(content(), tempfile::tempdir().unwrap(), Some(SERVER_TOKEN));
    let made = server
        .send_with(
            Some(SERVER_TOKEN),
            "POST",
            "/api/v1/worlds",
            Some(
                json!({ "id": "bonk", "system": "uugh", "scenario": "morning_bonk", "seed": "0" }),
            ),
        )
        .await;
    assert_eq!(made.0, StatusCode::CREATED, "{}", made.1);
    let player = made.1["tokens"]["player"].as_str().unwrap().to_string();
    let never_ends = || {
        Body::from_stream(futures_util::stream::pending::<
            Result<axum::body::Bytes, std::io::Error>,
        >())
    };
    for (uri, token) in [
        ("/api/v1/worlds/bonk/assets", "Bearer x"),
        ("/api/v1/worlds/bonk/actions", "Bearer x"),
        ("/api/v1/content/check", "Bearer x"),
        // A player's token lets them in, but not to a GM's pictures
        ("/api/v1/worlds/bonk/assets", &format!("Bearer {player}")),
    ] {
        let request = Request::builder()
            .method("POST")
            .uri(uri)
            .header("authorization", token)
            .header("content-length", "16000000")
            .body(never_ends())
            .unwrap();
        let answered = tokio::time::timeout(
            Duration::from_secs(5),
            server.router.clone().oneshot(request),
        )
        .await;
        let response = answered
            .unwrap_or_else(|_| panic!("{uri} with {token} read the body"))
            .unwrap();
        assert!(
            matches!(
                response.status(),
                StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
            ),
            "{uri}: {}",
            response.status()
        );
    }
}

/// Every answer is to be read as the type it says, and over TLS, to a host
/// with a name, the browser is told to keep to TLS (see The API server in
/// docs/server/api-server.md).
#[tokio::test]
async fn answers_are_not_sniffed_and_tls_is_kept_to() {
    let headers_of = |router: Router, host: &'static str| async move {
        let request = Request::builder()
            .uri("/api/v1/version")
            .header("host", host)
            .body(Body::empty())
            .unwrap();
        router.oneshot(request).await.unwrap().headers().clone()
    };
    let plain = server();
    for uri in ["/api/v1/version", "/api/v1/nothing-here"] {
        let response = plain
            .router
            .clone()
            .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.headers()["x-content-type-options"], "nosniff");
        assert!(!response.headers().contains_key("strict-transport-security"));
    }

    let dir = tempfile::tempdir().unwrap();
    let worlds = Worlds::new(Config {
        content: content(),
        worlds: dir.path().join("worlds"),
        idle: None,
        clock: Arc::new(|| Box::new(FixedClock(0))),
        server_token: None,
        oidc: None,
        // Only said, as the router never reads them
        tls: Some(charming_rpg_server::Tls {
            cert: dir.path().join("cert.pem"),
            key: dir.path().join("key.pem"),
        }),
        discord: charming_rpg_server::DiscordPosting::Off,
        files: charming_rpg_server::FilesConfig::default(),
        limits: Default::default(),
    })
    .unwrap();
    let tls = router(Arc::new(worlds));
    let named = headers_of(tls.clone(), "charming.example.org").await;
    assert_eq!(named["strict-transport-security"], "max-age=31536000");
    for host in [
        "localhost:7878",
        "127.0.0.1:7878",
        "[::1]:7878",
        "dev.localhost",
    ] {
        let headers = headers_of(tls.clone(), host).await;
        assert!(!headers.contains_key("strict-transport-security"), "{host}");
        assert_eq!(headers["x-content-type-options"], "nosniff");
    }
}

/// What failed on the server is written to its log, and the answer says so
/// in plain words, with no path or error of the server's own.
#[tokio::test]
async fn a_failure_on_the_server_is_said_plainly() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    let tokens = server.dir.path().join("worlds/bonk.tokens.json");
    std::fs::remove_file(&tokens).unwrap();
    std::fs::create_dir(&tokens).unwrap();
    let (status, said) = server.send("GET", "/api/v1/worlds/bonk", None).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{said}");
    let error = said["error"].as_str().unwrap();
    assert!(
        error.starts_with("the server could not read or write what it keeps; the server's log says more, as failure "),
        "{error}"
    );
    assert!(!error.contains("os error"), "{error}");
    assert!(
        !error.contains(server.dir.path().to_str().unwrap()),
        "{error}"
    );
}

/// No two paths differ by an s (see Paths in docs/API.md): the old one of
/// each pair is gone, and a client which sends it is told so, not given
/// the other.
#[tokio::test]
async fn paths_come_one_of_each() {
    let server = server();
    server.create("bonk", "morning_bonk", 1).await;
    let gm = server.token("bonk", true);
    for (method, path) in [
        ("POST", "/api/v1/worlds/bonk/command"),
        ("POST", "/api/v1/worlds/bonk/edit"),
        ("GET", "/api/v1/worlds/bonk/encounter"),
        ("POST", "/api/v1/worlds/bonk/scenario"),
        ("POST", "/api/v1/worlds/bonk/scenario/check"),
        ("POST", "/api/v1/worlds/bonk/scenario/event"),
        ("GET", "/api/v1/content/block?system=uugh&id=procedure:bonk"),
    ] {
        let body = (method == "POST").then(|| json!({}));
        let (status, _) = server.send_with(gm.as_deref(), method, path, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {path}");
    }
    // `/edits` is the GM's edits, made by `POST`; the players' requests
    // are `/edit-requests`
    let (status, _) = server
        .send_with(gm.as_deref(), "GET", "/api/v1/worlds/bonk/edits", None)
        .await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
}
