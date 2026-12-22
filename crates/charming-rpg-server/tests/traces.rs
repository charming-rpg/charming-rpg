//! Traces (see Traces, logs and metrics in docs/server/api-server.md): each request a span
//! named by its route's pattern, with its world, the role which sent it and
//! the seat it plays; the world's job a child of it, though it runs on the
//! world's own thread, and a request sent with an `Idempotency-Key` too,
//! which runs in a task of its own; the engine's work within it, a tick
//! saying what started it and how it ended, and the world's file storing
//! it; a failure's reference its trace; and no token in any span.
//!
//! Spans are collected for the whole process, so this file has one test.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::sync::{Arc, OnceLock};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use opentelemetry::trace::{SpanId, TracerProvider as _};
use opentelemetry::{KeyValue, Value as Said};
use opentelemetry_sdk::trace::{InMemorySpanExporter, SdkTracerProvider, SpanData};
use serde_json::{Value, json};
use tower::ServiceExt;
use tracing_subscriber::layer::SubscriberExt as _;

use charming_rpg_engine::storage::FixedClock;
use charming_rpg_server::{Config, Worlds, router};

mod support;

/// The spans finished so far, in this process.
struct Collected {
    exporter: InMemorySpanExporter,
    _provider: SdkTracerProvider,
}

fn collected() -> &'static Collected {
    static COLLECTED: OnceLock<Collected> = OnceLock::new();
    COLLECTED.get_or_init(|| {
        let exporter = InMemorySpanExporter::default();
        let provider = SdkTracerProvider::builder()
            .with_simple_exporter(exporter.clone())
            .build();
        let layer = tracing_opentelemetry::layer().with_tracer(provider.tracer("test"));
        tracing::subscriber::set_global_default(tracing_subscriber::registry().with(layer))
            .unwrap();
        Collected {
            exporter,
            _provider: provider,
        }
    })
}

fn said<'a>(span: &'a SpanData, key: &str) -> Option<&'a Said> {
    span.attributes
        .iter()
        .find(|KeyValue { key: k, .. }| k.as_str() == key)
        .map(|kv| &kv.value)
}

fn text(span: &SpanData, key: &str) -> Option<String> {
    said(span, key).map(Said::to_string)
}

