use axum::Router;
use axum::extract::State;
use axum::routing::get;
use metrics::{Unit, describe_counter, describe_gauge, describe_histogram};
use metrics_exporter_prometheus::PrometheusHandle;
use tokio_util::sync::CancellationToken;

// A provider's series, registered on first use: registering one looks its name and labels up in
// the recorder each time, which every finished request did for each of these. Each handle is made
// when it is first counted, so a series nothing counted stays out of the scrape as before.
#[derive(Default)]
pub struct ProviderSeries {
    by_provider: std::sync::RwLock<std::collections::HashMap<&'static str, std::sync::Arc<Series>>>,
}

impl std::fmt::Debug for ProviderSeries {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProviderSeries").finish_non_exhaustive()
    }
}

/// A provider as a label. An organization's own provider ids would make the series unbounded and
/// show one tenant's names to whoever scrapes the metrics.
pub fn provider_label(id: &str) -> &'static str {
    match kaeso_core::provider::provider(id) {
        Some(p) => p.id,
        None if id.is_empty() => "",
        None => kaeso_core::providers::METRIC_LABEL,
    }
}

const TOKEN_KINDS: [&str; 5] = ["input", "output", "cache_read", "cache_write", "reasoning"];

#[derive(Default)]
pub struct Series {
    provider: &'static str,
    tokens: [std::sync::OnceLock<metrics::Counter>; TOKEN_KINDS.len()],
    cost: std::sync::OnceLock<metrics::Counter>,
    first_byte: std::sync::OnceLock<metrics::Histogram>,
    overhead: std::sync::OnceLock<metrics::Histogram>,
    upload: std::sync::OnceLock<metrics::Histogram>,
}

impl ProviderSeries {
    pub fn of(&self, provider: &'static str) -> std::sync::Arc<Series> {
        let known = self
            .by_provider
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(provider)
            .cloned();
        known.unwrap_or_else(|| {
            std::sync::Arc::clone(
                self.by_provider
                    .write()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .entry(provider)
                    .or_insert_with(|| {
                        std::sync::Arc::new(Series {
                            provider,
                            ..Series::default()
                        })
                    }),
            )
        })
    }
}

impl Series {
    pub fn tokens(&self, kind: usize, n: u64) {
        let (Some(handle), Some(&name)) = (self.tokens.get(kind), TOKEN_KINDS.get(kind)) else {
            return;
        };
        handle
            .get_or_init(|| metrics::counter!(TOKENS, "provider" => self.provider, "kind" => name))
            .increment(n);
    }

    pub fn cost(&self, micro_usd: u64) {
        self.cost
            .get_or_init(|| metrics::counter!(COST, "provider" => self.provider))
            .increment(micro_usd);
    }

    pub fn first_byte(&self, secs: f64) {
        self.first_byte
            .get_or_init(|| metrics::histogram!(TIME_TO_FIRST_BYTE, "provider" => self.provider))
            .record(secs);
    }

    pub fn overhead(&self, secs: f64) {
        self.overhead
            .get_or_init(|| metrics::histogram!(GATEWAY_OVERHEAD, "provider" => self.provider))
            .record(secs);
    }

    pub fn upload(&self, secs: f64) {
        self.upload
            .get_or_init(|| metrics::histogram!(REQUEST_UPLOAD, "provider" => self.provider))
            .record(secs);
    }
}

/// What an answered request is counted by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Answered<'a> {
    pub surface: &'static str,
    pub route: &'a str,
    pub status: u16,
    pub provider: &'static str,
    pub model: &'a str,
}

impl Answered<'_> {
    fn register(&self) -> (metrics::Counter, metrics::Histogram) {
        (
            metrics::counter!(REQUESTS, "surface" => self.surface, "route" => self.route.to_owned(), "status" => self.status.to_string(), "provider" => self.provider, "model" => self.model.to_owned()),
            metrics::histogram!(REQUEST_DURATION, "surface" => self.surface, "route" => self.route.to_owned()),
        )
    }
}

#[derive(Debug)]
struct KeptSeries {
    surface: &'static str,
    route: Box<str>,
    status: u16,
    provider: &'static str,
    model: Box<str>,
    requests: metrics::Counter,
    duration: metrics::Histogram,
}

