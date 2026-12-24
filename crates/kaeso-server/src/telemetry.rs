use metrics_exporter_prometheus::{BuildError, Matcher, PrometheusBuilder, PrometheusHandle};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::format::FmtSpan;

use crate::config::{LogConfig, LogFormat};

mod span_fields;

#[derive(Debug, thiserror::Error)]
pub enum TelemetryError {
    #[error("KAESO_LOG_LEVEL (log.level) is not a valid filter: {0}")]
    Filter(#[from] tracing_subscriber::filter::ParseError),
    #[error("cannot install the logger: {0}")]
    Logger(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("cannot configure metrics: {0}")]
    Buckets(#[source] BuildError),
    #[error("cannot install the metrics recorder: {0}")]
    Recorder(#[source] BuildError),
}

pub fn init_logging(config: &LogConfig) -> Result<(), TelemetryError> {
    let filter = EnvFilter::try_new(&config.level)?;
    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_span_events(FmtSpan::NONE)
        .with_writer(std::io::stdout);
    let result = match config.format {
        LogFormat::Json => builder
            .json()
            .flatten_event(true)
            .with_current_span(true)
            .with_span_list(false)
            .fmt_fields(span_fields::SpanFields)
            .try_init(),
        LogFormat::Text => builder.try_init(),
    };
    result.map_err(TelemetryError::Logger)
}

/// What a provider or another server said, for the gateway's log: its words may quote a key or what
/// an app sent, at any length, so the log gets their beginning without anything like a key.
pub struct Said<'a>(pub &'a str);

const SAID: usize = 300;
// Enough to redact in: a key or token that a shorter text would cut in two is found whole.
const READ: usize = 8 * 1024;

fn start_of(text: &str, most: usize) -> &str {
    let mut end = text.len().min(most);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.get(..end).unwrap_or_default()
}

impl std::fmt::Display for Said<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut read = start_of(self.0, READ);
        if read.len() < self.0.len() {
            // The last word may be the start of a key that no longer looks like one.
            read = read
                .rsplit_once(char::is_whitespace)
                .map_or("", |(before, _)| before);
        }
        let clean = kaeso_core::secret::redact_tokens(read);
        let start = start_of(&clean, SAID);
        f.write_str(start)?;
        if start.len() < clean.len() || read.len() < self.0.len() {
            f.write_str("…")?;
        }
        Ok(())
    }
}

/// An address from the settings, for the log and the console: without the user name and password or
/// the query a mirror may ask for.
pub fn shown(url: &url::Url) -> String {
    let mut plain = url.clone();
    let _ = plain.set_username("");
    let _ = plain.set_password(None);
    plain.set_fragment(None);
    plain.set_query(None);
    if url.query().is_some() {
        format!("{plain}?…")
    } else {
        plain.into()
    }
}

/// A failed request in words, with its causes and without the address it was sent to.
pub fn unsent(e: reqwest::Error) -> String {
    let e = e.without_url();
    let mut message = e.to_string();
    let mut cause = std::error::Error::source(&e);
    while let Some(c) = cause {
        message = format!("{message}: {c}");
        cause = c.source();
    }
    message
}

const LATENCY_BUCKETS: &[f64] = &[
    0.001, 0.0025, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 30.0, 60.0,
    120.0, 300.0, 600.0,
];

// Kaeso's own work before a provider call takes from about 0.1 ms to tens of milliseconds,
// below the first latency bucket.
const OVERHEAD_BUCKETS: &[f64] = &[
    0.0001, 0.00025, 0.0005, 0.001, 0.0025, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 1.0,
];

fn builder() -> Result<PrometheusBuilder, TelemetryError> {
    PrometheusBuilder::new()
        .set_buckets(LATENCY_BUCKETS)
        .and_then(|b| {
            b.set_buckets_for_metric(
                Matcher::Full(crate::metrics::GATEWAY_OVERHEAD.to_owned()),
                OVERHEAD_BUCKETS,
            )
        })
        .map_err(TelemetryError::Buckets)
}

pub fn init_metrics() -> Result<PrometheusHandle, TelemetryError> {
    let handle = builder()?
        .install_recorder()
        .map_err(TelemetryError::Recorder)?;
    crate::metrics::describe();
    Ok(handle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_provider_said_is_logged_without_keys_and_cut_short() {
        assert_eq!(Said("The model is busy.").to_string(), "The model is busy.");
        let key = "sk-proj-0123456789abcdefghij";
        assert_eq!(
            Said(&format!("Incorrect API key provided: {key}.")).to_string(),
            "Incorrect API key provided: sk-[redacted]."
        );
        let quoted = format!(
            "Invalid message: {}",
            "ein geheimer Prompt ä ".repeat(5_000)
        );
        let said = Said(&quoted).to_string();
        assert!(said.len() <= SAID + '…'.len_utf8(), "{}", said.len());
        assert!(said.starts_with("Invalid message: ein geheimer") && said.ends_with('…'));
        let jwt = format!(
            "eyJ{}.{}.{}",
            "a".repeat(40),
            "b".repeat(400),
            "c".repeat(80)
        );
        for (secret, part) in [(key, "0123"), (jwt.as_str(), "aaaa")] {
            for before in [0, 200, SAID - 30, SAID - 1, READ - 300, READ - 20, READ] {
                let said = Said(&format!("{}{secret} end", "x ".repeat(before / 2))).to_string();
                assert!(!said.contains(part), "{before} before {part}: {said}");
            }
        }
        assert_eq!(Said(&"x".repeat(READ + 1)).to_string(), "…");
    }

    #[test]
    fn an_address_is_shown_without_what_signs_in_to_it() {
        let shown = |url: &str| shown(&url.parse().unwrap());
        assert_eq!(
            shown("https://kpmr.kaeso.app/v1/catalogue"),
            "https://kpmr.kaeso.app/v1/catalogue"
        );
        assert_eq!(
            shown("https://mirror:s3cret@mirror.example.com:8443/kpmr?token=abc#x"),
            "https://mirror.example.com:8443/kpmr?…"
        );
    }

    #[test]
    fn gateway_overhead_is_counted_in_sub_millisecond_buckets() {
        let recorder = builder().unwrap().build_recorder();
        let handle = recorder.handle();
        metrics::with_local_recorder(&recorder, || {
            metrics::histogram!(crate::metrics::GATEWAY_OVERHEAD, "provider" => "openai")
                .record(0.0003);
            metrics::histogram!(crate::metrics::TIME_TO_FIRST_BYTE, "provider" => "openai")
                .record(0.0003);
        });
        let text = handle.render();
        assert!(
            text.contains(
                "kaeso_gateway_overhead_seconds_bucket{provider=\"openai\",le=\"0.00025\"} 0"
            ),
            "{text}"
        );
        assert!(
            text.contains(
                "kaeso_gateway_overhead_seconds_bucket{provider=\"openai\",le=\"0.0005\"} 1"
            ),
            "{text}"
        );
        assert!(
            text.contains(
                "kaeso_time_to_first_byte_seconds_bucket{provider=\"openai\",le=\"0.001\"} 1"
            ),
            "{text}"
        );
        assert!(
            !text.contains("time_to_first_byte_seconds_bucket{provider=\"openai\",le=\"0.0005\"}"),
            "{text}"
        );
    }
}
