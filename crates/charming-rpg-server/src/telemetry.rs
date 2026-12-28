//! Where the server's time goes: a span for every request, and within it
//! the world's work, and metrics of what holds up a world, sent by OTLP over
//! HTTP to a collector the operator names, e.g. Grafana Alloy (see Traces,
//! logs and metrics in docs/server/api-server.md). Nothing is sent, and no span is kept,
//! when none is named. The log, on
//! standard error, is written by the same subscriber (see `logs`).
//!
//! Spans read the time, so nothing in them reaches a game result, the
//! Timeline or a replay: the engine only names its work, and never reads a
//! span back (see Determinism in AGENTS.md).

use std::io::Read as _;
use std::sync::{Arc, OnceLock, Weak};
use std::time::{Duration, SystemTime};

use axum::extract::{MatchedPath, Request as Asked};
use axum::middleware::Next;
use axum::response::Response as Answer;
use opentelemetry::KeyValue;
use opentelemetry::metrics::{
    Counter, Histogram, Meter, MeterProvider as _, ObservableCounter, ObservableGauge,
};
use opentelemetry::trace::{
    SpanContext, SpanId, SpanKind, Status, TraceContextExt as _, TraceFlags, TraceId, TraceState,
    TracerProvider as _,
};
use opentelemetry::{Context as Traced, InstrumentationScope};
use opentelemetry_http::{Bytes, HttpClient, HttpError, Request, Response};
use opentelemetry_otlp::{Protocol, WithExportConfig as _, WithHttpConfig as _};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::metrics::SdkMeterProvider;
use opentelemetry_sdk::trace::{
    BatchSpanProcessor, SdkTracerProvider, SpanData, SpanEvents, SpanLinks, SpanProcessor as _,
};
use tracing::Instrument as _;
use tracing::Level;
use tracing::field::Empty;
use tracing::{Metadata, Subscriber};
use tracing_opentelemetry::OpenTelemetrySpanExt as _;
use tracing_subscriber::Layer as _;
use tracing_subscriber::filter::{DynFilterFn, LevelFilter, filter_fn};
use tracing_subscriber::layer::Context;
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::registry::LookupSpan;

use crate::logs::{Log, LogFormat};
use crate::quotas::Connections;
use crate::version::VERSION;
use crate::worlds::Worlds;

use charming_rpg_engine::PageCounts;

/// What the server is called in a collector, unless `OTEL_SERVICE_NAME`
/// says otherwise.
const SERVICE: &str = "charming";

/// What the page is called in a collector, after the server's own name:
/// its spans are its own service, so Tempo tells them from the server's.
const PAGE_SERVICE: &str = "page";

/// The variables which name a collector for traces, the first for traces
/// alone, as OpenTelemetry's own exporters read them.
const TRACES: [&str; 2] = [
    "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT",
    "OTEL_EXPORTER_OTLP_ENDPOINT",
];

/// The same, for metrics.
const METRICS: [&str; 2] = [
    "OTEL_EXPORTER_OTLP_METRICS_ENDPOINT",
    "OTEL_EXPORTER_OTLP_ENDPOINT",
];

/// The least a span must be to be sent, unless `CHARMING_TRACE_LEVEL` says
/// otherwise.
const LEVEL: LevelFilter = LevelFilter::INFO;

/// The most a collector's answer may be. It says only whether it took the
/// spans, so anything larger is not one.
const MOST_ANSWERED: u64 = 64 * 1024;

/// How long a collector has to take a batch of spans or metrics.
pub(crate) const SEND_TIME: Duration = Duration::from_secs(10);

/// The server's log, and the traces and metrics being sent, until the
/// server stops. Dropping it sends what is left, and waits for that.
pub struct Telemetry {
    traces: Option<(SdkTracerProvider, String)>,
    metrics: Option<(SdkMeterProvider, String)>,
    /// The gauges and counts read as metrics are sent, kept while they are.
    watching: Watching,
}

/// What is read as metrics are sent (see `Telemetry::watch`).
#[derive(Default)]
struct Watching {
    gauges: Vec<ObservableGauge<u64>>,
    counts: Vec<ObservableCounter<u64>>,
}

/// What the server counts, once metrics are sent (see Traces, logs and
/// metrics in docs/server/api-server.md). Each is made once, so counting costs nothing more
/// than the count, and nothing when metrics are not sent.
struct Instruments {
    /// How long each job waited in its world's queue, in milliseconds.
    wait: Histogram<u64>,
    /// The requests and connections refused by a limit, by which.
    refused: Counter<u64>,
    /// The requests a session's cookie authorised and which were refused as
    /// forged, by why.
    forged: Counter<u64>,
    /// The pages built and the pages kept, by kind.
    pages: Counter<u64>,
    /// The roles and seats of a world read, by whether they were kept, and
    /// those let go of as a member changed.
    members: Counter<u64>,
    /// How long each part of a stretch of time passing in parts ran, in
    /// milliseconds.
    part: Histogram<u64>,
    /// How long a read waited, while time passed in parts, in milliseconds.
    read_wait: Histogram<u64>,
    /// Event streams which fell too far behind and were sent one notice of
    /// everything missed.
    lagged: Counter<u64>,
    /// The ticks run, by what started each and how it ended.
    ticks: Counter<u64>,
    /// What pages measured, and sent back.
    page: Page,
}

static INSTRUMENTS: OnceLock<Instruments> = OnceLock::new();

/// Where the page's spans go, once traces are sent: a batch at a time, as
/// the server's own, but as a service of its own.
struct PageSpans {
    processor: BatchSpanProcessor,
    scope: InstrumentationScope,
}

static PAGE_SPANS: OnceLock<PageSpans> = OnceLock::new();

/// A span the page measured and sent back, as it was, with the ids the page
/// gave it, so the server's spans of its requests, which the page named
/// their parent by `traceparent`, are within it, in one trace.
pub(crate) struct PageSpan {
    /// What it was, e.g. `maker.choice`, or `long task`.
    pub(crate) name: &'static str,
    pub(crate) trace: TraceId,
    pub(crate) span: SpanId,
    /// The wait a long task came in, if any.
    pub(crate) parent: Option<SpanId>,
    pub(crate) start: SystemTime,
    pub(crate) end: SystemTime,
    pub(crate) attributes: Vec<KeyValue>,
}