impl KeptSeries {
    fn labels(&self) -> Answered<'_> {
        Answered {
            surface: self.surface,
            route: &self.route,
            status: self.status,
            provider: self.provider,
            model: &self.model,
        }
    }
}

// An install answers with a few hundred combinations of route, status, provider and model.
const KEPT_SERIES: usize = 2_048;

/// The series answered requests are counted in, registered on their first request as
/// [`ProviderSeries`] are. Once `KEPT_SERIES` combinations are kept, a request of any other looks
/// its series up in the recorder each time, under the same labels.
#[derive(Debug, Default)]
pub struct RequestSeries {
    hasher: std::hash::RandomState,
    // By the hash of their labels: a map keyed by the labels themselves takes owned ones to ask.
    // Of two combinations with one hash the second is looked up each time.
    kept: std::sync::RwLock<std::collections::HashMap<u64, KeptSeries>>,
    in_flight: std::sync::OnceLock<metrics::Gauge>,
}

impl RequestSeries {
    pub fn answered(&self, labels: Answered<'_>, secs: f64) {
        use std::hash::BuildHasher;
        let hash = self.hasher.hash_one(labels);
        let room = {
            let kept = self
                .kept
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(series) = kept.get(&hash).filter(|k| k.labels() == labels) {
                series.requests.increment(1);
                series.duration.record(secs);
                return;
            }
            kept.len() < KEPT_SERIES
        };
        let (requests, duration) = labels.register();
        requests.increment(1);
        duration.record(secs);
        if !room {
            return;
        }
        let mut kept = self
            .kept
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if kept.len() < KEPT_SERIES {
            kept.entry(hash).or_insert_with(|| KeptSeries {
                surface: labels.surface,
                route: labels.route.into(),
                status: labels.status,
                provider: labels.provider,
                model: labels.model.into(),
                requests,
                duration,
            });
        }
    }

    /// Counts a model request in `kaeso_model_requests_in_flight` until what this returns is
    /// dropped.
    pub fn serving(&self) -> Serving {
        let in_flight = self
            .in_flight
            .get_or_init(|| metrics::gauge!(MODEL_REQUESTS_IN_FLIGHT))
            .clone();
        in_flight.increment(1.0);
        Serving(in_flight)
    }
}

