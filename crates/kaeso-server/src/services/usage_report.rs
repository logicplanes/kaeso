use reqwest::StatusCode;
use reqwest::header::{CONTENT_TYPE, RETRY_AFTER};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::config::{Config, InstalledWith};
use crate::state::AppState;
use crate::telemetry::shown;
use kaeso_store::StoreError;
use kaeso_store::pg::usage_report::{self as store, Row};

// A new field means a new number, and instance admins are asked again: a choice holds only for the
// schema it was given for.
pub const SCHEMA: u8 = 2;
pub const PATH: &str = "/v1/reports";
pub const REPLICA_WINDOW: time::Duration = time::Duration::minutes(15);
// Well inside REPLICA_WINDOW, so a running process is never missed.
pub const BEAT: std::time::Duration = std::time::Duration::from_secs(300);
// The report carries no id, so the reports of a UTC day count the installs: one per install and
// UTC day, at a random time that ends an hour before midnight so a check every 5 minutes still
// sends it that day.
const LATEST_IN_DAY_SECONDS: u32 = 23 * 3600;
const MAX_WAIT: time::Duration = time::Duration::days(7);

// Never the exact number: an exact daily count is unique enough to follow an install from day to
// day, and an operator's traffic is theirs.
pub const REQUEST_RANGES: [&str; 8] = [
    "0",
    "1-99",
    "100-999",
    "1000-9999",
    "10000-99999",
    "100000-999999",
    "1000000-9999999",
    "10000000+",
];

pub const REPLICA_RANGES: [&str; 4] = ["1", "2-3", "4-9", "10+"];

pub const DEPLOY_KINDS: [&str; 10] = [
    "compose",
    "helm",
    "kubernetes",
    "cloud-run",
    "ecs",
    "fly",
    "render",
    "railway",
    "azure-container-apps",
    "other",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(
    description = "The anonymous usage report, exactly as the gateway sends it: no names, addresses, models, keys or content, and the request count only as a range."
)]
pub struct UsageReport {
    #[doc = "The report's format."]
    #[schema(example = 2)]
    pub schema: u8,
    #[doc = "The Kaeso version the gateway runs."]
    #[schema(example = json!(env!("CARGO_PKG_VERSION")))]
    pub version: String,
    #[doc = "The install's update channel: `stable` or `prerelease`."]
    #[schema(example = "stable")]
    pub channel: String,
    #[doc = "How Kaeso runs: `compose`, `helm`, `kubernetes`, `cloud-run`, `ecs`, `fly`, `render`, `railway`, `azure-container-apps` or `other`."]
    #[schema(example = "compose")]
    pub deploy: String,
    #[doc = "The gateway's CPU architecture: `x86_64`, `aarch64` or `other`."]
    #[schema(example = "x86_64")]
    pub arch: String,
    #[doc = "Gateway processes running in the last 15 minutes, as a range: `1`, `2-3`, `4-9` or `10+`."]
    #[schema(example = "1")]
    pub replicas: String,
    #[doc = "Model requests the gateway processed on the previous UTC day, as a range: `0`, `1-99`, `100-999` and so on up to `10000000+`."]
    #[schema(example = "1000-9999")]
    pub requests: String,
}

pub fn requests_range(count: i64) -> &'static str {
    match count {
        ..=0 => REQUEST_RANGES[0],
        1..=99 => REQUEST_RANGES[1],
        100..=999 => REQUEST_RANGES[2],
        1_000..=9_999 => REQUEST_RANGES[3],
        10_000..=99_999 => REQUEST_RANGES[4],
        100_000..=999_999 => REQUEST_RANGES[5],
        1_000_000..=9_999_999 => REQUEST_RANGES[6],
        _ => REQUEST_RANGES[7],
    }
}

pub fn replicas_range(count: i64) -> &'static str {
    match count {
        ..=1 => REPLICA_RANGES[0],
        2..=3 => REPLICA_RANGES[1],
        4..=9 => REPLICA_RANGES[2],
        _ => REPLICA_RANGES[3],
    }
}