/// Sends a span of the page's, if traces are sent.
pub(crate) fn page_span(said: PageSpan) {
    let Some(spans) = PAGE_SPANS.get() else {
        return;
    };
    spans.processor.on_end(SpanData {
        span_context: SpanContext::new(
            said.trace,
            said.span,
            TraceFlags::SAMPLED,
            false,
            TraceState::default(),
        ),
        parent_span_id: said.parent.unwrap_or(SpanId::INVALID),
        parent_span_is_remote: false,
        span_kind: if said.parent.is_some() {
            SpanKind::Internal
        } else {
            SpanKind::Client
        },
        name: said.name.into(),
        start_time: said.start,
        end_time: said.end,
        attributes: said.attributes,
        dropped_attributes_count: 0,
        events: SpanEvents::default(),
        links: SpanLinks::default(),
        status: Status::Unset,
        instrumentation_scope: spans.scope.clone(),
    });
}

/// The page's span which a request was sent in, from its `traceparent`
/// (W3C Trace Context), if it says one well: the request's span is then
/// within the page's, in its trace. Always sampled, as the server sends
/// every span, whatever the page says.
fn sent_within(headers: &axum::http::HeaderMap) -> Option<SpanContext> {
    let said = headers.get("traceparent")?.to_str().ok()?;
    let mut parts = said.split('-');
    let (version, trace, span, _flags) =
        (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    let hex = |part: &str, len: usize| {
        part.len() == len
            && part
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    };
    if version != "00" || parts.next().is_some() || !hex(trace, 32) || !hex(span, 16) {
        return None;
    }
    let trace = TraceId::from_hex(trace).ok()?;
    let span = SpanId::from_hex(span).ok()?;
    (trace != TraceId::INVALID && span != SpanId::INVALID).then(|| {
        SpanContext::new(
            trace,
            span,
            TraceFlags::SAMPLED,
            true,
            TraceState::default(),
        )
    })
}

impl Instruments {
    fn new(meter: &Meter) -> Instruments {
        Instruments {
            wait: meter
                .u64_histogram("charming.world.wait")
                .with_unit("ms")
                .with_description("How long a request's job waited for its world's earlier ones")
                .build(),
            refused: meter
                .u64_counter("charming.limit.refused")
                .with_description("Requests and connections refused by a limit, by which")
                .build(),
            forged: meter
                .u64_counter("charming.session.forged")
                .with_description(
                    "Requests a session's cookie authorised and which were refused as not from the page, by why",
                )
                .build(),
            pages: meter
                .u64_counter("charming.pages")
                .with_description("Pages built, and pages given as kept, by kind")
                .build(),
            members: meter
                .u64_counter("charming.members.kept")
                .with_description(
                    "A world's roles and seats read, by whether they were kept, and those let go of as a member changed",
                )
                .build(),
            part: meter
                .u64_histogram("charming.passing.part")
                .with_unit("ms")
                .with_description("How long a part of a stretch of time passing in parts ran")
                .build(),
            read_wait: meter
                .u64_histogram("charming.passing.read_wait")
                .with_unit("ms")
                .with_description(
                    "How long a request which reads waited for its world while time passed in parts",
                )
                .build(),
            lagged: meter
                .u64_counter("charming.stream.lagged")
                .with_description(
                    "Event streams which fell too far behind, and were told of everything missed at once",
                )
                .build(),
            ticks: meter
                .u64_counter("charming.ticks")
                .with_description("Ticks run, by what started each and how it ended")
                .build(),
            page: Page::new(meter),
        }
    }
}

/// What the page measured of a person's waits, and how it failed, as it
/// sends them back (see What the page sends in docs/server/api-server.md). Each is by one
/// of a few kinds the server knows, so none has more than a handful of
/// series.
pub(crate) struct Page {
    /// From a person's click to the page settled after it, in
    /// milliseconds, by what it was.
    pub(crate) wait: Histogram<u64>,
    /// A task which kept the page from answering, in milliseconds, by the
    /// screen it was on.
    pub(crate) long_task: Histogram<u64>,
    /// The page's requests sent again, by why.
    pub(crate) resent: Counter<u64>,
    /// From the page beginning to load to its first screen drawn, in
    /// milliseconds.
    pub(crate) load: Histogram<u64>,
    /// The page's failures, by kind, each a line of the log too.
    pub(crate) failed: Counter<u64>,
}

/// The edges of the buckets of the page's times, in milliseconds, so a wait
/// of 15 seconds, as one was in the session of 2026-12-03, is told from one
/// of a minute. OpenTelemetry takes them as floating point: they are whole
/// milliseconds, and nothing is worked out with them here.
const PAGE_BUCKETS: [f64; 14] = [
    25.0, 50.0, 100.0, 250.0, 500.0, 750.0, 1_000.0, 2_500.0, 5_000.0, 10_000.0, 15_000.0,
    30_000.0, 60_000.0, 120_000.0,
];

impl Page {
    pub(crate) fn new(meter: &Meter) -> Page {
        Page {
            wait: meter
                .u64_histogram("charming.page.wait")
                .with_unit("ms")
                .with_description(
                    "How long a person waited on the page, from a click to the page settled after it",
                )
                .with_boundaries(PAGE_BUCKETS.to_vec())
                .build(),
            long_task: meter
                .u64_histogram("charming.page.long_task")
                .with_unit("ms")
                .with_description("Tasks which kept the page from answering for 50 ms or more")
                .with_boundaries(PAGE_BUCKETS.to_vec())
                .build(),
            resent: meter
                .u64_counter("charming.page.resent")
                .with_description("The page's requests sent again")
                .build(),
            load: meter
                .u64_histogram("charming.page.load")
                .with_unit("ms")
                .with_description("From the page beginning to load to its first screen drawn")
                .with_boundaries(PAGE_BUCKETS.to_vec())
                .build(),
            failed: meter
                .u64_counter("charming.page.failed")
                .with_description(
                    "The page's failures: a screen it could not draw, or an error it did not catch",
                )
                .build(),
        }
    }
}

/// The page's instruments, if metrics are sent: with none, what pages send
/// is taken and dropped.
pub(crate) fn page() -> Option<&'static Page> {
    INSTRUMENTS.get().map(|counted| &counted.page)
}

/// Counts a job's wait in its world's queue, if metrics are sent.
pub(crate) fn waited(ms: u64) {
    if let Some(counted) = INSTRUMENTS.get() {
        counted.wait.record(ms, &[]);
    }
}

