//! The server's log: what it says on standard error, as it starts, stops,
//! warns and fails, as plain lines, or as JSON for a collector such as
//! Grafana Alloy to send to Loki, each line with the trace it was said in
//! (see Traces, logs and metrics in docs/server/api-server.md).

use std::fmt::Write as _;
use std::io::Write;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use opentelemetry::trace::TraceContextExt as _;
use serde_json::{Map, Value};
use tracing::dispatcher::WeakDispatch;
use tracing::field::{Field, Visit};
use tracing::{Dispatch, Event, Level, Subscriber};
use tracing_subscriber::layer::{Context, Layer};

/// How the log is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LogFormat {
    /// A line of plain words for each, as a person reads them in a
    /// terminal: a warning begins `Warning: `.
    Text,
    /// A JSON object on each line, with `time`, `level`, `target`,
    /// `message`, any other fields, and `trace_id` and `span_id` where it
    /// was said within a trace.
    Json,
}

impl LogFormat {
    /// The format `CHARMING_LOG_FORMAT` says, `text` if it says none.
    pub(crate) fn said(said: Option<&str>) -> Result<LogFormat, String> {
        match said.map(str::trim).filter(|s| !s.is_empty()) {
            None | Some("text") => Ok(LogFormat::Text),
            Some("json") => Ok(LogFormat::Json),
            Some(other) => Err(format!(
                "CHARMING_LOG_FORMAT is `{other}`: it is text or json"
            )),
        }
    }
}

/// Where the lines go: standard error, or what a test keeps.
type Writer = Box<dyn Fn() -> Box<dyn Write> + Send + Sync>;

/// Writes each event it is given as a line, as `LogFormat` says.
pub(crate) struct Log {
    format: LogFormat,
    writer: Writer,
    /// The subscriber it is part of, so a line can find the trace it was
    /// said in, which only the subscriber knows.
    dispatch: OnceLock<WeakDispatch>,
}

impl Log {
    /// A log on standard error.
    pub(crate) fn to_stderr(format: LogFormat) -> Log {
        Log::to(format, Box::new(|| Box::new(std::io::stderr())))
    }

    fn to(format: LogFormat, writer: Writer) -> Log {
        Log {
            format,
            writer,
            dispatch: OnceLock::new(),
        }
    }

    /// The line `event` is written as, with its newline.
    fn line(&self, event: &Event<'_>) -> String {
        let mut fields = Fields::default();
        event.record(&mut fields);
        let level = *event.metadata().level();
        match self.format {
            LogFormat::Text => {
                let mut line = String::new();
                if level == Level::WARN {
                    line.push_str("Warning: ");
                }
                line.push_str(&fields.message);
                for (name, value) in &fields.rest {
                    let _ = write!(line, " {name}={value}");
                }
                line.push('\n');
                line
            }
            LogFormat::Json => {
                let mut line = Map::new();
                line.insert("time".into(), Value::String(rfc3339(SystemTime::now())));
                line.insert("level".into(), Value::String(level.as_str().to_lowercase()));
                line.insert(
                    "target".into(),
                    Value::String(event.metadata().target().to_string()),
                );
                line.insert("message".into(), Value::String(fields.message));
                for (name, value) in fields.rest {
                    line.entry(name).or_insert(value);
                }
                // A line which names its own trace, as the page's failures
                // do, is in that trace, not the request's which said it
                if !line.contains_key("trace_id")
                    && let Some((trace, span)) = self.current_trace()
                {
                    line.insert("trace_id".into(), Value::String(trace));
                    line.insert("span_id".into(), Value::String(span));
                }
                format!("{}\n", Value::Object(line))
            }
        }
    }

    /// The trace and span a line is said in, as hex, if traces are sent.
    /// The span is the subscriber's current one, which this layer, given
    /// events alone, does not see for itself.
    fn current_trace(&self) -> Option<(String, String)> {
        let dispatch = self.dispatch.get()?.upgrade()?;
        let current = dispatch.current_span();
        let context = tracing_opentelemetry::get_otel_context(current.id()?, &dispatch)?;
        let span = context.span();
        let said = span.span_context();
        said.is_valid()
            .then(|| (said.trace_id().to_string(), said.span_id().to_string()))
    }
}

impl<S: Subscriber> Layer<S> for Log {
    fn on_register_dispatch(&self, subscriber: &Dispatch) {
        let _ = self.dispatch.set(subscriber.downgrade());
    }

    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let line = self.line(event);
        // The log failing to be written is no reason to stop the server
        let _ = (self.writer)().write_all(line.as_bytes());
    }
}

/// The trace a request is part of, as hex, if traces are sent: what a
/// failure's answer gives as its reference, for the operator to find it by.
pub(crate) fn trace_id() -> Option<String> {
    use tracing_opentelemetry::OpenTelemetrySpanExt as _;
    let context = tracing::Span::current().context();
    let span = context.span();
    let said = span.span_context();
    said.is_valid().then(|| said.trace_id().to_string())
}

/// An event's message, and its other fields, in the order given.
#[derive(Default)]
struct Fields {
    message: String,
    rest: Vec<(String, Value)>,
}

impl Visit for Fields {
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.message = value.to_string();
        } else {
            self.rest
                .push((field.name().to_string(), Value::String(value.to_string())));
        }
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.rest
            .push((field.name().to_string(), Value::from(value)));
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.rest
            .push((field.name().to_string(), Value::from(value)));
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.rest
            .push((field.name().to_string(), Value::Bool(value)));
    }

    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        let said = format!("{value:?}");
        if field.name() == "message" {
            self.message = said;
        } else {
            self.rest
                .push((field.name().to_string(), Value::String(said)));
        }
    }
}