// Only whether a platform's own variable is set is read, never its value (Render's documented
// `true` and ECS's `AWS_ECS_` prefix aside): the values name the operator's app and project.
pub fn deploy_kind(
    installed_with: InstalledWith,
    updater: bool,
    var: impl Fn(&str) -> Option<String>,
) -> &'static str {
    let set = |name: &str| var(name).is_some_and(|v| !v.is_empty());
    if installed_with == InstalledWith::Helm {
        "helm"
    } else if set("K_SERVICE") {
        "cloud-run"
    } else if var("AWS_EXECUTION_ENV").is_some_and(|v| v.starts_with("AWS_ECS_")) {
        "ecs"
    } else if set("FLY_APP_NAME") {
        "fly"
    } else if var("RENDER").as_deref() == Some("true") {
        "render"
    } else if set("RAILWAY_SERVICE_ID") {
        "railway"
    } else if set("CONTAINER_APP_NAME") {
        "azure-container-apps"
    } else if set("KUBERNETES_SERVICE_HOST") {
        "kubernetes"
    } else if updater {
        "compose"
    } else {
        "other"
    }
}

pub fn arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "x86_64",
        "aarch64" => "aarch64",
        _ => "other",
    }
}

pub fn next_day(now: OffsetDateTime, offset: u32) -> OffsetDateTime {
    let tomorrow = now
        .to_offset(time::UtcOffset::UTC)
        .date()
        .next_day()
        .unwrap_or(time::Date::MAX)
        .midnight()
        .assume_utc();
    tomorrow.saturating_add(time::Duration::seconds(i64::from(
        offset.min(LATEST_IN_DAY_SECONDS),
    )))
}

// A mirror of the release list gets the report instead of update.kaeso.app; GitHub takes none.
pub fn destination(config: &Config) -> Option<url::Url> {
    let releases = &config.updates.releases_url;
    if releases.host_str() == Some("api.github.com") {
        return None;
    }
    let mut url = releases.clone();
    url.set_path(PATH);
    url.set_query(None);
    url.set_fragment(None);
    Some(url)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoppedBy {
    Config,
    UpdateChecks,
    ReleaseServer,
}

impl StoppedBy {
    pub fn as_str(self) -> &'static str {
        match self {
            StoppedBy::Config => "config",
            StoppedBy::UpdateChecks => "update_checks",
            StoppedBy::ReleaseServer => "release_server",
        }
    }
}

pub fn stopped_by(config: &Config) -> Option<StoppedBy> {
    if config.usage_report == Some(false) {
        Some(StoppedBy::Config)
    } else if !config.updates.check {
        Some(StoppedBy::UpdateChecks)
    } else if destination(config).is_none() {
        Some(StoppedBy::ReleaseServer)
    } else {
        None
    }
}

fn schema() -> i16 {
    i16::from(SCHEMA)
}

/// Whether an instance admin answered for the report's current schema.
pub fn decided(row: &Row) -> bool {
    row.consent_schema == Some(schema())
}

// Consent (§ 25 TDDDG): the configuration's `usage_report` when it is set, else an instance admin's
// choice for this schema. Nothing else, and never a default, turns the report on.
pub fn consented(config: &Config, row: &Row) -> bool {
    match config.usage_report {
        Some(on) => on,
        None => decided(row) && row.enabled,
    }
}

pub fn sending(config: &Config, row: &Row) -> bool {
    stopped_by(config).is_none() && consented(config, row)
}

/// When the next report goes out at the earliest, at a release check from then on.
pub fn due_at(row: &Row, now: OffsetDateTime) -> OffsetDateTime {
    row.next_at.map_or(now, |next| next.max(now))
}

/// Whether instance admins are still to be asked: the configuration leaves it to them, nothing
/// else stops the report and nobody answered for this schema.
pub fn notice(config: &Config, row: &Row) -> bool {
    config.usage_report.is_none() && stopped_by(config).is_none() && !decided(row)
}

/// Whether the console asks now: once a request went through, so the question never stands before
/// someone who is still setting Kaeso up.
pub async fn asks(state: &AppState) -> Result<bool, StoreError> {
    Ok(notice(&state.config, &store::get(&state.pg).await?)
        && store::went_through(&state.pg).await?)
}

#[derive(Clone, Debug)]
pub struct Facts<'a> {
    pub version: String,
    pub channel: &'a str,
    pub deploy: &'static str,
    pub arch: &'static str,
    pub replicas: i64,
    pub requests: i64,
}