/// What a limit refused, as a few kinds, so none has more than a handful
/// of series: one counter by which, as an operator asks "what is refusing?"
/// first, and one query then says it for every kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Limit {
    /// A user's worlds, at `Limits::worlds_each`.
    Worlds,
    /// A user's library characters, at `Limits::characters_each`.
    Characters,
    /// A user's event streams, at `Limits::streams_each`.
    Streams,
    /// What a user makes in a minute, at `Limits::makes_a_minute`.
    Makes,
    /// The connections open, at `Limits::connections`.
    Connections,
    /// A request not answered in a minute, and given up.
    RequestTime,
    /// A world which did not answer a request in 30 seconds.
    WorldTime,
    /// A world with `MAX_WAITING` requests waiting: busy for everyone.
    WorldBusy,
    /// A player with `PLAYER_PLACES` of a world's places taken: crowded
    /// out of their own share, while the world is not busy for others.
    PlayerPlaces,
}

impl Limit {
    fn name(self) -> &'static str {
        match self {
            Limit::Worlds => "worlds",
            Limit::Characters => "characters",
            Limit::Streams => "streams",
            Limit::Makes => "makes",
            Limit::Connections => "connections",
            Limit::RequestTime => "request_time",
            Limit::WorldTime => "world_time",
            Limit::WorldBusy => "world_busy",
            Limit::PlayerPlaces => "player_places",
        }
    }
}

/// Why a request a session's cookie authorised was refused as forged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Forged {
    /// It did not send `Charming-Page`: a form or a link on another site,
    /// or a client which should send its session in `Authorization`.
    NoPageHeader,
    /// The browser said it came from another site.
    OtherSite,
}

impl Forged {
    fn name(self) -> &'static str {
        match self {
            Forged::NoPageHeader => "no_page_header",
            Forged::OtherSite => "other_site",
        }
    }

    /// For the log: nothing of who sent it or what it said.
    pub(crate) fn said(self) -> &'static str {
        match self {
            Forged::NoPageHeader => "it did not come from the page (no `Charming-Page`)",
            Forged::OtherSite => "it came from another site",
        }
    }
}

impl Instruments {
    fn refuse(&self, limit: Limit) {
        self.refused.add(1, &[KeyValue::new("limit", limit.name())]);
    }

    fn forge(&self, why: Forged) {
        self.forged.add(1, &[KeyValue::new("why", why.name())]);
    }

