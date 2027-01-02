use std::fmt;

use serde::{Serialize, Serializer};
use tracing::field::{Field, Visit};
use tracing_subscriber::field::RecordFields;
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::{FormatFields, FormattedFields};

// A span's fields as the JSON log format reads them: one object, in which a field recorded later
// is appended and wins over an earlier value. tracing-subscriber's `JsonFields` writes the same
// values, but parses and writes the whole object again for every field a span records.
#[derive(Debug, Default)]
pub(crate) struct SpanFields;

impl<'w> FormatFields<'w> for SpanFields {
    fn format_fields<R: RecordFields>(&self, mut writer: Writer<'w>, fields: R) -> fmt::Result {
        let mut object = Object::new();
        fields.record(&mut object);
        writer.write_str(&object.finish()?)
    }

    fn add_fields(
        &self,
        current: &'w mut FormattedFields<Self>,
        fields: &tracing::span::Record<'_>,
    ) -> fmt::Result {
        let mut object = Object::new();
        fields.record(&mut object);
        if object.json.is_empty() {
            return Ok(());
        }
        let added = object.finish()?;
        match current.fields.strip_suffix('}').map(str::len) {
            Some(open) if open > 1 => {
                current.fields.truncate(open);
                current.fields.push(',');
                current.fields.push_str(added.get(1..).unwrap_or_default());
            }
            _ => current.fields = added,
        }
        Ok(())
    }
}

struct Object {
    json: Vec<u8>,
    failed: bool,
}

/// What a value prints as, written as a string.
struct Printed<'a>(&'a dyn fmt::Debug);

impl Serialize for Printed<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&format_args!("{:?}", self.0))
    }
}

impl Object {
    fn new() -> Object {
        Object {
            // A request's id and method, or its status.
            json: Vec::with_capacity(96),
            failed: false,
        }
    }

    fn entry(&mut self, name: &str, value: impl Serialize) {
        self.json
            .push(if self.json.is_empty() { b'{' } else { b',' });
        let written = serde_json::to_writer(&mut self.json, name).and_then(|()| {
            self.json.push(b':');
            serde_json::to_writer(&mut self.json, &value)
        });
        self.failed |= written.is_err();
    }

    fn finish(mut self) -> Result<String, fmt::Error> {
        if self.failed {
            return Err(fmt::Error);
        }
        if self.json.is_empty() {
            self.json.push(b'{');
        }
        self.json.push(b'}');
        String::from_utf8(self.json).map_err(|_| fmt::Error)
    }
}

// The values `JsonFields` writes for each kind of field, `Display` and `Debug` ones as strings.
impl Visit for Object {
    fn record_f64(&mut self, field: &Field, value: f64) {
        self.entry(field.name(), value);
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.entry(field.name(), value);
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.entry(field.name(), value);
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.entry(field.name(), value);
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        self.entry(field.name(), value);
    }

    fn record_bytes(&mut self, field: &Field, value: &[u8]) {
        self.entry(field.name(), value);
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        let name = field.name();
        if name.starts_with("log.") {
            return;
        }
        let name = name.strip_prefix("r#").unwrap_or(name);
        self.entry(name, Printed(value));
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::sync::{Arc, Mutex};

    use super::SpanFields;

    #[derive(Clone, Default)]
    struct Lines(Arc<Mutex<Vec<u8>>>);

    impl Write for Lines {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn logged<N>(fields: N) -> String
    where
        N: for<'w> tracing_subscriber::fmt::FormatFields<'w> + Send + Sync + 'static,
    {
        let lines = Lines::default();
        let writer = lines.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(move || writer.clone())
            .without_time()
            .json()
            .flatten_event(true)
            .with_current_span(true)
            .with_span_list(false)
            .fmt_fields(fields)
            .finish();
        tracing::subscriber::with_default(subscriber, || {
            let span = tracing::info_span!(
                "request",
                request_id = %"req_1",
                method = ?"POST",
                r#type = ?"model",
                route = tracing::field::Empty,
                status = tracing::field::Empty,
                ratio = 0.5,
                infinite = f64::INFINITY,
                count = -3_i64,
                large = u128::MAX,
                ok = true,
                quote = "a \"quoted\" line\nwith a break",
                bytes = &b"ab"[..],
                pieces = ?["tab\t", "ü", "\u{1}", "\\"],
            );
            let _in_span = span.enter();
            tracing::info!("before");
            span.record("status", 200_u16);
            tracing::info!("after");
            span.record("status", 503_u16);
            span.record("route", "/v1/messages");
            tracing::warn!(error = %"timed out", "last");
        });
        let bytes = lines.0.lock().unwrap().clone();
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn log_lines_read_as_with_tracing_subscribers_json_fields() {
        let ours = logged(SpanFields);
        assert_eq!(
            ours,
            logged(tracing_subscriber::fmt::format::JsonFields::new())
        );
        assert_eq!(ours.lines().count(), 3, "{ours}");
        let last: serde_json::Value = serde_json::from_str(ours.lines().last().unwrap()).unwrap();
        assert_eq!(last["span"]["status"], 503);
        assert_eq!(last["span"]["route"], "/v1/messages");
        assert_eq!(last["span"]["type"], "\"model\"");
        assert!(last["span"]["infinite"].is_null(), "{last}");
    }

    #[test]
    fn a_span_without_fields_logs_an_empty_object() {
        let lines = Lines::default();
        let writer = lines.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(move || writer.clone())
            .without_time()
            .json()
            .with_current_span(true)
            .fmt_fields(SpanFields)
            .finish();
        tracing::subscriber::with_default(subscriber, || {
            let span = tracing::info_span!("job", id = tracing::field::Empty);
            let _in_span = span.enter();
            tracing::info!("ran");
        });
        let line = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
        let line: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(line["span"], serde_json::json!({ "name": "job" }));
    }
}
