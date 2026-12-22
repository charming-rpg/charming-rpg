//! Malformed and out-of-order requests to the API (see Tests from generated input in
//! docs/DEVELOPERS.md), through the router, with no port. Each
//! route in the router is sent what it is not meant for: no token, a wrong
//! one, one of the wrong role, a body of the wrong shape, ids which are
//! nothing, and requests in no sensible order. Whatever is sent:
//!
//! * the answer is never a server error, and is JSON
//! * a request refused (`4xx`) says why, in `error`
//! * a request refused changes nothing in the world's file
//!
//! `CHARMING_FUZZ_CASES` and `CHARMING_FUZZ_SEED` make a longer run by hand.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

#[path = "../../charming-rpg-dsl/tests/support/mod.rs"]
mod fuzz;
mod support;

use std::path::Path;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use charming_rpg_engine::storage::FixedClock;
use charming_rpg_server::{Config, Worlds, router};

use fuzz::{Rng, cases, seed};

/// A server's token, long enough to be one.
const SERVER_TOKEN: &str = "the server's token, long enough to keep";

/// A route of the router: a method, and its path with `{names}` for what
/// varies.
#[derive(Clone, Debug)]
struct Route {
    method: &'static str,
    path: String,
}

/// The routes under a world, read from where the router is made, so a route
/// added is fuzzed with no change here.
fn routes() -> Vec<Route> {
    let source =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/api/routes.rs"))
            .unwrap();
    let mut found = Vec::new();
    for chunk in source.split(".route(").skip(1) {
        let Some(open) = chunk.find('"') else {
            continue;
        };
        let Some(len) = chunk[open + 1..].find('"') else {
            continue;
        };
        let path = &chunk[open + 1..open + 1 + len];
        if !path.starts_with("/api/v1/") {
            continue;
        }
        // The handlers named before the next route
        let handlers = &chunk[open + 1 + len..];
        let handlers = handlers
            .split("\n        .route(")
            .next()
            .unwrap_or(handlers);
        for (name, method) in [
            ("get", "GET"),
            ("post", "POST"),
            ("put", "PUT"),
            ("delete", "DELETE"),
            ("patch", "PATCH"),
        ] {
            let call = format!("{name}(");
            let has = handlers.match_indices(&call).any(|(i, _)| {
                handlers[..i]
                    .chars()
                    .last()
                    .is_none_or(|c| !(c.is_alphanumeric() || c == '_'))
            });
            if has {
                found.push(Route {
                    method,
                    path: path.to_string(),
                });
            }
        }
    }
    found.sort_by(|a, b| (&a.path, a.method).cmp(&(&b.path, b.method)));
    found.dedup_by(|a, b| a.path == b.path && a.method == b.method);
    // A test of every route passes on none, were the router moved
    assert!(found.len() > 200, "{} routes found", found.len());
    found
}

struct Server {
    router: Router,
    dir: tempfile::TempDir,
    world: String,
    player: String,
    gm: String,
}

impl Server {
    fn new() -> Server {
        let dir = tempfile::tempdir().unwrap();
        let worlds = Worlds::new(Config {
            content: support::content(),
            worlds: dir.path().join("worlds"),
            idle: None,
            clock: Arc::new(|| Box::new(FixedClock(0))),
            server_token: Some(SERVER_TOKEN.to_string()),
            oidc: None,
            tls: None,
            discord: charming_rpg_server::DiscordPosting::Off,
            files: charming_rpg_server::FilesConfig::default(),
            limits: Default::default(),
        })
        .unwrap();
        // The list of content made first, as a server makes it as it starts
        // (serve.rs): it loads every game, and on a busy machine took longer
        // than the 10 seconds a request is given here
        worlds.content();
        Server {
            router: router(Arc::new(worlds)),
            dir,
            world: String::new(),
            player: String::new(),
            gm: String::new(),
        }
    }