/// A time as RFC 3339, in UTC to the millisecond, e.g.
/// `2026-12-03T14:05:09.123Z`. Only for the log, never for a game.
fn rfc3339(time: SystemTime) -> String {
    let since = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = since.as_secs();
    let (days, of_day) = (secs / 86_400, secs % 86_400);
    let (year, month, day) =
        charming_rpg_storage::files::civil(i64::try_from(days).unwrap_or_default());
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        of_day / 3600,
        of_day % 3600 / 60,
        of_day % 60,
        since.subsec_millis()
    )
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use opentelemetry::trace::TracerProvider as _;
    use opentelemetry_sdk::trace::SdkTracerProvider;
    use tracing_subscriber::layer::SubscriberExt as _;

    use super::*;

    /// What a log layer wrote, kept to be read.
    #[derive(Clone, Default)]
    struct Kept(Arc<Mutex<Vec<u8>>>);

    impl Write for Kept {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl Kept {
        fn lines(&self) -> Vec<String> {
            let bytes = self.0.lock().unwrap().clone();
            String::from_utf8(bytes)
                .unwrap()
                .lines()
                .map(String::from)
                .collect()
        }
    }

    /// The lines `say` writes, in `format`, with traces kept, and the trace
    /// it said them in.
    fn written(format: LogFormat, say: impl FnOnce()) -> (Vec<String>, Option<String>) {
        let kept = Kept::default();
        let writer = kept.clone();
        let log = Log::to(format, Box::new(move || Box::new(writer.clone())));
        let provider = SdkTracerProvider::builder().build();
        let subscriber = tracing_subscriber::registry()
            .with(log)
            .with(tracing_opentelemetry::layer().with_tracer(provider.tracer("test")));
        let trace = tracing::subscriber::with_default(subscriber, || {
            let span = tracing::info_span!("request");
            let _in = span.enter();
            say();
            trace_id()
        });
        (kept.lines(), trace)
    }

    /// A person reads the lines as the server has always said them: a
    /// warning begins `Warning: `, and nothing else is added.
    #[test]
    fn a_text_line_is_the_words_alone() {
        let (lines, _) = written(LogFormat::Text, || {
            tracing::info!("Stopping: every world is closed.");
            tracing::warn!("world w posts nothing to Discord: no link");
        });
        assert_eq!(
            lines,
            [
                "Stopping: every world is closed.",
                "Warning: world w posts nothing to Discord: no link"
            ]
        );
    }

    /// A JSON line has the time, the level, the words and any other
    /// fields, and the trace and span it was said in, so Loki and Tempo
    /// join them.
    #[test]
    fn a_json_line_says_the_trace_it_was_said_in() {
        let (lines, trace) = written(LogFormat::Json, || {
            tracing::error!(failure = 3, "Failure 3: the world's file failed");
        });
        let trace = trace.expect("a trace");
        assert_eq!(lines.len(), 1, "{lines:?}");
        let line: Value = serde_json::from_str(&lines[0]).unwrap();
        assert_eq!(line["level"], "error");
        assert_eq!(line["message"], "Failure 3: the world's file failed");
        assert_eq!(line["failure"], 3);
        assert_eq!(line["trace_id"], trace.as_str());
        assert_eq!(line["span_id"].as_str().map(str::len), Some(16));
        let time = line["time"].as_str().unwrap();
        assert!(time.len() == 24 && time.ends_with('Z'), "{time}");
    }

    /// A line which names its own trace, as a failure of the page's names
    /// the trace of what the person was doing, keeps it, and is not put in
    /// the trace of the request which brought it.
    #[test]
    fn a_line_which_names_its_trace_keeps_it() {
        let page = "4bf92f3577b34da6a3ce929d0e0e4736";
        let (lines, trace) = written(LogFormat::Json, || {
            tracing::error!(trace_id = page, "An error in the page: x");
        });
        assert!(trace.is_some_and(|t| t != page));
        let line: Value = serde_json::from_str(&lines[0]).unwrap();
        assert_eq!(line["trace_id"], page);
        assert_eq!(line.get("span_id"), None);
    }

    #[test]
    fn the_format_is_text_unless_said() {
        assert_eq!(LogFormat::said(None), Ok(LogFormat::Text));
        assert_eq!(LogFormat::said(Some(" ")), Ok(LogFormat::Text));
        assert_eq!(LogFormat::said(Some("json")), Ok(LogFormat::Json));
        let wrong = LogFormat::said(Some("xml")).unwrap_err();
        assert!(wrong.contains("`xml`"), "{wrong}");
    }

    #[test]
    fn a_time_is_written_as_rfc_3339_in_utc() {
        let at =
            |secs, millis| UNIX_EPOCH + Duration::from_secs(secs) + Duration::from_millis(millis);
        assert_eq!(rfc3339(at(0, 0)), "1970-01-01T00:00:00.000Z");
        // A leap day, and the end of a century which was a leap year
        assert_eq!(rfc3339(at(951_782_400, 5)), "2000-02-29T00:00:00.005Z");
        assert_eq!(rfc3339(at(1_796_333_093, 542)), "2026-12-03T21:24:53.542Z");
        assert_eq!(rfc3339(at(4_102_444_799, 999)), "2099-12-31T23:59:59.999Z");
    }
}