    fn count_pages(&self, kinds: &[(&'static str, PageCounts)]) {
        for (kind, counts) in kinds {
            for (result, n) in [("built", counts.built), ("kept", counts.kept)] {
                if n > 0 {
                    self.pages.add(
                        n,
                        &[
                            KeyValue::new("kind", *kind),
                            KeyValue::new("result", result),
                        ],
                    );
                }
            }
        }
    }

    fn count_members(&self, result: &'static str, n: u64) {
        if n > 0 {
            self.members.add(n, &[KeyValue::new("result", result)]);
        }
    }
}

/// Counts a request or connection refused by `limit`, if metrics are sent.
pub(crate) fn refused(limit: Limit) {
    if let Some(counted) = INSTRUMENTS.get() {
        counted.refuse(limit);
    }
}

/// Counts a request refused as forged, if metrics are sent.
pub(crate) fn forged(why: Forged) {
    if let Some(counted) = INSTRUMENTS.get() {
        counted.forge(why);
    }
}

/// Counts the pages a world built and kept, as of kind, if metrics are
/// sent. Each page is counted once (see `Game::take_page_counts`).
pub(crate) fn pages(kinds: Vec<(&'static str, PageCounts)>) {
    if let Some(counted) = INSTRUMENTS.get() {
        counted.count_pages(&kinds);
    }
}

/// Counts a world's roles and seats read, kept or not, if metrics are sent.
pub(crate) fn members_read(kept: bool) {
    if let Some(counted) = INSTRUMENTS.get() {
        counted.count_members(if kept { "hit" } else { "miss" }, 1);
    }
}

/// Counts `n` worlds' roles and seats let go of, if metrics are sent.
pub(crate) fn members_dropped(n: usize) {
    if let Some(counted) = INSTRUMENTS.get() {
        counted.count_members("dropped", u64::try_from(n).unwrap_or(u64::MAX));
    }
}

/// Counts an event stream which fell too far behind, if metrics are sent.
pub(crate) fn stream_lagged() {
    if let Some(counted) = INSTRUMENTS.get() {
        counted.lagged.add(1, &[]);
    }
}

/// Counts how long a part of time passing ran, if metrics are sent.
pub(crate) fn part_passed(ms: u64) {
    if let Some(counted) = INSTRUMENTS.get() {
        counted.part.record(ms, &[]);
    }
}

/// Counts how long a read waited while time passed in parts, if metrics
/// are sent.
pub(crate) fn read_waited(ms: u64) {
    if let Some(counted) = INSTRUMENTS.get() {
        counted.read_wait.record(ms, &[]);
    }
}

impl Telemetry {
    /// Writes the log to standard error, as `CHARMING_LOG_FORMAT` says (see
    /// `logs`), and sends traces and metrics to the collector the
    /// environment names, if it names one, as `OTEL_EXPORTER_OTLP_ENDPOINT`
    /// does, unless `OTEL_SDK_DISABLED` is `true`. A collector named which
    /// cannot be used stops the server starting, rather than leaving it
    /// untraced unawares.
    pub fn start() -> Result<Telemetry, String> {
        let format = LogFormat::said(std::env::var("CHARMING_LOG_FORMAT").ok().as_deref())?;
        // Charming's own lines, as the server has always said them, and
        // nothing a library says
        let log = Log::to_stderr(format).with_filter(filter_fn(|said| {
            said.is_event() && said.target().starts_with("charming") && *said.level() <= Level::INFO
        }));
        let read = |name: &str| std::env::var(name).ok();
        let traces = match named(read, &TRACES) {
            Some(endpoint) => {
                let provider = traces(&endpoint)?;
                let _ = PAGE_SPANS.set(page_spans(&endpoint)?);
                Some((provider, endpoint))
            }
            None => None,
        };
        let metrics = match named(read, &METRICS) {
            Some(endpoint) => {
                let provider = metrics(&endpoint)?;
                let _ = INSTRUMENTS.set(Instruments::new(&provider.meter(SERVICE)));
                Some((provider, endpoint))
            }
            None => None,
        };
        let ticks = INSTRUMENTS
            .get()
            .map(|counted| ticks_layer(counted.ticks.clone()));
        let level = level(std::env::var("CHARMING_TRACE_LEVEL").ok().as_deref())?;
        let sent = traces.as_ref().map(|(provider, _)| {
            tracing_opentelemetry::layer()
                .with_tracer(provider.tracer(SERVICE))
                .with_filter(sent_at(level))
        });
        // Set once for the process; a second server in it, as in a test,
        // keeps the first's.
        let _ = tracing::subscriber::set_global_default(
            tracing_subscriber::registry()
                .with(log)
                .with(sent)
                .with(ticks),
        );
        Ok(Telemetry {
            traces,
            metrics,
            watching: Watching::default(),
        })
    }

    /// Reads what is open now, as metrics are sent, for as long as `worlds`
    /// is served: the requests waiting for each world, the worlds open, the
    /// connections open, and the users' store's pool.
    pub fn watch(&mut self, worlds: &Arc<Worlds>, connections: &Connections) {
        let Some((provider, _)) = &self.metrics else {
            return;
        };
        self.watching = watching(&provider.meter(SERVICE), worlds, connections);
    }

    /// Where traces and metrics go, said as the server starts, if anywhere.
    pub fn describe(&self) -> Vec<String> {
        let mut said = Vec::new();
        if let Some((_, endpoint)) = &self.traces {
            said.push(format!("Traces are sent to {endpoint}."));
        }
        if let Some((_, endpoint)) = &self.metrics {
            said.push(format!("Metrics are sent to {endpoint}."));
        }
        said
    }
}

/// The gauges and counts read as metrics are sent: each holds `worlds` and
/// `connections` weakly, or as a cheap handle, so none keeps a server alive.
fn watching(meter: &Meter, worlds: &Arc<Worlds>, connections: &Connections) -> Watching {
    let whole = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
    let mut watching = Watching::default();
    let weak: Weak<Worlds> = Arc::downgrade(worlds);
    let seen = weak.clone();
    watching.gauges.push(
        meter
            .u64_observable_gauge("charming.world.waiting")
            .with_description("Requests waiting for each open world, counting the one it works on")
            .with_callback(move |observer| {
                let Some(worlds) = seen.upgrade() else {
                    return;
                };
                for (world, waiting) in worlds.waiting() {
                    observer.observe(whole(waiting), &[KeyValue::new("charming.world", world)]);
                }
            })
            .build(),
    );
    let seen = weak.clone();
    watching.gauges.push(
        meter
            .u64_observable_gauge("charming.worlds.open")
            .with_description("Worlds open: loaded, with a worker, until they are idle")
            .with_callback(move |observer| {
                if let Some(worlds) = seen.upgrade() {
                    observer.observe(whole(worlds.waiting().len()), &[]);
                }
            })
            .build(),
    );
    let open = connections.clone();
    watching.gauges.push(
        meter
            .u64_observable_gauge("charming.connections.open")
            .with_description("Connections open, event streams among them")
            .with_callback(move |observer| observer.observe(whole(open.open()), &[]))
            .build(),
    );
    let seen = weak.clone();
    watching.gauges.push(
        meter
            .u64_observable_gauge("charming.users.pool.in_use")
            .with_description("The users' store's connections in use")
            .with_callback(move |observer| {
                if let Some(pool) = pool_of(&seen) {
                    observer.observe(u64::from(pool.open.saturating_sub(pool.idle)), &[]);
                }
            })
            .build(),
    );
    let seen = weak.clone();
    watching.gauges.push(
        meter
            .u64_observable_gauge("charming.users.pool.waiting")
            .with_description("Requests waiting for one of the users' store's connections")
            .with_callback(move |observer| {
                if let Some(pool) = pool_of(&seen) {
                    observer.observe(u64::from(pool.waiting), &[]);
                }
            })
            .build(),
    );
    watching.counts.push(
        meter
            .u64_observable_counter("charming.users.pool.timeouts")
            .with_description(
                "Requests which gave up waiting for one of the users' store's connections",
            )
            .with_callback(move |observer| {
                if let Some(pool) = pool_of(&weak) {
                    observer.observe(pool.timeouts, &[]);
                }
            })
            .build(),
    );
    watching
}

/// How the users' store's pool is used, if the server has one.
fn pool_of(worlds: &Weak<Worlds>) -> Option<charming_rpg_storage::PoolState> {
    worlds
        .upgrade()?
        .sign_in()
        .and_then(|sign_in| sign_in.users().pool_state())
}

/// The layer which counts ticks into `counter`, reading no span but a
/// tick's.
fn ticks_layer<S>(counter: Counter<u64>) -> impl tracing_subscriber::Layer<S>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    Ticks(counter).with_filter(filter_fn(|said| said.is_span() && said.name() == "tick"))
}

/// Counts each tick as its span ends, by what started it and how it ended,
/// so ticks a second come from `rate`, with none of the ticks of a
/// stretch of time left out for being at `debug`: it reads spans, it
/// changes nothing.
struct Ticks(Counter<u64>);

/// What a tick's span said it was, read as it was made and ended.
#[derive(Default)]
struct TickSaid {
    kind: Option<String>,
    outcome: Option<String>,
}

/// Reads the fields a tick's span says of itself.
struct Reads<'a>(&'a mut TickSaid);

impl tracing::field::Visit for Reads<'_> {
    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        match field.name() {
            "charming.kind" => self.0.kind = Some(value.to_string()),
            "charming.outcome" => self.0.outcome = Some(value.to_string()),
            _ => {}
        }
    }

    fn record_debug(&mut self, _: &tracing::field::Field, _: &dyn std::fmt::Debug) {}
}

impl<S> tracing_subscriber::Layer<S> for Ticks
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    fn on_new_span(
        &self,
        attributes: &tracing::span::Attributes<'_>,
        id: &tracing::span::Id,
        context: Context<'_, S>,
    ) {
        let mut said = TickSaid::default();
        attributes.record(&mut Reads(&mut said));
        if let Some(span) = context.span(id) {
            span.extensions_mut().insert(said);
        }
    }

    fn on_record(
        &self,
        id: &tracing::span::Id,
        values: &tracing::span::Record<'_>,
        context: Context<'_, S>,
    ) {
        if let Some(span) = context.span(id)
            && let Some(said) = span.extensions_mut().get_mut::<TickSaid>()
        {
            values.record(&mut Reads(said));
        }
    }

    fn on_close(&self, id: tracing::span::Id, context: Context<'_, S>) {
        let Some(span) = context.span(&id) else {
            return;
        };
        let Some(said) = span.extensions_mut().remove::<TickSaid>() else {
            return;
        };
        // A tick which ended without saying how is one dropped part way
        self.0.add(
            1,
            &[
                KeyValue::new("charming.kind", said.kind.unwrap_or_default()),
                KeyValue::new(
                    "outcome",
                    said.outcome.unwrap_or_else(|| "dropped".to_string()),
                ),
            ],
        );
    }
}