    async fn send(&self, token: Option<&str>, route: &Route, uri: &str, body: Body) -> Answer {
        let mut request = Request::builder()
            .method(route.method)
            .uri(uri)
            .header("content-type", "application/json");
        if let Some(token) = token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        let Ok(request) = request.body(body) else {
            return Answer::nothing();
        };
        // An answer which never comes is a failure, but for a stream of
        // notices, which does not end
        let router = self.router.clone();
        let sent = async move {
            let response = router.oneshot(request).await.unwrap();
            let status = response.status();
            let bytes = response.into_body().collect().await.unwrap().to_bytes();
            Answer { status, bytes }
        };
        match tokio::time::timeout(std::time::Duration::from_secs(10), sent).await {
            Ok(answer) => answer,
            Err(_) if uri.ends_with("/events") => Answer::nothing(),
            Err(_) => panic!("{} {uri} was not answered in 10 seconds", route.method),
        }
    }

    /// Makes the world to fuzz, and keeps its tokens.
    async fn create(&mut self, scenario: &str, seed: u64) {
        self.world = format!("fuzz{seed}");
        let body = json!({
            "id": self.world, "system": "uugh", "scenario": scenario, "seed": seed.to_string()
        });
        let route = Route {
            method: "POST",
            path: "/api/v1/worlds".into(),
        };
        let answer = self
            .send(
                Some(SERVER_TOKEN),
                &route,
                "/api/v1/worlds",
                Body::from(body.to_string()),
            )
            .await;
        assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.text());
        let made = answer.json();
        self.player = made["tokens"]["player"].as_str().unwrap().to_string();
        self.gm = made["tokens"]["gm"].as_str().unwrap().to_string();
    }

    /// Everything in the world's file, as text, to compare.
    fn dump(&self) -> String {
        let file = self
            .dir
            .path()
            .join("worlds")
            .join(format!("{}.db", self.world));
        let Ok(db) = rusqlite::Connection::open_with_flags(
            &file,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        ) else {
            return "no file".into();
        };
        let tables: Vec<String> = db
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        let mut out = String::new();
        for table in tables {
            let mut query = db
                .prepare(&format!("SELECT * FROM \"{table}\" ORDER BY rowid"))
                .unwrap();
            let columns = query.column_count();
            let rows = query
                .query_map([], |r| {
                    (0..columns)
                        .map(|i| {
                            r.get::<_, rusqlite::types::Value>(i)
                                .map(|v| format!("{v:?}"))
                        })
                        .collect::<Result<Vec<_>, _>>()
                })
                .unwrap();
            out.push_str(&format!("{table}\n"));
            for row in rows {
                out.push_str(&row.unwrap().join("|"));
                out.push('\n');
            }
        }
        out
    }
}

struct Answer {
    status: StatusCode,
    bytes: axum::body::Bytes,
}

impl Answer {
    fn nothing() -> Answer {
        Answer {
            status: StatusCode::OK,
            bytes: Default::default(),
        }
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }

    fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes).unwrap_or(Value::Null)
    }
}

/// Ids which are something, nothing and worse, for each part of a path.
fn path_part(rng: &mut Rng, name: &str, server: &Server, entities: &[String]) -> String {
    match name {
        "world" if rng.chance(8) => rng
            .pick(&["nope", "..", "a b", "%00", "a%2Fb", ""])
            .to_string(),
        "world" => server.world.clone(),
        "entity" | "seat" | "map" | "offer" | "ask" | "entry" | "draft" | "item" | "invite"
            if rng.chance(2) && !entities.is_empty() =>
        {
            rng.pick(entities).clone()
        }
        _ => rng
            .pick(&[
                "1",
                "2",
                "0",
                "-1",
                "99999999999999999999",
                "x",
                "hit",
                "..",
                "%00",
                "%2e%2e",
                "é",
                "a b",
                "BONK",
                "play",
                "uugh",
                "branch",
                "cave",
                "gm",
                "player",
            ])
            .to_string(),
    }
}

/// The route's path with its `{names}` filled by `part`.
fn fill(path: &str, mut part: impl FnMut(&str) -> String) -> String {
    let mut out = String::new();
    let mut rest = path;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let close = rest[open..].find('}').map_or(rest.len(), |c| open + c);
        out.push_str(&part(rest[open + 1..close].trim_start_matches('*')));
        rest = rest.get(close + 1..).unwrap_or("");
    }
    out.push_str(rest);
    out
}