pub const REQUESTS: &str = "kaeso_requests_total";
pub const REQUEST_DURATION: &str = "kaeso_request_duration_seconds";
pub const TIME_TO_FIRST_BYTE: &str = "kaeso_time_to_first_byte_seconds";
pub const GATEWAY_OVERHEAD: &str = "kaeso_gateway_overhead_seconds";
pub const REQUEST_UPLOAD: &str = "kaeso_request_upload_seconds";
pub const TOKENS: &str = "kaeso_tokens_total";
pub const COST: &str = "kaeso_cost_microusd_total";
pub const LIMIT_REFUSALS: &str = "kaeso_limit_refusals_total";
pub const AGENT_RULES_TRIPPED: &str = "kaeso_agent_rules_tripped_total";
pub const SPIKES: &str = "kaeso_spikes_total";
pub const UPSTREAM_ERRORS: &str = "kaeso_upstream_errors_total";
pub const ALIAS_FALLBACKS: &str = "kaeso_alias_fallbacks_total";
pub const ROUTE_CLASSIFICATIONS: &str = "kaeso_route_classifications_total";
pub const ROUTE_CLASSIFY_DURATION: &str = "kaeso_route_classify_duration_seconds";
pub const UPSTREAM_RETRIES: &str = "kaeso_upstream_retries_total";
pub const RETIRED_MODEL_REQUESTS: &str = "kaeso_retired_model_requests_total";
pub const STREAM_FAILURES: &str = "kaeso_stream_failures_total";
pub const USAGE_ESTIMATES: &str = "kaeso_usage_estimates_total";
pub const REASONING_CONTINUITY: &str = "kaeso_reasoning_continuity_total";
pub const RESPONSE_CACHE_LOOKUPS: &str = "kaeso_response_cache_lookups_total";
pub const RESPONSE_CACHE_WRITES: &str = "kaeso_response_cache_writes_total";
pub const LOG_BUFFER_BYTES: &str = "kaeso_log_buffer_bytes";
pub const LOG_BUFFER_ROWS: &str = "kaeso_log_buffer_rows";
pub const LOG_ROWS_DROPPED: &str = "kaeso_log_rows_dropped_total";
pub const OTEL_SPANS: &str = "kaeso_otel_spans_total";
pub const WEBHOOK_DELIVERIES: &str = "kaeso_webhook_deliveries_total";
pub const CLICKHOUSE_WRITE_FAILURES: &str = "kaeso_clickhouse_write_failures_total";
pub const USAGE_ROWS_DROPPED: &str = "kaeso_usage_rows_dropped_total";
pub const USAGE_ROWS_SPOOLED: &str = "kaeso_usage_rows_spooled_total";
pub const USAGE_ROWS_REPLAYED: &str = "kaeso_usage_rows_replayed_total";
pub const USAGE_JOURNAL_SYNC: &str = "kaeso_usage_journal_sync_seconds";
pub const USAGE_JOURNAL_FAILURES: &str = "kaeso_usage_journal_failures_total";
pub const MEDIA_JOBS_GIVEN_UP: &str = "kaeso_media_jobs_given_up_total";
pub const VALKEY_FAILURES: &str = "kaeso_valkey_failures_total";
pub const FAIL_OPEN: &str = "kaeso_limits_fail_open_total";
pub const JOB_RUNS: &str = "kaeso_job_runs_total";
pub const AUTH_FAILURES: &str = "kaeso_auth_failures_total";
pub const IP_ALLOWLIST_REFUSALS: &str = "kaeso_ip_allowlist_refusals_total";
pub const KEY_FAILURE_BLOCKS: &str = "kaeso_key_failure_blocks_total";
pub const EMAILS: &str = "kaeso_emails_total";
pub const BUILD_INFO: &str = "kaeso_build_info";
pub const UPDATE_AVAILABLE: &str = "kaeso_update_available";
pub const KPMR_FETCHED: &str = "kaeso_kpmr_fetched_timestamp_seconds";
pub const CONNECTIONS_OPEN: &str = "kaeso_connections_open";
pub const TOOL_CALLS: &str = "kaeso_tool_calls_total";
pub const TOOL_CALL_DURATION: &str = "kaeso_tool_call_duration_seconds";
pub const CONNECTIONS_MAX: &str = "kaeso_connections_max";
pub const MODEL_REQUESTS_IN_FLIGHT: &str = "kaeso_model_requests_in_flight";
pub const KPMR_LAST_ATTEMPT: &str = "kaeso_kpmr_last_attempt_timestamp_seconds";
pub const KPMR_LAST_ATTEMPT_FAILED: &str = "kaeso_kpmr_last_attempt_failed";
pub const GUARDRAIL_RUNS: &str = "kaeso_guardrail_runs_total";
pub const GUARDRAIL_DURATION: &str = "kaeso_guardrail_duration_seconds";
pub const MASKED_VALUES: &str = "kaeso_masked_values_total";

