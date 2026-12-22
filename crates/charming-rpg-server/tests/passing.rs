//! A long stretch of time passes a part at a time (see Time passing in
//! docs/engine/time.md): the GM is answered as it begins, the world is read while it
//! passes, the stream says how far it has got, and anything which changes
//! the world waits until it has passed.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use axum::http::StatusCode;
use opentelemetry::trace::TracerProvider as _;
use opentelemetry_sdk::trace::{InMemorySpanExporter, SdkTracerProvider};
use serde_json::json;
use tracing_subscriber::layer::SubscriberExt as _;

mod support;
use support::skirmish::{self, Server};

const SYSTEM: &str = r##"
system "skirmish" {
  name    = "Skirmish"
  version = "0.1.0"
  time {
    unit   = "round"
    event  = round_passes
    action = 1
  }
}

entity_type "place" {}

entity_type "being" {
  attribute "ROUNDS" {
    type    = number
    default = 0
  }
}

event "round_passes" {}

# Each round a rule runs, so each round is run
rule "count" {
  applies_to = being
  on         = round_passes
  effect "change" {
    attribute = self.ROUNDS
    by        = 1
  }
}
"##;

const SCENARIO: &str = r##"
scenario "pit" {
  name               = "Pit"
  version            = "0.1.0"
  system             = skirmish
  min_system_version = "0.1.0"
  players            = [red]
  gm                 = "manual"
}

entity "attic" {
  type = place
  name = "Attic"
}

entity "red" {
  type     = being
  name     = "Red"
  location = attic
}
"##;

/// More beings, each counting, so each round takes a while.
fn scenario() -> String {
    let mut text = SCENARIO.to_string();
    for n in 1..=20 {
        text.push_str(&format!(
            "\nentity \"rat_{n}\" {{\n  type     = being\n  name     = \"Rat {n}\"\n  location = attic\n}}\n"
        ));
    }
    text
}

const AMOUNT: u64 = 10_000;

async fn time(server: &Server) -> serde_json::Value {
    server.gm_get("/time").await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_long_stretch_is_answered_as_it_begins_and_read_while_it_passes() {
    let server = skirmish::server(SYSTEM, &scenario()).await;
    let mut stream = server.stream(&server.player, Some("red")).await;
    let before = time(&server).await["time"]["now"].as_u64().unwrap();
    let advance = json!({ "kind": "advance", "amount": AMOUNT, "confirm": true });
    let (status, answer) = server
        .send(&server.gm, "POST", "/worlds/w/time", Some(advance), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["kind"], "passing", "{answer}");
    assert_eq!(answer["amount"], AMOUNT);
    assert_eq!(answer["text"], "10000 rounds");

    // Read while it passes, between its parts, each read at a unit's end
    let reading = time(&server).await;
    let passing = &reading["passing"];
    let passed = passing["passed"].as_u64().unwrap();
    assert!(passed < AMOUNT, "{reading}");
    assert_eq!(passing["amount"], AMOUNT);
    assert_eq!(reading["time"]["now"].as_u64().unwrap(), before + passed);
    // A player reads it too, as far as it has got, if it is still passing
    let (status, summary) = server.red("").await;
    assert_eq!(status, StatusCode::OK, "{summary}");
    if let Some(later) = summary["passing"]["passed"].as_u64() {
        assert!((passed..AMOUNT).contains(&later), "{summary}");
    }

    // Anything else waits until it has passed: a round more, after it
    let one = json!({ "kind": "advance", "amount": 1 });
    let (status, after) = server
        .send(&server.gm, "POST", "/worlds/w/time", Some(one), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{after}");
    assert_eq!(after["kind"], "accepted", "{after}");
    let done = time(&server).await;
    assert_eq!(done["time"]["now"].as_u64().unwrap(), before + AMOUNT + 1);
    assert!(done.get("passing").is_none(), "{done}");

    // The stream told how far it had got, then that it had passed
    let mut told = Vec::new();
    loop {
        let notice = stream.next().await;
        let last = notice.get("passing").is_none() && told.len() > 1;
        told.push(notice);
        if last {
            break;
        }
    }
    let partway = told
        .iter()
        .filter_map(|n| n["passing"]["passed"].as_u64())
        .collect::<Vec<_>>();
    assert!(!partway.is_empty(), "{told:?}");
    assert!(partway.windows(2).all(|w| w[0] <= w[1]), "{partway:?}");
    assert!(
        told.iter()
            .any(|n| n["changes"].as_array().unwrap().contains(&json!("time")))
    );
}

/// Each part of a stretch is a span which says how far the stretch got, and
/// the stretch's world and cause, the same in every part, tie them together
/// in Tempo, though each part is a trace of its own.
#[tokio::test(flavor = "multi_thread")]
async fn the_parts_of_a_stretch_are_spans_which_say_how_far_it_got() {
    let exporter = InMemorySpanExporter::default();
    let provider = SdkTracerProvider::builder()
        .with_simple_exporter(exporter.clone())
        .build();
    let layer = tracing_opentelemetry::layer().with_tracer(provider.tracer("test"));
    tracing::subscriber::set_global_default(tracing_subscriber::registry().with(layer)).unwrap();

    // Not the amount of the other tests, which run beside this one
    let amount = AMOUNT - 7;
    let server = skirmish::server(SYSTEM, &scenario()).await;
    let advance = json!({ "kind": "advance", "amount": amount, "confirm": true });
    let (status, answer) = server
        .send(&server.gm, "POST", "/worlds/w/time", Some(advance), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["kind"], "passing", "{answer}");
    // A read between parts, which shortens the next; a change waits until
    // the stretch has passed
    time(&server).await;
    let one = json!({ "kind": "advance", "amount": 1 });
    let (status, after) = server
        .send(&server.gm, "POST", "/worlds/w/time", Some(one), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{after}");

    let number = |span: &opentelemetry_sdk::trace::SpanData, key: &str| {
        span.attributes
            .iter()
            .find(|kv| kv.key.as_str() == key)
            .map(|kv| kv.value.to_string())
    };
    let parts: Vec<_> = exporter
        .get_finished_spans()
        .unwrap()
        .into_iter()
        .filter(|s| {
            s.name == "world passes time"
                && number(s, "charming.amount").as_deref() == Some(&amount.to_string())
        })
        .collect();
    assert!(parts.len() >= 2, "{} parts", parts.len());
    let first = &parts[0];
    for part in &parts {
        assert_eq!(number(part, "charming.world").as_deref(), Some("w"));
        assert_eq!(
            number(part, "charming.stretch"),
            number(first, "charming.stretch")
        );
    }
    assert_ne!(number(first, "charming.stretch").as_deref(), Some("0"));
    let passed: Vec<u64> = parts
        .iter()
        .map(|p| number(p, "charming.passed").unwrap().parse().unwrap())
        .collect();
    assert!(passed.windows(2).all(|w| w[0] < w[1]), "{passed:?}");
    assert_eq!(passed.last(), Some(&amount), "{passed:?}");
}
