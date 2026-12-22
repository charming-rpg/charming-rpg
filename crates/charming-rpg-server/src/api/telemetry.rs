//! What the page measured of a person's waits, and how it failed, sent back
//! by its model now and then, and turned into the server's own metrics and
//! log lines, beside its own, and each wait, with the long tasks in it, a
//! span of the page's own trace, which the server's spans of the requests
//! sent in it are within (see What the page sends in docs/server/api-server.md). Only
//! measures and kinds of failure the server knows are kept, and nothing a
//! person typed or a world holds: what a message quotes is left out.

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use opentelemetry::KeyValue;
use opentelemetry::trace::{SpanId, TraceId};
use serde::Deserialize;

use super::extract::{Player, ServerAccess, WorldRole};
use super::{ApiError, Sent, bearer};
use crate::telemetry::{self, Page, PageSpan};
use crate::worlds::{MEASURES_A_MINUTE, MEASURES_FROM_ANYONE_A_MINUTE, Worlds};

/// The most a batch may be, in bytes.
pub(super) const MAX_BODY: usize = 32 * 1024;

/// The most measures and failures a batch may hold, in all.
const MOST_ITEMS: usize = 100;

/// The most failures a batch may hold: the same failure again is one, with
/// how many times it came.
const MOST_FAILURES: usize = 20;

/// The longest time kept, in milliseconds: ten minutes. A longer one is a
/// page left open, not a wait, and is dropped.
const MOST_MS: u64 = 600_000;

/// The most times one thing may be said to have happened in a batch.
const MOST_TIMES: u64 = 1_000;

/// The most characters of a failure's message kept.
const MESSAGE_CHARS: usize = 300;

/// How long before the server's time a span of the page's may begin, in
/// milliseconds: an hour, as a batch is sent within a minute, or as the
/// page goes. One older, or after the server's time by more than a minute,
/// is a page whose clock is wrong, and is counted, not traced.
const SPAN_AGE_MS: u64 = 3_600_000;
const SPAN_AHEAD_MS: u64 = 60_000;

/// What a person waits for, by what they did: a choice in the character
/// maker, Next in it, Finish, an action, a move on the map, a sheet opened,
/// a map opened, a world opened, a seat taken, a tab of the workshop shown,
/// a file of a
/// design saved, a tab of the GM's page shown, a dialog read from the world
/// opened, and an encounter's difficulty weighed.
pub(crate) const WAITS: [&str; 14] = [
    "maker.choice",
    "maker.next",
    "maker.finish",
    "action",
    "move",
    "sheet",
    "map",
    "world",
    "seat",
    "workshop.tab",
    "workshop.save",
    "gm.tab",
    "dialog",
    "encounter",
];

/// How a long task was found: the browser's `longtask`, its
/// `long-animation-frame`, which says which script held it, or, in a
/// browser with neither, a timer which came late.
pub(crate) const MEASURED_BY: [&str; 3] = ["task", "frame", "lag"];

/// The parts of a wait: its answer drawn and presented, and what it set off
/// to draw after, as the maker's options' words or a map's pictures.
pub(crate) const PARTS: [&str; 2] = ["draw", "fill"];

/// The most parts a wait may have kept.
const MOST_PARTS: usize = 8;

/// The screens a long task may be on.
pub(crate) const SCREENS: [&str; 8] = [
    "start", "maker", "workshop", "gm", "users", "play", "table", "window",
];

/// Why a request was sent again: no answer in time, the network failing,
/// a session renewed, or a world's stream of notices begun again.
pub(crate) const WHYS: [&str; 4] = ["timeout", "network", "session", "stream"];

/// The page's failures: a screen it could not draw, an error it did not
/// catch, and a promise whose failure nothing handled.
pub(crate) const FAILURES: [&str; 3] = ["draw", "error", "rejection"];

/// A batch, as the page sends it. Fields it does not know are left out, as
/// kinds it does not know are, so a page newer than its server is not
/// refused.
#[derive(Deserialize)]
pub(super) struct Batch {
    #[serde(default)]
    waits: Vec<Wait>,
    #[serde(default)]
    long_tasks: Vec<LongTask>,
    #[serde(default)]
    resent: Vec<Resent>,
    #[serde(default)]
    loads: Vec<Load>,
    #[serde(default)]
    failures: Vec<Failure>,
    /// The page's time as it sent the batch, in milliseconds since 1970, by
    /// which the times it gives are put on the server's clock.
    #[serde(default)]
    now: Option<u64>,
    /// Which page sent it, a random id of its own, by which a server which
    /// needs no token counts each page's batches apart.
    #[serde(default)]
    sender: Option<String>,
}

