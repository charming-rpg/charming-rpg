//! Limits for those signed in.

use super::*;

// Limits for those signed in (see Limits for those signed in in docs/server/api-server.md)

/// A stack with the limits `limits` says.
async fn stack_limited(limits: charming_rpg_server::Limits) -> Stack {
    stack_limited_naming(limits, &[]).await
}

/// The same, with the server's GMs named.
async fn stack_limited_naming(limits: charming_rpg_server::Limits, gms: &[&str]) -> Stack {
    let (issuer, script) = start_provider().await;
    let dir = tempfile::tempdir().unwrap();
    let now_ms = Arc::new(AtomicU64::new(NOW_SECONDS * 1000));
    let mut config = config(&issuer, &dir, &now_ms);
    config.limits = limits;
    let users: Arc<dyn UserStore> = Arc::new(MemoryUsers::new());
    if let Some(oidc) = &mut config.oidc {
        oidc.users = Arc::clone(&users);
        oidc.gms = gms.iter().map(|entry| entry.to_string()).collect();
    }
    let worlds = Arc::new(
        tokio::task::spawn_blocking(move || Worlds::new(config))
            .await
            .unwrap()
            .unwrap(),
    );
    Stack {
        router: router(Arc::clone(&worlds)),
        worlds,
        issuer,
        script,
        now_ms,
        dir,
        users,
    }
}

impl Stack {
    async fn make_world(&self, session: &str, id: &str) -> (StatusCode, Value) {
        self.send(
            "POST",
            "/api/v1/worlds",
            Some(session),
            Some(json!({"id": id, "system": "uugh", "scenario": "morning_bonk", "seed": 0})),
        )
        .await
    }

    async fn make_character(&self, session: &str, name: &str) -> (StatusCode, Value) {
        self.send(
            "POST",
            "/api/v1/characters",
            Some(session),
            Some(json!({"system": "uugh", "name": name})),
        )
        .await
    }
}

