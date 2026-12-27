//! Signing in and out: the provider, the lists of who may, sessions and their refreshes, and TLS.

use super::*;

#[tokio::test]
async fn a_server_without_sign_in_says_so_and_stays_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let now_ms = Arc::new(AtomicU64::new(0));
    let mut config = config("http://127.0.0.1:1", &dir, &now_ms);
    config.oidc = None;
    config.server_token = None;
    let worlds = Arc::new(Worlds::new(config).unwrap());
    let stack = Stack {
        router: router(Arc::clone(&worlds)),
        worlds,
        issuer: String::new(),
        script: start_provider().await.1,
        now_ms,
        dir,
        users: Arc::new(MemoryUsers::new()),
    };
    let (status, info) = stack.send("GET", "/api/v1/auth", None, None).await;
    assert_eq!((status, info), (StatusCode::OK, json!({"sign_in": false})));
    let (status, said) = stack.exchange().await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(said["error"].as_str().unwrap().contains("no sign-in"));
    let (status, _) = stack.send("GET", "/api/v1/me", None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = stack.send("GET", "/api/v1/content", None, None).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn login_sends_the_browser_to_the_provider_with_a_pkce_challenge() {
    let stack = stack().await;
    let query = form_query(&[
        ("redirect_uri", CALLBACK),
        ("state", "the state"),
        ("code_challenge", CHALLENGE),
    ]);
    let response = stack
        .router
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/auth/login?{query}"))
                .header(header::HOST, HOST)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    let location = response.headers()[header::LOCATION].to_str().unwrap();
    let start = format!("{}/auth?client_id=charming&", stack.issuer);
    assert!(location.starts_with(&start), "{location}");
    for part in [
        "response_type=code",
        "scope=openid+email+profile+offline_access",
        "state=the+state",
        "code_challenge_method=S256",
        "redirect_uri=https%3A%2F%2Fcharming.test%2Fauth%2Fcallback",
    ] {
        assert!(location.contains(part), "{part} in {location}");
    }
    assert!(location.contains(&format!("code_challenge={CHALLENGE}")));
}

#[tokio::test]
async fn login_needs_a_challenge_in_form() {
    let stack = stack().await;
    for query in [
        form_query(&[("redirect_uri", CALLBACK), ("state", "s")]),
        form_query(&[
            ("redirect_uri", CALLBACK),
            ("state", "s"),
            ("code_challenge", "short"),
        ]),
        form_query(&[
            ("redirect_uri", CALLBACK),
            ("state", ""),
            ("code_challenge", CHALLENGE),
        ]),
    ] {
        let path = format!("/api/v1/auth/login?{query}");
        let (status, said) = stack.send("GET", &path, None, None).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    }
}

/// The provider's addresses and keys are kept for five minutes, so signing
/// in does not ask it each time (see Signing in in docs/server/signing-in.md).
#[tokio::test]
async fn the_providers_addresses_and_keys_are_kept_a_while() {
    let stack = stack().await;
    stack.will_answer(Ok(stack.sign(&stack.claims("ann", "ann@example.org"))));
    for _ in 0..3 {
        assert!(login_answer(&stack, None).await.is_ok());
        let (status, said) = stack.exchange().await;
        assert_eq!(status, StatusCode::OK, "{said}");
    }
    let read = |stack: &Stack| {
        let script = stack.script.lock().unwrap();
        (script.discovered, script.keys_read)
    };
    assert_eq!(read(&stack), (1, 1));
    stack
        .now_ms
        .fetch_add(5 * 60 * 1000, std::sync::atomic::Ordering::SeqCst);
    // The session it gives runs out by the clock, so the ID token is made again
    let mut claims = stack.claims("ann", "ann@example.org");
    claims["exp"] = json!(NOW_SECONDS + 3600);
    stack.will_answer(Ok(stack.sign(&claims)));
    let (status, said) = stack.exchange().await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(read(&stack), (2, 2));
}

/// The provider is sent back only to this server's own page, at the host
/// the request came to, so a link made elsewhere cannot send a sign-in's
/// code away (see Signing in in docs/server/signing-in.md).
#[tokio::test]
async fn the_callback_is_this_servers_own_page() {
    let stack = stack().await;
    for redirect in [
        "https://evil.test/auth/callback",
        "https://charming.test.evil.test/auth/callback",
        "https://charming.test/elsewhere",
        "https://charming.test/auth/callback?next=https://evil.test",
        "https://someone@charming.test/auth/callback",
        "javascript:alert(1)",
        "not an address",
    ] {
        let query = form_query(&[
            ("redirect_uri", redirect),
            ("state", "s"),
            ("code_challenge", CHALLENGE),
        ]);
        let path = format!("/api/v1/auth/login?{query}");
        let (status, said) = stack.send("GET", &path, None, None).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{redirect}: {said}");
        assert!(
            said["error"].as_str().unwrap().contains("/auth/callback"),
            "{said}"
        );
        let body = json!({"code": "c", "code_verifier": VERIFIER, "redirect_uri": redirect});
        let (status, said) = stack
            .send("POST", "/api/v1/auth/exchange", None, Some(body))
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{redirect}: {said}");
    }
    assert!(stack.script.lock().unwrap().forms.is_empty());
    // At the default port, said or not
    for redirect in [CALLBACK, "https://charming.test:443/auth/callback"] {
        let query = form_query(&[
            ("redirect_uri", redirect),
            ("state", "s"),
            ("code_challenge", CHALLENGE),
        ]);
        let path = format!("/api/v1/auth/login?{query}");
        let (status, said) = stack.send("GET", &path, None, None).await;
        assert_eq!(status, StatusCode::SEE_OTHER, "{redirect}: {said}");
    }
}

#[tokio::test]
async fn a_code_becomes_a_session_with_the_clients_secret_and_verifier() {
    let stack = stack().await;
    stack.will_answer(Ok(stack.sign(&stack.claims("ann", "ann@example.org"))));
    let (status, signed) = stack.exchange().await;
    assert_eq!(status, StatusCode::OK, "{signed}");
    assert_eq!(signed["expires_in"], SESSION_SECONDS);
    assert_eq!(signed["token_type"], "Bearer");
    // This server's refresh token, which holds the provider's
    let refresh = text(&signed, "refresh_token");
    assert_ne!(refresh, "next refresh");
    assert_eq!(signed["user"]["id"], "ann");
    assert_eq!(signed["user"]["admin"], false);

    let forms = stack.script.lock().unwrap().forms.clone();
    assert_eq!(forms.len(), 1);
    let form = &forms[0];
    assert_eq!(form["grant_type"], "authorization_code");
    assert_eq!(form["code"], "the code");
    assert_eq!(form["code_verifier"], VERIFIER);
    assert_eq!(form["client_secret"], CLIENT_SECRET);
    assert_eq!(form["redirect_uri"], CALLBACK);

    let session = signed["access_token"].as_str().unwrap();
    let (status, me) = stack.send("GET", "/api/v1/me", Some(session), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["user"]["email"], "ann@example.org");
    assert_eq!(me["worlds"], json!([]));

    // A refresh sends the provider its own token, and gives another
    let (status, again) = stack.refreshed(&refresh, "ann", "ann@example.org").await;
    assert_eq!(status, StatusCode::OK, "{again}");
    let form = stack.script.lock().unwrap().forms.last().unwrap().clone();
    assert_eq!(form["refresh_token"], "next refresh");
    assert_eq!(
        stack.status_of_me(&text(&again, "access_token")).await,
        StatusCode::OK
    );
    // A refresh token is not a session
    assert_eq!(stack.status_of_me(&refresh).await, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn sessions_are_not_kept_by_anything_on_the_way() {
    let stack = stack().await;
    stack.will_answer(Ok(stack.sign(&stack.claims("ann", "ann@example.org"))));
    let body = json!({"code": "c", "code_verifier": VERIFIER, "redirect_uri": CALLBACK});
    let response = stack
        .router
        .clone()
        .oneshot(
            Request::post("/api/v1/auth/exchange")
                .header(header::HOST, HOST)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
}

/// A sign-in carries no token, so its key would be a nonce alone: its answer,
/// with the session's tokens, is never kept to be given again.
#[tokio::test]
async fn a_sign_in_is_never_answered_again_from_its_key() {
    let stack = stack().await;
    for (path, body) in [
        (
            "/api/v1/auth/exchange",
            json!({"code": "c", "code_verifier": "short", "redirect_uri": CALLBACK}),
        ),
        (
            "/api/v1/auth/refresh",
            json!({"refresh_token": "not-a-token"}),
        ),
    ] {
        for _ in 0..2 {
            let response = stack
                .router
                .clone()
                .oneshot(
                    Request::post(path)
                        .header(header::HOST, HOST)
                        .header(header::CONTENT_TYPE, "application/json")
                        .header("idempotency-key", "guessable-nonce-0123456789")
                        .body(Body::from(body.to_string()))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert!(
                !response.headers().contains_key("idempotent-replayed"),
                "{path} was answered again"
            );
        }
    }
}

#[tokio::test]
async fn an_exchange_needs_a_verifier() {
    let stack = stack().await;
    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/auth/exchange",
            None,
            Some(json!({"code": "c", "code_verifier": "short", "redirect_uri": CALLBACK})),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(said["error"].as_str().unwrap().contains("code_verifier"));
    assert!(stack.script.lock().unwrap().forms.is_empty());
}

/// Where `/auth/login` sends the browser, or the status if it does not.
async fn login_answer(stack: &Stack, connector: Option<&str>) -> Result<String, StatusCode> {
    let mut pairs = vec![
        ("redirect_uri", CALLBACK),
        ("state", "the state"),
        ("code_challenge", CHALLENGE),
    ];
    pairs.extend(connector.map(|c| ("connector", c)));
    let query = form_query(&pairs);
    let response = stack
        .router
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/auth/login?{query}"))
                .header(header::HOST, HOST)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    match response.status() {
        StatusCode::SEE_OTHER => Ok(response.headers()[header::LOCATION]
            .to_str()
            .unwrap()
            .to_string()),
        status => Err(status),
    }
}

#[tokio::test]
async fn a_server_says_how_to_sign_in_and_whether_it_is_by_invitation() {
    let stack = stack().await;
    let (_, info) = stack.send("GET", "/api/v1/auth", None, None).await;
    assert_eq!(
        info,
        json!({"sign_in": true, "ways": [], "by_invitation": false, "world_tokens": true})
    );

    let users = Arc::new(MemoryUsers::new());
    let ways = ["local=Email", " google = Google ", ""];
    let stack = stack_offering(users, &["ann@example.org"], &ways).await;
    let (_, info) = stack.send("GET", "/api/v1/auth", None, None).await;
    assert_eq!(
        info,
        json!({
            "sign_in": true,
            "ways": [
                {"id": "local", "label": "Email"},
                {"id": "google", "label": "Google"},
            ],
            "by_invitation": true,
            "world_tokens": true,
        })
    );
}

#[tokio::test]
async fn a_way_in_goes_straight_to_its_connector() {
    let users = Arc::new(MemoryUsers::new());
    let stack = stack_offering(users, &[], &["google=Google"]).await;
    let location = login_answer(&stack, Some("google")).await.unwrap();
    assert!(location.contains("connector_id=google"), "{location}");
    let location = login_answer(&stack, None).await.unwrap();
    assert!(!location.contains("connector_id"), "{location}");
}

#[tokio::test]
async fn a_connector_the_server_does_not_offer_is_refused() {
    let users = Arc::new(MemoryUsers::new());
    let stack = stack_offering(users, &[], &["google=Google"]).await;
    assert_eq!(
        login_answer(&stack, Some("local")).await,
        Err(StatusCode::BAD_REQUEST)
    );
}

#[tokio::test]
async fn a_way_in_with_no_label_stops_the_server_starting() {
    let (issuer, _) = start_provider().await;
    let dir = tempfile::tempdir().unwrap();
    let mut config = config(&issuer, &dir, &Arc::new(AtomicU64::new(0)));
    if let Some(oidc) = &mut config.oidc {
        oidc.ways = vec!["google".to_string()];
    }
    let Err(error) = Worlds::new(config) else {
        panic!("a way with no label was taken");
    };
    assert!(error.to_string().contains("`google=Google`"), "{error}");
}

#[tokio::test]
async fn the_list_of_who_may_sign_in_takes_emails_and_domains_whatever_their_case() {
    let users = Arc::new(MemoryUsers::new());
    let stack = stack_allowing(users, &[" Ann@Example.org ", "@Friends.test", ""]).await;
    for email in ["ann@example.org", "ANN@EXAMPLE.ORG", "bob@friends.test"] {
        stack.will_answer(Ok(stack.sign(&stack.claims("ann", email))));
        let (status, signed) = stack.exchange().await;
        assert_eq!(status, StatusCode::OK, "{email}: {signed}");
    }
}

#[tokio::test]
async fn someone_not_on_the_list_is_told_so_and_not_recorded() {
    let users = Arc::new(MemoryUsers::new());
    let stack = stack_allowing(
        Arc::clone(&users) as _,
        &["ann@example.org", "@friends.test"],
    )
    .await;
    for email in [
        "bob@example.org",
        "ann@example.org.evil.test",
        "bob@notfriends.test",
        "bob@sub.friends.test",
    ] {
        stack.will_answer(Ok(stack.sign(&stack.claims("bob", email))));
        let (status, answer) = stack.exchange().await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{email}: {answer}");
        let error = answer["error"].as_str().unwrap();
        assert!(error.contains("by invitation"), "{error}");
        assert!(error.contains(email), "{error}");
    }
    assert_eq!(users.user("bob"), None);
}

#[tokio::test]
async fn the_list_of_who_may_sign_in_counts_only_verified_emails() {
    let stack = stack_allowing(Arc::new(MemoryUsers::new()), &["ann@example.org"]).await;
    let mut claims = stack.claims("ann", "ann@example.org");
    claims["email_verified"] = json!(false);
    stack.will_answer(Ok(stack.sign(&claims)));
    let (status, answer) = stack.exchange().await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{answer}");

    claims.as_object_mut().unwrap().remove("email");
    stack.will_answer(Ok(stack.sign(&claims)));
    let (status, answer) = stack.exchange().await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{answer}");
}

#[tokio::test]
async fn someone_taken_off_the_list_cannot_refresh() {
    let stack = stack_allowing(Arc::new(MemoryUsers::new()), &["ann@example.org"]).await;
    stack.will_answer(Ok(stack.sign(&stack.claims("bob", "bob@example.org"))));
    let (status, answer) = stack
        .send(
            "POST",
            "/api/v1/auth/refresh",
            None,
            Some(json!({"refresh_token": "the refresh"})),
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{answer}");
}

#[tokio::test]
async fn a_list_entry_which_is_no_address_stops_the_server_starting() {
    let (issuer, _) = start_provider().await;
    let dir = tempfile::tempdir().unwrap();
    let mut config = config(&issuer, &dir, &Arc::new(AtomicU64::new(0)));
    if let Some(oidc) = &mut config.oidc {
        oidc.allowed = ["friends.test".to_string()].into();
    }
    let Err(error) = Worlds::new(config) else {
        panic!("a domain without its @ was taken");
    };
    assert!(error.to_string().contains("`@friends.test`"), "{error}");
}

#[tokio::test]
async fn a_code_the_provider_refuses_gives_no_session() {
    let stack = stack().await;
    stack.will_answer(Err("invalid_grant"));
    let (status, said) = stack.exchange().await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(said["error"].as_str().unwrap().contains("invalid_grant"));
}

#[tokio::test]
async fn id_tokens_which_are_not_good_give_no_session() {
    let stack = stack().await;
    let good = stack.claims("ann", "ann@example.org");
    let with = |name: &str, value: Value| {
        let mut claims = good.clone();
        claims[name] = value;
        claims
    };
    let header_with = |alg, kid: Option<&str>| {
        let mut header = Header::new(alg);
        header.kid = kid.map(String::from);
        header
    };
    let rs256 = |kid| header_with(Algorithm::RS256, kid);
    let no_sub = {
        let mut claims = good.clone();
        claims.as_object_mut().unwrap().remove("sub");
        claims
    };
    let cases = [
        ("another audience", stack.sign(&with("aud", json!("other")))),
        (
            "another issuer",
            stack.sign(&with("iss", json!("https://evil.test"))),
        ),
        (
            "expired",
            stack.sign(&with("exp", json!(NOW_SECONDS - 3600))),
        ),
        ("no subject", stack.sign(&no_sub)),
        (
            "signed with another key",
            jsonwebtoken::encode(&rs256(Some(KEY_ID)), &good, &key("other.key")).unwrap(),
        ),
        (
            "naming an unknown key",
            jsonwebtoken::encode(&rs256(Some("key-2")), &good, &key("other.key")).unwrap(),
        ),
        (
            "naming no key",
            jsonwebtoken::encode(&rs256(None), &good, &key("tls.key")).unwrap(),
        ),
        (
            // The client secret is known to more than the provider.
            "signed with the client secret",
            jsonwebtoken::encode(
                &header_with(Algorithm::HS256, Some(KEY_ID)),
                &good,
                &EncodingKey::from_secret(CLIENT_SECRET.as_bytes()).unwrap(),
            )
            .unwrap(),
        ),
        ("not a token at all", "garbage".to_string()),
    ];
    for (why, token) in cases {
        stack.will_answer(Ok(token));
        let (status, said) = stack.exchange().await;
        assert_eq!(status, StatusCode::BAD_GATEWAY, "{why}: {said}");
        assert!(said["access_token"].is_null(), "{why}");
    }
}

#[tokio::test]
async fn a_provider_which_says_it_is_another_issuer_is_not_used() {
    let stack = stack().await;
    stack.script.lock().unwrap().says_issuer = Some("https://evil.test".into());
    stack.will_answer(Ok(stack.sign(&stack.claims("ann", "ann@example.org"))));
    let (status, said) = stack.exchange().await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    // Said in the server's log, not to whoever signs in
    let error = said["error"].as_str().unwrap();
    assert!(error.contains("the identity provider failed"), "{error}");
    assert!(!error.contains("evil.test"), "{error}");
    assert!(stack.script.lock().unwrap().forms.is_empty());
}

#[tokio::test]
async fn sign_in_guards_the_server_and_its_token_still_works() {
    let stack = stack().await;
    let (status, said) = stack.send("GET", "/api/v1/content", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(said["error"].as_str().unwrap().contains("sign in"));
    let session = stack.sign_in("ann", "ann@example.org").await;
    for token in [session.as_str(), "the server token, long enough to keep"] {
        let (status, _) = stack
            .send("GET", "/api/v1/content", Some(token), None)
            .await;
        assert_eq!(status, StatusCode::OK);
    }
}

#[tokio::test]
async fn a_session_runs_out_and_a_refresh_gives_a_new_one() {
    let stack = stack().await;
    let session = stack.sign_in("ann", "ann@example.org").await;
    stack.pass_time(SESSION_SECONDS - 1);
    let (status, _) = stack.send("GET", "/api/v1/me", Some(&session), None).await;
    assert_eq!(status, StatusCode::OK);
    stack.pass_time(1);
    let (status, _) = stack.send("GET", "/api/v1/me", Some(&session), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let mut claims = stack.claims("ann", "ann@example.org");
    claims["exp"] = json!(NOW_SECONDS + SESSION_SECONDS + 600);
    stack.will_answer(Ok(stack.sign(&claims)));
    let (status, signed) = stack
        .send(
            "POST",
            "/api/v1/auth/refresh",
            None,
            Some(json!({"refresh_token": "the refresh"})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{signed}");
    let form = stack.script.lock().unwrap().forms.last().unwrap().clone();
    assert_eq!(form["grant_type"], "refresh_token");
    assert_eq!(form["refresh_token"], "the refresh");
    let session = signed["access_token"].as_str().unwrap();
    let (status, _) = stack.send("GET", "/api/v1/me", Some(session), None).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn a_refresh_outlasts_the_users_database() {
    let users = Arc::new(Flaky::default());
    let stack = stack_with(users.clone()).await;
    stack.sign_in("ann", "ann@example.org").await;
    users.down.store(true, Ordering::SeqCst);

    // The provider has now used up the refresh token, so refusing here would
    // leave the client with nothing to refresh with.
    stack.will_answer(Ok(stack.sign(&stack.claims("ann", "ann@example.org"))));
    let (status, signed) = stack
        .send(
            "POST",
            "/api/v1/auth/refresh",
            None,
            Some(json!({"refresh_token": "the refresh"})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{signed}");
    assert_eq!(signed["user"]["id"], "ann");

    // Signing in afresh is what records a user, and can simply be tried again.
    let (status, _) = stack.exchange().await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn a_stream_stops_for_those_turned_out_of_a_world() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let tokens = stack.create(&ann, "bonk").await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    stack.invited(&bob, "bonk", &tokens, "player").await;
    let member = stack.stream("bonk", &bob).await;
    let invited = stack.stream("bonk", &text(&tokens, "player")).await;
    let creator = stack.stream("bonk", &ann).await;

    let admin = stack.sign_in("root", "admin@example.org").await;
    let (status, _) = stack
        .send("POST", "/api/v1/worlds/bonk/tokens", Some(&admin), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    stack.wake_up("bonk", &ann).await;

    assert!(!ended(member).await.contains("action"));
    assert!(!ended(invited).await.contains("action"));
    let mut creator = creator;
    let frame = creator.frame().await.unwrap().unwrap();
    let notice = frame.into_data().unwrap();
    assert!(std::str::from_utf8(&notice).unwrap().contains("action"));
}

/// A member's role is kept, so their stream need not read it at each notice,
/// and let go of as they are taken out, so the next notice does not reach
/// them.
#[tokio::test]
async fn a_stream_stops_at_once_for_a_member_taken_out() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let tokens = stack.create(&ann, "bonk").await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    stack.invited(&bob, "bonk", &tokens, "player").await;
    let member = stack.stream("bonk", &bob).await;
    // Bob's role is read, and kept
    let (status, _) = stack
        .send("GET", "/api/v1/worlds/bonk", Some(&bob), None)
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = stack
        .send(
            "DELETE",
            "/api/v1/worlds/bonk/members/bob",
            Some(&ann),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    stack.wake_up("bonk", &ann).await;
    assert!(!ended(member).await.contains("action"));
    let (status, _) = stack
        .send("GET", "/api/v1/worlds/bonk", Some(&bob), None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

/// Taking someone out is itself the notice which ends their stream, so
/// their open page is shut out at once, not at its next request.
#[tokio::test]
async fn a_member_taken_out_is_told_by_their_stream_without_another_change() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let tokens = stack.create(&ann, "bonk").await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    stack.invited(&bob, "bonk", &tokens, "player").await;
    let member = stack.stream("bonk", &bob).await;
    let (status, _) = stack
        .send(
            "DELETE",
            "/api/v1/worlds/bonk/members/bob",
            Some(&ann),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    // Nothing else changes, and the stream ends all the same
    ended(member).await;
}

#[tokio::test]
async fn a_stream_stops_when_its_session_runs_out() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let tokens = stack.create(&ann, "bonk").await;
    let stream = stack.stream("bonk", &ann).await;

    stack.pass_time(SESSION_SECONDS);
    stack.wake_up("bonk", &text(&tokens, "gm")).await;
    assert!(!ended(stream).await.contains("action"));
}

#[tokio::test]
async fn a_user_the_provider_no_longer_knows_cannot_refresh() {
    let stack = stack().await;
    stack.will_answer(Err("invalid_request"));
    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/auth/refresh",
            None,
            Some(json!({"refresh_token": "the refresh"})),
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(said["access_token"].is_null());
}

/// Dex answers `500` when Google took a sign-in back, as it does when Google
/// only did not answer: a refresh failed once can be tried again, and one
/// still failing a minute on is to sign in again, not to try for ever.
#[tokio::test]
async fn a_refresh_the_provider_goes_on_failing_is_to_sign_in_again() {
    let stack = stack().await;
    let (_, ann) = stack.signed_in("ann", "ann@example.org").await;
    let refresh = async |token: &str, error: &'static str| {
        stack.will_answer(Err(error));
        stack.script.lock().unwrap().refuses_with = StatusCode::INTERNAL_SERVER_ERROR;
        stack
            .send(
                "POST",
                "/api/v1/auth/refresh",
                None,
                Some(json!({"refresh_token": token})),
            )
            .await
    };
    let (status, _) = refresh(&ann, "invalid_request").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    stack.pass_time(59);
    let (status, _) = refresh(&ann, "invalid_request").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    stack.pass_time(1);
    // Another's, failing for the first time, is not ended with hers
    let (status, _) = refresh("another's", "invalid_request").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    let (status, said) = refresh(&ann, "invalid_request").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(text(&said, "error").contains("sign in again"), "{said}");
    // The provider was only away after all: hers is good again, and a later
    // failure counts from its own start
    let (status, _) = stack.refreshed(&ann, "ann", "ann@example.org").await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = refresh(&ann, "invalid_request").await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
}

/// What is not the provider's word on the sign-in, e.g. a proxy before it
/// saying it is down, signs nobody out however long it lasts.
#[tokio::test]
async fn a_provider_which_is_down_ends_no_sign_in() {
    let stack = stack().await;
    let (_, ann) = stack.signed_in("ann", "ann@example.org").await;
    stack.will_answer(Err(""));
    stack.script.lock().unwrap().refuses_with = StatusCode::SERVICE_UNAVAILABLE;
    for _ in 0..3 {
        let (status, _) = stack
            .send(
                "POST",
                "/api/v1/auth/refresh",
                None,
                Some(json!({"refresh_token": ann})),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_GATEWAY);
        stack.pass_time(600);
    }
}

/// Signing out ends every session of the user, on every device, and their
/// refreshes, and nobody else's; signing in again gives a new one.
#[tokio::test]
async fn signing_out_ends_every_session_and_its_refreshes() {
    let stack = stack().await;
    let (laptop, laptop_refresh) = stack.signed_in("ann", "ann@example.org").await;
    stack.pass_time(5);
    let (phone, phone_refresh) = stack.signed_in("ann", "ann@example.org").await;
    let (bob, _) = stack.signed_in("bob", "bob@example.org").await;
    stack.pass_time(5);

    let (status, said) = stack
        .send("POST", "/api/v1/auth/sign-out", Some(&phone), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said["user"], "ann");
    for session in [&laptop, &phone] {
        assert_eq!(stack.status_of_me(session).await, StatusCode::UNAUTHORIZED);
    }
    assert_eq!(stack.status_of_me(&bob).await, StatusCode::OK);
    for refresh in [&laptop_refresh, &phone_refresh] {
        let (status, said) = stack.refreshed(refresh, "ann", "ann@example.org").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{said}");
        assert!(
            said["error"].as_str().unwrap().contains("sign in again"),
            "{said}"
        );
    }
    // Nor is a session already ended any use for signing out
    let (status, _) = stack
        .send("POST", "/api/v1/auth/sign-out", Some(&laptop), None)
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    stack.pass_time(1);
    let (again, again_refresh) = stack.signed_in("ann", "ann@example.org").await;
    assert_eq!(stack.status_of_me(&again).await, StatusCode::OK);
    let (status, said) = stack
        .refreshed(&again_refresh, "ann", "ann@example.org")
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    // An hour on, the refreshed session still counts from signing in
    stack.pass_time(SESSION_SECONDS);
    let (status, said) = stack
        .refreshed(&text(&said, "refresh_token"), "ann", "ann@example.org")
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(
        stack.status_of_me(&text(&said, "access_token")).await,
        StatusCode::OK
    );
}

/// Ended on one server, a user's sessions end on another sharing its users'
/// store when it next reads it, as it does as anyone signs in, and when it
/// starts.
#[tokio::test]
async fn sessions_ended_are_ended_on_every_server() {
    let stack = stack().await;
    let (ann, _) = stack.signed_in("ann", "ann@example.org").await;
    stack.pass_time(1);
    let other = stack.restarted(|_| {});
    assert_eq!(other.status_of_me(&ann).await, StatusCode::OK);
    let (status, _) = stack
        .send("POST", "/api/v1/auth/sign-out", Some(&ann), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    stack.pass_time(1);
    other.signed_in("bob", "bob@example.org").await;
    assert_eq!(other.status_of_me(&ann).await, StatusCode::UNAUTHORIZED);
    let again = stack.restarted(|_| {});
    assert_eq!(again.status_of_me(&ann).await, StatusCode::UNAUTHORIZED);
}

/// A refresh token the provider gave a client before this server kept its
/// own still works, until the user's sessions are ended.
#[tokio::test]
async fn the_providers_own_refresh_token_works_until_sessions_are_ended() {
    let stack = stack().await;
    let (status, said) = stack
        .refreshed("the provider's", "ann", "ann@example.org")
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let session = text(&said, "access_token");
    stack.pass_time(1);
    let (status, _) = stack
        .send("POST", "/api/v1/auth/sign-out", Some(&session), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    stack.pass_time(1);
    let (status, said) = stack
        .refreshed("the provider's", "ann", "ann@example.org")
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{said}");
}

/// A refresh token is for the user it was given to, whoever the provider
/// says its own token is now.
#[tokio::test]
async fn a_refresh_token_is_for_its_own_user() {
    let stack = stack().await;
    let (_, refresh) = stack.signed_in("ann", "ann@example.org").await;
    let (status, said) = stack.refreshed(&refresh, "bob", "bob@example.org").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{said}");
}

/// A session is held to the server's lists as they are now, so one taken
/// off `--oidc-admins`, `--oidc-gms` or `--oidc-allowed` loses what it gave
/// as the server starts with it, not an hour later.
#[tokio::test]
async fn a_session_is_held_to_the_lists_as_the_server_has_them_now() {
    let users: Arc<dyn UserStore> = Arc::new(MemoryUsers::new());
    let stack = stack_naming(
        users,
        &["admin@example.org", "gm@example.org", "ann@example.org"],
        &[],
        content(),
        &["gm@example.org"],
    )
    .await;
    let root = stack.sign_in("root", "admin@example.org").await;
    let gm = stack.sign_in("gm", "gm@example.org").await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let (_, said) = stack.send("GET", "/api/v1/me", Some(&root), None).await;
    assert_eq!(said["user"]["admin"], true);
    let (_, said) = stack.send("GET", "/api/v1/me", Some(&gm), None).await;
    assert_eq!(said["user"]["gm"], true);

    let after = stack.restarted(|oidc| {
        oidc.admins = Default::default();
        oidc.gms = ["someone@example.org".to_string()].into();
        oidc.allowed = ["admin@example.org", "gm@example.org"]
            .iter()
            .map(|e| e.to_string())
            .collect();
    });
    let (status, said) = after.send("GET", "/api/v1/me", Some(&root), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said["user"]["admin"], false);
    assert_eq!(said["user"]["gm"], false);
    let (status, _) = after.send("GET", "/api/v1/users", Some(&root), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, said) = after.send("GET", "/api/v1/me", Some(&gm), None).await;
    assert_eq!(said["user"]["gm"], false);
    assert_eq!(after.status_of_me(&ann).await, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn only_this_servers_sessions_are_sessions() {
    let stack = stack().await;
    let claims = json!({
        "iss": "charming",
        "aud": "charming-session",
        "sub": "ann",
        "exp": NOW_SECONDS + 600,
        "email": "admin@example.org",
        "name": "Ann",
        "admin": true,
    });
    let forged = jsonwebtoken::encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(b"not the secret, though it is long enough").unwrap(),
    )
    .unwrap();
    // Signed well, for something else.
    let mut other = claims.clone();
    other["aud"] = json!("another service");
    let other = jsonwebtoken::encode(
        &Header::new(Algorithm::HS256),
        &other,
        &EncodingKey::from_secret(SESSION_SECRET.as_bytes()).unwrap(),
    )
    .unwrap();
    // The provider's own token is not one of this server's sessions.
    let id_token = stack.sign(&stack.claims("ann", "admin@example.org"));
    for token in [forged, other, id_token] {
        let (status, _) = stack.send("GET", "/api/v1/me", Some(&token), None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
}

#[tokio::test]
async fn the_page_comes_back_from_the_provider() {
    let stack = stack().await;
    let response = stack
        .router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/auth/callback?code=c&state=s")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()["referrer-policy"],
        "no-referrer",
        "the code in the address must not reach another site"
    );
    let (status, info) = stack.send("GET", "/api/v1/auth", None, None).await;
    assert_eq!(
        (status, info),
        (
            StatusCode::OK,
            json!({"sign_in": true, "ways": [], "by_invitation": false, "world_tokens": true})
        )
    );
}

#[test]
fn sign_in_which_cannot_work_stops_the_server_starting() {
    let dir = tempfile::tempdir().unwrap();
    let now_ms = Arc::new(AtomicU64::new(0));
    let failure = |change: &dyn Fn(&mut OidcConfig)| {
        let mut config = config("https://dex.test/dex", &dir, &now_ms);
        change(config.oidc.as_mut().unwrap());
        Worlds::new(config).err().unwrap().to_string()
    };
    let short = failure(&|o| o.session_secret = "short".into());
    assert!(short.contains("32 characters"), "{short}");
    let plain = failure(&|o| o.issuer = "http://dex.example.org/dex".into());
    assert!(plain.contains("must use https"), "{plain}");
    let ca = failure(&|o| o.ca = Some("no such file".into()));
    assert!(ca.contains("no such file"), "{ca}");
}

/// Starts `serve` with the fixture's certificate, and gives its address.
fn serve_tls() -> std::net::SocketAddr {
    let dir = tempfile::tempdir().unwrap();
    let now_ms = Arc::new(AtomicU64::new(0));
    let mut config = config("http://127.0.0.1:1", &dir, &now_ms);
    config.oidc = None;
    config.tls = Some(Tls {
        cert: fixture("tls.crt"),
        key: fixture("tls.key"),
    });
    let (ready, address) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _dir = dir;
        charming_rpg_server::serve(config, "127.0.0.1:0", "", |a| ready.send(a).unwrap())
    });
    address.recv().unwrap()
}

#[test]
fn the_server_speaks_tls_with_its_certificate() {
    use rustls::RootCertStore;
    use rustls::pki_types::CertificateDer;
    use rustls::pki_types::pem::PemObject;

    let address = serve_tls();
    let url = format!("https://localhost:{}/api/v1/version", address.port());

    // A client which does not trust the certificate gets nowhere.
    assert!(ureq::get(&url).call().is_err());

    let mut roots = RootCertStore::empty();
    for cert in CertificateDer::pem_file_iter(fixture("ca.crt")).unwrap() {
        roots.add(cert.unwrap()).unwrap();
    }
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let tls = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let agent = ureq::AgentBuilder::new().tls_config(Arc::new(tls)).build();
    let version: Value = agent.get(&url).call().unwrap().into_json().unwrap();
    assert_eq!(version["api"], charming_rpg_server::API_VERSION);

    // Nor does plain HTTP reach the API.
    let plain = format!("http://localhost:{}/api/v1/version", address.port());
    assert!(ureq::get(&plain).call().is_err());
}

#[test]
fn a_server_told_to_use_tls_which_cannot_does_not_start() {
    let dir = tempfile::tempdir().unwrap();
    let now_ms = Arc::new(AtomicU64::new(0));
    let mut config = config("http://127.0.0.1:1", &dir, &now_ms);
    config.oidc = None;
    config.tls = Some(Tls {
        cert: "no such certificate".into(),
        key: fixture("tls.key"),
    });
    let failed = charming_rpg_server::serve(config, "127.0.0.1:0", "", |_| panic!("it started"));
    assert!(failed.unwrap_err().contains("no such certificate"));
}

#[tokio::test]
async fn signing_in_records_the_user() {
    let (issuer, script) = start_provider().await;
    let dir = tempfile::tempdir().unwrap();
    let now_ms = Arc::new(AtomicU64::new(NOW_SECONDS * 1000));
    let users = Arc::new(MemoryUsers::new());
    let mut config = config(&issuer, &dir, &now_ms);
    config.oidc.as_mut().unwrap().users = Arc::clone(&users) as _;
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
    stack.sign_in("ann", "ann@example.org").await;
    let email = users.user("ann").unwrap().email;
    assert_eq!(email.as_deref(), Some("ann@example.org"));

    // A changed email is the same user, whose id does not change.
    stack.sign_in("ann", "new@example.org").await;
    let email = users.user("ann").unwrap().email;
    assert_eq!(email.as_deref(), Some("new@example.org"));
}

/// A guide as a browser asks for it: no `Authorization`, and a cookie, if
/// it has one.
async fn guide_as(stack: &Stack, guide: &str, cookie: Option<&str>) -> (StatusCode, String) {
    let mut request = Request::builder().uri(format!("/help/{guide}"));
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    let response = stack
        .router
        .clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

#[tokio::test]
async fn every_guide_but_start_needs_a_session_on_a_server_with_sign_in() {
    let stack = stack().await;
    let (status, start) = guide_as(&stack, "start", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(start.contains("Charming"));
    // What a stranger is shown lists only what they may read
    let list = start.split("</header>").next().unwrap();
    assert!(!list.contains("href=\"help/gm\""), "{list}");
    for guide in ["player", "gm", "design", "workshop", "maps", "language"] {
        let (status, said) = guide_as(&stack, guide, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{guide}");
        assert!(said.contains("signed in"), "{said}");
    }
    let (status, _) = guide_as(&stack, "nothing", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = guide_as(&stack, "gm", Some("charming_help=not-a-session")).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // The page signing in sets the cookie, for the guides alone, which a
    // browser sends (see Sessions in cookies in docs/server/signing-in.md)
    stack.will_answer(Ok(stack.sign(&stack.claims("ann", "ann@example.org"))));
    let response = stack
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/exchange")
                .header(header::HOST, HOST)
                .header(header::CONTENT_TYPE, "application/json")
                .header("charming-page", "1")
                .body(Body::from(
                    json!({"code": "the code", "code_verifier": VERIFIER, "redirect_uri": CALLBACK})
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let set = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|v| v.to_str().unwrap().to_string())
        .find(|c| c.starts_with("charming_help="))
        .unwrap();
    assert!(set.contains("Path=/help;"), "{set}");
    assert!(
        set.contains("HttpOnly") && set.contains("SameSite=Strict"),
        "{set}"
    );
    let cookie = set.split(';').next().unwrap();
    let (status, page) = guide_as(&stack, "gm", Some(cookie)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        page.contains("href=\"help/player\""),
        "all are listed to those in"
    );
    // A session which has run out opens nothing
    stack
        .now_ms
        .fetch_add((SESSION_SECONDS + 1) * 1000, Ordering::SeqCst);
    let (status, _) = guide_as(&stack, "gm", Some(cookie)).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

/// The cookie which carries a session to the guides, from signing in as
/// `sub`.
async fn help_cookie(stack: &Stack, sub: &str, email: &str) -> String {
    stack.will_answer(Ok(stack.sign(&stack.claims(sub, email))));
    let response = stack
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/exchange")
                .header(header::HOST, HOST)
                .header(header::CONTENT_TYPE, "application/json")
                .header("charming-page", "1")
                .body(Body::from(
                    json!({"code": "the code", "code_verifier": VERIFIER, "redirect_uri": CALLBACK})
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let set = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|v| v.to_str().unwrap().to_string())
        .find(|c| c.starts_with("charming_help="))
        .unwrap();
    set.split(';').next().unwrap().to_string()
}

/// How a world runs, the page and running Charming are for GMs: a player
/// does not see them in any guide's list, and is refused them, in words.
#[tokio::test]
async fn the_guides_to_how_a_world_runs_the_page_and_the_server_are_for_gms_alone() {
    let stack = stack_naming(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        content(),
        &["gm@example.org"],
    )
    .await;
    let player = help_cookie(&stack, "pat", "pat@example.org").await;
    let (status, page) = guide_as(&stack, "player", Some(&player)).await;
    assert_eq!(status, StatusCode::OK);
    let list = page.split("</header>").next().unwrap();
    for shown in ["start", "player", "gm", "language", "cookbook", "glossary"] {
        assert!(list.contains(&format!("href=\"help/{shown}\"")), "{shown}");
    }
    for hidden in ["engine", "page", "server"] {
        assert!(
            !list.contains(&format!("href=\"help/{hidden}\"")),
            "{hidden}"
        );
        let (status, said) = guide_as(&stack, hidden, Some(&player)).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{hidden}");
        assert!(said.contains("for GMs"), "{said}");
    }
    // A GM has them all
    let gm = help_cookie(&stack, "gail", "gm@example.org").await;
    let (status, page) = guide_as(&stack, "player", Some(&gm)).await;
    assert_eq!(status, StatusCode::OK);
    let list = page.split("</header>").next().unwrap();
    for shown in ["engine", "page", "server"] {
        assert!(list.contains(&format!("href=\"help/{shown}\"")), "{shown}");
        let (status, _) = guide_as(&stack, shown, Some(&gm)).await;
        assert_eq!(status, StatusCode::OK, "{shown}");
    }
}