#[derive(Deserialize)]
struct Wait {
    kind: String,
    ms: u64,
    /// Its trace and span, as the page sent its requests within it, and
    /// when it began, by the page's clock.
    #[serde(default)]
    trace: Option<String>,
    #[serde(default)]
    span: Option<String>,
    #[serde(default)]
    start: Option<u64>,
    #[serde(default)]
    parts: Vec<Part>,
}

/// A part of a wait, as a span within it.
#[derive(Deserialize)]
struct Part {
    name: String,
    span: String,
    start: u64,
    ms: u64,
}

#[derive(Deserialize)]
struct LongTask {
    screen: String,
    ms: u64,
    #[serde(default)]
    by: Option<String>,
    /// The script which held the page, `file.js:function`, where the
    /// browser says it.
    #[serde(default)]
    script: Option<String>,
    /// The wait it came in, if any: its trace and span, and the task's own
    /// span and start.
    #[serde(default)]
    trace: Option<String>,
    #[serde(default)]
    parent: Option<String>,
    #[serde(default)]
    span: Option<String>,
    #[serde(default)]
    start: Option<u64>,
}

#[derive(Deserialize)]
struct Resent {
    why: String,
    #[serde(default = "once")]
    times: u64,
}

#[derive(Deserialize)]
struct Load {
    ms: u64,
}

#[derive(Deserialize)]
struct Failure {
    kind: String,
    level: String,
    message: String,
    #[serde(default)]
    at: Option<String>,
    #[serde(default = "once")]
    times: u64,
    /// The trace of what the person was doing, if anything.
    #[serde(default)]
    trace: Option<String>,
}

fn once() -> u64 {
    1
}

/// How bad a failure was, as its log line says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Level {
    Warn,
    Error,
}

/// A failure the server keeps.
#[derive(Debug, PartialEq, Eq)]
struct Failed {
    kind: &'static str,
    level: Level,
    message: String,
    at: String,
    times: u64,
    trace: Option<String>,
}