/// Sends spans to `endpoint`, a batch at a time.
fn traces(endpoint: &str) -> Result<SdkTracerProvider, String> {
    let exporter = opentelemetry_otlp::SpanExporter::builder()
        .with_http()
        .with_protocol(Protocol::HttpBinary)
        .with_http_client(Ureq(ureq::AgentBuilder::new().timeout(SEND_TIME).build()))
        .build()
        .map_err(|e| format!("cannot send traces to {endpoint}: {e}"))?;
    Ok(SdkTracerProvider::builder()
        .with_batch_exporter(exporter)
        .with_resource(resource())
        .build())
}

/// Sends the page's spans to `endpoint`, as the server's, from a service of
/// its own, the server's name and `-page`.
fn page_spans(endpoint: &str) -> Result<PageSpans, String> {
    let exporter = opentelemetry_otlp::SpanExporter::builder()
        .with_http()
        .with_protocol(Protocol::HttpBinary)
        .with_http_client(Ureq(ureq::AgentBuilder::new().timeout(SEND_TIME).build()))
        .build()
        .map_err(|e| format!("cannot send the page's traces to {endpoint}: {e}"))?;
    let mut processor = BatchSpanProcessor::builder(exporter).build();
    let server = std::env::var("OTEL_SERVICE_NAME").unwrap_or_else(|_| SERVICE.to_string());
    processor.set_resource(
        &Resource::builder()
            .with_service_name(format!("{server}-{PAGE_SERVICE}"))
            .with_attribute(KeyValue::new("service.version", VERSION))
            .build(),
    );
    Ok(PageSpans {
        processor,
        scope: InstrumentationScope::builder(PAGE_SERVICE).build(),
    })
}

/// Sends metrics to `endpoint`, read as often as
/// `OTEL_METRIC_EXPORT_INTERVAL` says, in milliseconds, by default a
/// minute.
fn metrics(endpoint: &str) -> Result<SdkMeterProvider, String> {
    let exporter = opentelemetry_otlp::MetricExporter::builder()
        .with_http()
        .with_protocol(Protocol::HttpBinary)
        .with_http_client(Ureq(ureq::AgentBuilder::new().timeout(SEND_TIME).build()))
        .build()
        .map_err(|e| format!("cannot send metrics to {endpoint}: {e}"))?;
    Ok(SdkMeterProvider::builder()
        .with_periodic_exporter(exporter)
        .with_resource(resource())
        .build())
}

/// What the server is, to a collector: its name and version.
fn resource() -> Resource {
    let mut resource =
        Resource::builder().with_attribute(KeyValue::new("service.version", VERSION));
    if std::env::var("OTEL_SERVICE_NAME").is_err() {
        resource = resource.with_service_name(SERVICE);
    }
    resource.build()
}

impl Telemetry {
    /// Sends the last traces and metrics, as the server stops: whether the
    /// collector took them, or `None` if none are sent. Nothing is recorded
    /// after.
    pub fn finish(&mut self) -> Option<bool> {
        let mut took = None;
        let mut sent = |ok: bool| took = Some(took.unwrap_or(true) && ok);
        // The process is ending: a collector gone is no reason to wait
        if let Some((traces, _)) = self.traces.take() {
            sent(traces.shutdown().is_ok());
            if let Some(page) = PAGE_SPANS.get() {
                sent(page.processor.shutdown().is_ok());
            }
        }
        if let Some((metrics, _)) = self.metrics.take() {
            sent(metrics.shutdown().is_ok());
        }
        took
    }
}

impl Drop for Telemetry {
    fn drop(&mut self) {
        self.finish();
    }
}

/// The collector the environment names, by `read`, if any, by the first of
/// `endpoints` it gives.
fn named(read: impl Fn(&str) -> Option<String>, endpoints: &[&str]) -> Option<String> {
    if read("OTEL_SDK_DISABLED").is_some_and(|d| d.trim().eq_ignore_ascii_case("true")) {
        return None;
    }
    endpoints
        .iter()
        .filter_map(|name| read(name))
        .map(|e| e.trim().to_string())
        .find(|e| !e.is_empty())
}

/// The name of the span of a stretch of time (see `Game::pass_time`).
const STRETCH: &str = "time passes";

/// Which spans are sent, at `level`: those at it or above, but for what is
/// within a stretch of time, which is `debug`, as each unit's tick is, so a
/// Long Rest sends one span, not thousands, which would overflow the queue
/// of spans to send.
///
/// Only Charming's own spans are sent, never a library's: Twilight's span for
/// a request to Discord holds its path, which for a webhook is its token, and
/// a trace store is read by more people than the log is. Nothing in the
/// dashboards is read from a library's spans (see Traces, logs and metrics in
/// docs/server/api-server.md).
fn sent_at<S>(level: LevelFilter) -> DynFilterFn<S, impl Fn(&Metadata<'_>, &Context<'_, S>) -> bool>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    let quiet = level < LevelFilter::DEBUG;
    DynFilterFn::new(move |said: &Metadata<'_>, within: &Context<'_, S>| {
        said.target().starts_with("charming")
            && level >= *said.level()
            && !(quiet
                && said.is_span()
                && within
                    .lookup_current()
                    .is_some_and(|parent| parent.name() == STRETCH))
    })
}

/// Which spans and events the server sends to its collector, as a test reads
/// them: `sent_at` as it is by default.
#[doc(hidden)]
pub fn exported<S>() -> DynFilterFn<S, impl Fn(&Metadata<'_>, &Context<'_, S>) -> bool>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    sent_at(LEVEL)
}

/// The least a span must be to be sent: `error`, `warn`, `info`, `debug`
/// or `trace`.
fn level(said: Option<&str>) -> Result<LevelFilter, String> {
    match said.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(LEVEL),
        Some(said) => said.parse().map_err(|_| {
            format!(
                "CHARMING_TRACE_LEVEL is `{said}`: it is one of error, warn, info, debug or trace"
            )
        }),
    }
}

/// A count as a span holds it: signed, as OpenTelemetry's numbers are, so
/// a collector can compare it, where an unsigned one would be sent as text.
pub(crate) fn number(n: impl TryInto<i64>) -> i64 {
    n.try_into().unwrap_or(i64::MAX)
}

