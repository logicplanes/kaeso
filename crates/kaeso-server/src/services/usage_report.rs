use reqwest::StatusCode;
use reqwest::header::{CONTENT_TYPE, RETRY_AFTER};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::config::{Config, InstalledWith};
use crate::state::AppState;
use kaeso_store::StoreError;
use kaeso_store::pg::usage_report::{self as store, Row};

// A new field means a new number, and a new notice to admins.
pub const SCHEMA: u8 = 1;
pub const PATH: &str = "/v1/reports";
pub const EVERY: time::Duration = time::Duration::hours(24);
// Time for admins to read the notice and turn the report off before the first one goes out.
pub const GRACE: time::Duration = time::Duration::days(7);
pub const REPLICA_WINDOW: time::Duration = time::Duration::minutes(15);
// Well inside REPLICA_WINDOW, so a running process is never missed.
pub const BEAT: std::time::Duration = std::time::Duration::from_secs(300);
const JITTER_SECONDS: u32 = 3600;
const MAX_WAIT: time::Duration = time::Duration::days(7);

// Never the exact number: an exact daily count is unique enough to follow an install through a
// new install id, and an operator's traffic is theirs.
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
    #[schema(example = 1)]
    pub schema: u8,
    #[doc = "A random id made once for the install and tied to nothing else in it; instance admins replace it."]
    #[schema(example = "5f0c9a1e5b7d4c2a8e6f1b0d9c7a5e3f")]
    pub install_id: String,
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

pub fn new_install_id() -> String {
    kaeso_crypto::random_bytes::<16>()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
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
    if !config.usage_report {
        Some(StoppedBy::Config)
    } else if !config.updates.check {
        Some(StoppedBy::UpdateChecks)
    } else if destination(config).is_none() {
        Some(StoppedBy::ReleaseServer)
    } else {
        None
    }
}

pub fn sending(config: &Config, row: &Row) -> bool {
    stopped_by(config).is_none() && row.enabled
}

pub fn due_at(row: &Row) -> OffsetDateTime {
    let start = if row.notice_closed_at.is_some() {
        row.started_at
    } else {
        row.started_at.saturating_add(GRACE)
    };
    row.next_at.map_or(start, |next| next.max(start))
}

pub fn notice(config: &Config, row: &Row) -> bool {
    sending(config, row) && row.notice_closed_at.is_none()
}

#[derive(Clone, Debug)]
pub struct Facts<'a> {
    pub install_id: &'a str,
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
        install_id: f.install_id.to_owned(),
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

pub async fn report(state: &AppState, row: &Row) -> Result<UsageReport, StoreError> {
    let now = state.clock.now();
    let yesterday = now
        .to_offset(time::UtcOffset::UTC)
        .date()
        .previous_day()
        .unwrap_or(time::Date::MIN);
    let requests = store::requests_on(&state.pg, yesterday).await?;
    let replicas = store::replicas(&state.pg, now.saturating_sub(REPLICA_WINDOW)).await?;
    let settings = kaeso_store::pg::updates::settings(&state.pg).await?;
    Ok(build(&Facts {
        install_id: &row.install_id,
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

fn jitter() -> time::Duration {
    let random = u32::from_le_bytes(kaeso_crypto::random_bytes::<4>());
    time::Duration::seconds(i64::from(random % JITTER_SECONDS))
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
    let row = store::get(&state.pg).await?;
    let now = state.clock.now();
    if !row.enabled || now < due_at(&row) {
        return Ok(Sent::Not);
    }
    // One attempt a period: a failure waits for the next one like a success, so failures never
    // pile up into retries.
    let next = now.saturating_add(EVERY).saturating_add(jitter());
    if !store::claim(&state.pg, now, next).await? {
        return Ok(Sent::Not);
    }
    let report = report(state, &row).await?;
    // Serialized from the struct, not a `Value`, so the bytes keep the order the console's preview shows.
    let bytes = serde_json::to_vec(&report).map_err(|e| StoreError::Corrupt(e.to_string()))?;
    let body = serde_json::to_value(&report).map_err(|e| StoreError::Corrupt(e.to_string()))?;
    let outcome = post(&url, bytes).await;
    let at = state.clock.now();
    match outcome {
        Ok(()) => {
            store::record(&state.pg, at, Ok(&body), None).await?;
            tracing::info!(destination = %url, "sent the anonymous usage report");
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

async fn post(
    url: &url::Url,
    bytes: Vec<u8>,
) -> Result<(), (String, Option<time::Duration>)> {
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

// So an install whose admins never open the console still learns about the report.
pub async fn announce(state: &AppState) {
    let Ok(row) = store::get(&state.pg).await else {
        return;
    };
    match (stopped_by(&state.config), destination(&state.config)) {
        (None, Some(url)) if row.enabled => tracing::info!(
            destination = %url,
            "Kaeso sends an anonymous usage report once a day: a random install id, the version, update channel, how it runs, CPU architecture, the replica count and yesterday's model requests as a range; never names, addresses or content. Turn it off with KAESO_USAGE_REPORT=off or under Instance › Updates in the console"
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
            install_id: "5f0c9a1e5b7d4c2a8e6f1b0d9c7a5e3f",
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
            r#"{"schema":1,"install_id":"5f0c9a1e5b7d4c2a8e6f1b0d9c7a5e3f","version":"40.2.0","channel":"stable","deploy":"compose","arch":"x86_64","replicas":"1","requests":"1000-9999"}"#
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
    fn install_ids_are_random_hex() {
        let a = new_install_id();
        let b = new_install_id();
        assert_eq!(a.len(), 32);
        assert!(
            a.bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        );
        assert_ne!(a, b);
    }

    fn row(notice: bool, next: Option<OffsetDateTime>) -> Row {
        let started = time::macros::datetime!(2026-12-03 12:00 UTC);
        Row {
            enabled: true,
            install_id: new_install_id(),
            started_at: started,
            notice_closed_at: notice.then_some(started),
            next_at: next,
            last_sent_at: None,
            last_report: None,
            last_error: None,
        }
    }

    #[test]
    fn the_first_report_waits_a_week_unless_an_admin_answered_the_notice() {
        let started = time::macros::datetime!(2026-12-03 12:00 UTC);
        assert_eq!(due_at(&row(false, None)), started + time::Duration::days(7));
        assert_eq!(due_at(&row(true, None)), started);
        let later = time::macros::datetime!(2026-12-20 08:00 UTC);
        assert_eq!(due_at(&row(false, Some(later))), later);
        let early = time::macros::datetime!(2026-12-04 08:00 UTC);
        assert_eq!(
            due_at(&row(false, Some(early))),
            started + time::Duration::days(7)
        );
    }
}
