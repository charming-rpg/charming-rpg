//! A theme's files, served from the content folder as art is (see Themes in
//! DSL.md): a stylesheet kept to the sheets which use it, a picture checked
//! to be only a picture.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

use charming_rpg_engine::storage::FixedClock;
use charming_rpg_server::{Config, Worlds, router};

async fn get(app: &axum::Router, path: &str) -> (StatusCode, String, String) {
    let answer = app
        .clone()
        .oneshot(Request::get(path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = answer.status();
    let kind = answer
        .headers()
        .get("content-type")
        .map(|v| v.to_str().unwrap().to_string())
        .unwrap_or_default();
    let body = answer.into_body().collect().await.unwrap().to_bytes();
    (status, kind, String::from_utf8_lossy(&body).into_owned())
}

#[tokio::test]
async fn theme_files_are_served_checked_and_scoped() {
    let dir = tempfile::tempdir().unwrap();
    let content = dir.path().join("content");
    let shared = content.join("themes/plain");
    let own = content.join("systems/s/theme");
    std::fs::create_dir_all(&shared).unwrap();
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(
        shared.join("theme.charmrpg"),
        "theme \"plain\" {\n  css = \"plain.css\"\n}\n",
    )
    .unwrap();
    std::fs::write(
        shared.join("plain.css"),
        "--paper: white;\n.sheet-stat { color: red; }\n",
    )
    .unwrap();
    std::fs::write(shared.join("good.svg"), "<svg><g id=\"a\"/></svg>").unwrap();
    std::fs::write(shared.join("bad.svg"), "<svg><script>x()</script></svg>").unwrap();
    std::fs::write(shared.join("escape.css"), "} body { display: none }").unwrap();
    std::fs::write(
        content.join("systems/s/system.charmrpg"),
        "system \"s\" {\n  name    = \"S\"\n  version = \"1\"\n}\n",
    )
    .unwrap();
    std::fs::write(
        own.join("theme.charmrpg"),
        "theme \"mine\" {\n  extends = \"plain\"\n  css     = \"mine.css\"\n}\n",
    )
    .unwrap();
    std::fs::write(own.join("mine.css"), ".sheet-row { color: blue; }\n").unwrap();
    let worlds = Worlds::new(Config {
        content,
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
    .unwrap();
    let app = router(Arc::new(worlds));

    let (status, kind, css) = get(&app, "/api/v1/themes/plain/plain.css").await;
    assert_eq!(status, StatusCode::OK);
    assert!(kind.starts_with("text/css"));
    assert!(
        css.starts_with(".sheet[data-themes~=\"plain\"] {\n--paper: white;"),
        "{css}"
    );
    assert!(css.trim_end().ends_with('}'));

    let (status, kind, svg) = get(&app, "/api/v1/themes/plain/good.svg").await;
    assert_eq!((status, kind.as_str()), (StatusCode::OK, "image/svg+xml"));
    assert!(svg.contains("id=\"a\""));
    // Opened on its own, nothing in a theme's file runs or loads (see What
    // players send in BACKLOG.md)
    for path in [
        "/api/v1/themes/plain/good.svg",
        "/api/v1/themes/plain/plain.css",
    ] {
        let answer = app
            .clone()
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(answer.headers()["x-content-type-options"], "nosniff");
        assert_eq!(
            answer.headers()["content-security-policy"],
            "default-src 'none'; style-src 'unsafe-inline'; sandbox",
            "{path}"
        );
    }

    // A game system's own theme is kept to its own name.
    let (status, _, css) = get(&app, "/api/v1/systems/s/theme/mine.css").await;
    assert_eq!(status, StatusCode::OK);
    assert!(css.starts_with(".sheet[data-themes~=\"mine\"] {"), "{css}");

    // What is not only a picture or a style, or not a theme's file, is not
    // served.
    for path in [
        "/api/v1/themes/plain/bad.svg",
        "/api/v1/themes/plain/escape.css",
        "/api/v1/themes/plain/theme.charmrpg",
        "/api/v1/themes/plain/..%2Ftheme.charmrpg",
        "/api/v1/themes/Plain/plain.css",
        "/api/v1/themes/nothing/plain.css",
    ] {
        let status = get(&app, path).await.0;
        assert!(status.is_client_error(), "{path}: {status}");
    }
}