/// A JSON value, of the shapes bodies come in.
fn value(rng: &mut Rng, depth: usize) -> Value {
    match rng.below(if depth > 3 { 6 } else { 9 }) {
        0 => Value::Null,
        1 => json!(rng.chance(2)),
        2 => json!(rng.below(100) as i64 - 10),
        3 => json!(*rng.pick(&[0.5, 1e300, -0.0, 3.0])),
        4 => json!(*rng.pick(&[
            "",
            "yes",
            "hit",
            "uugh",
            "branch",
            "1",
            "BONK",
            "a\u{0}b",
            "\u{1F600}",
            "x".repeat(70_000).as_str()
        ])),
        5 => json!(u64::MAX),
        6 => Value::Array((0..rng.below(4)).map(|_| value(rng, depth + 1)).collect()),
        _ => object(rng, depth + 1),
    }
}

fn object(rng: &mut Rng, depth: usize) -> Value {
    const KEYS: &[&str] = &[
        "action",
        "inputs",
        "yes",
        "entity",
        "attribute",
        "value",
        "name",
        "amount",
        "answer",
        "reason",
        "to",
        "tick",
        "faces",
        "id",
        "system",
        "scenario",
        "seed",
        "kind",
        "edit",
        "seat",
        "on",
        "text",
        "label",
        "x",
        "y",
        "map",
        "choices",
        "target",
        "holder",
    ];
    let mut object = serde_json::Map::new();
    for _ in 0..rng.below(5) {
        object.insert(rng.pick(KEYS).to_string(), value(rng, depth));
    }
    Value::Object(object)
}

fn body(rng: &mut Rng) -> Body {
    match rng.below(10) {
        0 => Body::empty(),
        1 => Body::from("not json"),
        2 => Body::from("{\"action\": "),
        3 => Body::from("[".repeat(5000)),
        4 => Body::from(vec![0xff, 0xfe, 0x00, 0x7b]),
        _ => Body::from(object(rng, 0).to_string()),
    }
}