/// A user who has made as many worlds as the server allows is told so, and
/// told what to do; another user, and an operator, are not held to it, and
/// removing one makes room.
#[tokio::test]
async fn worlds_each_user_makes_are_limited() {
    let stack = stack_limited(charming_rpg_server::Limits {
        worlds_each: 2,
        ..limits()
    })
    .await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    for id in ["one", "two"] {
        assert_eq!(stack.make_world(&ann, id).await.0, StatusCode::CREATED);
    }
    let (status, said) = stack.make_world(&ann, "three").await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    let error = said["error"].as_str().unwrap();
    assert!(
        error.contains("You have made 2 worlds, the most this server allows; remove one"),
        "{error}"
    );
    // It made nothing
    let (_, listed) = stack.send("GET", "/api/v1/worlds", Some(&ann), None).await;
    assert_eq!(listed["worlds"], json!(["one", "two"]));

    let bob = stack.sign_in("bob", "bob@example.org").await;
    assert_eq!(stack.make_world(&bob, "bobs").await.0, StatusCode::CREATED);
    let admin = stack.sign_in("admin", "admin@example.org").await;
    for id in ["a", "b", "c"] {
        assert_eq!(stack.make_world(&admin, id).await.0, StatusCode::CREATED);
    }

    // Removed, there is room for another
    let (status, _) = stack
        .send(
            "DELETE",
            "/api/v1/worlds/one",
            Some("the server token, long enough to keep"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(stack.make_world(&ann, "three").await.0, StatusCode::CREATED);
}

/// The library holds as many characters as the server allows, for a user
/// who is not an operator.
#[tokio::test]
async fn characters_in_a_library_are_limited() {
    let stack = stack_limited(charming_rpg_server::Limits {
        characters_each: 2,
        ..limits()
    })
    .await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    for name in ["Ann", "Anne"] {
        assert_eq!(
            stack.make_character(&ann, name).await.0,
            StatusCode::CREATED
        );
    }
    let (status, said) = stack.make_character(&ann, "Annie").await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    assert!(
        said["error"]
            .as_str()
            .unwrap()
            .contains("Your library has 2 characters, the most this server allows; remove one"),
        "{said}"
    );
    let bob = stack.sign_in("bob", "bob@example.org").await;
    assert_eq!(
        stack.make_character(&bob, "Bob").await.0,
        StatusCode::CREATED
    );
    let admin = stack.sign_in("admin", "admin@example.org").await;
    for name in ["A", "B", "C"] {
        assert_eq!(
            stack.make_character(&admin, name).await.0,
            StatusCode::CREATED
        );
    }
}

/// Worlds and characters made faster than the limit are refused, whatever
/// room there is, and operators are not held to it.
#[tokio::test]
async fn making_things_too_fast_is_refused() {
    let stack = stack_limited(charming_rpg_server::Limits {
        makes_a_minute: 3,
        ..limits()
    })
    .await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    assert_eq!(stack.make_world(&ann, "one").await.0, StatusCode::CREATED);
    assert_eq!(stack.make_character(&ann, "A").await.0, StatusCode::CREATED);
    assert_eq!(stack.make_character(&ann, "B").await.0, StatusCode::CREATED);
    let (status, said) = stack.make_character(&ann, "C").await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{said}");
    assert!(
        said["error"].as_str().unwrap().contains("3 a minute"),
        "{said}"
    );
    assert_eq!(
        stack.make_world(&ann, "two").await.0,
        StatusCode::TOO_MANY_REQUESTS
    );
    let bob = stack.sign_in("bob", "bob@example.org").await;
    assert_eq!(stack.make_character(&bob, "A").await.0, StatusCode::CREATED);
    let admin = stack.sign_in("admin", "admin@example.org").await;
    for name in ["A", "B", "C", "D"] {
        assert_eq!(
            stack.make_character(&admin, name).await.0,
            StatusCode::CREATED
        );
    }
}

/// Streams a user has open are counted, and one which ends gives its place
/// back.
#[tokio::test]
async fn event_streams_each_user_has_are_limited() {
    let stack = stack_limited(charming_rpg_server::Limits {
        streams_each: 2,
        ..limits()
    })
    .await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    assert_eq!(stack.make_world(&ann, "one").await.0, StatusCode::CREATED);
    let open = |session: String| {
        let router = stack.router.clone();
        async move {
            let request = Request::builder()
                .uri("/api/v1/worlds/one/events")
                .header(header::HOST, HOST)
                .header(header::AUTHORIZATION, format!("Bearer {session}"))
                .body(Body::empty())
                .unwrap();
            router.oneshot(request).await.unwrap()
        }
    };
    let first = open(ann.clone()).await;
    let second = open(ann.clone()).await;
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(second.status(), StatusCode::OK);
    let third = open(ann.clone()).await;
    assert_eq!(third.status(), StatusCode::TOO_MANY_REQUESTS);
    let said = support::answer(&third.into_body().collect().await.unwrap().to_bytes());
    assert!(
        said["error"]
            .as_str()
            .unwrap()
            .contains("You have 2 event streams open, the most this server allows"),
        "{said}"
    );
    // Closing one gives its place back
    drop(first);
    assert_eq!(open(ann.clone()).await.status(), StatusCode::OK);
    drop(second);
}

/// The user's own stream counts among their streams, with a world's.
#[tokio::test]
async fn the_users_own_stream_is_limited_with_their_worlds() {
    let stack = stack_limited(charming_rpg_server::Limits {
        streams_each: 2,
        ..limits()
    })
    .await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    assert_eq!(stack.make_world(&ann, "one").await.0, StatusCode::CREATED);
    let open = |path: &'static str| {
        let router = stack.router.clone();
        let ann = ann.clone();
        async move {
            let request = Request::builder()
                .uri(path)
                .header(header::HOST, HOST)
                .header(header::AUTHORIZATION, format!("Bearer {ann}"))
                .body(Body::empty())
                .unwrap();
            router.oneshot(request).await.unwrap()
        }
    };
    let first = open("/api/v1/me/events").await;
    let second = open("/api/v1/worlds/one/events").await;
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(second.status(), StatusCode::OK);
    let third = open("/api/v1/me/events").await;
    assert_eq!(third.status(), StatusCode::TOO_MANY_REQUESTS);
    // Only the signed in have one
    let request = Request::builder()
        .uri("/api/v1/me/events")
        .header(header::HOST, HOST)
        .body(Body::empty())
        .unwrap();
    let response = stack.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    // Closing one gives its place back
    drop(first);
    assert_eq!(open("/api/v1/me/events").await.status(), StatusCode::OK);
    drop(second);
}

/// A session starting or ending is told to each other member of the world,
/// on the stream of their own, and the first screen says which worlds are in
/// session; nobody is told of their own start, nor who is not a member.
#[tokio::test]
async fn a_session_starting_or_ending_is_told_to_each_members_own_stream() {
    let stack = stack().await;
    let (gina, bob, cy) = stack.manual_table().await;
    let dee = stack.sign_in("dee", "dee@example.org").await;
    let mut bobs = stack.my_stream(&bob).await;
    let mut cys = stack.my_stream(&cy).await;
    let mut ginas = stack.my_stream(&gina).await;
    let mut dees = stack.my_stream(&dee).await;

    let uri = "/api/v1/worlds/table/session";
    let (status, started) = stack
        .send("POST", uri, Some(&gina), Some(json!({"kind": "start"})))
        .await;
    assert_eq!(status, StatusCode::OK, "{started}");
    for body in [&mut bobs, &mut cys] {
        let told = next_text(body).await;
        assert!(told.starts_with("event: notice\n"), "{told}");
        assert!(told.contains(r#""kind":"session_started""#), "{told}");
        assert!(told.contains(r#""world":"table""#), "{told}");
        assert!(told.contains(r#""session":1"#), "{told}");
        assert!(
            told.contains("Session 1 of Two Bonk with a GM has started."),
            "{told}"
        );
    }
    // Said to the GM who pressed it, or to who is no member, it would be noise
    for body in [&mut ginas, &mut dees] {
        let read = tokio::time::timeout(std::time::Duration::from_millis(300), body.frame());
        assert!(read.await.is_err(), "told when it should not be");
    }

    // The first screen of whoever opens Charming later says it
    let (_, me) = stack.send("GET", "/api/v1/me", Some(&bob), None).await;
    assert_eq!(
        me["worlds"][0]["session"],
        json!({"number": 1, "open": true}),
        "{me}"
    );

    let (status, ended) = stack
        .send(
            "POST",
            uri,
            Some(&gina),
            Some(json!({"kind": "end", "played": []})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{ended}");
    let told = next_text(&mut bobs).await;
    assert!(told.contains(r#""kind":"session_ended""#), "{told}");
    assert!(
        told.contains("Session 1 of Two Bonk with a GM has ended."),
        "{told}"
    );
    let (_, me) = stack.send("GET", "/api/v1/me", Some(&bob), None).await;
    assert_eq!(
        me["worlds"][0]["session"],
        json!({"number": 1, "open": false}),
        "{me}"
    );

    // The Event Log, which the players' Discord channel is posted from,
    // says so too
    let (_, log) = stack
        .send("GET", "/api/v1/worlds/table/log", Some(&bob), None)
        .await;
    let log = log.to_string();
    assert!(
        log.contains("Session 1 of Two Bonk with a GM has started."),
        "{log}"
    );
    assert!(
        log.contains("Session 1 of Two Bonk with a GM has ended."),
        "{log}"
    );
}

/// A long list is read in pages, `next` says where the next starts, and a
/// request with no limit reads as it did before.
#[tokio::test]
async fn the_library_and_the_entities_are_read_in_pages() {
    let stack = stack_limited(limits()).await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    for name in ["Cy", "Ann", "Bea"] {
        assert_eq!(
            stack.make_character(&ann, name).await.0,
            StatusCode::CREATED
        );
    }
    let names = |said: &Value| -> Vec<String> {
        said["systems"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| s["characters"].as_array().unwrap())
            .map(|c| c["name"].as_str().unwrap().to_string())
            .collect()
    };
    let (status, whole) = stack
        .send("GET", "/api/v1/characters", Some(&ann), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{whole}");
    assert_eq!(names(&whole), ["Ann", "Bea", "Cy"]);
    assert!(whole.get("next").is_none(), "{whole}");
    let mut read = Vec::new();
    let mut at = "/api/v1/characters?limit=2".to_string();
    let mut pages = 0;
    loop {
        let (status, page) = stack.send("GET", &at, Some(&ann), None).await;
        assert_eq!(status, StatusCode::OK, "{page}");
        read.extend(names(&page));
        pages += 1;
        match page["next"].as_str() {
            Some(next) => {
                let next = next.replace('\n', "%0A");
                at = format!("/api/v1/characters?limit=2&after={next}");
            }
            None => break,
        }
    }
    assert_eq!(
        (pages, read),
        (2, vec!["Ann".into(), "Bea".into(), "Cy".into()])
    );
    // The next page starts after a character which has gone
    let (_, first) = stack
        .send("GET", "/api/v1/characters?limit=1", Some(&ann), None)
        .await;
    let id = first["systems"][0]["characters"][0]["id"].as_str().unwrap();
    let (status, _) = stack
        .send(
            "DELETE",
            &format!("/api/v1/characters/{id}"),
            Some(&ann),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let next = first["next"].as_str().unwrap().replace('\n', "%0A");
    let (_, rest) = stack
        .send(
            "GET",
            &format!("/api/v1/characters?after={next}"),
            Some(&ann),
            None,
        )
        .await;
    assert_eq!(names(&rest), ["Bea", "Cy"]);
    for bad in ["limit=0", "limit=1001", "after=nonsense"] {
        let (status, said) = stack
            .send(
                "GET",
                &format!("/api/v1/characters?{bad}"),
                Some(&ann),
                None,
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}: {said}");
    }

    // The entities, for a world's GM
    let tokens = stack.create(&ann, "one").await;
    let gm = text(&tokens, "gm");
    let entities = |query: &'static str| {
        let (stack, gm) = (&stack, gm.clone());
        async move {
            let (status, said) = stack
                .send(
                    "GET",
                    &format!("/api/v1/worlds/one/entities{query}"),
                    Some(&gm),
                    None,
                )
                .await;
            assert_eq!(status, StatusCode::OK, "{said}");
            said
        }
    };
    let whole = entities("").await;
    let ids = |said: &Value| -> Vec<u64> {
        said["entities"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["id"].as_u64().unwrap())
            .collect()
    };
    let every = ids(&whole);
    assert!(every.len() > 2, "{whole}");
    assert!(whole.get("next").is_none());
    let mut read = Vec::new();
    let mut after = 0;
    loop {
        let page = entities_after(&stack, &gm, after).await;
        assert!(page["entities"].as_array().unwrap().len() <= 2);
        // What is not about the list is on every page
        assert_eq!(page["types"], whole["types"]);
        read.extend(ids(&page));
        match page["next"].as_u64() {
            Some(next) => after = next,
            None => break,
        }
    }
    assert_eq!(read, every);
}

/// Until they are in a world, someone who is no operator or GM keeps three
/// characters and drafts together, and no pictures or sounds; a GM's
/// invitation lifts it for good, even if they leave, and operators and GMs
/// never meet it.
#[tokio::test]
async fn those_in_no_world_keep_three_characters_and_no_files() {
    let stack = stack_limited_naming(
        charming_rpg_server::Limits {
            characters_before_a_world: 3,
            ..limits()
        },
        &["gm@example.org"],
    )
    .await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let said_lock = |said: &Value, what: &str| {
        let error = said["error"].as_str().unwrap().to_string();
        assert!(
            error.contains(what)
                && error.contains("until you join a world: ask your GM for an invitation"),
            "{error}"
        );
    };
    // A draft counts with the characters, and finishing one is not another
    for name in ["A", "B"] {
        assert_eq!(
            stack.make_character(&ann, name).await.0,
            StatusCode::CREATED
        );
    }
    let draft = stack.draft(&ann, "dicey").await;
    let (status, said) = stack.make_character(&ann, "C").await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    said_lock(&said, "You can keep 3 characters");
    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/drafts",
            Some(&ann),
            Some(json!({ "system": "dicey" })),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    said_lock(&said, "You can keep 3 characters");
    let (status, _, bytes) = stack
        .send_bytes("POST", "/api/v1/assets", &ann, vec![1, 2, 3])
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    said_lock(
        &support::answer(&bytes),
        "You can keep no pictures or sounds",
    );
    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/assets/links",
            Some(&ann),
            Some(json!({ "link": "https://example.org/a.png" })),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    said_lock(&said, "You can keep no pictures or sounds");
    // Finishing the draft is not another character, though the library is
    // full: it was counted already
    stack.finish_dicey(&ann, &draft).await;
    assert_eq!(
        stack.make_character(&ann, "C").await.0,
        StatusCode::CONFLICT
    );

    // Operators and GMs are not held to it
    let admin = stack.sign_in("admin", "admin@example.org").await;
    let gm = stack.sign_in("gm", "gm@example.org").await;
    for session in [&admin, &gm] {
        for name in ["A", "B", "C", "D"] {
            assert_eq!(
                stack.make_character(session, name).await.0,
                StatusCode::CREATED
            );
        }
    }

    // A place in a world lifts it, and it stays lifted after leaving
    let tokens = stack.create(&gm, "table").await;
    assert_eq!(
        stack.invited(&ann, "table", &tokens, "player").await.0,
        StatusCode::OK
    );
    assert_eq!(stack.make_character(&ann, "C").await.0, StatusCode::CREATED);
    let (_, _, bytes) = stack
        .send_bytes("POST", "/api/v1/assets", &ann, vec![1, 2, 3])
        .await;
    assert!(
        !String::from_utf8_lossy(&bytes).contains("until you join"),
        "{}",
        String::from_utf8_lossy(&bytes)
    );
    let (status, _) = stack
        .send(
            "DELETE",
            "/api/v1/worlds/table",
            Some("the server token, long enough to keep"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(stack.make_character(&ann, "D").await.0, StatusCode::CREATED);
}

/// The lock is off at 0.
#[tokio::test]
async fn the_lock_before_a_world_is_off_at_nought() {
    let stack = stack_limited_naming(limits(), &["gm@example.org"]).await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    for name in ["A", "B", "C", "D"] {
        assert_eq!(
            stack.make_character(&ann, name).await.0,
            StatusCode::CREATED
        );
    }
}