pub fn describe() {
    describe_counter!(
        REQUESTS,
        "Requests by surface, route, status, provider and model."
    );
    describe_histogram!(REQUEST_DURATION, Unit::Seconds, "Request duration.");
    describe_histogram!(
        TIME_TO_FIRST_BYTE,
        Unit::Seconds,
        "Model API time to the first byte of the reply."
    );
    describe_histogram!(
        GATEWAY_OVERHEAD,
        Unit::Seconds,
        "Model API time Kaeso spent on a request before it called the provider, without the request upload, by provider."
    );
    describe_histogram!(
        REQUEST_UPLOAD,
        Unit::Seconds,
        "Model API time the app took to send the request body, by provider."
    );
    describe_counter!(
        TOKENS,
        "Tokens by kind (input, output, cache_read, cache_write, reasoning)."
    );
    describe_counter!(
        COST,
        "Cost in millionths of USD at the prices in force at request time, by provider."
    );
    describe_counter!(
        LIMIT_REFUSALS,
        "Requests refused by a limit, by kind and level."
    );
    describe_counter!(
        AGENT_RULES_TRIPPED,
        "Agent sessions that tripped a rule of their project's protection, by rule and action."
    );
    describe_counter!(
        SPIKES,
        "Spikes alerted: an hour of an organization, project, member or key far above its usual, by metric."
    );
    describe_counter!(UPSTREAM_ERRORS, "Provider errors by kind.");
    describe_counter!(
        kaeso_crypto::tls::KEY_EXCHANGES,
        "TLS handshakes Kaeso opened, by the key exchange group they settled on and whether it is post-quantum."
    );
    describe_counter!(
        ALIAS_FALLBACKS,
        "Alias route steps that failed and fell back to the next, by provider and reason."
    );
    describe_counter!(
        ROUTE_CLASSIFICATIONS,
        "Labels alias route classify steps gave requests, by outcome: label, cached or the reason the request took else."
    );
    describe_histogram!(
        ROUTE_CLASSIFY_DURATION,
        Unit::Seconds,
        "Time a classify step waited for its decision model's label, cached labels left out."
    );
    describe_counter!(
        UPSTREAM_RETRIES,
        "Requests a step sent its model again after a short-lived failure, by provider and outcome (answered, gave_up)."
    );
    describe_counter!(
        RETIRED_MODEL_REQUESTS,
        "Steps that named a model past its shutdown day, by outcome (refused, replaced)."
    );
    describe_counter!(
        STREAM_FAILURES,
        "Streamed replies that failed after their headers were sent, by error kind and provider."
    );
    describe_counter!(
        USAGE_ESTIMATES,
        "Replies whose usage Kaeso estimated, by provider and reason (unreported, cancelled, failed)."
    );
    describe_counter!(
        REASONING_CONTINUITY,
        "Reasoning kept between turns for OpenAI Chat apps, by outcome (kept, restored, missing, unavailable)."
    );
    describe_counter!(
        RESPONSE_CACHE_LOOKUPS,
        "Requests of projects with the response cache on, by result (hit, miss, bypass)."
    );
    describe_counter!(
        RESPONSE_CACHE_WRITES,
        "Replies offered to the response cache, by outcome (stored, too_large, full, failed)."
    );
    describe_gauge!(
        LOG_BUFFER_BYTES,
        Unit::Bytes,
        "Bytes waiting in the request log buffer."
    );
    describe_gauge!(LOG_BUFFER_ROWS, "Rows waiting in the request log buffer.");
    describe_counter!(
        LOG_ROWS_DROPPED,
        "Log rows dropped because the buffer was full."
    );
    describe_counter!(CLICKHOUSE_WRITE_FAILURES, "Failed ClickHouse writes.");
    describe_counter!(
        OTEL_SPANS,
        "Trace spans for the OpenTelemetry collector, by outcome: exported, failed (an export that failed; sent again unless refused) or dropped (lost)."
    );
    describe_counter!(
        WEBHOOK_DELIVERIES,
        "Tries to deliver webhook events, by outcome: delivered, retried, failed (after the last try) or dropped (the webhook was off)."
    );
    describe_counter!(
        USAGE_ROWS_DROPPED,
        "Usage rows PostgreSQL refused for good, or that could not be written at shutdown and had no spool to go to, which are dropped."
    );
    describe_counter!(
        USAGE_ROWS_SPOOLED,
        "Usage rows PostgreSQL could not take while the gateway stopped, left in the spool for the next start."
    );
    describe_counter!(
        USAGE_ROWS_REPLAYED,
        "Usage rows from the spool that this gateway added to PostgreSQL."
    );
    describe_histogram!(
        USAGE_JOURNAL_SYNC,
        Unit::Seconds,
        "Time from the first notification of new usage through a successful journal sync."
    );
    describe_counter!(
        USAGE_JOURNAL_FAILURES,
        "Writes of the usage journal to the spool that failed; usage counted meanwhile would be lost if the gateway were killed."
    );
    describe_counter!(
        MEDIA_JOBS_GIVEN_UP,
        "Videos and image generations Kaeso ended as failed without a bill, by kind: a day after they started, or once their provider no longer knew them."
    );
    describe_counter!(VALKEY_FAILURES, "Valkey failures by operation.");
    describe_counter!(
        FAIL_OPEN,
        "Requests let through because Valkey was unreachable."
    );
    describe_counter!(JOB_RUNS, "Background job runs by job and outcome.");
    describe_counter!(AUTH_FAILURES, "Sign-in failures by method and reason.");
    describe_counter!(
        IP_ALLOWLIST_REFUSALS,
        "Requests refused because the caller's address is outside an allowlist, by list."
    );
    describe_counter!(
        KEY_FAILURE_BLOCKS,
        "Client addresses blocked from API key lookups after too many failed ones, once per instance and block."
    );
    describe_counter!(EMAILS, "Emails by kind and outcome.");
    describe_gauge!(BUILD_INFO, "Build information.");
    describe_counter!(
        TOOL_CALLS,
        "Tool calls through the MCP portal and the Playground by source, status (ok, refused, error) and error type."
    );
    describe_histogram!(
        TOOL_CALL_DURATION,
        Unit::Seconds,
        "Tool call duration by source and status."
    );
    describe_counter!(
        GUARDRAIL_RUNS,
        "Guardrail checks by phase (request, reply) and action (allow, block, replace)."
    );
    describe_histogram!(
        GUARDRAIL_DURATION,
        Unit::Seconds,
        "How long guardrails took to answer, by phase."
    );
    describe_counter!(
        MASKED_VALUES,
        "Values built-in guardrail rules found, by detector and action (mask, block, flag)."
    );
    describe_gauge!(
        CONNECTIONS_OPEN,
        "Connections the public listener serves now; at kaeso_connections_max, new ones wait."
    );
    describe_gauge!(
        CONNECTIONS_MAX,
        "The most connections the public listener serves at once (server.max_connections)."
    );
    describe_gauge!(
        MODEL_REQUESTS_IN_FLIGHT,
        "Model requests being served, streams and realtime sessions included."
    );
    describe_gauge!(
        KPMR_FETCHED,
        Unit::Seconds,
        "When KPMR published the model data in use, or generated the built-in snapshot; it moves only when KPMR publishes new data."
    );
    describe_gauge!(
        KPMR_LAST_ATTEMPT,
        Unit::Seconds,
        "When the gateway last tried to fetch KPMR's data."
    );
    describe_gauge!(
        KPMR_LAST_ATTEMPT_FAILED,
        "1 while the last attempt to fetch KPMR's data failed, 0 after one succeeded."
    );
    describe_gauge!(
        UPDATE_AVAILABLE,
        "1 while a newer release is offered on the install's channel, with it as version; 0 with the running version while the install is up to date. Absent while update checks are off."
    );
    metrics::gauge!(BUILD_INFO, "version" => env!("CARGO_PKG_VERSION")).set(1.0);
}