pub fn build(f: &Facts<'_>) -> UsageReport {
    UsageReport {
        schema: SCHEMA,
        version: f.version.clone(),
        channel: if f.channel == "prerelease" {
            "prerelease"
        } else {
            "stable"
        }
        .to_owned(),
        deploy: f.deploy.to_owned(),
        arch: f.arch.to_owned(),
        replicas: replicas_range(f.replicas).to_owned(),
        requests: requests_range(f.requests).to_owned(),
    }
}

/// Where the replica count starts: the last [`REPLICA_WINDOW`], but never before this process
/// started. A gateway that just replaced another doesn't count the one it replaced, which may have
/// stopped without taking itself out (a crash, a kill); a replica that keeps running beats again
/// within [`BEAT`] and counts.
pub fn replicas_since(started_at: OffsetDateTime, now: OffsetDateTime) -> OffsetDateTime {
    now.saturating_sub(REPLICA_WINDOW).max(started_at)
}

/// Whether this process has run for the whole [`REPLICA_WINDOW`], so its count no longer leaves
/// anything out. Only then does it send; in an install with more replicas, one that has run longer
/// sends meanwhile.
pub fn settled(started_at: OffsetDateTime, now: OffsetDateTime) -> bool {
    now >= started_at.saturating_add(REPLICA_WINDOW)
}

pub async fn report(state: &AppState) -> Result<UsageReport, StoreError> {
    let now = state.clock.now();
    let yesterday = now
        .to_offset(time::UtcOffset::UTC)
        .date()
        .previous_day()
        .unwrap_or(time::Date::MIN);
    let requests = store::requests_on(&state.pg, yesterday).await?;
    let replicas = store::replicas(&state.pg, replicas_since(state.started_at, now)).await?;
    let settings = kaeso_store::pg::updates::settings(&state.pg).await?;
    Ok(build(&Facts {
        version: crate::services::updates::running().to_string(),
        channel: &settings.channel,
        deploy: deploy_kind(
            state.config.updates.installed_with,
            crate::services::updater::of(state).is_some(),
            |name| std::env::var(name).ok(),
        ),
        arch: arch(),
        replicas,
        requests,
    }))
}

pub async fn beat(state: &AppState) {
    if let Err(e) = store::beat(&state.pg, state.running.replica(), state.clock.now()).await {
        tracing::debug!(error = %e, "cannot note this gateway for the replica count");
    }
}

/// A gateway that stops takes itself out of the replica count, so a report soon after a restart
/// or a rolling update counts only the gateways that run.
pub async fn leave(state: &AppState) {
    if let Err(e) = store::leave(&state.pg, state.running.replica()).await {
        tracing::debug!(error = %e, "cannot take this gateway out of the replica count");
    }
}

