//! The page and the guides, served.

use super::*;

/// The answer to an unauthenticated GET, as its status, headers and text.
async fn fetch_page(server: &Server, uri: &str) -> (StatusCode, axum::http::HeaderMap, String) {
    let response = server
        .router
        .clone()
        .oneshot(Request::get(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let (parts, body) = response.into_parts();
    let bytes = body.collect().await.unwrap().to_bytes();
    (
        parts.status,
        parts.headers,
        String::from_utf8_lossy(&bytes).into_owned(),
    )
}

#[tokio::test]
async fn the_web_page_is_served_without_a_token() {
    let server = server_with_token(content(), tempfile::tempdir().unwrap(), Some(SERVER_TOKEN));
    for (uri, kind) in [
        ("/", "text/html; charset=utf-8"),
        ("/app.js", "text/javascript; charset=utf-8"),
        ("/creation.js", "text/javascript; charset=utf-8"),
        ("/engine.js", "text/javascript; charset=utf-8"),
        ("/map.js", "text/javascript; charset=utf-8"),
        ("/signin.js", "text/javascript; charset=utf-8"),
        ("/library.js", "text/javascript; charset=utf-8"),
        ("/world.js", "text/javascript; charset=utf-8"),
        ("/actions.js", "text/javascript; charset=utf-8"),
        ("/listen.js", "text/javascript; charset=utf-8"),
        ("/dialogs.js", "text/javascript; charset=utf-8"),
        ("/people.js", "text/javascript; charset=utf-8"),
        ("/lists.js", "text/javascript; charset=utf-8"),
        ("/explain.js", "text/javascript; charset=utf-8"),
        ("/play.js", "text/javascript; charset=utf-8"),
        ("/table.js", "text/javascript; charset=utf-8"),
        ("/entities.js", "text/javascript; charset=utf-8"),
        ("/asks.js", "text/javascript; charset=utf-8"),
        ("/askrequests.js", "text/javascript; charset=utf-8"),
        ("/statuses.js", "text/javascript; charset=utf-8"),
        ("/fights.js", "text/javascript; charset=utf-8"),
        ("/panels.js", "text/javascript; charset=utf-8"),
        ("/windows.js", "text/javascript; charset=utf-8"),
        ("/model.js", "text/javascript; charset=utf-8"),
        ("/sheet.js", "text/javascript; charset=utf-8"),
        ("/picker.js", "text/javascript; charset=utf-8"),
        ("/markdown.js", "text/javascript; charset=utf-8"),
        ("/words.js", "text/javascript; charset=utf-8"),
        ("/prose.js", "text/javascript; charset=utf-8"),
        ("/style.css", "text/css; charset=utf-8"),
        ("/backdrop.webp", "image/webp"),
    ] {
        let (status, headers, _) = fetch_page(&server, uri).await;
        assert_eq!(status, StatusCode::OK, "{uri}");
        assert_eq!(headers["content-type"], kind, "{uri}");
        assert_eq!(headers["x-content-type-options"], "nosniff", "{uri}");
        assert_eq!(headers["referrer-policy"], "no-referrer", "{uri}");
        let policy = headers["content-security-policy"].to_str().unwrap();
        assert!(policy.contains("default-src 'none'"), "{policy}");
        assert!(policy.contains("connect-src 'self'"), "{policy}");
    }
    let (_, headers, page) = fetch_page(&server, "/").await;
    assert_eq!(headers["cache-control"], "no-cache");
    // Nothing goes into an HTML sink as a string, and the one policy the
    // page may make is its own, for its workers' addresses (see The page's
    // security policy in docs/page/module.md); its scripts, as workers, are held so too
    for uri in ["/", "/model.js", "/previews.js"] {
        let (_, headers, _) = fetch_page(&server, uri).await;
        let policy = headers["content-security-policy"].to_str().unwrap();
        assert!(
            policy.contains("; require-trusted-types-for 'script'; trusted-types charming"),
            "{uri}: {policy}"
        );
    }
    // Every script and stylesheet the page names is one of its own files,
    // named by its stamp, relative to the page's `<base>`: one with no stamp
    // is not served. The modules are named by the import map, where each
    // plain name is given its stamp
    assert!(page.contains(r#"<base href="/">"#), "{page}");
    let named: Vec<&str> = page
        .split("src=\"")
        .skip(1)
        .chain(page.split("href=\"").skip(1))
        .chain(page.split("\":\"").skip(1))
        .filter_map(|rest| rest.split('"').next())
        .filter(|path| path.contains(".js") || path.contains(".css"))
        .collect();
    assert!(named.len() >= 6, "{named:?}");
    for path in named {
        assert!(path.contains("?v="), "{path} has no stamp");
        assert!(
            !path.starts_with('/'),
            "{path} is not relative to the page's <base>"
        );
    }
    // Each file is named by its stamp, and kept for good by that name, but
    // checked each time by its bare name (see The page and the module in docs/page/module.md)
    let app = page
        .split(r#""./app.js":"./"#)
        .find_map(|s| s.strip_prefix("app.js?v="))
        .and_then(|s| s.split('"').next())
        .unwrap_or_else(|| panic!("{page}"));
    assert_eq!(app.len(), 16, "{page}");
    assert!(page.contains(r#"href="style.css?v="#), "{page}");
    let (_, headers, _) = fetch_page(&server, &format!("/app.js?v={app}")).await;
    assert_eq!(
        headers["cache-control"],
        "public, max-age=31536000, immutable"
    );
    let (_, headers, _) = fetch_page(&server, "/app.js").await;
    assert_eq!(headers["cache-control"], "no-cache");
    // A stamp it no longer has is refused, so a page from before an upgrade
    // is not given today's file, and the page and every answer of the API
    // say which build they are, for a page to see it was left behind
    let (status, headers, _) = fetch_page(&server, "/app.js?v=0123456789abcdef").await;
    assert_eq!(status, StatusCode::GONE);
    assert_eq!(headers["cache-control"], "no-store");
    let build = page
        .split(r#"<meta name="charming-build" content=""#)
        .nth(1)
        .and_then(|s| s.split('"').next())
        .unwrap_or_else(|| panic!("{page}"));
    let (_, headers, _) = fetch_page(&server, "/api/v1/version").await;
    assert_eq!(headers["charming-build"], build);
}

/// A server under a path, e.g. behind a proxy at `/charming`: the page and
/// the API are there, the page's `<base>` says so, the root and the bare path
/// send the browser to it, and nothing else is served (see `charming-rpg serve`
/// in docs/server/command-line.md).
#[tokio::test]
async fn a_server_under_a_path_serves_everything_there() {
    let plain = server_with_token(content(), tempfile::tempdir().unwrap(), Some(SERVER_TOKEN));
    let server = Server {
        router: charming_rpg_server::under(plain.router.clone(), "/charming"),
        ..plain
    };
    for uri in ["/charming/", "/charming/auth/callback?code=1&state=2"] {
        let (status, _, page) = fetch_page(&server, uri).await;
        assert_eq!(status, StatusCode::OK, "{uri}");
        assert!(
            page.contains(r#"<base href="/charming/">"#),
            "{uri}: {page}"
        );
    }
    let (status, headers, _) = fetch_page(&server, "/charming/app.js").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["content-type"], "text/javascript; charset=utf-8");
    let (status, _, version) = fetch_page(&server, "/charming/api/v1/version").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        version.contains(charming_rpg_server::API_VERSION),
        "{version}"
    );
    for uri in ["/", "/charming"] {
        let (status, headers, _) = fetch_page(&server, uri).await;
        assert!(status.is_redirection(), "{uri}: {status}");
        assert_eq!(headers["location"], "/charming/", "{uri}");
    }
    for uri in [
        "/api/v1/version",
        "/app.js",
        "/charmingx/",
        "/other/charming/",
    ] {
        let (status, _, _) = fetch_page(&server, uri).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
    }
}

/// Charming's icon (see The tab's icon in docs/page/playing.md): the page and
/// the guides name it relative to their `<base>`, and each file is served
/// there, with no token, under a path too, as an image.
#[tokio::test]
async fn the_icon_is_served_where_the_page_names_it() {
    let plain = server_with_token(content(), tempfile::tempdir().unwrap(), Some(SERVER_TOKEN));
    let server = Server {
        router: charming_rpg_server::under(plain.router.clone(), "/charming"),
        ..plain
    };
    let (_, _, page) = fetch_page(&server, "/charming/").await;
    let (_, _, guide) = fetch_page(&server, "/charming/help/start").await;
    for (file, kind) in [
        ("icon.svg", "image/svg+xml"),
        ("icon-32.png", "image/png"),
        ("icon-180.png", "image/png"),
    ] {
        assert!(
            page.contains(&format!(r#"href="{file}""#)),
            "{file}: {page}"
        );
        let (status, headers, body) = fetch_page(&server, &format!("/charming/{file}")).await;
        assert_eq!(status, StatusCode::OK, "{file}");
        assert_eq!(headers["content-type"], kind, "{file}");
        assert!(!body.is_empty(), "{file}");
    }
    assert!(guide.contains(r#"href="icon.svg""#), "{guide}");
    assert!(!page.contains(r#"href="data:,""#), "{page}");
    let (status, _, _) = fetch_page(&server, "/icon.svg").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

/// The guides (see Guides in docs/page/module.md): each served as a page of its own, with
/// no token, under the page's policy and its stylesheet, relative to the
/// path the server is served under; each link to a guide reaches one, at a
/// heading it has; and nothing in them runs.
#[tokio::test]
async fn the_guides_are_served_and_their_links_reach_them() {
    let plain = server_with_token(content(), tempfile::tempdir().unwrap(), Some(SERVER_TOKEN));
    let guides = [
        "start", "player", "gm", "design", "workshop", "maps", "language", "engine", "page",
        "server", "cookbook", "glossary",
    ];
    let mut pages = Vec::new();
    for guide in guides {
        let (status, headers, page) = fetch_page(&plain, &format!("/help/{guide}")).await;
        assert_eq!(status, StatusCode::OK, "{guide}");
        assert_eq!(headers["content-type"], "text/html; charset=utf-8");
        assert_eq!(headers["x-content-type-options"], "nosniff");
        let policy = headers["content-security-policy"].to_str().unwrap();
        assert!(policy.contains("default-src 'none'"), "{policy}");
        assert!(policy.contains("script-src 'self'"), "{policy}");
        assert!(page.contains(r#"<base href="/">"#), "{guide}");
        assert!(page.contains(r#"href="style.css?v="#), "{guide}");
        assert!(
            page.contains(&format!(r#"<a href="help/{guide}" aria-current="page">"#)),
            "{guide}: its own guide is marked in the list"
        );
        // Nothing which runs, or styles itself, as the policy would refuse
        let lower = page.to_lowercase();
        for refused in ["<script", "<style", "javascript:", "<img", "<iframe"] {
            assert!(!lower.contains(refused), "{guide} has {refused:?}");
        }
        for tag in lower.split('<').skip(1).filter_map(|t| t.split('>').next()) {
            let handler = tag
                .split_whitespace()
                .skip(1)
                .any(|a| a.starts_with("on") || a.starts_with("style="));
            assert!(!handler, "{guide} has <{tag}>");
        }
        pages.push((guide, page));
    }
    let (status, _, first) = fetch_page(&plain, "/help").await;
    assert_eq!(status, StatusCode::OK);
    assert!(first.contains(r#"<a href="help/start" aria-current="page">"#));
    let (status, _, said) = fetch_page(&plain, "/help/nothing").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(said.contains("no guide"), "{said}");
    // Each link in a guide is to a guide, a heading of one, the page, or
    // the web; a guide or a heading it names is there
    let ids = |page: &str| -> Vec<String> {
        page.split(" id=\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .map(String::from)
            .collect()
    };
    let mut followed = 0;
    for (guide, page) in &pages {
        // The guide, and its contents where it has them
        let body = page.split("</header>").nth(1).unwrap_or_default();
        for href in body
            .split("href=\"")
            .skip(1)
            .filter_map(|r| r.split('"').next())
        {
            if href.starts_with("https://") {
                continue;
            }
            let (path, heading) = href.split_once('#').unwrap_or((href, ""));
            let target = if path.is_empty() {
                *guide
            } else {
                path.strip_prefix("help/")
                    .unwrap_or_else(|| panic!("{guide}: {href} is not to a guide"))
            };
            let (_, to) = pages
                .iter()
                .find(|(g, _)| *g == target)
                .unwrap_or_else(|| panic!("{guide}: {href} names no guide"));
            if !heading.is_empty() {
                assert!(
                    ids(to).iter().any(|id| id == heading),
                    "{guide}: {href} names no heading of {target}; it has {:?}",
                    ids(to)
                );
            }
            followed += 1;
        }
    }
    assert!(followed >= 6, "the guides link to each other");
    // Under a path, their addresses are there too
    let server = Server {
        router: charming_rpg_server::under(plain.router.clone(), "/charming"),
        ..plain
    };
    let (status, _, page) = fetch_page(&server, "/charming/help/start").await;
    assert_eq!(status, StatusCode::OK);
    assert!(page.contains(r#"<base href="/charming/">"#), "{page}");
}

#[test]
fn a_base_path_is_a_plain_path() {
    use charming_rpg_server::base_path;
    assert_eq!(base_path("").unwrap(), "");
    assert_eq!(base_path("/").unwrap(), "");
    assert_eq!(base_path("/charming").unwrap(), "/charming");
    assert_eq!(base_path("/charming/").unwrap(), "/charming");
    assert_eq!(
        base_path("/games/charming-1.0").unwrap(),
        "/games/charming-1.0"
    );
    for bad in ["charming", "/char ming", "/a//b", "/../x", "/a\"b", "/<x>"] {
        assert!(base_path(bad).is_err(), "{bad}");
    }
}

/// The module, if it was built, is the same gzipped as plain, and is gzipped
/// only when asked (see `scripts/build-module.sh`).
#[tokio::test]
async fn the_engine_module_and_the_pages_files_are_compressed_as_a_browser_accepts() {
    use std::io::Read;
    let server = server();
    let fetch = |path: &'static str, encoding: Option<&'static str>| {
        let router = server.router.clone();
        async move {
            let mut request = Request::get(path);
            if let Some(encoding) = encoding {
                request = request.header("accept-encoding", encoding);
            }
            let response = router
                .oneshot(request.body(Body::empty()).unwrap())
                .await
                .unwrap();
            let (parts, body) = response.into_parts();
            (parts, body.collect().await.unwrap().to_bytes())
        }
    };
    let unzipped = |body: &[u8]| {
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(body)
            .read_to_end(&mut out)
            .unwrap();
        out
    };
    let unbrotlied = |body: &[u8]| {
        let mut out = Vec::new();
        brotli::Decompressor::new(body, 4096)
            .read_to_end(&mut out)
            .unwrap();
        out
    };

    // A page's script, and the page's policy with it, however it is sent
    let (plain, plain_body) = fetch("/app.js", None).await;
    assert_eq!(plain.status, StatusCode::OK);
    assert_eq!(plain.headers.get("content-encoding"), None);
    let (gzipped, gzipped_body) = fetch("/app.js", Some("gzip, deflate")).await;
    assert_eq!(gzipped.headers["content-encoding"], "gzip");
    assert_eq!(unzipped(&gzipped_body), plain_body);
    let (brotli, brotli_body) = fetch("/app.js", Some("gzip, deflate, br, zstd")).await;
    assert_eq!(brotli.headers["content-encoding"], "br");
    assert_eq!(brotli.headers["vary"], "accept-encoding");
    assert!(
        brotli.headers["content-type"]
            .to_str()
            .unwrap()
            .starts_with("text/javascript")
    );
    assert!(brotli.headers.contains_key("content-security-policy"));
    assert!(brotli_body.len() < gzipped_body.len());
    assert_eq!(unbrotlied(&brotli_body), plain_body);

    // The engine is two modules, and the name it had is gone
    let (gone, _) = fetch("/engine.wasm", None).await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
    for path in ["/creation.wasm", "/maps.wasm"] {
        let (plain, plain_body) = fetch(path, None).await;
        if plain.status == StatusCode::NOT_FOUND {
            // Not built, so nothing to send.
            continue;
        }
        assert_eq!(plain.status, StatusCode::OK);
        assert_eq!(plain.headers.get("content-encoding"), None);
        assert!(plain_body.starts_with(b"\0asm"));
        let (gzipped, gzipped_body) = fetch(path, Some("gzip, deflate")).await;
        assert_eq!(gzipped.status, StatusCode::OK);
        assert_eq!(gzipped.headers["content-encoding"], "gzip");
        assert_eq!(gzipped.headers["content-type"], "application/wasm");
        assert_eq!(gzipped.headers["vary"], "accept-encoding");
        assert!(gzipped_body.len() < plain_body.len() / 2);
        assert_eq!(unzipped(&gzipped_body), plain_body);
        let (brotli, brotli_body) = fetch(path, Some("gzip, deflate, br, zstd")).await;
        assert_eq!(brotli.headers["content-encoding"], "br");
        assert_eq!(brotli.headers["content-type"], "application/wasm");
        assert!(brotli_body.len() < gzipped_body.len());
        assert_eq!(unbrotlied(&brotli_body), plain_body);
    }
}

#[tokio::test]
async fn the_web_page_leaves_api_errors_as_json() {
    let server = server();
    let (status, _, text) = fetch_page(&server, "/no/such/page").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let error: Value = serde_json::from_str(&text).unwrap();
    assert!(error["error"].as_str().unwrap().contains("/api/v1"));
}

#[tokio::test]
async fn the_web_page_knows_no_game_and_shows_text_as_text() {
    let server = server();
    // Every script the page names, by its stamp: those it loads, and the
    // modules its import map names
    let (_, _, page) = fetch_page(&server, "/").await;
    let mut texts = vec![("the page".to_string(), page.clone())];
    let mut paths: Vec<&str> = page
        .split('"')
        .filter(|s| s.contains(".js?v="))
        .map(|s| s.trim_start_matches("./").split('?').next().unwrap())
        .collect();
    paths.sort_unstable();
    paths.dedup();
    for path in paths {
        let path = format!("/{path}");
        let path = path.as_str();
        let (_, _, script) = fetch_page(&server, path).await;
        // Others' code, as published, sets HTML only for what asks it to,
        // which the page's own never does
        let ours = !path.starts_with("/vendor/");
        let refused = ["innerHTML", "outerHTML", "insertAdjacentHTML", "eval("];
        let refused = if ours { &refused[..] } else { &refused[3..] };
        for word in refused {
            assert!(!script.contains(word), "{path} has {word}");
        }
        if ours {
            assert!(!script.contains("dangerouslySetInnerHTML"), "{path}");
        }
        texts.push((path.to_string(), script));
    }
    assert!(texts.len() > 20, "{} scripts", texts.len());
    for (name, text) in &texts {
        let lower = text.to_lowercase();
        for word in ["uugh", "bonk", "bunny", "rabbit"] {
            assert!(!lower.contains(word), "{name} mentions {word}");
        }
    }
}