/// A span for each request, named by its method and its route's pattern,
/// e.g. `GET /api/v1/worlds/{world}/view`, never by its path, which holds
/// ids and codes; with its status, and the world it is to, if any. What
/// role sent it, and which seat it plays, are recorded as they are worked
/// out. No token, body, email or name is recorded.
pub(crate) async fn traced(request: Asked, next: Next) -> Answer {
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map_or("unmatched", MatchedPath::as_str)
        .to_string();
    let method = request.method().clone();
    let span = tracing::info_span!(
        "request",
        otel.name = %format_args!("{method} {route}"),
        otel.kind = "server",
        otel.status_code = Empty,
        http.request.method = %method,
        http.route = %route,
        http.response.status_code = Empty,
        charming.world = Empty,
        charming.role = Empty,
        charming.seat = Empty,
    );
    if let Some(world) = world_of(&route, request.uri().path()) {
        span.record("charming.world", world);
    }
    // Sent by the page within something a person did: the page's trace
    if let Some(page) = sent_within(request.headers()) {
        let _ = span.set_parent(Traced::new().with_remote_span_context(page));
    }
    let answer = next.run(request).instrument(span.clone()).await;
    let status = answer.status();
    span.record("http.response.status_code", number(status.as_u16()));
    if status.is_server_error() {
        span.record("otel.status_code", "ERROR");
    }
    answer
}

/// The world a request is to, if its route is to one.
fn world_of<'a>(route: &str, path: &'a str) -> Option<&'a str> {
    route.strip_prefix("/api/v1/worlds/{world}")?;
    path.strip_prefix("/api/v1/worlds/")?
        .split('/')
        .next()
        .filter(|w| !w.is_empty())
}

/// Sends a batch of spans by `ureq`, as the server already sends its other
/// requests. The exporter sends from a thread of its own, so waiting here
/// holds up no request.
#[derive(Debug)]
struct Ureq(ureq::Agent);

#[async_trait::async_trait]
impl HttpClient for Ureq {
    async fn send_bytes(&self, request: Request<Bytes>) -> Result<Response<Bytes>, HttpError> {
        let (parts, body) = request.into_parts();
        let mut call = self
            .0
            .request(parts.method.as_str(), &parts.uri.to_string());
        for (name, value) in &parts.headers {
            if let Ok(value) = value.to_str() {
                call = call.set(name.as_str(), value);
            }
        }
        let answer = match call.send_bytes(&body) {
            Ok(answer) | Err(ureq::Error::Status(_, answer)) => answer,
            Err(e) => return Err(Box::new(e)),
        };
        let status = answer.status();
        let mut read = Vec::new();
        answer
            .into_reader()
            .take(MOST_ANSWERED)
            .read_to_end(&mut read)?;
        Ok(Response::builder().status(status).body(Bytes::from(read))?)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let vars: BTreeMap<String, String> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        move |name| vars.get(name).cloned()
    }

    /// No collector named sends nothing; one for traces alone comes before
    /// one for everything; and the SDK turned off sends nothing either.
    #[test]
    fn a_collector_is_sent_to_only_when_named() {
        let for_traces = |read| named(read, &TRACES);
        assert_eq!(for_traces(env(&[])), None);
        assert_eq!(
            for_traces(env(&[("OTEL_EXPORTER_OTLP_ENDPOINT", " ")])),
            None
        );
        assert_eq!(
            for_traces(env(&[("OTEL_EXPORTER_OTLP_ENDPOINT", "http://tempo:4318")])),
            Some("http://tempo:4318".to_string())
        );
        assert_eq!(
            for_traces(env(&[
                ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://all:4318"),
                (
                    "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT",
                    "http://tempo:4318/v1/traces"
                ),
            ])),
            Some("http://tempo:4318/v1/traces".to_string())
        );
        assert_eq!(
            for_traces(env(&[
                ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://tempo:4318"),
                ("OTEL_SDK_DISABLED", "TRUE"),
            ])),
            None
        );
        // Metrics have their own, which comes first, as traces do
        let for_metrics = |read| named(read, &METRICS);
        assert_eq!(
            for_metrics(env(&[
                ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://alloy:4318"),
                (
                    "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT",
                    "http://tempo:4318/v1/traces"
                ),
            ])),
            Some("http://alloy:4318".to_string())
        );
        assert_eq!(
            for_metrics(env(&[(
                "OTEL_EXPORTER_OTLP_METRICS_ENDPOINT",
                "http://prometheus:9090/api/v1/otlp/v1/metrics"
            )])),
            Some("http://prometheus:9090/api/v1/otlp/v1/metrics".to_string())
        );
        assert_eq!(
            for_traces(env(&[(
                "OTEL_EXPORTER_OTLP_METRICS_ENDPOINT",
                "http://prometheus:9090/api/v1/otlp/v1/metrics"
            )])),
            None
        );
    }

    /// Only a route to a world has one, and its id is read from the path
    /// in the place the pattern gives it.
    #[test]
    fn a_world_is_read_only_from_a_route_to_one() {
        assert_eq!(
            world_of("/api/v1/worlds/{world}/view", "/api/v1/worlds/w1/view"),
            Some("w1")
        );
        assert_eq!(
            world_of("/api/v1/worlds/{world}", "/api/v1/worlds/w1"),
            Some("w1")
        );
        assert_eq!(world_of("/api/v1/worlds", "/api/v1/worlds"), None);
        assert_eq!(world_of("unmatched", "/api/v1/worlds/w1/nothing"), None);
    }

    /// The metrics a provider has flushed, by name.
    fn flushed(
        provider: &SdkMeterProvider,
        exporter: &opentelemetry_sdk::metrics::InMemoryMetricExporter,
    ) -> Vec<opentelemetry_sdk::metrics::data::ResourceMetrics> {
        provider.force_flush().unwrap();
        exporter.get_finished_metrics().unwrap()
    }

    /// A provider whose metrics a test reads.
    fn measured() -> (
        SdkMeterProvider,
        opentelemetry_sdk::metrics::InMemoryMetricExporter,
    ) {
        use opentelemetry_sdk::metrics::{InMemoryMetricExporter, PeriodicReader};
        let exporter = InMemoryMetricExporter::default();
        let provider = SdkMeterProvider::builder()
            .with_reader(PeriodicReader::builder(exporter.clone()).build())
            .build();
        (provider, exporter)
    }

    /// The points of the count `name`, by the value of its attribute `by`,
    /// last flush; or of a gauge, if it is one.
    fn points(
        metrics: &[opentelemetry_sdk::metrics::data::ResourceMetrics],
        name: &str,
        by: &[&str],
    ) -> BTreeMap<String, u64> {
        use opentelemetry_sdk::metrics::data::{AggregatedMetrics, MetricData};
        let found = metrics
            .iter()
            .flat_map(|r| r.scope_metrics())
            .flat_map(|s| s.metrics())
            .find(|m| m.name() == name)
            .unwrap_or_else(|| panic!("no {name}"));
        let key = |attributes: Vec<&KeyValue>| {
            by.iter()
                .map(|k| {
                    attributes
                        .iter()
                        .find(|kv| kv.key.as_str() == *k)
                        .map_or(String::new(), |kv| kv.value.to_string())
                })
                .collect::<Vec<_>>()
                .join("/")
        };
        match found.data() {
            AggregatedMetrics::U64(MetricData::Sum(sum)) => sum
                .data_points()
                .map(|p| (key(p.attributes().collect()), p.value()))
                .collect(),
            AggregatedMetrics::U64(MetricData::Gauge(gauge)) => gauge
                .data_points()
                .map(|p| (key(p.attributes().collect()), p.value()))
                .collect(),
            AggregatedMetrics::U64(MetricData::Histogram(h)) => h
                .data_points()
                .map(|p| (key(p.attributes().collect()), p.sum()))
                .collect(),
            other => panic!("not a count, gauge or histogram: {other:?}"),
        }
    }

