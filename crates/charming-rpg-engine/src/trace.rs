//! Spans of the engine's work, for a server which sends them on (see Traces,
//! logs and metrics in docs/server/api-server.md). Built only with the `trace` feature;
//! without it, as in the browser's modules, each is nothing.
//!
//! A span reads the time, and so does a phase, to sum a stretch of time's,
//! so nothing here is read back: it only names work the engine does, and
//! says what it worked out and how long it took, never the reverse (see
//! Determinism in AGENTS.md).

/// A count as a span holds it: signed, as OpenTelemetry's numbers are, so
/// a collector can compare it, where an unsigned one would be sent as text.
#[cfg(feature = "trace")]
pub(crate) fn number(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// A rule of the game which failed as it ran, whole, with the file and line
/// it is at, to the server's log, so the place is kept where a GM reads the
/// sentence alone (see Errors in actions in docs/engine/worlds.md).
/// A text is said the first time, then every hundredth time with how often,
/// so a rule polled every second does not fill the log, nor goes quiet in it
/// for good. Nothing without the `trace` feature, as in the browser's modules.
#[cfg_attr(not(feature = "trace"), allow(unused_variables))]
pub(crate) fn content_error(text: &str) {
    #[cfg(feature = "trace")]
    {
        use std::collections::BTreeMap;
        use std::sync::{Mutex, OnceLock};
        static SEEN: OnceLock<Mutex<BTreeMap<String, u64>>> = OnceLock::new();
        let mut seen = SEEN
            .get_or_init(Mutex::default)
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if seen.len() >= 256 && !seen.contains_key(text) {
            seen.clear();
        }
        let times = seen.entry(text.to_string()).or_insert(0);
        *times += 1;
        if *times == 1 {
            tracing::warn!(target: "charming::content", "a rule of the game failed: {text}");
        } else if times.is_multiple_of(100) {
            tracing::warn!(target: "charming::content", "a rule of the game failed, {times} times now: {text}");
        }
    }
}

/// The span of a tick, from its start until it ends, and the work in it is
/// its children, e.g. the store's.
pub(crate) struct TickSpan {
    #[cfg(feature = "trace")]
    span: tracing::span::EnteredSpan,
}

/// How a tick ended, for its span.
#[cfg_attr(not(feature = "trace"), allow(dead_code))]
pub(crate) enum TickEnd {
    Accepted,
    Waiting,
    Halted(&'static str),
}

impl TickSpan {
    /// Starts the span of tick number `tick`, started by `kind`, e.g. an
    /// action or a unit of time. A unit of time is one of many in a long
    /// stretch, so its span is `debug`, and the stretch's is the one sent.
    #[cfg_attr(not(feature = "trace"), allow(unused_variables))]
    pub(crate) fn start(kind: &'static str, tick: u64) -> TickSpan {
        #[cfg(feature = "trace")]
        {
            use tracing::field::Empty;
            let span = if kind == "time" {
                tracing::debug_span!(
                    "tick",
                    charming.kind = kind,
                    charming.tick = number(tick),
                    charming.passes = Empty,
                    charming.steps = Empty,
                    charming.outcome = Empty,
                    charming.halt = Empty,
                )
            } else {
                tracing::info_span!(
                    "tick",
                    charming.kind = kind,
                    charming.tick = number(tick),
                    charming.passes = Empty,
                    charming.steps = Empty,
                    charming.outcome = Empty,
                    charming.halt = Empty,
                )
            };
            TickSpan {
                span: span.entered(),
            }
        }
        #[cfg(not(feature = "trace"))]
        TickSpan {}
    }

    /// Ends the span: the Passes the tick ran, the steps of its budget it
    /// used, and how it ended.
    #[cfg_attr(not(feature = "trace"), allow(unused_variables))]
    pub(crate) fn end(self, passes: u32, steps: u64, ended: TickEnd) {
        #[cfg(feature = "trace")]
        {
            let span = self.span;
            span.record("charming.passes", i64::from(passes));
            span.record("charming.steps", number(steps));
            let outcome = match ended {
                TickEnd::Accepted => "accepted",
                TickEnd::Waiting => "waiting",
                TickEnd::Halted(why) => {
                    span.record("charming.halt", why);
                    "halted"
                }
            };
            span.record("charming.outcome", outcome);
        }
    }
}

/// A part of a tick's work, timed so a slow tick says where its time went.
#[derive(Clone, Copy)]
pub(crate) enum Phase {
    /// Copying the world for the tick to change, so a halted tick leaves
    /// it as it was.
    Copy,
    /// Running the tick's rules: the action, command or unit of time, and
    /// every Pass of what it triggers.
    Rules,
    /// Storing the tick: the world after it, its entries, and the world
    /// before it, for undo.
    Store,
}

#[cfg(feature = "trace")]
impl Phase {
    fn name(self) -> &'static str {
        match self {
            Phase::Copy => "copy world",
            Phase::Rules => "rules",
            Phase::Store => "store",
        }
    }
}

/// The span of a phase of a tick, ended when it is dropped. Within a
/// stretch of time, which sends no span for each unit, its time is added
/// to the stretch's (see `Stretch`).
pub(crate) struct PhaseSpan {
    #[cfg(feature = "trace")]
    phase: Phase,
    #[cfg(feature = "trace")]
    started: std::time::Instant,
    #[cfg(feature = "trace")]
    _span: tracing::span::EnteredSpan,
}

impl PhaseSpan {
    /// Starts the span of `phase`, under the span current, e.g. a tick's.
    #[cfg_attr(not(feature = "trace"), allow(unused_variables))]
    pub(crate) fn start(phase: Phase) -> PhaseSpan {
        PhaseSpan {
            #[cfg(feature = "trace")]
            phase,
            #[cfg(feature = "trace")]
            started: std::time::Instant::now(),
            #[cfg(feature = "trace")]
            _span: tracing::info_span!("phase", otel.name = phase.name()).entered(),
        }
    }

    /// Ends the span, before the end of the scope it was started in.
    pub(crate) fn end(self) {}
}

#[cfg(feature = "trace")]
impl Drop for PhaseSpan {
    fn drop(&mut self) {
        let micros = u64::try_from(self.started.elapsed().as_micros()).unwrap_or(u64::MAX);
        let phase = self.phase;
        STRETCH.with(|stretch| {
            if let Some(totals) = stretch.borrow_mut().as_mut() {
                totals.add(phase, micros);
            }
        });
    }
}

/// The time of each phase, summed over the ticks of a stretch of time.
#[cfg(feature = "trace")]
#[derive(Default)]
struct Totals {
    ticks: u64,
    copy: u64,
    rules: u64,
    store: u64,
}

#[cfg(feature = "trace")]
impl Totals {
    fn add(&mut self, phase: Phase, micros: u64) {
        let sum = match phase {
            Phase::Copy => {
                self.ticks += 1;
                &mut self.copy
            }
            Phase::Rules => &mut self.rules,
            Phase::Store => &mut self.store,
        };
        *sum = sum.saturating_add(micros);
    }
}

#[cfg(feature = "trace")]
thread_local! {
    /// The totals of the stretch of time this thread is passing, if any.
    static STRETCH: std::cell::RefCell<Option<Totals>> = const { std::cell::RefCell::new(None) };
}

/// A stretch of time being passed, from its start until it is dropped:
/// its units' ticks send no spans of their own, at `info`, so as it ends it
/// says on its own span, `time passes`, how many ticks it ran and how long
/// it spent copying the world, running rules and storing, in milliseconds,
/// so a Long Rest of 4,800 units says where its time went in one span.
pub(crate) struct Stretch {
    #[cfg(feature = "trace")]
    outer: Option<Totals>,
}

impl Stretch {
    /// Starts a stretch, within the span `time passes`, which has the
    /// fields `charming.ticks`, `charming.copy_ms`, `charming.rules_ms` and
    /// `charming.store_ms` to fill.
    pub(crate) fn start() -> Stretch {
        Stretch {
            #[cfg(feature = "trace")]
            outer: STRETCH.with(|stretch| stretch.borrow_mut().replace(Totals::default())),
        }
    }
}

#[cfg(feature = "trace")]
impl Drop for Stretch {
    fn drop(&mut self) {
        let totals = STRETCH
            .with(|stretch| std::mem::replace(&mut *stretch.borrow_mut(), self.outer.take()));
        if let Some(totals) = totals {
            let span = tracing::Span::current();
            span.record("charming.ticks", number(totals.ticks));
            span.record("charming.copy_ms", number(totals.copy / 1000));
            span.record("charming.rules_ms", number(totals.rules / 1000));
            span.record("charming.store_ms", number(totals.store / 1000));
        }
    }
}