/// What a world's `GET entities` calls its entities, for ids which exist.
async fn entity_ids(server: &Server) -> Vec<String> {
    let route = Route {
        method: "GET",
        path: String::new(),
    };
    let uri = format!("/api/v1/worlds/{}/entities", server.world);
    let answer = server
        .send(Some(&server.gm), &route, &uri, Body::empty())
        .await;
    answer.json()["entities"]
        .as_array()
        .map(|all| {
            all.iter()
                .filter_map(|e| e["id"].as_u64().map(|i| i.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

/// What a request must keep to, whoever sent it.
fn holds(route: &Route, uri: &str, answer: &Answer, before: &str, after: &str) {
    let what = format!(
        "{} {uri} gave {}: {}",
        route.method,
        answer.status,
        answer.text()
    );
    assert!(!answer.status.is_server_error(), "a server error: {what}");
    if answer.status == StatusCode::NO_CONTENT || answer.bytes.is_empty() {
        return;
    }
    let value: Result<Value, _> = serde_json::from_slice(&answer.bytes);
    let Ok(value) = value else {
        // A page or a picture, which is no API answer
        return;
    };
    if let Err(why) = fuzz::caught(|| support::holds_the_rules(&value)) {
        panic!("{why}: {what}");
    }
    if answer.status.is_client_error() {
        let said = value["error"].as_str().unwrap_or("");
        assert!(!said.is_empty(), "refused with no reason: {what}");
        assert!(
            before == after,
            "refused, and the world's file changed: {what}"
        );
    }
}

#[tokio::test]
async fn requests_in_no_sensible_order_are_answered_and_refusals_change_nothing() {
    let routes: Vec<Route> = routes()
        .into_iter()
        .filter(|r| r.path.contains("{world}") && !r.path.ends_with("/tokens"))
        // A stream of notices, which does not end (tested in `api.rs`)
        .filter(|r| !r.path.ends_with("/events"))
        // A world removed ends the run, and it is not this test's
        .filter(|r| !(r.method == "DELETE" && r.path.ends_with("{world}")))
        .collect();
    assert!(routes.len() > 100, "{} routes found", routes.len());
    let mut rng = Rng::new(seed());
    let mut server = Server::new();
    server.create("morning_bonk", 1).await;
    let mut refused = 0;
    let mut entities = Vec::new();
    for case in 0..cases(1000) {
        if case % 500 == 499 {
            // A world started again, so a run does not stay where it ended
            let n = case as u64;
            server.create("morning_bonk", 100 + n).await;
        }
        let route = rng.pick(&routes).clone();
        if case % 20 == 0 {
            entities = entity_ids(&server).await;
        }
        let uri = fill(&route.path, |name| {
            path_part(&mut rng, name, &server, &entities)
        });
        let token = match rng.below(8) {
            0 => None,
            1 => Some("wrong".to_string()),
            2 => Some(SERVER_TOKEN.to_string()),
            3 | 4 => Some(server.player.clone()),
            _ => Some(server.gm.clone()),
        };
        let sent = body(&mut rng);
        let before = server.dump();
        let answer = server.send(token.as_deref(), &route, &uri, sent).await;
        let after = server.dump();
        holds(&route, &uri, &answer, &before, &after);
        if answer.status.is_client_error() {
            refused += 1;
        }
    }
    assert!(refused > cases(1000) / 10, "only {refused} were refused");
}

#[tokio::test]
async fn every_route_under_a_world_turns_away_who_has_no_right_token() {
    let routes: Vec<Route> = routes()
        .into_iter()
        .filter(|r| r.path.contains("{world}"))
        .collect();
    let mut server = Server::new();
    server.create("morning_bonk", 2).await;
    let mut rng = Rng::new(seed());
    for route in routes {
        let uri = fill(&route.path, |name| {
            if name == "world" {
                server.world.clone()
            } else {
                "1".to_string()
            }
        });
        for token in [None, Some("wrong"), Some("Bearer")] {
            let before = server.dump();
            let answer = server.send(token, &route, &uri, body(&mut rng)).await;
            let what = format!(
                "{} {uri} with {token:?}: {} {}",
                route.method,
                answer.status,
                answer.text()
            );
            assert!(
                answer.status == StatusCode::UNAUTHORIZED
                    || answer.status == StatusCode::FORBIDDEN
                    // What needs a member says the server has no sign-in, and
                    // a part of the path which is nothing, e.g. a Discord
                    // channel `1`, is said so, in the world's own words
                    || answer.status == StatusCode::NOT_FOUND,
                "{what}"
            );
            assert_eq!(before, server.dump(), "{what}");
        }
    }
}

/// Found by the generated requests: with no Prompt waiting, `GET .../prompt`
/// answers `{"prompt": null}`, and no answer has `null` (see How answers look
/// in docs/API.md, and 1.153.0 in its Versions): the field should be left
/// out. `prompt` in `crates/charming-rpg-server/src/api/play.rs` wraps
/// `summary_as(viewer).prompt` in `json!`, which makes the `None` null.
#[tokio::test]
async fn no_prompt_waiting_is_left_out_not_null() {
    let mut server = Server::new();
    server.create("morning_bonk", 3).await;
    let route = Route {
        method: "GET",
        path: String::new(),
    };
    let uri = format!("/api/v1/worlds/{}/prompt", server.world);
    let answer = server
        .send(Some(&server.player), &route, &uri, Body::empty())
        .await;
    assert_eq!(answer.status, StatusCode::OK);
    support::holds_the_rules(&answer.json());
}

/// Found by the generated requests: bytes added to a world which begin as
/// an MP3's do (`ff fe 00 7b`) are a sound, answered `{"height": null, "id":
/// 1, "width": null}`, and no answer has `null`: a sound has no size, so the
/// two should be left out (`add_asset` in
/// `crates/charming-rpg-server/src/api/assets.rs`).
#[tokio::test]
async fn a_sound_is_added_with_no_size_left_out() {
    let mut server = Server::new();
    server.create("morning_bonk", 4).await;
    let route = Route {
        method: "POST",
        path: String::new(),
    };
    let uri = format!("/api/v1/worlds/{}/assets", server.world);
    let answer = server
        .send(
            Some(&server.gm),
            &route,
            &uri,
            Body::from(vec![0xff, 0xfe, 0x00, 0x7b]),
        )
        .await;
    assert!(answer.status.is_success(), "{}", answer.text());
    support::holds_the_rules(&answer.json());
}