    /// A job's wait is a histogram in milliseconds.
    #[test]
    fn waits_are_counted() {
        use opentelemetry_sdk::metrics::data::{AggregatedMetrics, MetricData};

        let (provider, exporter) = measured();
        let counted = Instruments::new(&provider.meter(SERVICE));
        counted.wait.record(3, &[]);
        counted.wait.record(7_400, &[]);
        let metrics = flushed(&provider, &exporter);
        let found: Vec<_> = metrics
            .iter()
            .flat_map(|r| r.scope_metrics())
            .flat_map(|s| s.metrics())
            .collect();
        let wait = found
            .iter()
            .find(|m| m.name() == "charming.world.wait")
            .expect("a wait");
        assert_eq!(wait.unit(), "ms");
        match wait.data() {
            AggregatedMetrics::U64(MetricData::Histogram(h)) => {
                let point = h.data_points().next().unwrap();
                assert_eq!((point.count(), point.sum()), (2, 7_403));
            }
            other => panic!("not a histogram: {other:?}"),
        }
    }

    /// An event stream which fell behind is counted.
    #[test]
    fn a_stream_which_fell_behind_is_counted() {
        let (provider, exporter) = measured();
        let counted = Instruments::new(&provider.meter(SERVICE));
        counted.lagged.add(1, &[]);
        counted.lagged.add(1, &[]);
        let metrics = flushed(&provider, &exporter);
        assert_eq!(points(&metrics, "charming.stream.lagged", &[])[""], 2);
    }

    /// Each limit is counted by its own name, and a player crowded out of
    /// their share is told apart from a world busy for everyone.
    #[test]
    fn what_a_limit_refused_is_counted_by_which() {
        let (provider, exporter) = measured();
        let counted = Instruments::new(&provider.meter(SERVICE));
        for limit in [
            Limit::Worlds,
            Limit::Characters,
            Limit::Streams,
            Limit::Makes,
            Limit::Connections,
            Limit::RequestTime,
            Limit::WorldTime,
            Limit::WorldBusy,
            Limit::PlayerPlaces,
            Limit::PlayerPlaces,
        ] {
            counted.refuse(limit);
        }
        let metrics = flushed(&provider, &exporter);
        let refused = points(&metrics, "charming.limit.refused", &["limit"]);
        assert_eq!(
            refused.into_iter().collect::<Vec<_>>(),
            [
                ("characters".to_string(), 1),
                ("connections".to_string(), 1),
                ("makes".to_string(), 1),
                ("player_places".to_string(), 2),
                ("request_time".to_string(), 1),
                ("streams".to_string(), 1),
                ("world_busy".to_string(), 1),
                ("world_time".to_string(), 1),
                ("worlds".to_string(), 1),
            ]
        );
    }

    /// A request forged is counted by why, and what is said of it in the
    /// log holds nothing of who sent it.
    #[test]
    fn a_forged_request_is_counted_by_why() {
        let (provider, exporter) = measured();
        let counted = Instruments::new(&provider.meter(SERVICE));
        counted.forge(Forged::NoPageHeader);
        counted.forge(Forged::OtherSite);
        counted.forge(Forged::OtherSite);
        let metrics = flushed(&provider, &exporter);
        let forged = points(&metrics, "charming.session.forged", &["why"]);
        assert_eq!(forged["no_page_header"], 1);
        assert_eq!(forged["other_site"], 2);
        for why in [Forged::NoPageHeader, Forged::OtherSite] {
            assert!(!why.said().contains("http"), "{}", why.said());
        }
    }

    /// Pages are counted by kind and whether they were built or kept, and a
    /// kind which built none says no built.
    #[test]
    fn pages_are_counted_by_kind_and_result() {
        let (provider, exporter) = measured();
        let counted = Instruments::new(&provider.meter(SERVICE));
        counted.count_pages(&[
            ("sheet", PageCounts { built: 2, kept: 5 }),
            ("map", PageCounts { built: 0, kept: 3 }),
        ]);
        counted.count_pages(&[("sheet", PageCounts { built: 1, kept: 0 })]);
        let metrics = flushed(&provider, &exporter);
        let pages = points(&metrics, "charming.pages", &["kind", "result"]);
        assert_eq!(
            pages.into_iter().collect::<Vec<_>>(),
            [
                ("map/kept".to_string(), 3),
                ("sheet/built".to_string(), 3),
                ("sheet/kept".to_string(), 5),
            ]
        );
    }

    /// A world's roles and seats are counted as hit or missed, and the
    /// worlds' let go of as a member changed.
    #[test]
    fn roles_and_seats_kept_are_counted() {
        let (provider, exporter) = measured();
        let counted = Instruments::new(&provider.meter(SERVICE));
        counted.count_members("miss", 1);
        counted.count_members("hit", 1);
        counted.count_members("hit", 1);
        counted.count_members("dropped", 3);
        counted.count_members("dropped", 0);
        let metrics = flushed(&provider, &exporter);
        let kept = points(&metrics, "charming.members.kept", &["result"]);
        assert_eq!((kept["hit"], kept["miss"], kept["dropped"]), (2, 1, 3));
    }

    /// The parts of a stretch of time, and the reads which waited for
    /// them, are timed in milliseconds.
    #[test]
    fn time_passing_in_parts_is_timed() {
        let (provider, exporter) = measured();
        let counted = Instruments::new(&provider.meter(SERVICE));
        counted.part.record(900, &[]);
        counted.part.record(1_000, &[]);
        counted.read_wait.record(40, &[]);
        let metrics = flushed(&provider, &exporter);
        assert_eq!(points(&metrics, "charming.passing.part", &[])[""], 1_900);
        assert_eq!(points(&metrics, "charming.passing.read_wait", &[])[""], 40);
    }

