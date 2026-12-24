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
/// the query a mirror may ask for, and only up to a part of its path that looks like a key.
pub fn shown(url: &url::Url) -> String {
    let mut plain = url.clone();
    let _ = plain.set_username("");
    let _ = plain.set_password(None);
    plain.set_fragment(None);
    plain.set_query(None);
    let segments: Vec<&str> = url.path().split('/').collect();
    if let Some(key) = segments.iter().position(|s| looks_like_a_key(s)) {
        plain.set_path(&segments.get(..key).unwrap_or_default().join("/"));
        format!("{}/…", plain.as_str().trim_end_matches('/'))
    } else if url.query().is_some() {
        format!("{plain}?…")
    } else {
        plain.into()
    }
}

// A name such as `kaeso-releases-2026` or `x86_64` is made of words and numbers; a key has a part
// that is longer than a word or mixes letters and digits, or several short ones that do.
fn looks_like_a_key(segment: &str) -> bool {
    // Decoded first: the digits of `%20` would read as part of the word after them.
    let text = percent_encoding::percent_decode_str(segment).decode_utf8_lossy();
    let mixed = |part: &&str| {
        let digits = part.bytes().filter(u8::is_ascii_digit).count();
        digits > 0 && digits < part.len()
    };
    let parts: Vec<&str> = text.split(|c: char| !c.is_ascii_alphanumeric()).collect();
    kaeso_core::secret::redact_tokens(&text) != text
        || parts
            .iter()
            .any(|p| p.len() >= 16 || (p.len() >= 8 && mixed(p)))
        || parts.iter().filter(|p| p.len() >= 4 && mixed(p)).count() >= 3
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
    fn an_address_is_shown_up_to_what_looks_like_a_key_in_its_path() {
        let shown = |path: &str| shown(&format!("https://m.example.com{path}").parse().unwrap());
        for key in [
            "sk-abcd1234",
            "glpat-AbCdEfGhIjKlMnOpQrSt",
            "3f2504e0-4f89-41d3-9a0c-0305e82c3301",
            "9f86d081884c7d659a2feaa0c55ad015",
            "Zm9vYmFy-YmF6_cXV4MTIz",
            "abcdefghijklmnopqrstuvwxyz",
            "AbCdEfGhIjKlMnOp",
            "123456789012345678",
            "a1b2c3d4",
            "k3J9-x7Qa-2Lp0-Zz81",
            "abc123.def456.ghi789",
            "eyJhbGciOiJub25lIn0.eyJzdWIiOiJhIn0.c2ln",
            "Zm9vYmFyYmF6cXV4%3D%3D",
        ] {
            assert_eq!(
                shown(&format!("/{key}/v1/catalogue")),
                "https://m.example.com/…"
            );
            assert_eq!(
                shown(&format!("/kpmr/{key}/v1/catalogue?token=abc")),
                "https://m.example.com/kpmr/…"
            );
            assert_eq!(
                shown(&format!("/kpmr/{key}")),
                "https://m.example.com/kpmr/…"
            );
        }
        for path in [
            "/",
            "/v1/catalogue",
            "/v1/releases.json",
            "/stats/eurofxref/",
            "/repos/logicplanes/kaeso/releases",
            "/artifactory/kaeso-generic-local/kpmr/v1/catalogue",
            "/kaeso-releases-2026/x86_64/",
            "/mirror2/kaeso%20mirror/",
            "/api/v4/projects/tools%2Fmirrors/packages/generic/kpmr/2026-12-24/",
            "/kpmr/v0.11.1-rc1/linux-arm64/",
        ] {
            assert_eq!(shown(path), format!("https://m.example.com{path}"));
        }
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
