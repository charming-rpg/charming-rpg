//! What the page measured, sent back (see What the page sends in
//! docs/server/api-server.md): taken from whoever may use the server or a world, answered
//! `204` whether a collector is named or not, a batch too large or too long
//! refused, and no more than 30 a minute from one sender. What is kept of a
//! batch, and the metrics and log lines it becomes, are tested beside the
//! code, in `src/api/telemetry.rs`.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use charming_rpg_engine::storage::FixedClock;
use charming_rpg_server::{Config, Worlds, router};

mod support;

const SERVER_TOKEN: &str = "the server's token, long enough to keep";

fn server(server_token: Option<&str>) -> (Router, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let worlds = Worlds::new(Config {
        content: support::content(),
        worlds: dir.path().join("worlds"),
        idle: None,
        clock: Arc::new(|| Box::new(FixedClock(0))),
        server_token: server_token.map(String::from),
        oidc: None,
        tls: None,
        discord: charming_rpg_server::DiscordPosting::Off,
        files: charming_rpg_server::FilesConfig::default(),
        limits: Default::default(),
    })
    .unwrap();
    (router(Arc::new(worlds)), dir)
}

/// What the server answers, and what it said, if anything.
async fn send(
    router: &Router,
    uri: &str,
    token: Option<&str>,
    body: String,
) -> (StatusCode, Option<String>, Value) {
    let mut request = Request::builder()
        .method("POST")
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    let answer = router
        .clone()
        .oneshot(request.body(Body::from(body)).unwrap())
        .await
        .unwrap();
    let status = answer.status();
    let retry = answer
        .headers()
        .get(header::RETRY_AFTER)
        .map(|v| v.to_str().unwrap().to_string());
    let bytes = answer.into_body().collect().await.unwrap().to_bytes();
    let said = if bytes.is_empty() {
        Value::Null
    } else {
        support::answer(&bytes)
    };
    (status, retry, said)
}

/// A batch as the page sends it: a choice in the character maker, a map
/// opened, a long task, a request sent again, and a screen not drawn.
fn good() -> String {
    json!({
        "waits": [{ "kind": "maker.choice", "ms": 412 }, { "kind": "map", "ms": 1310 }],
        "long_tasks": [{ "screen": "maker", "ms": 230 }],
        "resent": [{ "why": "timeout", "times": 1 }],
        "loads": [{ "ms": 1840 }],
        "failures": [{ "kind": "draw", "level": "error", "message": "x is undefined", "at": "play.js:712:9", "times": 2 }],
    })
    .to_string()
}