/// One model request being served, streams included; see [`RequestSeries::serving`].
#[derive(Debug)]
pub struct Serving(metrics::Gauge);

impl Drop for Serving {
    fn drop(&mut self) {
        self.0.decrement(1.0);
    }
}

/// The time of the model data in use.
pub fn kpmr_fetched(at: time::OffsetDateTime) {
    metrics::gauge!(KPMR_FETCHED).set(at.unix_timestamp() as f64);
}

/// The last attempt to fetch KPMR's data, and whether it failed.
pub fn kpmr_attempt(at: time::OffsetDateTime, failed: bool) {
    metrics::gauge!(KPMR_LAST_ATTEMPT).set(at.unix_timestamp() as f64);
    metrics::gauge!(KPMR_LAST_ATTEMPT_FAILED).set(if failed { 1.0 } else { 0.0 });
}

/// What `kaeso_update_available` last said, so a newer release sets the old one's series to 0
/// instead of leaving two releases at 1.
#[derive(Debug, Default)]
pub struct UpdateAvailable(std::sync::Mutex<Option<String>>);

pub static UPDATE_REPORTED: UpdateAvailable = UpdateAvailable(std::sync::Mutex::new(None));

impl UpdateAvailable {
    /// `newest` is the newest release offered on the install's channel when it is newer than
    /// the running version.
    pub fn report(&self, newest: Option<&str>) {
        let (version, value) = match newest {
            Some(v) => (v, 1.0),
            None => (env!("CARGO_PKG_VERSION"), 0.0),
        };
        let mut last = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(old) = last.as_deref()
            && old != version
        {
            metrics::gauge!(UPDATE_AVAILABLE, "version" => old.to_owned()).set(0.0);
        }
        metrics::gauge!(UPDATE_AVAILABLE, "version" => version.to_owned()).set(value);
        *last = Some(version.to_owned());
    }
}

const UPKEEP_EVERY: std::time::Duration = std::time::Duration::from_secs(5);