/// A span of the page's the server keeps: a wait, or a long task in one,
/// its start on the server's clock, in milliseconds since 1970.
#[derive(Debug, PartialEq, Eq)]
struct Spanned {
    name: &'static str,
    trace: String,
    span: String,
    parent: Option<String>,
    start: u64,
    ms: u64,
    attributes: Vec<(&'static str, String)>,
}

/// What the server keeps of a batch: each measure of a kind it knows, in
/// range.
#[derive(Debug, Default, PartialEq, Eq)]
struct Kept {
    waits: Vec<(&'static str, u64)>,
    /// By screen and how each was found.
    long_tasks: Vec<(&'static str, &'static str, u64)>,
    resent: Vec<(&'static str, u64)>,
    loads: Vec<u64>,
    failures: Vec<Failed>,
    spans: Vec<Spanned>,
}

/// `POST /api/v1/telemetry`: what a page measured, from someone signed in,
/// or with the server's token, or anyone on a server which needs no token.
pub(super) async fn measured(
    State(worlds): State<Arc<Worlds>>,
    _: ServerAccess,
    headers: HeaderMap,
    Sent(batch): Sent<Batch>,
) -> Result<Response, ApiError> {
    take(&worlds, &headers, batch)
}

/// `POST /api/v1/worlds/{world}/telemetry`: the same, with any of a world's
/// tokens, for a page which plays it with no one signed in. The world is
/// not kept with what was measured.
pub(super) async fn measured_in_world(
    State(worlds): State<Arc<Worlds>>,
    _: WorldRole<Player>,
    headers: HeaderMap,
    Sent(batch): Sent<Batch>,
) -> Result<Response, ApiError> {
    take(&worlds, &headers, batch)
}

/// Keeps what a batch measured, if the server sends metrics, and answers
/// `204` whether it does or not.
fn take(worlds: &Worlds, headers: &HeaderMap, batch: Batch) -> Result<Response, ApiError> {
    // Counted by who sent it, not by the session, which is renewed each hour;
    // with no token, as on a server which needs none, by the page's own id,
    // and all such pages together at most `MEASURES_FROM_ANYONE_A_MINUTE`
    let (who, most) = match bearer(headers) {
        Some(token) => (
            worlds.session(token).map_or_else(
                || format!("token {token}"),
                |user| format!("user {}", user.id),
            ),
            MEASURES_A_MINUTE,
        ),
        None if !worlds.may_send_measures("anyone", MEASURES_FROM_ANYONE_A_MINUTE) => {
            ("anyone".to_string(), MEASURES_FROM_ANYONE_A_MINUTE)
        }
        None => match batch.sender.as_deref().and_then(|s| hex_id(s, 16..=32)) {
            Some(sender) => (format!("page {sender}"), MEASURES_A_MINUTE),
            None => ("a page which says not which".to_string(), MEASURES_A_MINUTE),
        },
    };
    if who == "anyone" || !worlds.may_send_measures(&who, MEASURES_A_MINUTE) {
        let mut refused = ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            format!("that is more than {most} batches of measures a minute; wait a moment"),
        )
        .into_response();
        refused
            .headers_mut()
            .insert(header::RETRY_AFTER, HeaderValue::from_static("60"));
        return Ok(refused);
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
    let kept = kept(batch, now)?;
    if let Some(page) = telemetry::page() {
        record(&kept, page);
    }
    for span in kept.spans {
        telemetry::page_span(span.into());
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// What the server keeps of `batch`, sent when the server's clock said
/// `now`: a batch too long is refused, and a measure of a kind it does not
/// know, or out of range, is left out. A wait, or a long task in one, is a
/// span too, if it says its trace well and when it began.
fn kept(batch: Batch, now: u64) -> Result<Kept, ApiError> {
    let items = batch.waits.len()
        + batch.long_tasks.len()
        + batch.resent.len()
        + batch.loads.len()
        + batch.failures.len();
    if items > MOST_ITEMS {
        return Err(ApiError::bad_request(format!(
            "a batch holds at most {MOST_ITEMS} measures and failures, and this has {items}; send the rest in the next"
        )));
    }
    if batch.failures.len() > MOST_FAILURES {
        return Err(ApiError::bad_request(format!(
            "a batch holds at most {MOST_FAILURES} failures, each with how many `times` it came, and this has {}",
            batch.failures.len()
        )));
    }
    let timed = |ms: u64| (ms <= MOST_MS).then_some(ms);
    let counted = |times: u64| (1..=MOST_TIMES).contains(&times).then_some(times);
    // The page's clock put on the server's: what it says is now, is now
    let clock = |start: Option<u64>, ms: u64| -> Option<u64> {
        let page_now = i128::from(batch.now.unwrap_or(now));
        let start = i128::from(start?) + i128::from(now) - page_now;
        let start = u64::try_from(start).ok()?;
        (start >= now.saturating_sub(SPAN_AGE_MS)
            && start.checked_add(ms)? <= now.saturating_add(SPAN_AHEAD_MS))
        .then_some(start)
    };
    let id = |said: &Option<String>, len: usize| said.as_deref().and_then(|s| hex_id(s, len..=len));
    let mut spans = Vec::new();
    let mut waits = Vec::new();
    for w in &batch.waits {
        let Some(kind) = known(&WAITS, &w.kind) else {
            continue;
        };
        let Some(ms) = timed(w.ms) else {
            continue;
        };
        waits.push((kind, ms));
        if let (Some(trace), Some(span), Some(start)) =
            (id(&w.trace, 32), id(&w.span, 16), clock(w.start, ms))
        {
            for part in w.parts.iter().take(MOST_PARTS) {
                if let (Some(name), Some(id), Some(ms), Some(at)) = (
                    known(&PARTS, &part.name),
                    hex_id(&part.span, 16..=16),
                    timed(part.ms),
                    clock(Some(part.start), part.ms),
                ) {
                    spans.push(Spanned {
                        name,
                        trace: trace.clone(),
                        span: id,
                        parent: Some(span.clone()),
                        start: at,
                        ms,
                        attributes: vec![("charming.wait", kind.to_string())],
                    });
                }
            }
            spans.push(Spanned {
                name: kind,
                trace,
                span,
                parent: None,
                start,
                ms,
                attributes: vec![("charming.wait", kind.to_string())],
            });
        }
    }
    let mut long_tasks = Vec::new();
    for t in &batch.long_tasks {
        let Some(screen) = known(&SCREENS, &t.screen) else {
            continue;
        };
        let Some(ms) = timed(t.ms) else {
            continue;
        };
        let Some(by) = known(&MEASURED_BY, t.by.as_deref().unwrap_or("task")) else {
            continue;
        };
        long_tasks.push((screen, by, ms));
        if let (Some(trace), Some(parent), Some(span), Some(start)) = (
            id(&t.trace, 32),
            id(&t.parent, 16),
            id(&t.span, 16),
            clock(t.start, ms),
        ) {
            let mut attributes = vec![
                ("charming.screen", screen.to_string()),
                ("charming.measured_by", by.to_string()),
            ];
            if let Some(script) = t.script.as_deref().filter(|s| a_script(s)) {
                attributes.push(("charming.script", script.to_string()));
            }
            spans.push(Spanned {
                name: "long task",
                trace,
                span,
                parent: Some(parent),
                start,
                ms,
                attributes,
            });
        }
    }
    Ok(Kept {
        waits,
        long_tasks,
        spans,
        resent: batch
            .resent
            .iter()
            .filter_map(|r| Some((known(&WHYS, &r.why)?, counted(r.times)?)))
            .collect(),
        loads: batch.loads.iter().filter_map(|l| timed(l.ms)).collect(),
        failures: batch
            .failures
            .iter()
            .filter_map(|f| {
                Some(Failed {
                    kind: known(&FAILURES, &f.kind)?,
                    level: match f.level.as_str() {
                        "warn" => Level::Warn,
                        "error" => Level::Error,
                        _ => return None,
                    },
                    message: cleaned(&f.message),
                    at: f
                        .at
                        .as_deref()
                        .filter(|at| a_place(at))
                        .unwrap_or("unknown")
                        .to_string(),
                    times: counted(f.times)?,
                    trace: id(&f.trace, 32),
                })
            })
            .collect(),
    })
}

/// An id the page made, `said` in lower case hex, of a length in `len`, as
/// a trace's or a span's in W3C Trace Context; never all noughts, which is
/// no id.
fn hex_id(said: &str, len: std::ops::RangeInclusive<usize>) -> Option<String> {
    (len.contains(&said.len())
        && said
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        && said.bytes().any(|b| b != b'0'))
    .then(|| said.to_string())
}

/// The script which held the page, as `file.js:function`, the function
/// optional: a file's name alone, never its address.
fn a_script(said: &str) -> bool {
    let (file, function) = said.split_once(':').unwrap_or((said, ""));
    a_place(file)
        && !file.is_empty()
        && function.len() <= 64
        && function
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_$.<>-".contains(&b))
}

impl From<Spanned> for PageSpan {
    fn from(said: Spanned) -> PageSpan {
        let at = |ms: u64| UNIX_EPOCH + Duration::from_millis(ms);
        PageSpan {
            name: said.name,
            trace: TraceId::from_hex(&said.trace).unwrap_or(TraceId::INVALID),
            span: SpanId::from_hex(&said.span).unwrap_or(SpanId::INVALID),
            parent: said.parent.and_then(|p| SpanId::from_hex(&p).ok()),
            start: at(said.start),
            end: at(said.start.saturating_add(said.ms)),
            attributes: said
                .attributes
                .into_iter()
                .map(|(key, value)| KeyValue::new(key, value))
                .collect(),
        }
    }
}

/// The server's own name for `said`, if it is one of `names`.
fn known(names: &[&'static str], said: &str) -> Option<&'static str> {
    names.iter().copied().find(|name| *name == said)
}

/// Where in the page's code a failure was, as `file.js:line:column`, the
/// line and column each optional: a file's name alone, never its address.
fn a_place(at: &str) -> bool {
    let mut parts = at.split(':');
    let file = parts.next().unwrap_or_default();
    let numbers: Vec<&str> = parts.collect();
    (1..=64).contains(&file.len())
        && file
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        && numbers.len() <= 2
        && numbers
            .iter()
            .all(|n| (1..=7).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()))
}

/// A failure's message as it is kept: what it quotes, which may be what a
/// person typed or a world holds, as a browser quotes the text it could not
/// read as JSON, and any address, left out; no control characters; and at
/// most `MESSAGE_CHARS` characters.
fn cleaned(message: &str) -> String {
    let mut quiet = String::new();
    let mut quote = None;
    for c in message.chars() {
        match quote {
            Some(q) if c == q => {
                quiet.push('…');
                quiet.push(c);
                quote = None;
            }
            Some(_) => {}
            None => {
                quiet.push(if c.is_control() { ' ' } else { c });
                if c == '"' || c == '`' {
                    quote = Some(c);
                }
            }
        }
    }
    if quote.is_some() {
        quiet.push('…');
    }
    let words: Vec<&str> = quiet
        .split(' ')
        .map(|word| if word.contains("://") { "…" } else { word })
        .collect();
    let quiet = words.join(" ");
    let mut kept: String = quiet.trim().chars().take(MESSAGE_CHARS).collect();
    if quiet.trim().chars().count() > MESSAGE_CHARS {
        kept.push('…');
    }
    kept
}

/// Counts what was kept, and says each failure in the log, for Loki.
fn record(kept: &Kept, page: &Page) {
    for (kind, ms) in &kept.waits {
        page.wait.record(*ms, &[KeyValue::new("kind", *kind)]);
    }
    for (screen, by, ms) in &kept.long_tasks {
        page.long_task.record(
            *ms,
            &[KeyValue::new("screen", *screen), KeyValue::new("by", *by)],
        );
    }
    for (why, times) in &kept.resent {
        page.resent.add(*times, &[KeyValue::new("why", *why)]);
    }
    for ms in &kept.loads {
        page.load.record(*ms, &[]);
    }
    for failed in &kept.failures {
        page.failed
            .add(failed.times, &[KeyValue::new("kind", failed.kind)]);
        say(failed);
    }
}

/// A failure as a line of the log, with target `charming_page`, so it is
/// told from the server's own.
fn say(failed: &Failed) {
    let what = match failed.kind {
        "draw" => "The page could not be drawn",
        "rejection" => "A promise in the page failed, and nothing handled it",
        _ => "An error in the page",
    };
    let Failed {
        kind,
        message,
        at,
        times,
        trace,
        ..
    } = failed;
    // In the trace of what the person was doing, where the page says it, so
    // the line is found from the trace (see `logs`), not from this request's
    let trace_id = trace.as_deref();
    match failed.level {
        Level::Warn => {
            tracing::warn!(target: "charming_page", failure = kind, at = %at, times, trace_id, "{what}: {message}");
        }
        Level::Error => {
            tracing::error!(target: "charming_page", failure = kind, at = %at, times, trace_id, "{what}: {message}");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use opentelemetry::metrics::MeterProvider as _;
    use opentelemetry_sdk::metrics::data::{AggregatedMetrics, MetricData};
    use opentelemetry_sdk::metrics::{InMemoryMetricExporter, PeriodicReader, SdkMeterProvider};
    use serde_json::json;
    use tracing::field::{Field, Visit};
    use tracing_subscriber::layer::{Context, SubscriberExt as _};

    use super::*;

    /// The server's clock as a test sends a batch: 2026-12-04, 03:00.
    const NOW: u64 = 1_796_353_200_000;

    fn batch(value: serde_json::Value) -> Batch {
        serde_json::from_value(value).unwrap_or_else(|e| panic!("{e}"))
    }

    /// Kinds the server does not know, and times out of range, are left
    /// out, and the rest kept.
    #[test]
    fn only_kinds_known_and_times_in_range_are_kept() {
        let kept = kept(batch(json!({
            "waits": [
                { "kind": "maker.choice", "ms": 412 },
                { "kind": "a wizard's name", "ms": 10 },
                { "kind": "map", "ms": 600_001 },
                { "kind": "map", "ms": 0 },
            ],
            "long_tasks": [{ "screen": "maker", "ms": 230 }, { "screen": "nowhere", "ms": 60 }],
            "resent": [{ "why": "timeout" }, { "why": "network", "times": 0 }, { "why": "boredom" }],
            "loads": [{ "ms": 1840 }, { "ms": 700_000 }],
            "failures": [
                { "kind": "draw", "level": "error", "message": "x is undefined", "at": "play.js:712:9", "times": 3 },
                { "kind": "error", "level": "warn", "message": "late", "at": "https://example.org/a.js:1" },
                { "kind": "draw", "level": "loud", "message": "no" },
                { "kind": "crash", "level": "error", "message": "no" },
            ],
            "newer": "a field a newer page sends",
        })), NOW)
        .unwrap_or_else(|e| panic!("{}", e.message));
        assert_eq!(kept.waits, [("maker.choice", 412), ("map", 0)]);
        assert_eq!(kept.long_tasks, [("maker", "task", 230)]);
        assert_eq!(kept.resent, [("timeout", 1)]);
        assert_eq!(kept.loads, [1840]);
        assert_eq!(
            kept.failures,
            [
                Failed {
                    kind: "draw",
                    level: Level::Error,
                    message: "x is undefined".into(),
                    at: "play.js:712:9".into(),
                    times: 3,
                    trace: None,
                },
                Failed {
                    kind: "error",
                    level: Level::Warn,
                    message: "late".into(),
                    at: "unknown".into(),
                    times: 1,
                    trace: None,
                },
            ]
        );
    }

    #[test]
    fn a_batch_too_long_is_refused() {
        let many: Vec<_> = (0..=MOST_ITEMS)
            .map(|_| json!({ "kind": "map", "ms": 5 }))
            .collect();
        let said = kept(batch(json!({ "waits": many })), NOW)
            .err()
            .map(|e| e.message);
        assert!(said.is_some_and(|s| s.contains("at most 100")));
        let failures: Vec<_> = (0..=MOST_FAILURES)
            .map(|_| json!({ "kind": "error", "level": "error", "message": "m" }))
            .collect();
        let said = kept(batch(json!({ "failures": failures })), NOW)
            .err()
            .map(|e| e.message);
        assert!(said.is_some_and(|s| s.contains("at most 20 failures")));
    }

    /// What a message quotes, and any address, is left out, as it may be
    /// what someone typed; and it is short, on one line.
    #[test]
    fn a_message_keeps_nothing_quoted() {
        assert_eq!(
            cleaned(r#"Unexpected token 'B', "Bob the gre"... is not valid JSON"#),
            r#"Unexpected token 'B', "…"... is not valid JSON"#
        );
        assert_eq!(
            cleaned("Cannot read properties of undefined (reading 'name')"),
            "Cannot read properties of undefined (reading 'name')"
        );
        assert_eq!(cleaned("a `secret"), "a `…");
        assert_eq!(
            cleaned("failed to load https://charming.test/api/v1/worlds/ann/view\nagain"),
            "failed to load … again"
        );
        let long = cleaned(&"x".repeat(1000));
        assert_eq!(long.chars().count(), MESSAGE_CHARS + 1);
        assert!(long.ends_with('…'));
    }

    #[test]
    fn a_place_is_a_file_and_its_line() {
        assert!(a_place("creation.js"));
        assert!(a_place("creation.js:412"));
        assert!(a_place("preact.module.js:1:2345"));
        assert!(!a_place("https://charming.test/creation.js:1:2"));
        assert!(!a_place("../x.js:1"));
        assert!(!a_place("x.js:1:2:3"));
        assert!(!a_place("x.js:twelve"));
        assert!(!a_place(""));
    }

    /// An event a log layer was told: its level, target and fields.
    type Told = (tracing::Level, String, Vec<(String, String)>);

    /// What a log layer was told.
    #[derive(Clone, Default)]
    struct Said(Arc<Mutex<Vec<Told>>>);

    struct Fields(Vec<(String, String)>);

    impl Visit for Fields {
        fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
            self.0.push((field.name().into(), format!("{value:?}")));
        }
        fn record_str(&mut self, field: &Field, value: &str) {
            self.0.push((field.name().into(), value.into()));
        }
    }

    impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Said {
        fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
            let mut fields = Fields(Vec::new());
            event.record(&mut fields);
            let meta = event.metadata();
            self.0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push((*meta.level(), meta.target().into(), fields.0));
        }
    }

    /// A wait is a histogram by its kind, a resend a count by why, and a
    /// failure a count and a line of the log, at its level, which names
    /// where it was and how often.
    #[test]
    fn what_is_kept_is_counted_and_failures_are_said() {
        let exporter = InMemoryMetricExporter::default();
        let provider = SdkMeterProvider::builder()
            .with_reader(PeriodicReader::builder(exporter.clone()).build())
            .build();
        let page = Page::new(&provider.meter("test"));
        let kept = kept(batch(json!({
            "waits": [{ "kind": "maker.next", "ms": 900 }, { "kind": "maker.next", "ms": 15_000 }, { "kind": "map", "ms": 1300 }],
            "long_tasks": [{ "screen": "table", "ms": 1200 }],
            "resent": [{ "why": "timeout", "times": 2 }],
            "loads": [{ "ms": 2000 }],
            "failures": [{ "kind": "draw", "level": "error", "message": "x is undefined", "at": "play.js:712", "times": 4 }],
        })), NOW)
        .unwrap_or_else(|e| panic!("{}", e.message));
        let said = Said::default();
        let subscriber = tracing_subscriber::registry().with(said.clone());
        tracing::subscriber::with_default(subscriber, || record(&kept, &page));
        provider.force_flush().unwrap_or_else(|e| panic!("{e}"));

        let metrics = exporter
            .get_finished_metrics()
            .unwrap_or_else(|e| panic!("{e}"));
        let found: Vec<_> = metrics
            .iter()
            .flat_map(|r| r.scope_metrics())
            .flat_map(|s| s.metrics())
            .collect();
        let named = |name: &str| {
            found
                .iter()
                .find(|m| m.name() == name)
                .copied()
                .unwrap_or_else(|| panic!("no {name}"))
        };
        let by = |attributes: Vec<&KeyValue>, key: &str| {
            attributes
                .iter()
                .find(|kv| kv.key.as_str() == key)
                .map(|kv| kv.value.to_string())
        };
        let wait = named("charming.page.wait");
        assert_eq!(wait.unit(), "ms");
        match wait.data() {
            AggregatedMetrics::U64(MetricData::Histogram(h)) => {
                let mut points: Vec<_> = h
                    .data_points()
                    .map(|p| (by(p.attributes().collect(), "kind"), p.count(), p.sum()))
                    .collect();
                points.sort();
                assert_eq!(
                    points,
                    [
                        (Some("maker.next".into()), 2, 15_900),
                        (Some("map".into()), 1, 1300)
                    ]
                );
                // Fifteen seconds is told from a minute
                let point = h.data_points().next().unwrap_or_else(|| panic!("none"));
                assert!(point.bounds().any(|b| b.to_bits() == 15_000.0f64.to_bits()));
            }
            other => panic!("not a histogram: {other:?}"),
        }
        match named("charming.page.long_task").data() {
            AggregatedMetrics::U64(MetricData::Histogram(h)) => {
                let point = h.data_points().next().unwrap_or_else(|| panic!("none"));
                assert_eq!(
                    by(point.attributes().collect(), "screen").as_deref(),
                    Some("table")
                );
                assert_eq!(point.sum(), 1200);
            }
            other => panic!("not a histogram: {other:?}"),
        }
        match named("charming.page.resent").data() {
            AggregatedMetrics::U64(MetricData::Sum(sum)) => {
                let point = sum.data_points().next().unwrap_or_else(|| panic!("none"));
                assert_eq!(
                    by(point.attributes().collect(), "why").as_deref(),
                    Some("timeout")
                );
                assert_eq!(point.value(), 2);
            }
            other => panic!("not a count: {other:?}"),
        }
        match named("charming.page.load").data() {
            AggregatedMetrics::U64(MetricData::Histogram(h)) => {
                let point = h.data_points().next().unwrap_or_else(|| panic!("none"));
                assert_eq!((point.count(), point.sum()), (1, 2000));
            }
            other => panic!("not a histogram: {other:?}"),
        }
        match named("charming.page.failed").data() {
            AggregatedMetrics::U64(MetricData::Sum(sum)) => {
                let point = sum.data_points().next().unwrap_or_else(|| panic!("none"));
                assert_eq!(
                    by(point.attributes().collect(), "kind").as_deref(),
                    Some("draw")
                );
                assert_eq!(point.value(), 4);
            }
            other => panic!("not a count: {other:?}"),
        }

        let said = said
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        assert_eq!(said.len(), 1, "{:?}", *said);
        let (level, target, fields) = &said[0];
        assert_eq!(*level, tracing::Level::ERROR);
        assert_eq!(target, "charming_page");
        let field = |name: &str| {
            fields
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, v)| v.as_str())
        };
        assert_eq!(
            field("message"),
            Some("The page could not be drawn: x is undefined")
        );
        assert_eq!(field("failure"), Some("draw"));
        assert_eq!(field("at"), Some("play.js:712"));
        assert_eq!(field("times"), Some("4"));
    }

    /// A wait with its trace is a span, with its parts and the long tasks
    /// in it within it, its times put on the server's clock by the batch's
    /// `now`: the page's clock here is a minute fast. One whose ids are not
    /// ids, or which began too long ago, is counted but not traced.
    #[test]
    fn a_wait_and_what_was_in_it_are_spans_on_the_servers_clock() {
        let fast = NOW + 60_000;
        let trace = "4bf92f3577b34da6a3ce929d0e0e4736";
        let kept = kept(
            batch(json!({
                "now": fast,
                "waits": [
                    {
                        "kind": "maker.choice", "ms": 700, "trace": trace,
                        "span": "00f067aa0ba902b7", "start": fast - 5_000,
                        "parts": [
                            { "name": "draw", "span": "00f067aa0ba902b8", "start": fast - 4_700, "ms": 40 },
                            { "name": "paint", "span": "00f067aa0ba902b9", "start": fast - 4_700, "ms": 40 },
                        ],
                    },
                    { "kind": "maker.next", "ms": 300, "trace": "BOB", "span": "00f067aa0ba902b7", "start": fast - 5_000 },
                    { "kind": "map", "ms": 300, "trace": trace, "span": "00f067aa0ba902ba", "start": fast - 7_200_000 },
                    { "kind": "map", "ms": 300, "trace": "00000000000000000000000000000000", "span": "00f067aa0ba902ba", "start": fast - 5_000 },
                ],
                "long_tasks": [{
                    "screen": "maker", "ms": 450, "by": "frame", "script": "creation.js:workOutOwed",
                    "trace": trace, "parent": "00f067aa0ba902b7", "span": "00f067aa0ba902bb", "start": fast - 4_600,
                }, {
                    "screen": "maker", "ms": 60, "by": "lag", "script": "https://x.test/a.js",
                    "trace": trace, "parent": "00f067aa0ba902b7", "span": "00f067aa0ba902bc", "start": fast - 4_000,
                }],
            })),
            NOW,
        )
        .unwrap_or_else(|e| panic!("{}", e.message));
        assert_eq!(kept.waits.len(), 4);
        assert_eq!(
            kept.long_tasks,
            [("maker", "frame", 450), ("maker", "lag", 60)]
        );
        let named: Vec<_> = kept
            .spans
            .iter()
            .map(|s| (s.name, s.span.as_str(), s.parent.as_deref(), s.start, s.ms))
            .collect();
        assert_eq!(
            named,
            [
                (
                    "draw",
                    "00f067aa0ba902b8",
                    Some("00f067aa0ba902b7"),
                    NOW - 4_700,
                    40
                ),
                ("maker.choice", "00f067aa0ba902b7", None, NOW - 5_000, 700),
                (
                    "long task",
                    "00f067aa0ba902bb",
                    Some("00f067aa0ba902b7"),
                    NOW - 4_600,
                    450
                ),
                (
                    "long task",
                    "00f067aa0ba902bc",
                    Some("00f067aa0ba902b7"),
                    NOW - 4_000,
                    60
                ),
            ]
        );
        assert!(kept.spans.iter().all(|s| s.trace == trace));
        let script = |i: usize| {
            kept.spans[i]
                .attributes
                .iter()
                .find(|(k, _)| *k == "charming.script")
                .map(|(_, v)| v.as_str())
        };
        assert_eq!(script(2), Some("creation.js:workOutOwed"));
        assert_eq!(script(3), None);
    }

    /// A failure in what a person was doing keeps its trace, so its line
    /// is found from the trace; an id which is not one is left out.
    #[test]
    fn a_failure_keeps_the_trace_it_came_in() {
        let kept = kept(
            batch(json!({ "failures": [
                { "kind": "error", "level": "error", "message": "x", "trace": "4bf92f3577b34da6a3ce929d0e0e4736" },
                { "kind": "error", "level": "warn", "message": "y", "trace": "Bob" },
            ] })),
            NOW,
        )
        .unwrap_or_else(|e| panic!("{}", e.message));
        let traces: Vec<_> = kept.failures.iter().map(|f| f.trace.as_deref()).collect();
        assert_eq!(traces, [Some("4bf92f3577b34da6a3ce929d0e0e4736"), None]);
    }

    #[test]
    fn a_script_is_a_file_and_its_function() {
        assert!(a_script("creation.js"));
        assert!(a_script("creation.js:workOutOwed"));
        assert!(a_script("vdom.js:<anonymous>"));
        assert!(!a_script("https://charming.test/creation.js"));
        assert!(!a_script("creation.js:a b"));
        assert!(!a_script(""));
    }

    /// The page names only what the server knows: each kind here is in the
    /// page's own list, so neither drops what the other sends.
    #[test]
    fn the_page_and_the_server_know_the_same_kinds() {
        let page = include_str!("../../web/measure.js");
        for kind in WAITS
            .iter()
            .chain(&SCREENS)
            .chain(&FAILURES)
            .chain(&MEASURED_BY)
            .chain(&PARTS)
        {
            assert!(
                page.contains(&format!("\"{kind}\"")),
                "the page never says {kind}"
            );
        }
        let model = include_str!("../../web/model.js");
        for why in WHYS {
            assert!(
                model.contains(&format!("\"{why}\"")),
                "the model never says {why}"
            );
        }
    }
}
