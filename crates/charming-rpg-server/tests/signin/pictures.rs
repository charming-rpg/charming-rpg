//! Pictures in a user's library, and those linked by an address.

use super::*;

/// A stack whose links may name the tests' own sites, with a player signed
/// in, who is no GM.
async fn linking() -> (Stack, String, Arc<MemoryUsers>) {
    let users = Arc::new(MemoryUsers::new());
    let (issuer, script) = start_provider().await;
    let dir = tempfile::tempdir().unwrap();
    let now_ms = Arc::new(AtomicU64::new(NOW_SECONDS * 1000));
    let mut config = config(&issuer, &dir, &now_ms);
    if let Some(oidc) = &mut config.oidc {
        oidc.users = Arc::clone(&users) as Arc<dyn UserStore>;
        oidc.gms = ["gm@example.org".to_string()].into();
    }
    config.files.links = charming_rpg_server::Links::StandIn;
    let worlds = Arc::new(Worlds::new(config).unwrap());
    let stack = Stack {
        router: router(Arc::clone(&worlds)),
        worlds,
        issuer,
        script,
        now_ms,
        dir,
        users: Arc::clone(&users) as _,
    };
    let player = stack.sign_in("pip", "pip@example.org").await;
    (stack, player, users)
}

#[tokio::test]
async fn a_player_keeps_pictures_in_a_library_of_their_own() {
    let (stack, pip, _) = linking().await;
    let other = stack.sign_in("other", "other@example.org").await;
    let (status, added) = stack
        .add_to_library(&pip, a_png(200), "Pip%20by%20the%20fire")
        .await;
    assert_eq!(status, StatusCode::CREATED, "{added}");
    assert_eq!(added["label"], "Pip by the fire");
    assert_eq!(added["kind"], "picture");
    assert_eq!(
        (added["width"].clone(), added["height"].clone()),
        (json!(6), json!(3))
    );
    let id = added["id"].as_str().unwrap().to_string();

    // Its file, by its address, needs no sign-in
    let url = format!("/{}", added["url"].as_str().unwrap());
    let response = stack
        .router
        .clone()
        .oneshot(Request::builder().uri(&url).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CONTENT_TYPE], "image/png");

    let (_, listed) = stack.send("GET", "/api/v1/assets", Some(&pip), None).await;
    assert_eq!(listed["assets"].as_array().unwrap().len(), 1);
    assert_eq!(listed["held"]["count"], 1);
    assert_eq!(listed["held"]["most"], 200, "a player's library");

    // Named and credited, in plain words
    let at = format!("/api/v1/assets/{id}");
    let change = json!({"label": "Pip", "description": "Pip, in a green hood", "credit": "Drawn by Pip's player", "licence": "CC BY 4.0"});
    let (status, changed) = stack.send("PATCH", &at, Some(&pip), Some(change)).await;
    assert_eq!(status, StatusCode::OK, "{changed}");
    assert_eq!(changed["description"], "Pip, in a green hood");
    let (status, refused) = stack
        .send(
            "PATCH",
            &at,
            Some(&pip),
            Some(json!({"label": "<b>Pip</b>"})),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        refused["error"].as_str().unwrap().contains("plain text"),
        "{refused}"
    );

    // Another user sees none of it, and cannot change or remove it
    let (_, theirs) = stack
        .send("GET", "/api/v1/assets", Some(&other), None)
        .await;
    assert_eq!(theirs["assets"], json!([]));
    let (status, _) = stack.send("DELETE", &at, Some(&other), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = stack
        .send("PATCH", &at, Some(&other), Some(json!({"label": "Mine"})))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // What is not a picture or a sound is refused, and keeps nothing
    let (status, refused) = stack.add_to_library(&pip, b"<svg/>".to_vec(), "x").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        refused["error"]
            .as_str()
            .unwrap()
            .contains("not a picture or a sound"),
        "{refused}"
    );

    let (status, _) = stack.send("DELETE", &at, Some(&pip), None).await;
    assert_eq!(status, StatusCode::OK);
    let (_, listed) = stack.send("GET", "/api/v1/assets", Some(&pip), None).await;
    assert_eq!(listed["assets"], json!([]));

    // No sign-in, no library
    let (status, _) = stack.send("GET", "/api/v1/assets", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_full_library_is_said_so() {
    let (stack, pip, users) = linking().await;
    let (_, me) = stack.send("GET", "/api/v1/me", Some(&pip), None).await;
    let owner = me["user"]["id"].as_str().unwrap();
    for n in 0..200 {
        users
            .add_library_asset(
                owner,
                &charming_rpg_storage::LibraryAsset {
                    id: format!("a{n}"),
                    hash: "0".repeat(64),
                    kind: "picture".into(),
                    media: "image/png".into(),
                    width: Some(1),
                    height: Some(1),
                    length_ms: None,
                    size: 10,
                    label: "A picture".into(),
                    description: String::new(),
                    licence: String::new(),
                    credit: String::new(),
                    link: None,
                    fetched: None,
                    problem: None,
                    created: n,
                },
            )
            .unwrap();
    }
    let (status, refused) = stack.add_to_library(&pip, a_png(1), "One%20more").await;
    assert_eq!(status, StatusCode::CONFLICT, "{refused}");
    assert!(
        refused["error"]
            .as_str()
            .unwrap()
            .contains("as many as it can"),
        "{refused}"
    );
}

/// A site of pictures for links, whose picture can change and which can
/// go away.
async fn picture_site() -> (String, Arc<Mutex<Option<Vec<u8>>>>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let picture = Arc::new(Mutex::new(Some(a_png(10))));
    let shown = Arc::clone(&picture);
    let app = Router::new()
        .route(
            "/art/fen%20map.png",
            get(move || {
                let shown = Arc::clone(&shown);
                async move {
                    match shown.lock().unwrap().clone() {
                        Some(bytes) => (StatusCode::OK, bytes).into_response(),
                        None => StatusCode::NOT_FOUND.into_response(),
                    }
                }
            }),
        )
        .route(
            "/moved",
            get(|| async {
                (
                    StatusCode::FOUND,
                    [(header::LOCATION, "/art/fen%20map.png")],
                )
            }),
        );
    tokio::spawn(async move { axum::serve(listener, app).await });
    (address, picture)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_picture_is_linked_kept_and_fetched_again() {
    let (stack, pip, _) = linking().await;
    let (site, picture) = picture_site().await;
    let link = format!("{site}/moved?key=secret");
    let (status, added) = stack
        .send(
            "POST",
            "/api/v1/assets/links",
            Some(&pip),
            Some(json!({"link": link})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{added}");
    assert_eq!(added["label"], "moved", "named for its address");
    assert_eq!(added["link"], format!("{site}/moved"), "no key shown");
    let first = added["hash"].clone();
    let id = added["id"].as_str().unwrap().to_string();

    // The site changes the picture, and then goes away
    *picture.lock().unwrap() = Some(a_png(250));
    let again = format!("/api/v1/assets/{id}/fetch");
    let (status, fetched) = stack.send("POST", &again, Some(&pip), None).await;
    assert_eq!(status, StatusCode::OK, "{fetched}");
    assert_ne!(fetched["hash"], first);
    assert_eq!(fetched["problem"], Value::Null);
    *picture.lock().unwrap() = None;
    let (_, failed) = stack.send("POST", &again, Some(&pip), None).await;
    assert_eq!(failed["hash"], fetched["hash"], "what was fetched is kept");
    assert_eq!(failed["problem"], "the site answered 404, not the file");

    // Not an address, and not one to fetch
    for (bad, says) in [
        ("not an address", "is not an address"),
        ("file:///etc/passwd", "only https: and http:"),
    ] {
        let (status, refused) = stack
            .send(
                "POST",
                "/api/v1/assets/links",
                Some(&pip),
                Some(json!({"link": bad})),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{refused}");
        assert!(
            refused["error"].as_str().unwrap().contains(says),
            "{refused}"
        );
    }
}

#[tokio::test]
async fn a_link_to_the_servers_own_network_is_refused() {
    // The server as it is run: links anywhere but its own network
    let stack = stack().await;
    let pip = stack.sign_in("pip", "pip@example.org").await;
    let (site, _) = picture_site().await;
    for link in [
        format!("{site}/art/fen%20map.png"),
        "http://169.254.169.254/latest/meta-data/".to_string(),
    ] {
        let (status, refused) = stack
            .send(
                "POST",
                "/api/v1/assets/links",
                Some(&pip),
                Some(json!({"link": link})),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{refused}");
        assert!(
            refused["error"]
                .as_str()
                .unwrap()
                .contains("the server's own network"),
            "{refused}"
        );
    }
}

#[tokio::test]
async fn a_player_sends_the_gm_a_picture_from_their_library() {
    let stack = stack().await;
    let (gina, bob, cy) = stack.manual_table().await;
    assert_eq!(stack.claim(&bob, "table", "uugh").await, StatusCode::OK);
    assert_eq!(stack.claim(&cy, "table", "ugga").await, StatusCode::OK);
    let (_, sketch) = stack.add_to_library(&bob, a_png(90), "My%20sketch").await;
    let from = json!({"from": sketch["id"]});
    let (status, sent) = stack
        .send(
            "POST",
            "/api/v1/worlds/table/assets/from",
            Some(&bob),
            Some(from),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{sent}");
    assert_eq!(sent["label"], "My sketch");
    let id = sent["id"].clone();

    // The GM and Bob have it; Cy does not, until it is shown to him
    let listed = |session: String| {
        let stack = &stack;
        async move {
            let (_, said) = stack
                .send("GET", "/api/v1/worlds/table/assets", Some(&session), None)
                .await;
            said["assets"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a["id"].clone())
                .collect::<Vec<_>>()
        }
    };
    assert_eq!(listed(gina.clone()).await, std::slice::from_ref(&id));
    assert_eq!(listed(bob.clone()).await, std::slice::from_ref(&id));
    assert!(listed(cy.clone()).await.is_empty());

    // Bob makes it his portrait; then Cy sees it, as he sees Uugh
    let (status, set) = stack
        .send(
            "POST",
            "/api/v1/worlds/table/portrait",
            Some(&bob),
            Some(json!({"asset": id})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{set}");
    assert_eq!(listed(cy).await, [id]);

    // Removed from his library, the world keeps its copy
    let at = format!("/api/v1/assets/{}", sketch["id"].as_str().unwrap());
    stack.send("DELETE", &at, Some(&bob), None).await;
    assert_eq!(listed(gina).await.len(), 1);

    // What is not in your library is not brought
    let (status, _) = stack
        .send(
            "POST",
            "/api/v1/worlds/table/assets/from",
            Some(&bob),
            Some(json!({"from": "nothing"})),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