async fn send(
    router: &Router,
    method: &str,
    uri: &str,
    token: Option<&str>,
    key: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    if let Some(key) = key {
        request = request.header("idempotency-key", key);
    }
    let request = request
        .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
        .unwrap();
    let answer = router.clone().oneshot(request).await.unwrap();
    let status = answer.status();
    let bytes = answer.into_body().collect().await.unwrap().to_bytes();
    (status, support::answer(&bytes))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_is_one_trace_from_its_route_to_its_world() {
    let collected = collected();
    let dir = tempfile::tempdir().unwrap();
    let worlds = Worlds::new(Config {
        content: support::content(),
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
    let router = router(Arc::new(worlds));
    let made = json!({ "id": "bonk", "system": "uugh", "scenario": "morning_bonk", "seed": 1 });
    let (status, made) = send(&router, "POST", "/api/v1/worlds", None, None, Some(made)).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let player = made["tokens"]["player"].as_str().unwrap().to_string();
    let gm = made["tokens"]["gm"].as_str().unwrap().to_string();

    let uri = "/api/v1/worlds/bonk/actions";
    let (status, actions) = send(&router, "GET", uri, Some(&player), None, None).await;
    assert_eq!(status, StatusCode::OK, "{actions}");
    let wake = actions["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["label"] == "Wake up")
        .unwrap()
        .clone();
    let body = json!({ "action": wake["action"], "inputs": wake["inputs"] });
    let key = Some("the-first-wake-up");
    let (status, woke) = send(&router, "POST", uri, Some(&player), key, Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{woke}");
    assert_eq!(woke["kind"], "accepted", "{woke}");
    let time = "/api/v1/worlds/bonk/time";
    let advance = json!({ "kind": "advance", "amount": 3 });
    let (status, passed) = send(&router, "POST", time, Some(&gm), None, Some(advance)).await;
    assert_eq!(status, StatusCode::OK, "{passed}");
    // The world's file loses a table under it, as a broken file would, so
    // reading the layout fails on the server
    rusqlite::Connection::open(dir.path().join("worlds/bonk.db"))
        .unwrap()
        .execute_batch("DROP TABLE layouts")
        .unwrap();
    let layout = "/api/v1/worlds/bonk/layout";
    let (status, failed) = send(&router, "GET", layout, Some(&gm), None, None).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{failed}");
    let (status, _) = send(&router, "GET", "/api/v1/nothing/here", None, None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let spans = collected.exporter.get_finished_spans().unwrap();
    let named =
        |name: &str| -> Vec<&SpanData> { spans.iter().filter(|s| s.name == name).collect() };
    let children = |of: &SpanData| -> Vec<&SpanData> {
        spans
            .iter()
            .filter(|s| s.parent_span_id == of.span_context.span_id())
            .collect()
    };
    let within = |of: &SpanData| -> Vec<&SpanData> {
        let mut found = Vec::new();
        let mut parents = vec![of.span_context.span_id()];
        while let Some(parent) = parents.pop() {
            for s in spans.iter().filter(|s| s.parent_span_id == parent) {
                parents.push(s.span_context.span_id());
                found.push(s);
            }
        }
        found
    };

    // Making the world, on its own thread, is part of the request
    let making = named("POST /api/v1/worlds");
    assert_eq!(
        making.len(),
        1,
        "{:?}",
        spans.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
    assert!(
        within(making[0]).iter().any(|s| s.name == "sqlite create"),
        "no world made within {:?}",
        making[0]
    );
    // Where making it goes: what it is allowed, finding its content (kept,
    // or loaded within), the room made for it, and the world made
    for name in [
        "world limits",
        "world allowed",
        "world content",
        "world room",
        "create world",
        "work out choices",
        "build world",
        "start world",
    ] {
        assert!(
            within(making[0]).iter().any(|s| s.name == name),
            "no `{name}` within {:?}",
            making[0]
        );
    }
    // Loading its game system and scenario, and checking them, each a span
    let loaded = within(making[0])
        .into_iter()
        .find(|s| s.name == "load content")
        .unwrap_or_else(|| panic!("no content loaded within {:?}", making[0]));
    assert_eq!(
        text(loaded, "charming.content").as_deref(),
        Some("uugh + morning_bonk")
    );
    assert!(
        children(loaded).iter().any(|s| s.name == "check content"),
        "no check within {loaded:?}"
    );

    // Named by the route's pattern, never its path
    let looked = named("GET /api/v1/worlds/{world}/actions");
    assert_eq!(
        looked.len(),
        1,
        "{:?}",
        spans.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
    let looked = looked[0];
    assert_eq!(looked.parent_span_id, SpanId::INVALID);
    assert_eq!(
        text(looked, "http.route").as_deref(),
        Some("/api/v1/worlds/{world}/actions")
    );
    assert_eq!(text(looked, "http.request.method").as_deref(), Some("GET"));
    assert_eq!(
        said(looked, "http.response.status_code"),
        Some(&Said::I64(200))
    );
    assert_eq!(text(looked, "charming.world").as_deref(), Some("bonk"));
    assert_eq!(text(looked, "charming.role").as_deref(), Some("player"));
    // Numbers are sent as numbers, which a collector can compare
    let number = |span: &SpanData, key: &str| matches!(said(span, key), Some(Said::I64(_)));
    assert!(number(looked, "charming.seat"), "{looked:?}");
    // Its world's job is its child, from another thread
    let jobs: Vec<&SpanData> = children(looked)
        .into_iter()
        .filter(|s| s.name == "world job")
        .collect();
    assert!(!jobs.is_empty(), "no world job under {looked:?}");
    for job in &jobs {
        assert_eq!(job.span_context.trace_id(), looked.span_context.trace_id());
        assert!(number(job, "charming.ahead"), "{job:?}");
        assert!(number(job, "charming.waited_ms"), "{job:?}");
    }
    // The engine's work is in the world's job: here the list of actions
    assert!(
        within(looked).iter().any(|s| s.name == "actions"),
        "no actions span within {looked:?}"
    );

    // A request sent with a key runs in a task of its own, and is still one
    // trace with its world's work
    let acted = named("POST /api/v1/worlds/{world}/actions");
    assert_eq!(acted.len(), 1);
    assert!(
        children(acted[0]).iter().any(|s| s.name == "world job"),
        "no world job under {:?}",
        acted[0]
    );
    // The action is a tick, which says what started it, how it ended, and
    // what of its budget it used
    let ticks: Vec<&SpanData> = within(acted[0])
        .into_iter()
        .filter(|s| s.name == "tick")
        .collect();
    let tick = ticks
        .iter()
        .find(|t| text(t, "charming.kind").as_deref() == Some("action"))
        .unwrap_or_else(|| panic!("no action's tick in {ticks:?}"));
    assert_eq!(text(tick, "charming.outcome").as_deref(), Some("accepted"));
    for key in ["charming.tick", "charming.passes", "charming.steps"] {
        assert!(number(tick, key), "{key}: {tick:?}");
    }
    assert!(said(tick, "charming.halt").is_none(), "{tick:?}");
    // Its work in phases: copying the world, then its rules
    let phases: Vec<&str> = children(tick).iter().map(|s| s.name.as_ref()).collect();
    for phase in ["copy world", "rules"] {
        assert!(phases.contains(&phase), "no {phase} in {phases:?}");
    }

    // Storing the tick, after it, is a phase, and the world's file's own span
    // within it
    let storing = within(acted[0])
        .into_iter()
        .find(|s| s.name == "store")
        .unwrap_or_else(|| panic!("no store within {:?}", acted[0]));
    let stored = children(storing)
        .into_iter()
        .find(|s| s.name == "sqlite commit")
        .unwrap_or_else(|| panic!("no commit within {storing:?}"));
    assert_eq!(text(stored, "db.system.name").as_deref(), Some("sqlite"));
    assert!(number(stored, "charming.entries"), "{stored:?}");
    assert!(text(stored, "charming.undo").is_some(), "{stored:?}");

    // Time passing is one span, with a tick for each unit within it: the
    // GM's three, as waking up passes one of its own
    let passing = named("time passes")
        .into_iter()
        .find(|s| said(s, "charming.units") == Some(&Said::I64(3)))
        .unwrap_or_else(|| panic!("no three units passing in {spans:?}"));
    let units = within(passing)
        .into_iter()
        .filter(|s| s.name == "tick" && text(s, "charming.kind").as_deref() == Some("time"))
        .count();
    // a quiet stretch runs one and passes the rest in one step
    let jumped = match said(passing, "charming.jumped") {
        Some(Said::I64(n)) => usize::try_from(*n).unwrap(),
        other => panic!("jumped: {other:?}"),
    };
    assert_eq!(units + jumped, 3);
    // and the stretch says how many ticks it ran, and the time of each
    // phase summed over them, for when its ticks' own spans are not sent
    assert_eq!(
        said(passing, "charming.ticks"),
        Some(&Said::I64(i64::try_from(units).unwrap()))
    );
    for key in ["charming.copy_ms", "charming.rules_ms", "charming.store_ms"] {
        assert!(number(passing, key), "{key}: {passing:?}");
    }

    // A failure's reference is its trace, and its span is an error
    let broken = named("GET /api/v1/worlds/{world}/layout");
    assert_eq!(broken.len(), 1);
    let reference = format!("as failure {}", broken[0].span_context.trace_id());
    assert!(
        failed["error"].as_str().unwrap().ends_with(&reference),
        "{failed}, not {reference}"
    );
    assert!(
        matches!(broken[0].status, opentelemetry::trace::Status::Error { .. }),
        "{:?}",
        broken[0]
    );

    // A path no route has is not named by its path
    let unmatched = named("GET unmatched");
    assert_eq!(unmatched.len(), 1);
    assert_eq!(
        said(unmatched[0], "http.response.status_code"),
        Some(&Said::I64(404))
    );
    assert!(!spans.iter().any(|s| s.name.contains("nothing")));

    // No token in any span
    for span in &spans {
        for kv in &span.attributes {
            let value = kv.value.to_string();
            assert!(
                !value.contains(&player) && !value.contains(&gm),
                "{} of {} holds a token",
                kv.key,
                span.name
            );
        }
    }
}