fn random_offset() -> u32 {
    u32::from_le_bytes(kaeso_crypto::random_bytes::<4>()) % LATEST_IN_DAY_SECONDS
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sent {
    Not,
    Sent,
    Failed(String),
}

// Only from the update check job, right after a scheduled check reached the release server, so it
// goes over that connection and never on a request's path.
pub async fn send_if_due(state: &AppState) -> Result<Sent, StoreError> {
    beat(state).await;
    let Some(url) = destination(&state.config).filter(|_| stopped_by(&state.config).is_none())
    else {
        return Ok(Sent::Not);
    };
    let now = state.clock.now();
    // Until this gateway has run for the whole window, one it replaced may still be in the count.
    if !settled(state.started_at, now) {
        return Ok(Sent::Not);
    }
    let row = store::get(&state.pg).await?;
    if !consented(&state.config, &row) || row.next_at.is_some_and(|next| now < next) {
        return Ok(Sent::Not);
    }
    // One attempt a day: a failure waits for the next day like a success, so failures never pile up
    // into retries.
    let next = next_day(now, random_offset());
    let by_config = state.config.usage_report == Some(true);
    if !store::claim(&state.pg, now, next, by_config, schema()).await? {
        return Ok(Sent::Not);
    }
    let report = report(state).await?;
    // Serialized from the struct, not a `Value`, so the bytes keep the order the console's preview shows.
    let bytes = serde_json::to_vec(&report).map_err(|e| StoreError::Corrupt(e.to_string()))?;
    let body = serde_json::to_value(&report).map_err(|e| StoreError::Corrupt(e.to_string()))?;
    let outcome = post(&url, bytes).await;
    let at = state.clock.now();
    match outcome {
        Ok(()) => {
            store::record(&state.pg, at, Ok(&body), None).await?;
            tracing::info!(destination = shown(&url), "sent the anonymous usage report");
            Ok(Sent::Sent)
        }
        Err((message, wait)) => {
            let later = wait.map(|w| at.saturating_add(w.min(MAX_WAIT)));
            store::record(&state.pg, at, Err(&message), later).await?;
            tracing::debug!(error = %message, "the usage report wasn't taken; it goes again in a day");
            Ok(Sent::Failed(message))
        }
    }
}

async fn post(url: &url::Url, bytes: Vec<u8>) -> Result<(), (String, Option<time::Duration>)> {
    let host = url.host_str().unwrap_or("the release server").to_owned();
    let client =
        crate::services::updates::client().ok_or_else(|| ("no HTTP client".to_owned(), None))?;
    let resp = client
        .post(url.clone())
        .header(CONTENT_TYPE, "application/json")
        .body(bytes)
        .send()
        .await
        .map_err(|e| {
            let kind = if e.is_timeout() {
                "timed out"
            } else if e.is_connect() {
                "no connection"
            } else {
                "request failed"
            };
            (format!("{host} cannot be reached ({kind})"), None)
        })?;
    let status = resp.status();
    if status.is_success() {
        return Ok(());
    }
    let wait = (status == StatusCode::TOO_MANY_REQUESTS
        || status == StatusCode::SERVICE_UNAVAILABLE)
        .then(|| {
            resp.headers()
                .get(RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.trim().parse::<i64>().ok())
                .map(|s| time::Duration::seconds(s.max(0)))
        })
        .flatten();
    Err((format!("{host} answered {}", status.as_u16()), wait))
}

// Once at start, neutrally: an install nobody signs in to learns how to turn the report on, and one
// that sends it how to turn it off. An admin's "no" isn't repeated.
pub async fn announce(state: &AppState) {
    let Ok(row) = store::get(&state.pg).await else {
        return;
    };
    match (stopped_by(&state.config), destination(&state.config)) {
        (None, Some(url)) if consented(&state.config, &row) => tracing::info!(
            destination = shown(&url),
            "Kaeso sends an anonymous usage report once a day, without any id: the version, update channel, how it runs, CPU architecture, the replica count and yesterday's model requests as a range; never names, addresses or content. Turn it off with KAESO_USAGE_REPORT=off or under Settings › Instance › Updates in the console"
        ),
        (None, Some(url)) if notice(&state.config, &row) => tracing::info!(
            destination = shown(&url),
            "The anonymous usage report is off. It would tell Kaeso's maintainers once a day, without any id, the version, update channel, how Kaeso runs, CPU architecture, the replica count and yesterday's model requests as a range. An instance admin turns it on under Settings › Instance › Updates in the console, or set KAESO_USAGE_REPORT=on"
        ),
        _ => tracing::debug!("the anonymous usage report is off"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        move |name| map.get(name).cloned()
    }

    #[test]
    fn requests_are_only_ever_a_range() {
        let cases = [
            (-5, "0"),
            (0, "0"),
            (1, "1-99"),
            (99, "1-99"),
            (100, "100-999"),
            (999, "100-999"),
            (1_000, "1000-9999"),
            (9_999, "1000-9999"),
            (10_000, "10000-99999"),
            (99_999, "10000-99999"),
            (100_000, "100000-999999"),
            (999_999, "100000-999999"),
            (1_000_000, "1000000-9999999"),
            (9_999_999, "1000000-9999999"),
            (10_000_000, "10000000+"),
            (i64::MAX, "10000000+"),
        ];
        for (count, range) in cases {
            assert_eq!(requests_range(count), range, "{count}");
        }
        for (count, _) in cases {
            assert!(REQUEST_RANGES.contains(&requests_range(count)));
        }
    }

    #[test]
    fn the_replica_count_starts_with_this_process_and_it_sends_after_the_whole_window() {
        let started = OffsetDateTime::UNIX_EPOCH + time::Duration::days(1);
        let minutes = time::Duration::minutes;
        assert_eq!(replicas_since(started, started + minutes(5)), started);
        assert_eq!(
            replicas_since(started, started + minutes(40)),
            started + minutes(25)
        );
        assert!(!settled(started, started + minutes(14)));
        assert!(settled(started, started + REPLICA_WINDOW));
    }

    #[test]
    fn replicas_are_a_range_and_this_process_counts() {
        let cases = [
            (0, "1"),
            (1, "1"),
            (2, "2-3"),
            (3, "2-3"),
            (4, "4-9"),
            (9, "4-9"),
            (10, "10+"),
            (500, "10+"),
        ];
        for (count, range) in cases {
            assert_eq!(replicas_range(count), range, "{count}");
        }
    }

    #[test]
    fn the_platform_is_told_by_its_own_variables() {
        let compose = InstalledWith::Compose;
        assert_eq!(
            deploy_kind(InstalledWith::Helm, false, env(&[("K_SERVICE", "x")])),
            "helm"
        );
        assert_eq!(
            deploy_kind(compose, true, env(&[("K_SERVICE", "kaeso")])),
            "cloud-run"
        );
        assert_eq!(
            deploy_kind(
                compose,
                false,
                env(&[("AWS_EXECUTION_ENV", "AWS_ECS_FARGATE")])
            ),
            "ecs"
        );
        assert_eq!(
            deploy_kind(
                compose,
                false,
                env(&[("AWS_EXECUTION_ENV", "AWS_Lambda_nodejs")])
            ),
            "other"
        );
        assert_eq!(
            deploy_kind(compose, false, env(&[("FLY_APP_NAME", "k")])),
            "fly"
        );
        assert_eq!(
            deploy_kind(compose, false, env(&[("RENDER", "true")])),
            "render"
        );
        assert_eq!(
            deploy_kind(compose, false, env(&[("RENDER", "1")])),
            "other"
        );
        assert_eq!(
            deploy_kind(compose, false, env(&[("RAILWAY_SERVICE_ID", "s")])),
            "railway"
        );
        assert_eq!(
            deploy_kind(compose, false, env(&[("CONTAINER_APP_NAME", "k")])),
            "azure-container-apps"
        );
        assert_eq!(
            deploy_kind(
                compose,
                false,
                env(&[
                    ("KUBERNETES_SERVICE_HOST", "10.0.0.1"),
                    ("CONTAINER_APP_NAME", "k")
                ])
            ),
            "azure-container-apps"
        );
        assert_eq!(
            deploy_kind(
                compose,
                true,
                env(&[("KUBERNETES_SERVICE_HOST", "10.0.0.1")])
            ),
            "kubernetes"
        );
        assert_eq!(
            deploy_kind(compose, true, env(&[("FLY_APP_NAME", "")])),
            "compose"
        );
        assert_eq!(deploy_kind(compose, false, env(&[])), "other");
        for updater in [true, false] {
            assert!(DEPLOY_KINDS.contains(&deploy_kind(compose, updater, env(&[]))));
        }
    }

    fn facts(requests: i64) -> Facts<'static> {
        Facts {
            version: "40.2.0".to_owned(),
            channel: "stable",
            deploy: "compose",
            arch: "x86_64",
            replicas: 1,
            requests,
        }
    }

    #[test]
    fn the_payload_holds_these_fields_in_this_order_and_nothing_else() {
        let text = serde_json::to_string(&build(&facts(4_321))).unwrap();
        assert_eq!(
            text,
            r#"{"schema":2,"version":"40.2.0","channel":"stable","deploy":"compose","arch":"x86_64","replicas":"1","requests":"1000-9999"}"#
        );
        assert!(text.len() < 1024);
    }

    #[test]
    fn the_exact_count_never_reaches_the_payload() {
        for count in [55, 777, 4_321, 98_765, 12_345_678] {
            let text = serde_json::to_string(&build(&facts(count))).unwrap();
            assert!(!text.contains(&count.to_string()), "{text}");
        }
    }

    #[test]
    fn an_unknown_channel_is_reported_as_stable() {
        let mut f = facts(0);
        f.channel = "nightly";
        assert_eq!(build(&f).channel, "stable");
        f.channel = "prerelease";
        assert_eq!(build(&f).channel, "prerelease");
    }

    #[test]
    fn a_stored_report_with_more_fields_is_not_read_as_this_one() {
        let mut value = serde_json::to_value(build(&facts(0))).unwrap();
        value["host"] = serde_json::json!("kaeso.example.com");
        assert!(serde_json::from_value::<UsageReport>(value).is_err());
    }

    #[test]
    fn one_report_a_utc_day_at_a_random_time_before_its_last_hour() {
        let start = time::macros::datetime!(2026-12-04 00:00 UTC);
        let late = time::macros::datetime!(2026-12-03 23:59:30 UTC);
        let early = time::macros::datetime!(2026-12-03 00:00:01 UTC);
        assert_eq!(next_day(late, 0), start);
        assert_eq!(next_day(early, 0), start);
        assert_eq!(next_day(late, 3600), start + time::Duration::hours(1));
        assert_eq!(next_day(late, u32::MAX), start + time::Duration::hours(23));
        let berlin = time::macros::datetime!(2026-12-04 00:30 +01:00);
        assert_eq!(next_day(berlin, 0), start);
        for _ in 0..1000 {
            let next = next_day(late, random_offset());
            assert_eq!(next.date(), start.date());
            assert!(next < start + time::Duration::hours(23));
        }
    }

    fn row(enabled: bool, consent_schema: Option<i16>) -> Row {
        Row {
            enabled,
            consent_schema,
            next_at: None,
            last_sent_at: None,
            last_report: None,
            last_error: None,
        }
    }

    fn config(usage_report: &str) -> Config {
        let source = crate::config::MapSource::new()
            .set("KAESO_PUBLIC_URL", "https://kaeso.example.com")
            .set("KAESO_POSTGRES_URL", "postgres://kaeso@db/kaeso")
            .set("KAESO_CLICKHOUSE_URL", "http://kaeso:pw@clickhouse:8123")
            .set("KAESO_VALKEY_URL", "redis://valkey:6379")
            .set("KAESO_MASTER_KEYS", "k1:AAAA")
            .set("KAESO_MAIL_TRANSPORT", "log")
            .set("KAESO_USAGE_REPORT", usage_report);
        crate::config::load(&source).unwrap()
    }

    #[test]
    fn nothing_is_sent_without_consent_for_this_schema() {
        let now = i16::from(SCHEMA);
        let unset = config("");
        assert_eq!(unset.usage_report, None);
        assert!(!sending(&unset, &row(false, None)), "undecided");
        assert!(notice(&unset, &row(false, None)));
        assert!(sending(&unset, &row(true, Some(now))));
        assert!(!notice(&unset, &row(true, Some(now))));
        assert!(!sending(&unset, &row(false, Some(now))), "declined");
        assert!(!notice(&unset, &row(false, Some(now))));
        assert!(
            !sending(&unset, &row(true, Some(now - 1))),
            "an earlier schema's yes"
        );
        assert!(notice(&unset, &row(true, Some(now - 1))), "asked again");

        let on = config("on");
        assert!(
            sending(&on, &row(false, None)),
            "the configuration consents"
        );
        assert!(!notice(&on, &row(false, None)));
        let off = config("off");
        assert!(!sending(&off, &row(true, Some(now))));
        assert!(!notice(&off, &row(false, None)));
        assert_eq!(stopped_by(&off), Some(StoppedBy::Config));

        let mut no_checks = config("");
        no_checks.updates.check = false;
        assert!(!sending(&no_checks, &row(true, Some(now))));
        assert!(
            !notice(&no_checks, &row(false, None)),
            "nothing to ask about"
        );
    }

    #[test]
    fn the_first_report_goes_at_the_next_check_and_later_ones_wait_for_their_day() {
        let now = time::macros::datetime!(2026-12-04 08:00 UTC);
        assert_eq!(due_at(&row(true, Some(2)), now), now);
        let mut r = row(true, Some(2));
        r.next_at = Some(time::macros::datetime!(2026-12-05 03:00 UTC));
        assert_eq!(
            due_at(&r, now),
            time::macros::datetime!(2026-12-05 03:00 UTC)
        );
        r.next_at = Some(time::macros::datetime!(2026-12-01 03:00 UTC));
        assert_eq!(due_at(&r, now), now);
    }
}