    /// Ticks are counted as their spans end, by what started them and how
    /// they ended, those of a stretch of time too, though their spans are
    /// `debug`, and one which never said how is counted as dropped.
    #[test]
    fn ticks_are_counted_by_kind_and_outcome() {
        let (provider, exporter) = measured();
        let counted = Instruments::new(&provider.meter(SERVICE));
        let subscriber = tracing_subscriber::registry().with(ticks_layer(counted.ticks));
        tracing::subscriber::with_default(subscriber, || {
            let tick = |kind: &'static str, outcome: Option<&'static str>| {
                let span =
                    tracing::debug_span!("tick", charming.kind = kind, charming.outcome = Empty);
                if let Some(outcome) = outcome {
                    span.record("charming.outcome", outcome);
                }
            };
            tick("action", Some("accepted"));
            tick("action", Some("accepted"));
            tick("action", Some("halted"));
            tick("time", Some("accepted"));
            tick("free move", None);
            // Not a tick
            tracing::info_span!("request", charming.kind = "action").in_scope(|| {});
        });
        let metrics = flushed(&provider, &exporter);
        let ticks = points(&metrics, "charming.ticks", &["charming.kind", "outcome"]);
        assert_eq!(
            ticks.into_iter().collect::<Vec<_>>(),
            [
                ("action/accepted".to_string(), 2),
                ("action/halted".to_string(), 1),
                ("free move/dropped".to_string(), 1),
                ("time/accepted".to_string(), 1),
            ]
        );
    }

    /// Worlds open, requests waiting and connections open are read as
    /// metrics are sent, and a server with no users' store has no pool to
    /// say anything of.
    #[test]
    fn what_is_open_is_read_as_metrics_are_sent() {
        let dir = tempfile::tempdir().unwrap();
        let worlds = Arc::new(
            Worlds::new(crate::Config {
                content: dir.path().join("content"),
                worlds: dir.path().join("worlds"),
                idle: None,
                clock: Arc::new(|| Box::new(charming_rpg_engine::storage::FixedClock(0))),
                server_token: None,
                oidc: None,
                tls: None,
                discord: crate::DiscordPosting::Off,
                files: crate::FilesConfig::default(),
                limits: Default::default(),
            })
            .unwrap(),
        );
        let (provider, exporter) = measured();
        let connections = Connections::new(0);
        let _watching = watching(&provider.meter(SERVICE), &worlds, &connections);
        let metrics = flushed(&provider, &exporter);
        assert_eq!(points(&metrics, "charming.worlds.open", &[])[""], 0);
        assert_eq!(points(&metrics, "charming.connections.open", &[])[""], 0);
        let names: Vec<_> = metrics
            .iter()
            .flat_map(|r| r.scope_metrics())
            .flat_map(|s| s.metrics())
            .map(|m| m.name().to_string())
            .collect();
        assert!(
            !names.iter().any(|n| n.starts_with("charming.users.pool")),
            "{names:?}"
        );
    }

    /// The spans a filter lets through, of a stretch of time with a unit's
    /// tick and its storing within it, and an action's tick beside it.
    fn spans_sent(level: LevelFilter) -> Vec<&'static str> {
        use std::sync::Mutex;

        struct Names(Arc<Mutex<Vec<&'static str>>>);
        impl<S: Subscriber> tracing_subscriber::Layer<S> for Names {
            fn on_new_span(
                &self,
                attrs: &tracing::span::Attributes<'_>,
                _: &tracing::span::Id,
                _: Context<'_, S>,
            ) {
                self.0.lock().unwrap().push(attrs.metadata().name());
            }
        }
        let names = Arc::new(Mutex::new(Vec::new()));
        let subscriber = tracing_subscriber::registry()
            .with(Names(Arc::clone(&names)).with_filter(sent_at(level)));
        tracing::subscriber::with_default(subscriber, || {
            tracing::info_span!("time passes").in_scope(|| {
                tracing::debug_span!("tick").in_scope(|| {});
                tracing::info_span!("sqlite commit").in_scope(|| {});
            });
            tracing::info_span!("tick").in_scope(|| {
                tracing::info_span!("sqlite commit").in_scope(|| {});
            });
            // A library's, as Twilight's for a request to a webhook, whose
            // path is its token: never sent
            tracing::info_span!(target: "twilight_http::client", "request").in_scope(|| {});
        });
        names.lock().unwrap().clone()
    }

    /// A stretch of time is one span, with nothing within it, but at
    /// `debug`, so a Long Rest's 4,800 units do not overflow the queue.
    #[test]
    fn a_stretch_of_time_is_one_span_unless_asked_for_more() {
        assert_eq!(
            spans_sent(LevelFilter::INFO),
            ["time passes", "tick", "sqlite commit"]
        );
        assert_eq!(
            spans_sent(LevelFilter::DEBUG),
            [
                "time passes",
                "tick",
                "sqlite commit",
                "tick",
                "sqlite commit"
            ]
        );
    }

    #[test]
    fn the_level_is_info_unless_said() {
        assert_eq!(level(None), Ok(LevelFilter::INFO));
        assert_eq!(level(Some("")), Ok(LevelFilter::INFO));
        assert_eq!(level(Some("debug")), Ok(LevelFilter::DEBUG));
        let wrong = level(Some("loud")).unwrap_err();
        assert!(wrong.contains("`loud`"), "{wrong}");
    }
    /// A request the page sent within what a person did names its span by
    /// `traceparent`, and the request's span is within it; anything else is
    /// no parent, and the request's trace is its own.
    #[test]
    fn a_page_span_is_read_from_traceparent() {
        let with = |said: &str| {
            let mut headers = axum::http::HeaderMap::new();
            headers.insert("traceparent", said.parse().unwrap());
            sent_within(&headers)
        };
        let parent = with("00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-00")
            .unwrap_or_else(|| panic!("not read"));
        assert_eq!(
            parent.trace_id().to_string(),
            "4bf92f3577b34da6a3ce929d0e0e4736"
        );
        assert_eq!(parent.span_id().to_string(), "00f067aa0ba902b7");
        // Sent whatever the page says of sampling, as the server sends all
        assert!(parent.is_sampled());
        for bad in [
            "01-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01",
            "00-00000000000000000000000000000000-00f067aa0ba902b7-01",
            "00-4bf92f3577b34da6a3ce929d0e0e4736-0000000000000000-01",
            "00-4BF92F3577B34DA6A3CE929D0E0E4736-00f067aa0ba902b7-01",
            "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01-x",
            "00-4bf92f-00f067aa0ba902b7-01",
            "Bob",
        ] {
            assert!(with(bad).is_none(), "{bad}");
        }
        assert!(sent_within(&axum::http::HeaderMap::new()).is_none());
    }
}