#[tokio::test]
async fn a_batch_is_taken_from_whoever_may_use_the_server_or_a_world() {
    let (router, _dir) = server(Some(SERVER_TOKEN));
    let (status, _, said) = send(&router, "/api/v1/telemetry", Some(SERVER_TOKEN), good()).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{said}");
    assert_eq!(said, Value::Null, "a 204 says nothing");

    // Nobody let in is refused before the body is read
    let (status, _, said) = send(&router, "/api/v1/telemetry", None, good()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{said}");
    let (status, _, said) = send(&router, "/api/v1/telemetry", Some("nobody's"), good()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{said}");

    // A world's token, for a page which plays it with no one signed in, at
    // the world's own address, and only there
    let made = json!({ "id": "bonk", "system": "uugh", "scenario": "morning_bonk", "seed": 1 });
    let request = Request::post("/api/v1/worlds")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {SERVER_TOKEN}"))
        .body(Body::from(made.to_string()))
        .unwrap();
    let answer = router.clone().oneshot(request).await.unwrap();
    assert_eq!(answer.status(), StatusCode::CREATED);
    let bytes = answer.into_body().collect().await.unwrap().to_bytes();
    let made = support::answer(&bytes);
    let player = made["tokens"]["player"].as_str().unwrap();
    let world = "/api/v1/worlds/bonk/telemetry";
    let (status, _, said) = send(&router, world, Some(player), good()).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{said}");
    let (status, _, said) = send(&router, "/api/v1/telemetry", Some(player), good()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{said}");
    let (status, _, said) = send(&router, world, None, good()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{said}");
    let elsewhere = "/api/v1/worlds/nowhere/telemetry";
    let (status, _, said) = send(&router, elsewhere, Some(player), good()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{said}");
}

#[tokio::test]
async fn a_server_which_needs_no_token_takes_one_from_anyone() {
    let (router, _dir) = server(None);
    let (status, _, said) = send(&router, "/api/v1/telemetry", None, good()).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{said}");
}

/// Kinds it does not know, and times out of range, are dropped, and the
/// rest taken; a batch which is not one, too long or too large is refused.
#[tokio::test]
async fn what_is_not_known_is_dropped_and_what_is_wrong_refused() {
    let (router, _dir) = server(Some(SERVER_TOKEN));
    let post = |body: String| send(&router, "/api/v1/telemetry", Some(SERVER_TOKEN), body);
    let unknown = json!({
        "waits": [{ "kind": "Bob the wizard's sheet", "ms": 10 }, { "kind": "map", "ms": 99_999_999 }],
        "failures": [{ "kind": "crash", "level": "error", "message": "no" }],
        "newer": true,
    });
    let (status, _, said) = post(unknown.to_string()).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{said}");

    let (status, _, said) = post("{ not json".into()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    // Whole milliseconds, never a fraction or less than none
    let (status, _, said) =
        post(json!({ "waits": [{ "kind": "map", "ms": 1.5 }] }).to_string()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    let (status, _, said) = post(json!({ "loads": [{ "ms": -3 }] }).to_string()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");

    let many: Vec<Value> = (0..101)
        .map(|_| json!({ "kind": "map", "ms": 5 }))
        .collect();
    let (status, _, said) = post(json!({ "waits": many }).to_string()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(
        said["error"].as_str().unwrap().contains("at most 100"),
        "{said}"
    );

    let long = "x".repeat(40 * 1024);
    let large = json!({ "failures": [{ "kind": "error", "level": "error", "message": long }] });
    let (status, _, said) = post(large.to_string()).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE, "{said}");
}

#[tokio::test]
async fn no_more_than_thirty_batches_a_minute_are_taken_from_one_sender() {
    let (router, _dir) = server(Some(SERVER_TOKEN));
    for n in 1..=30 {
        let (status, _, said) =
            send(&router, "/api/v1/telemetry", Some(SERVER_TOKEN), good()).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "batch {n}: {said}");
    }
    let (status, retry, said) =
        send(&router, "/api/v1/telemetry", Some(SERVER_TOKEN), good()).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{said}");
    assert_eq!(retry.as_deref(), Some("60"));
    assert!(
        said["error"].as_str().unwrap().contains("30 batches"),
        "{said}"
    );
}

/// On a server which needs no token, each page's batches are counted
/// apart, by the id it sends: one page sending too many does not stop
/// another's. They were all counted as one, so a dozen players lost some.
#[tokio::test]
async fn a_server_which_needs_no_token_counts_each_page_apart() {
    let (router, _dir) = server(None);
    let from = |sender: &str| {
        let mut batch: Value = serde_json::from_str(&good()).unwrap();
        batch["sender"] = json!(sender);
        batch.to_string()
    };
    let ann = "0123456789abcdef0123456789abcdef";
    let bob = "fedcba9876543210fedcba9876543210";
    for n in 1..=30 {
        let (status, _, said) = send(&router, "/api/v1/telemetry", None, from(ann)).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "batch {n}: {said}");
    }
    let (status, _, said) = send(&router, "/api/v1/telemetry", None, from(ann)).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{said}");
    let (status, _, said) = send(&router, "/api/v1/telemetry", None, from(bob)).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{said}");
}