/// Runs the recorder's upkeep until the server stops. The recorder keeps every duration it is given
/// until a scrape or its upkeep counts it into a bucket, and nothing may ever scrape an install.
pub fn spawn_upkeep(run: impl Fn() + Send + Sync + 'static, shutdown: CancellationToken) {
    let run = std::sync::Arc::new(run);
    tokio::spawn(async move {
        loop {
            tokio::select! {
                () = shutdown.cancelled() => return,
                () = tokio::time::sleep(UPKEEP_EVERY) => {}
            }
            let run = std::sync::Arc::clone(&run);
            // A millisecond of work at 8,000 requests a second, so on no request's thread.
            drop(tokio::task::spawn_blocking(move || run()).await);
        }
    });
}

pub fn router(handle: PrometheusHandle) -> Router {
    Router::new()
        .route("/metrics", get(render))
        .with_state(handle)
}

async fn render(State(handle): State<PrometheusHandle>) -> String {
    handle.render()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use metrics_util::storage::AtomicBucket;
    use tokio_util::sync::CancellationToken;

    use super::{
        Answered, KEPT_SERIES, ProviderSeries, REQUEST_DURATION, REQUESTS, RequestSeries,
        spawn_upkeep,
    };

    const DURATIONS: usize = 100_000;

    #[tokio::test(start_paused = true)]
    async fn measured_durations_are_counted_and_let_go_every_five_seconds_until_the_server_stops() {
        // What the recorder keeps a histogram's durations in; its own can't be looked into.
        let kept = Arc::new(AtomicBucket::new());
        let counted = Arc::new(AtomicUsize::new(0));
        let stop = CancellationToken::new();
        let upkeep = (Arc::clone(&kept), Arc::clone(&counted));
        spawn_upkeep(
            move || {
                upkeep.0.clear_with(|durations| {
                    upkeep.1.fetch_add(durations.len(), Ordering::SeqCst);
                });
            },
            stop.clone(),
        );
        for round in 1..=3 {
            for _ in 0..DURATIONS {
                kept.push(0.05);
            }
            tokio::time::sleep(Duration::from_secs(6)).await;
            assert!(kept.is_empty(), "round {round}");
            assert_eq!(counted.load(Ordering::SeqCst), round * DURATIONS);
        }
        stop.cancel();
        tokio::time::sleep(Duration::from_secs(1)).await;
        kept.push(0.05);
        tokio::time::sleep(Duration::from_secs(60)).await;
        assert!(!kept.is_empty(), "nothing runs once the server stopped");
    }

    #[tokio::test(start_paused = true)]
    async fn a_scrape_counts_every_duration_measured_since_the_start() {
        let recorder = metrics_exporter_prometheus::PrometheusBuilder::new()
            .set_buckets(&[0.1, 1.0])
            .unwrap()
            .build_recorder();
        let handle = recorder.handle();
        let duration =
            metrics::with_local_recorder(&recorder, || metrics::histogram!(REQUEST_DURATION));
        let stop = CancellationToken::new();
        let upkeep = handle.clone();
        spawn_upkeep(move || upkeep.run_upkeep(), stop.clone());
        for _ in 0..3 {
            for _ in 0..1_000 {
                duration.record(0.05);
                duration.record(0.5);
            }
            tokio::time::sleep(Duration::from_secs(6)).await;
        }
        duration.record(5.0);
        let text = handle.render();
        for line in [
            "kaeso_request_duration_seconds_bucket{le=\"0.1\"} 3000",
            "kaeso_request_duration_seconds_bucket{le=\"1\"} 6000",
            "kaeso_request_duration_seconds_bucket{le=\"+Inf\"} 6001",
            "kaeso_request_duration_seconds_count 6001",
        ] {
            assert!(text.contains(line), "{line} in {text}");
        }
        assert_eq!(handle.render(), text, "a scrape takes nothing away");
        stop.cancel();
    }

    // The metrics after `count` counted every answer, in the order of their lines.
    fn counted(answers: &[Answered<'_>], count: impl Fn(Answered<'_>, f64)) -> Vec<String> {
        let recorder = metrics_exporter_prometheus::PrometheusBuilder::new()
            .set_buckets(&[0.1, 1.0])
            .unwrap()
            .build_recorder();
        metrics::with_local_recorder(&recorder, || {
            for (n, answer) in answers.iter().enumerate() {
                count(*answer, if n % 2 == 0 { 0.05 } else { 5.0 });
            }
        });
        let text = recorder.handle().render();
        let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
        lines.sort();
        lines
    }

    fn registered_each_time(a: Answered<'_>, secs: f64) {
        metrics::counter!(REQUESTS, "surface" => a.surface, "route" => a.route.to_owned(), "status" => a.status.to_string(), "provider" => a.provider, "model" => a.model.to_owned())
            .increment(1);
        metrics::histogram!(REQUEST_DURATION, "surface" => a.surface, "route" => a.route.to_owned())
            .record(secs);
    }

    fn answered(model: &str) -> Answered<'_> {
        Answered {
            surface: "model_api",
            route: "/v1/messages",
            status: 200,
            provider: "anthropic",
            model,
        }
    }

    #[test]
    fn kept_series_count_what_series_registered_each_time_do_also_above_the_limit() {
        let models: Vec<String> = (0..KEPT_SERIES + 20).map(|n| format!("m{n}")).collect();
        let one = answered("claude-haiku-4-5");
        let mut answers = vec![
            one,
            Answered { status: 429, ..one },
            Answered {
                route: "/v1/{kind}/\"x\"",
                ..one
            },
            Answered {
                provider: "",
                model: "",
                ..one
            },
            Answered {
                provider: "custom",
                model: "custom",
                ..one
            },
            Answered {
                surface: "other",
                ..one
            },
        ];
        answers.extend(models.iter().map(|m| answered(m)));
        answers.extend(answers.clone());
        let series = RequestSeries::default();
        let kept = counted(&answers, |a, secs| series.answered(a, secs));
        assert_eq!(series.kept.read().unwrap().len(), KEPT_SERIES);
        assert!(kept.len() > KEPT_SERIES, "{}", kept.len());
        assert!(kept == counted(&answers, registered_each_time));
    }

    #[test]
    fn of_two_combinations_with_one_hash_each_is_counted_under_its_own_labels() {
        use std::hash::BuildHasher;
        let series = RequestSeries::default();
        let (first, second) = (answered("claude-haiku-4-5"), answered("claude-opus-4-8"));
        let answers = [first, second, second, first];
        let kept = counted(&answers, |a, secs| {
            series.answered(a, secs);
            let mut kept = series.kept.write().unwrap();
            if let Some(of_first) = kept.remove(&series.hasher.hash_one(first)) {
                kept.insert(series.hasher.hash_one(second), of_first);
            }
        });
        assert!(kept == counted(&answers, registered_each_time), "{kept:?}");
    }

    #[test]
    fn requests_in_flight_are_counted_until_they_end() {
        let recorder = metrics_exporter_prometheus::PrometheusBuilder::new().build_recorder();
        let handle = recorder.handle();
        metrics::with_local_recorder(&recorder, || {
            let series = RequestSeries::default();
            assert!(!handle.render().contains("in_flight"), "before the first");
            let shown = |n: u8| {
                let text = handle.render();
                let line = format!("kaeso_model_requests_in_flight {n}\n");
                assert!(text.contains(&line), "{n}: {text}");
            };
            let first = series.serving();
            shown(1);
            let second = series.serving();
            shown(2);
            drop(first);
            shown(1);
            drop(second);
            shown(0);
        });
    }

    #[test]
    fn a_providers_series_counts_what_it_was_given_and_registers_nothing_else() {
        let recorder = metrics_exporter_prometheus::PrometheusBuilder::new().build_recorder();
        let handle = recorder.handle();
        metrics::with_local_recorder(&recorder, || {
            let series = ProviderSeries::default();
            series.of("anthropic").tokens(1, 7);
            series.of("anthropic").tokens(1, 3);
            series.of("anthropic").first_byte(0.2);
            series.of("openai").cost(5);
            series.of("openai").tokens(9, 1);
        });
        let text = handle.render();
        for needle in [
            "kaeso_tokens_total{provider=\"anthropic\",kind=\"output\"} 10",
            "kaeso_cost_microusd_total{provider=\"openai\"} 5",
            "kaeso_time_to_first_byte_seconds_count{provider=\"anthropic\"} 1",
        ] {
            assert!(text.contains(needle), "{needle} in {text}");
        }
        for absent in [
            "kind=\"input\"",
            "kaeso_tokens_total{provider=\"openai\"",
            "kaeso_cost_microusd_total{provider=\"anthropic\"}",
            "kaeso_gateway_overhead_seconds",
        ] {
            assert!(!text.contains(absent), "{absent} in {text}");
        }
    }
}
