//! The page's session, in cookies its script cannot read.

use super::*;

// The page's session, in cookies its script cannot read (see Sessions in
// cookies in docs/server/signing-in.md).

/// Where the page is under `/charming`, and its callback.
const PAGE_CALLBACK: &str = "https://charming.test/charming/auth/callback";

impl Stack {
    /// The same server, serving TLS itself, as behind Envoy or on the LAN.
    fn on_tls(&self) -> Stack {
        let dir = tempfile::tempdir().unwrap();
        let mut config = config(&self.issuer, &dir, &self.now_ms);
        if let Some(oidc) = &mut config.oidc {
            oidc.users = Arc::clone(&self.users);
        }
        config.tls = Some(Tls {
            cert: fixture("tls.crt"),
            key: fixture("tls.key"),
        });
        let worlds = Arc::new(Worlds::new(config).unwrap());
        Stack {
            router: router(Arc::clone(&worlds)),
            worlds,
            issuer: self.issuer.clone(),
            script: Arc::clone(&self.script),
            now_ms: Arc::clone(&self.now_ms),
            dir,
            users: Arc::clone(&self.users),
        }
    }

    /// A request under `/charming`, as a browser sends it: with `headers`,
    /// e.g. its cookies, `Charming-Page` and `Sec-Fetch-Site`. Its status,
    /// the cookies it sets, its `Cache-Control`, and its JSON.
    async fn browser(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Option<Value>,
    ) -> (StatusCode, Vec<String>, String, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(format!("/charming{path}"))
            .header(header::HOST, HOST);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let body = match body {
            Some(body) => {
                request = request.header(header::CONTENT_TYPE, "application/json");
                Body::from(body.to_string())
            }
            None => Body::empty(),
        };
        let app = charming_rpg_server::under(self.router.clone(), "/charming");
        let response = app.oneshot(request.body(body).unwrap()).await.unwrap();
        let status = response.status();
        let set: Vec<String> = response
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .map(|v| v.to_str().unwrap().to_string())
            .collect();
        let cache = response
            .headers()
            .get(header::CACHE_CONTROL)
            .map(|v| v.to_str().unwrap().to_string())
            .unwrap_or_default();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, set, cache, support::answer(&bytes))
    }

    /// Signs in as the page does, and gives the cookies set.
    async fn page_signs_in(&self, sub: &str, email: &str) -> Vec<String> {
        self.will_answer(Ok(self.sign(&self.claims(sub, email))));
        let (status, set, cache, signed) = self
            .browser(
                "POST",
                "/api/v1/auth/exchange",
                &[("charming-page", "1"), ("sec-fetch-site", "same-origin")],
                Some(json!({
                    "code": "the code",
                    "code_verifier": VERIFIER,
                    "redirect_uri": PAGE_CALLBACK,
                })),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{signed}");
        assert_eq!(cache, "no-store");
        // Who signed in, and for how long; never the tokens, which script
        // could read
        assert_eq!(signed["user"]["id"], sub);
        assert_eq!(signed["expires_in"], SESSION_SECONDS);
        assert!(signed.get("access_token").is_none(), "{signed}");
        assert!(signed.get("refresh_token").is_none(), "{signed}");
        set
    }
}

/// The value a `Set-Cookie` gives `name`, if it sets it.
fn set_value<'a>(set: &'a [String], name: &str) -> Option<&'a str> {
    set.iter()
        .find_map(|c| c.strip_prefix(&format!("{name}=")))
        .map(|rest| rest.split(';').next().unwrap())
}

/// The `Cookie` header a browser sends from what was set.
fn cookie_header(set: &[String]) -> String {
    set.iter()
        .map(|c| c.split(';').next().unwrap().to_string())
        .filter(|pair| !pair.ends_with('='))
        .collect::<Vec<_>>()
        .join("; ")
}

#[tokio::test]
async fn the_page_is_given_its_session_in_cookies_its_script_cannot_read() {
    let plain = stack().await;
    let stack = plain.on_tls();
    let set = stack.page_signs_in("ann", "ann@example.org").await;
    assert_eq!(set.len(), 3, "{set:?}");
    let session = set
        .iter()
        .find(|c| c.starts_with("charming_session="))
        .unwrap();
    let refresh = set
        .iter()
        .find(|c| c.starts_with("charming_refresh="))
        .unwrap();
    // Not for script, nor sent from another site, nor over plain HTTP, and
    // under the path the server is served at: the session to the API, for
    // as long as it lasts; the refresh to signing in alone, until the
    // browser closes
    for cookie in [session, refresh] {
        for part in ["; HttpOnly", "; SameSite=Strict", "; Secure"] {
            assert!(cookie.contains(part), "{cookie}");
        }
        assert!(!cookie.contains("Domain"), "{cookie}");
    }
    assert!(session.contains("; Path=/charming/api/;"), "{session}");
    assert!(
        session.contains(&format!("; Max-Age={SESSION_SECONDS}")),
        "{session}"
    );
    assert!(
        refresh.contains("; Path=/charming/api/v1/auth;"),
        "{refresh}"
    );
    assert!(!refresh.contains("Max-Age"), "{refresh}");
    // And the session again for the guides alone, which a browser opens by
    // navigating, with no `Authorization`
    let help = set
        .iter()
        .find(|c| c.starts_with("charming_help="))
        .unwrap();
    for part in ["; HttpOnly", "; SameSite=Strict", "; Secure"] {
        assert!(help.contains(part), "{help}");
    }
    assert!(help.contains("; Path=/charming/help;"), "{help}");
    let token = set_value(&set, "charming_session").unwrap();
    assert_eq!(stack.status_of_me(token).await, StatusCode::OK);

    // The cookie signs in a request with no `Authorization`, and `/auth`
    // says who, as the page cannot read it
    let cookies = cookie_header(&set);
    let (status, _, cache, me) = stack
        .browser("GET", "/api/v1/me", &[("cookie", &cookies)], None)
        .await;
    assert_eq!(status, StatusCode::OK, "{me}");
    assert_eq!(me["user"]["id"], "ann");
    assert_eq!(
        cache, "private",
        "a cache on the way keeps it for nobody else"
    );
    let (_, _, _, auth) = stack
        .browser("GET", "/api/v1/auth", &[("cookie", &cookies)], None)
        .await;
    assert_eq!(auth["user"]["id"], "ann");
    assert!(auth.get("can_refresh").is_none(), "{auth}");
    let (_, _, _, auth) = stack.browser("GET", "/api/v1/auth", &[], None).await;
    assert!(auth.get("user").is_none(), "{auth}");

    // On plain HTTP, as a developer's server is, not `Secure`, which a
    // browser would not keep from it; nor behind a proxy which says the page
    // was asked for over https
    let set = plain.page_signs_in("bob", "bob@example.org").await;
    assert!(set.iter().all(|c| !c.contains("Secure")), "{set:?}");
    plain.will_answer(Ok(plain.sign(&plain.claims("bob", "bob@example.org"))));
    let (_, set, _, _) = plain
        .browser(
            "POST",
            "/api/v1/auth/exchange",
            &[("charming-page", "1"), ("x-forwarded-proto", "https")],
            Some(json!({"code": "c", "code_verifier": VERIFIER, "redirect_uri": PAGE_CALLBACK})),
        )
        .await;
    assert!(set.iter().all(|c| c.contains("; Secure")), "{set:?}");

    // Any other client signs in as it did: the tokens in the JSON, and no
    // cookie
    plain.will_answer(Ok(plain.sign(&plain.claims("bob", "bob@example.org"))));
    let (status, set, _, signed) = plain
        .browser(
            "POST",
            "/api/v1/auth/exchange",
            &[],
            Some(json!({"code": "c", "code_verifier": VERIFIER, "redirect_uri": PAGE_CALLBACK})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{signed}");
    assert!(set.is_empty(), "{set:?}");
    assert!(signed["access_token"].is_string(), "{signed}");
}

/// A request refused as forged is a warning in the log, and says nothing of
/// who sent it, the session, the origin or the path, which hold ids.
#[tokio::test]
async fn a_forged_request_is_a_warning_with_nothing_personal() {
    use std::sync::{Arc, Mutex};

    use tracing_subscriber::layer::SubscriberExt as _;

    struct Lines(Arc<Mutex<Vec<(tracing::Level, String)>>>);
    struct Message(String);
    impl tracing::field::Visit for Message {
        fn record_debug(&mut self, _: &tracing::field::Field, value: &dyn std::fmt::Debug) {
            self.0.push_str(&format!("{value:?} "));
        }
    }
    impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Lines {
        fn on_event(
            &self,
            event: &tracing::Event<'_>,
            _: tracing_subscriber::layer::Context<'_, S>,
        ) {
            let mut said = Message(String::new());
            event.record(&mut said);
            self.0
                .lock()
                .unwrap()
                .push((*event.metadata().level(), said.0));
        }
    }

    let stack = stack().await;
    let set = stack.page_signs_in("ann", "ann@example.org").await;
    let cookies = cookie_header(&set);
    let told = Arc::new(Mutex::new(Vec::new()));
    // A test runs on one thread, so the lines of its requests are caught
    let _caught = tracing::subscriber::set_default(
        tracing_subscriber::registry().with(Lines(Arc::clone(&told))),
    );
    let (status, ..) = stack
        .browser(
            "POST",
            "/api/v1/characters",
            &[
                ("cookie", cookies.as_str()),
                ("origin", "https://elsewhere.example"),
            ],
            Some(json!({"system": "uugh", "name": "Ugg"})),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let told = told.lock().unwrap();
    let forged: Vec<_> = told
        .iter()
        .filter(|(_, said)| said.contains("was refused"))
        .collect();
    assert_eq!(forged.len(), 1, "{told:?}");
    let (level, said) = forged[0];
    assert_eq!(*level, tracing::Level::WARN);
    assert!(
        said.contains("POST request to /api/v1/characters"),
        "{said}"
    );
    for personal in ["ann", "elsewhere", "charming_session", "uugh", "Ugg"] {
        assert!(!said.contains(personal), "{personal} in: {said}");
    }
}

#[tokio::test]
async fn a_request_the_cookie_signs_in_must_come_from_the_page() {
    let stack = stack().await;
    let set = stack.page_signs_in("ann", "ann@example.org").await;
    let cookies = cookie_header(&set);
    let made = || Some(json!({"system": "uugh", "name": "Ugg"}));

    // A form or a script on another site: no `Charming-Page`, or the
    // browser says it came from elsewhere
    for headers in [
        vec![("cookie", cookies.as_str())],
        vec![
            ("cookie", cookies.as_str()),
            ("sec-fetch-site", "same-origin"),
        ],
        vec![
            ("cookie", cookies.as_str()),
            ("charming-page", "1"),
            ("sec-fetch-site", "cross-site"),
        ],
        vec![
            ("cookie", cookies.as_str()),
            ("charming-page", "1"),
            ("sec-fetch-site", "same-site"),
        ],
        vec![
            ("cookie", cookies.as_str()),
            ("charming-page", "1"),
            ("origin", "https://elsewhere.example"),
        ],
    ] {
        let (status, _, _, said) = stack
            .browser("POST", "/api/v1/characters", &headers, made())
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{headers:?}: {said}");
        assert!(
            said["error"].as_str().unwrap().contains("Charming's page")
                || said["error"]
                    .as_str()
                    .unwrap()
                    .contains("this server's own page"),
            "{said}"
        );
    }
    let (_, _, _, shelves) = stack
        .browser("GET", "/api/v1/characters", &[("cookie", &cookies)], None)
        .await;
    assert_eq!(shelves.to_string().matches("Ugg").count(), 0, "{shelves}");

    // The page's own: by `Sec-Fetch-Site`, or by `Origin` from a browser
    // which does not send it
    for headers in [
        vec![
            ("cookie", cookies.as_str()),
            ("charming-page", "1"),
            ("sec-fetch-site", "same-origin"),
        ],
        vec![
            ("cookie", cookies.as_str()),
            ("charming-page", "1"),
            ("origin", "https://charming.test"),
        ],
        vec![("cookie", cookies.as_str()), ("charming-page", "1")],
    ] {
        let (status, _, _, said) = stack
            .browser("POST", "/api/v1/characters", &headers, made())
            .await;
        assert_eq!(status, StatusCode::CREATED, "{headers:?}: {said}");
    }

    // A token in `Authorization` wins over the cookie, and needs no proof,
    // as no other site can send it
    let bob = stack.sign_in("bob", "bob@example.org").await;
    let bearer = format!("Bearer {bob}");
    let (status, _, _, said) = stack
        .browser(
            "POST",
            "/api/v1/characters",
            &[("cookie", &cookies), ("authorization", &bearer)],
            made(),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{said}");
    let (_, _, _, me) = stack
        .browser(
            "GET",
            "/api/v1/me",
            &[("cookie", &cookies), ("authorization", &bearer)],
            None,
        )
        .await;
    assert_eq!(me["user"]["id"], "bob");
}

#[tokio::test]
async fn the_page_refreshes_by_its_cookie_and_signing_out_takes_the_cookies_away() {
    let stack = stack().await;
    let set = stack.page_signs_in("ann", "ann@example.org").await;
    let page = |cookies: &str| {
        vec![
            ("cookie".to_string(), cookies.to_string()),
            ("charming-page".to_string(), "1".to_string()),
            ("sec-fetch-site".to_string(), "same-origin".to_string()),
        ]
    };
    let send = |method: &'static str, path: &'static str, headers: Vec<(String, String)>, body| {
        let stack = &stack;
        async move {
            let refs: Vec<(&str, &str)> = headers
                .iter()
                .map(|(n, v)| (n.as_str(), v.as_str()))
                .collect();
            stack.browser(method, path, &refs, body).await
        }
    };

    // The session runs out: the browser drops its cookie, and the refresh
    // token alone is sent, which `/auth` says can be refreshed
    stack.pass_time(SESSION_SECONDS);
    let refresh_only = format!(
        "charming_refresh={}",
        set_value(&set, "charming_refresh").unwrap()
    );
    let (_, _, _, auth) = send("GET", "/api/v1/auth", page(&refresh_only), None).await;
    assert_eq!(auth["can_refresh"], true, "{auth}");
    assert!(auth.get("user").is_none(), "{auth}");
    // An old session sent as well is refused, and left for its `Max-Age`
    // to end, as taking it away could race a refresh's new one
    let (status, cleared, _, _) = send("GET", "/api/v1/me", page(&cookie_header(&set)), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(cleared.is_empty(), "{cleared:?}");

    // A refresh with no body's token takes the cookie's
    let mut claims = stack.claims("ann", "ann@example.org");
    claims["exp"] = json!(NOW_SECONDS + SESSION_SECONDS + 600);
    stack.will_answer(Ok(stack.sign(&claims)));
    let (status, renewed, _, said) = send(
        "POST",
        "/api/v1/auth/refresh",
        page(&refresh_only),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert!(said.get("access_token").is_none(), "{said}");
    assert_eq!(said["user"]["id"], "ann");
    let form = stack.script.lock().unwrap().forms.last().unwrap().clone();
    assert_eq!(form["grant_type"], "refresh_token");
    assert_eq!(renewed.len(), 3, "{renewed:?}");
    let cookies = cookie_header(&renewed);
    let (status, _, _, _) = send("GET", "/api/v1/me", page(&cookies), None).await;
    assert_eq!(status, StatusCode::OK);
    // Not from another site, though: a refresh changes the session
    let (status, _, _, _) = send(
        "POST",
        "/api/v1/auth/refresh",
        vec![("cookie".into(), cookies.clone())],
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    // Nothing to refresh is a session to sign in again for
    let (status, _, _, said) =
        send("POST", "/api/v1/auth/refresh", page(""), Some(json!({}))).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{said}");

    // Signing out ends the sessions and takes both cookies away
    let (status, cleared, _, said) =
        send("POST", "/api/v1/auth/sign-out", page(&cookies), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let mut names: Vec<&str> = cleared
        .iter()
        .map(|c| {
            assert!(c.contains("; Max-Age=0"), "{c}");
            c.split('=').next().unwrap()
        })
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["charming_help", "charming_refresh", "charming_session"]
    );
    // A cookie kept anyway is no use, and its refresh is refused, which
    // takes the cookies away again
    let (status, _, _, _) = send("GET", "/api/v1/me", page(&cookies), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    stack.will_answer(Ok(stack.sign(&claims)));
    let (status, cleared, _, _) = send(
        "POST",
        "/api/v1/auth/refresh",
        page(&cookies),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(cleared.len(), 3, "{cleared:?}");
    // And signing out with a session already ended still takes them away
    let (status, cleared, _, _) = send("POST", "/api/v1/auth/sign-out", page(&cookies), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(cleared.len(), 3, "{cleared:?}");
}

/// The provider refuses to renew a sign-in whose session still holds, as Dex
/// does once its user has signed in on another device: the session is left,
/// and good for the rest of its hour. The cookies go once it has run out.
#[tokio::test]
async fn a_refused_refresh_leaves_a_session_which_still_holds() {
    let stack = stack().await;
    let set = stack.page_signs_in("ann", "ann@example.org").await;
    let cookies = cookie_header(&set);
    let page = |cookies| {
        [
            ("cookie", cookies),
            ("charming-page", "1"),
            ("sec-fetch-site", "same-origin"),
        ]
    };
    // As the page's model does by itself, half way through the hour
    stack.pass_time(SESSION_SECONDS / 2);
    stack.will_answer(Err("invalid_request"));
    let refresh = "/api/v1/auth/refresh";
    let (status, set_now, _, said) = stack
        .browser("POST", refresh, &page(cookies.as_str()), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{said}");
    assert!(set_now.is_empty(), "{set_now:?}");
    let (status, _, _, said) = stack
        .browser("GET", "/api/v1/me", &page(cookies.as_str()), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");

    // Run out, whether the browser still sends the session or has dropped it
    stack.pass_time(SESSION_SECONDS / 2);
    let refresh_only = format!(
        "charming_refresh={}",
        set_value(&set, "charming_refresh").unwrap()
    );
    for kept in [cookies.as_str(), refresh_only.as_str()] {
        let (status, cleared, _, _) = stack
            .browser("POST", refresh, &page(kept), Some(json!({})))
            .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(cleared.len(), 3, "{cleared:?}");
        assert!(cleared.iter().all(|c| c.contains("; Max-Age=0")));
    }
}
