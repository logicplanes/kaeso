use std::collections::HashMap;

use clickhouse::Row;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use super::clients::CLIENT_SQL;
use super::{Bounded, ClickHouse, parts};
use crate::StoreError;
use crate::pg::usage::{Filter as UsageFilter, Member, SplitPart, TopBy};

#[derive(Clone, Debug, PartialEq, Row, Serialize, Deserialize)]
pub struct LogRow {
    #[serde(with = "clickhouse::serde::uuid")]
    pub request_id: Uuid,
    #[serde(with = "clickhouse::serde::uuid")]
    pub org_id: Uuid,
    #[serde(with = "clickhouse::serde::uuid")]
    pub project_id: Uuid,
    #[serde(with = "clickhouse::serde::uuid")]
    pub key_id: Uuid,
    pub principal_kind: String,
    #[serde(with = "clickhouse::serde::uuid")]
    pub principal_id: Uuid,
    #[serde(with = "clickhouse::serde::time::datetime64::millis")]
    pub started_at: OffsetDateTime,
    #[serde(with = "clickhouse::serde::time::datetime64::millis")]
    pub finished_at: OffsetDateTime,
    pub duration_ms: u32,
    pub ttfb_ms: Option<u32>,
    pub endpoint: String,
    pub ingress_dialect: String,
    pub egress_dialect: String,
    pub provider: String,
    pub requested_model: String,
    pub resolved_model: String,
    pub stream: bool,
    pub status: u16,
    pub error_kind: String,
    pub error_message: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
    pub reasoning_tokens: u64,
    pub cost: i128,
    pub user_agent: String,
    pub client_ip: String,
    pub upstream_request_id: String,
    pub has_content: bool,
    pub logical_bytes: u64,
    #[serde(with = "clickhouse::serde::time::datetime")]
    pub expires_at: OffsetDateTime,
    pub stream_events: u32,
    pub stream_bytes: u64,
    pub stream_first_byte_ms: Option<u32>,
    pub stream_keepalives: u32,
    pub usage_estimated: bool,
    pub source: String,
    pub overhead_us: Option<u32>,
    pub stream_processing_us: Option<u32>,
    pub cache_breakpoints: Option<u16>,
    pub request_upload_us: Option<u32>,
    pub response_cache: String,
    pub alias: String,
    pub line: String,
    pub fallbacks: String,
    pub media_unit: String,
    pub media_input: u64,
    pub media_output: u64,
    pub media_detail: String,
    pub cost_known: bool,
    pub cost_basis: String,
    /// The app's own tags from `kaeso-tags`, in the order it sent them.
    pub tags: Vec<String>,
    /// The guardrails that checked the request and its reply, as JSON; empty without any.
    pub guardrails: String,
    /// The actions of those guardrails, so the log can filter by them.
    pub guardrail_actions: Vec<String>,
    /// The provider key that paid; the nil id when no provider was sent the request.
    #[serde(with = "clickhouse::serde::uuid")]
    pub credential_id: Uuid,
    /// The source that reported a request Kaeso observed; the nil id for the gateway's own.
    #[serde(with = "clickhouse::serde::uuid")]
    pub source_id: Uuid,
    /// The reasoning effort the request asked its model for, such as `high`; empty when it
    /// named none.
    pub reasoning_effort: String,
    /// What the `best` steps of the alias's route chose, as JSON; empty without one.
    pub route_choices: String,
    /// The library prompt the request was filled in from; the nil id without one.
    #[serde(with = "clickhouse::serde::uuid")]
    pub prompt_id: Uuid,
    /// That prompt's name when the request was made; empty without one.
    pub prompt_name: String,
    /// The version filled in; 0 without one.
    pub prompt_version: u32,
    /// The eval run the request was part of; the nil id for every other request.
    #[serde(with = "clickhouse::serde::uuid")]
    pub eval_run_id: Uuid,
    /// The session of the client app, such as Claude Code, that sent the request; empty when it
    /// named none.
    pub client_session_id: String,
    /// The user prompt of that session the request serves; empty when it named none.
    pub client_prompt_id: String,
    /// The client's agent that sent the request; empty for its main agent.
    pub client_agent_id: String,
    /// The agent that started that agent; empty unless it is nested.
    pub client_parent_agent_id: String,
    /// What kind of agent sent it, such as `Explore`; empty when the client named none.
    pub client_agent_type: String,
    /// What the request is to the client, such as `main`, `subagent` or `compaction`.
    pub client_request_class: String,
    /// The labels the `classify` steps of the alias's route gave the request, `else` for one
    /// that gave none, in the order they were asked.
    pub route_labels: Vec<String>,
    /// What each of those steps decided, as JSON; empty without one.
    pub route_classified: String,
    /// For a decision request a `classify` step sent: the request it labelled; the nil id for
    /// every other request.
    #[serde(with = "clickhouse::serde::uuid")]
    pub routed_for: Uuid,
    /// The repository a coding tool worked in, such as `git.example.com/acme/shop`, without
    /// credentials or local paths; empty when it named none.
    pub repository: String,
    /// The branch it worked on, such as `main`; empty when it named none.
    pub branch: String,
    /// The rules of agent protection the request's session tripped with it.
    pub agent_rules: Vec<String>,
    /// Those rules with their counts and actions, as JSON; empty without one.
    pub agent_tripped: String,
    /// Where the request's cost came from: `kpmr` or `project` for the prices it was costed at,
    /// `provider` for a charge the provider reported, `source` for a cost a source reported;
    /// empty when nothing was charged.
    pub price_source: String,
    /// The project price version that set its prices; the nil id for every other request.
    #[serde(with = "clickhouse::serde::uuid")]
    pub price_id: Uuid,
    /// The token prices it was costed at, in USD per million tokens, as JSON; empty without.
    pub prices: String,
    /// The groups the member who sent it was in, by their public ids (`grp_…`), sorted.
    pub groups: Vec<String>,
    /// The searches Kaeso capped a web search the app left uncapped at, because a spend budget
    /// applied; 0 when it set no cap.
    pub search_cap: u16,
    /// The model a provider's router chose; empty for a request to a model.
    pub chosen_model: String,
}

#[derive(Clone, Debug, PartialEq, Row, Serialize, Deserialize)]
pub struct ContentRow {
    #[serde(with = "clickhouse::serde::uuid")]
    pub request_id: Uuid,
    #[serde(with = "clickhouse::serde::uuid")]
    pub org_id: Uuid,
    #[serde(with = "clickhouse::serde::uuid")]
    pub project_id: Uuid,
    #[serde(with = "clickhouse::serde::time::datetime64::millis")]
    pub started_at: OffsetDateTime,
    pub request_body: String,
    pub reply: String,
    #[serde(with = "clickhouse::serde::time::datetime")]
    pub expires_at: OffsetDateTime,
    /// How many placeholders for parts `request_body` holds; 0 for a body stored whole.
    pub request_parts: u32,
    /// The values the request gave its prompt's variables, as JSON; empty without a prompt.
    pub prompt_variables: String,
}

/// A table the request log writes, each row known by its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Written {
    Logs,
    Contents,
    Calls,
    CallContents,
}

#[derive(Row, Deserialize)]
struct WrittenId {
    #[serde(with = "clickhouse::serde::uuid")]
    id: Uuid,
}

/// Which of `ids`, of rows that started at `since` or later, `table` already holds: a write
/// whose answer was lost may have been written all the same.
pub async fn already_written(
    ch: &ClickHouse,
    table: Written,
    ids: &[Uuid],
    since: OffsetDateTime,
) -> Result<std::collections::HashSet<Uuid>, StoreError> {
    if ids.is_empty() {
        return Ok(std::collections::HashSet::new());
    }
    let sql = match table {
        Written::Logs => {
            "SELECT DISTINCT request_id AS id FROM request_log WHERE started_at >= fromUnixTimestamp64Milli(?) AND request_id IN ?"
        }
        Written::Contents => {
            "SELECT DISTINCT request_id AS id FROM request_content WHERE started_at >= fromUnixTimestamp64Milli(?) AND request_id IN ?"
        }
        Written::Calls => {
            "SELECT DISTINCT id FROM tool_calls WHERE started_at >= fromUnixTimestamp64Milli(?) AND id IN ?"
        }
        Written::CallContents => {
            "SELECT DISTINCT id FROM tool_call_content WHERE started_at >= fromUnixTimestamp64Milli(?) AND id IN ?"
        }
    };
    Ok(ch
        .client()
        .query(sql)
        .bind(i64::try_from(since.unix_timestamp_nanos() / 1_000_000).unwrap_or(0))
        .bind(ids)
        .fetch_all::<WrittenId>()
        .bounded(ch)
        .await?
        .into_iter()
        .map(|r| r.id)
        .collect())
}

pub async fn insert_logs<'a>(
    ch: &ClickHouse,
    rows: impl IntoIterator<Item = &'a LogRow>,
) -> Result<(), StoreError> {
    ch.insert_batch("request_log", rows).await
}

pub async fn insert_contents<'a>(
    ch: &ClickHouse,
    rows: impl IntoIterator<Item = &'a ContentRow>,
) -> Result<(), StoreError> {
    ch.insert_batch("request_content", rows).await
}

#[derive(Clone, Debug, Default)]
pub struct Filter {
    pub from: Option<OffsetDateTime>,
    pub to: Option<OffsetDateTime>,
    pub key: Option<Uuid>,
    pub token_keys: Option<Vec<Uuid>>,
    pub principal: Option<Uuid>,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub status: Option<u16>,
    pub failed: Option<bool>,
    pub error_kind: Option<String>,
    pub stream: Option<bool>,
    pub source: Option<String>,
    pub ingress_dialect: Option<String>,
    pub egress_dialect: Option<String>,
    pub response_cache: Option<String>,
    pub min_duration_ms: Option<u32>,
    /// The alias the app named, exactly.
    pub alias: Option<String>,
    /// Whether an earlier route step failed and a later one answered.
    pub fell_back: Option<bool>,
    pub endpoint: Option<String>,
    /// A decimal amount in USD, compared as a decimal, never as a float.
    pub min_cost: Option<String>,
    /// The model or alias name exactly as the app sent it.
    pub requested_model: Option<String>,
    /// One of the request's tags.
    pub tag: Option<String>,
    /// Text the error message contains, in any case.
    pub error_message: Option<String>,
    /// The client app, as [`super::clients::client_of`] names it.
    pub client: Option<String>,
    /// An action a guardrail took on the request: `allow`, `block` or `replace`.
    pub guardrail_action: Option<String>,
    /// The source that reported the requests; the nil id for the gateway's own.
    pub source_id: Option<Uuid>,
    /// Only requests with a feedback score that matches.
    pub score: Option<ScoreFilter>,
    /// Only requests filled in from this library prompt.
    pub prompt_id: Option<Uuid>,
    /// Only requests filled in from a prompt of this name.
    pub prompt_name: Option<String>,
    /// Only requests filled in from this version of the prompt.
    pub prompt_version: Option<u32>,
    /// Only requests of this eval run.
    pub eval_run_id: Option<Uuid>,
    /// Only requests of this client session.
    pub client_session: Option<String>,
    /// Only requests that serve this prompt of a client session.
    pub client_prompt: Option<String>,
    /// Only requests this agent of a client session sent.
    pub client_agent: Option<String>,
    /// Only requests of this kind, such as `compaction`.
    pub client_request_class: Option<String>,
    /// Only requests a coding tool sent from this repository.
    pub repository: Option<String>,
    /// Only requests a coding tool sent from this branch.
    pub branch: Option<String>,
    /// Only requests a `classify` step gave this label, or `else`.
    pub route_label: Option<String>,
    /// Only requests whose session tripped this rule of agent protection with them.
    pub agent_rule: Option<String>,
    /// Only requests from people who were in this group, by its public id.
    pub group: Option<String>,
}

/// A feedback score a request must have: its name, and the range its value lies in.
#[derive(Clone, Debug, PartialEq)]
pub struct ScoreFilter {
    pub name: Option<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

pub async fn search(
    ch: &ClickHouse,
    org: Uuid,
    project: Uuid,
    f: &Filter,
    after: Option<(OffsetDateTime, Uuid)>,
    limit: i64,
) -> Result<Vec<LogRow>, StoreError> {
    let mut sql =
        String::from("SELECT ?fields FROM request_log WHERE org_id = ? AND project_id = ?");
    let mut q_parts: Vec<Bind> = vec![Bind::Uuid(org), Bind::Uuid(project)];
    filter_sql(f, org, project, &mut sql, &mut q_parts);
    if let Some((at, id)) = after {
        sql.push_str(" AND (started_at, request_id) < (fromUnixTimestamp64Milli(?), ?)");
        q_parts.push(Bind::Millis(at));
        q_parts.push(Bind::Uuid(id));
    }
    sql.push_str(" ORDER BY started_at DESC, request_id DESC LIMIT ?");
    q_parts.push(Bind::I64(limit));
    let mut q = ch.client().query(&sql);
    for b in q_parts {
        q = b.bind(q);
    }
    q.fetch_all::<LogRow>().bounded(ch).await
}

enum Bind {
    Uuid(Uuid),
    Uuids(Vec<Uuid>),
    Strs(Vec<String>),
    Millis(OffsetDateTime),
    Str(String),
    U16(u16),
    I64(i64),
    I64s(Vec<i64>),
    Bool(bool),
    F64(f64),
}

impl Bind {
    fn bind(self, q: clickhouse::query::Query) -> clickhouse::query::Query {
        match self {
            Bind::Uuid(u) => q.bind(u),
            Bind::Uuids(ids) => q.bind(ids),
            Bind::Strs(all) => q.bind(all),
            Bind::Millis(t) => {
                q.bind(i64::try_from(t.unix_timestamp_nanos() / 1_000_000).unwrap_or(0))
            }
            Bind::Str(s) => q.bind(s),
            Bind::U16(v) => q.bind(v),
            Bind::I64(v) => q.bind(v),
            Bind::I64s(v) => q.bind(v),
            Bind::Bool(v) => q.bind(v),
            Bind::F64(v) => q.bind(v),
        }
    }
}

fn filter_sql(f: &Filter, org: Uuid, project: Uuid, sql: &mut String, binds: &mut Vec<Bind>) {
    if let Some(t) = f.from {
        sql.push_str(" AND started_at >= fromUnixTimestamp64Milli(?)");
        binds.push(Bind::Millis(t));
    }
    if let Some(t) = f.to {
        sql.push_str(" AND started_at < fromUnixTimestamp64Milli(?)");
        binds.push(Bind::Millis(t));
    }
    if let Some(k) = f.key {
        sql.push_str(" AND key_id = ?");
        binds.push(Bind::Uuid(k));
    }
    if let Some(ids) = &f.token_keys {
        sql.push_str(" AND key_id IN ?");
        binds.push(Bind::Uuids(ids.clone()));
    }
    if let Some(p) = f.principal {
        sql.push_str(" AND principal_id = ?");
        binds.push(Bind::Uuid(p));
    }
    if let Some(m) = &f.model {
        sql.push_str(" AND resolved_model = ?");
        binds.push(Bind::Str(m.clone()));
    }
    if let Some(p) = &f.provider {
        sql.push_str(" AND provider = ?");
        binds.push(Bind::Str(p.clone()));
    }
    if let Some(s) = f.status {
        sql.push_str(" AND status = ?");
        binds.push(Bind::U16(s));
    }
    if let Some(failed) = f.failed {
        sql.push_str(if failed {
            " AND status >= 400"
        } else {
            " AND status < 400"
        });
    }
    if let Some(k) = &f.error_kind {
        sql.push_str(" AND error_kind = ?");
        binds.push(Bind::Str(k.clone()));
    }
    if let Some(s) = f.stream {
        sql.push_str(" AND stream = ?");
        binds.push(Bind::Bool(s));
    }
    if let Some(s) = &f.source {
        sql.push_str(" AND source = ?");
        binds.push(Bind::Str(s.clone()));
    }
    if let Some(s) = f.source_id {
        sql.push_str(" AND source_id = ?");
        binds.push(Bind::Uuid(s));
    }
    if let Some(d) = &f.ingress_dialect {
        sql.push_str(" AND ingress_dialect = ?");
        binds.push(Bind::Str(d.clone()));
    }
    if let Some(c) = &f.response_cache {
        sql.push_str(" AND response_cache = ?");
        binds.push(Bind::Str(c.clone()));
    }
    if let Some(d) = &f.egress_dialect {
        sql.push_str(" AND egress_dialect = ?");
        binds.push(Bind::Str(d.clone()));
    }
    if let Some(ms) = f.min_duration_ms {
        sql.push_str(" AND duration_ms >= ?");
        binds.push(Bind::I64(i64::from(ms)));
    }
    if let Some(a) = &f.alias {
        sql.push_str(" AND alias = ?");
        binds.push(Bind::Str(a.clone()));
    }
    // A try the step made again lists `"retried":true`; a fallback doesn't.
    if let Some(fell) = f.fell_back {
        sql.push_str(if fell {
            " AND arrayExists(x -> NOT JSONExtractBool(x, 'retried'), JSONExtractArrayRaw(fallbacks))"
        } else {
            " AND NOT arrayExists(x -> NOT JSONExtractBool(x, 'retried'), JSONExtractArrayRaw(fallbacks))"
        });
    }
    if let Some(e) = &f.endpoint {
        sql.push_str(" AND endpoint = ?");
        binds.push(Bind::Str(e.clone()));
    }
    if let Some(c) = &f.min_cost {
        sql.push_str(" AND cost >= toDecimal128(?, 12)");
        binds.push(Bind::Str(c.clone()));
    }
    if let Some(m) = &f.requested_model {
        sql.push_str(" AND requested_model = ?");
        binds.push(Bind::Str(m.clone()));
    }
    if let Some(t) = &f.tag {
        sql.push_str(" AND has(tags, ?)");
        binds.push(Bind::Str(t.clone()));
    }
    if let Some(a) = &f.guardrail_action {
        sql.push_str(" AND has(guardrail_actions, ?)");
        binds.push(Bind::Str(a.clone()));
    }
    if let Some(l) = &f.route_label {
        sql.push_str(" AND has(route_labels, ?)");
        binds.push(Bind::Str(l.clone()));
    }
    if let Some(r) = &f.agent_rule {
        sql.push_str(" AND has(agent_rules, ?)");
        binds.push(Bind::Str(r.clone()));
    }
    if let Some(g) = &f.group {
        sql.push_str(" AND has(groups, ?)");
        binds.push(Bind::Str(g.clone()));
    }
    if let Some(m) = &f.error_message {
        sql.push_str(" AND positionCaseInsensitiveUTF8(error_message, ?) > 0");
        binds.push(Bind::Str(m.clone()));
    }
    if let Some(c) = &f.client {
        sql.push_str(&format!(" AND {} = ?", CLIENT_SQL.as_str()));
        binds.push(Bind::Str(c.clone()));
    }
    if let Some(p) = f.prompt_id {
        sql.push_str(" AND prompt_id = ?");
        binds.push(Bind::Uuid(p));
    }
    if let Some(p) = &f.prompt_name {
        sql.push_str(" AND prompt_name = ?");
        binds.push(Bind::Str(p.clone()));
    }
    if let Some(v) = f.prompt_version {
        sql.push_str(" AND prompt_version = ?");
        binds.push(Bind::I64(i64::from(v)));
    }
    if let Some(r) = f.eval_run_id {
        sql.push_str(" AND eval_run_id = ?");
        binds.push(Bind::Uuid(r));
    }
    for (column, value) in [
        ("client_session_id", &f.client_session),
        ("client_prompt_id", &f.client_prompt),
        ("client_agent_id", &f.client_agent),
        ("client_request_class", &f.client_request_class),
        ("repository", &f.repository),
        ("branch", &f.branch),
    ] {
        if let Some(v) = value {
            sql.push_str(&format!(" AND {column} = ?"));
            binds.push(Bind::Str(v.clone()));
        }
    }
    if let Some(score) = &f.score {
        sql.push_str(
            " AND request_id IN (SELECT request_id FROM request_feedback FINAL \
             WHERE org_id = ? AND project_id = ? AND NOT deleted",
        );
        binds.push(Bind::Uuid(org));
        binds.push(Bind::Uuid(project));
        // A score has its request's start, so the range keeps the set to the partitions read.
        if let Some(t) = f.from {
            sql.push_str(" AND started_at >= fromUnixTimestamp64Milli(?)");
            binds.push(Bind::Millis(t));
        }
        if let Some(t) = f.to {
            sql.push_str(" AND started_at < fromUnixTimestamp64Milli(?)");
            binds.push(Bind::Millis(t));
        }
        if let Some(n) = &score.name {
            sql.push_str(" AND name = ?");
            binds.push(Bind::Str(n.clone()));
        }
        if let Some(min) = score.min {
            sql.push_str(" AND score >= ?");
            binds.push(Bind::F64(min));
        }
        if let Some(max) = score.max {
            sql.push_str(" AND score <= ?");
            binds.push(Bind::F64(max));
        }
        sql.push(')');
    }
}

/// One kind of failure: requests with the same error kind, status, provider and message once
/// its numbers and ids are left out, so "retry after 12 s" and "retry after 30 s" count as one.
#[derive(Clone, Debug, PartialEq, Row, Deserialize)]
pub struct ErrorGroup {
    pub error_kind: String,
    pub status: u16,
    pub provider: String,
    pub count: u64,
    #[serde(with = "clickhouse::serde::time::datetime64::millis")]
    pub first_at: OffsetDateTime,
    #[serde(with = "clickhouse::serde::time::datetime64::millis")]
    pub last_at: OffsetDateTime,
    /// The newest message of the group, as it was logged.
    pub example: String,
    #[serde(with = "clickhouse::serde::uuid")]
    pub request_id: Uuid,
}

// What a message's pattern leaves out, in order: request ids, UUIDs, then any other number.
const MESSAGE_VARIES: [(&str, &str); 3] = [
    ("req_[0-9A-Za-z]+", "req_"),
    (
        "[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}",
        "uuid",
    ),
    ("[0-9]+", "0"),
];

/// The most frequent failures among the requests the filter keeps, most first.
pub async fn common_errors(
    ch: &ClickHouse,
    org: Uuid,
    project: Uuid,
    f: &Filter,
    limit: u32,
) -> Result<Vec<ErrorGroup>, StoreError> {
    // The columns come in the order of `ErrorGroup`; the message's pattern only groups.
    let mut sql = String::from(
        "SELECT error_kind, status, provider, count() AS count, min(started_at) AS first_at, \
         max(started_at) AS last_at, argMax(error_message, started_at) AS example, \
         argMax(request_id, started_at) AS request_id \
         FROM request_log WHERE org_id = ? AND project_id = ? AND status >= 400",
    );
    let mut binds: Vec<Bind> = vec![Bind::Uuid(org), Bind::Uuid(project)];
    filter_sql(f, org, project, &mut sql, &mut binds);
    let mut pattern = String::from("error_message");
    for (regex, with) in MESSAGE_VARIES {
        pattern = format!("replaceRegexpAll({pattern}, ?, ?)");
        binds.push(Bind::Str(regex.to_owned()));
        binds.push(Bind::Str(with.to_owned()));
    }
    sql.push_str(&format!(
        " GROUP BY error_kind, status, provider, {pattern} ORDER BY count DESC, last_at DESC LIMIT ?"
    ));
    binds.push(Bind::I64(i64::from(limit)));
    let mut q = ch.client().query(&sql);
    for b in binds {
        q = b.bind(q);
    }
    q.fetch_all::<ErrorGroup>().bounded(ch).await
}

/// A stretch of one project's time, its end left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stretch {
    pub project: Uuid,
    pub from: OffsetDateTime,
    pub until: OffsetDateTime,
}

/// Why most of a stretch's failed requests failed.
#[derive(Clone, Debug, PartialEq, Eq, Row, Deserialize)]
pub struct MainError {
    /// Which of the stretches asked for, counted from 1.
    pub stretch: u32,
    pub error_kind: String,
    pub status: u16,
    pub provider: String,
    pub count: u64,
}

/// The most frequent error kind, status and provider of each stretch, in one read. A stretch
/// without a failed request in the log is left out.
pub async fn main_errors(
    ch: &ClickHouse,
    org: Uuid,
    stretches: &[Stretch],
) -> Result<Vec<MainError>, StoreError> {
    let (Some(from), Some(until)) = (
        stretches.iter().map(|s| s.from).min(),
        stretches.iter().map(|s| s.until).max(),
    ) else {
        return Ok(Vec::new());
    };
    let inside = vec![
        "(project_id = ? AND started_at >= fromUnixTimestamp64Milli(?) AND started_at < fromUnixTimestamp64Milli(?))";
        stretches.len()
    ];
    let sql = format!(
        "SELECT toUInt32(arrayFirstIndex(x -> x, [{}])) AS stretch, error_kind, status, provider, \
         count() AS count FROM request_log WHERE org_id = ? AND project_id IN ? \
         AND started_at >= fromUnixTimestamp64Milli(?) AND started_at < fromUnixTimestamp64Milli(?) \
         AND status >= 400 GROUP BY stretch, error_kind, status, provider HAVING stretch > 0 \
         ORDER BY stretch, count DESC, error_kind, status, provider LIMIT 1 BY stretch",
        inside.join(", ")
    );
    let mut binds = Vec::new();
    for s in stretches {
        binds.extend([
            Bind::Uuid(s.project),
            Bind::Millis(s.from),
            Bind::Millis(s.until),
        ]);
    }
    let mut projects: Vec<Uuid> = stretches.iter().map(|s| s.project).collect();
    projects.sort_unstable();
    projects.dedup();
    binds.extend([
        Bind::Uuid(org),
        Bind::Uuids(projects),
        Bind::Millis(from),
        Bind::Millis(until),
    ]);
    let mut q = ch.client().query(&sql);
    for b in binds {
        q = b.bind(q);
    }
    q.fetch_all::<MainError>().bounded(ch).await
}

/// How the request log is split: as [`crate::pg::usage::Split`], also by what only it knows.
#[derive(Clone, Debug)]
pub struct LogSplit {
    pub by: TimelineGroup,
    pub top: u32,
    pub also: Option<String>,
    pub then: Option<TimelineGroup>,
    pub then_top: u32,
    pub top_by: TopBy,
}

impl LogSplit {
    fn keys(&self) -> String {
        let then = self.then.map_or("''", TimelineGroup::key);
        format!("{} AS split, {then} AS part", self.by.key())
    }

    // Millions of requests share a few of these; an app's name is found once for each, not once
    // for every request.
    fn columns(&self) -> String {
        let mut columns = self.by.columns().to_vec();
        columns.extend(self.then.map_or(&[][..], TimelineGroup::columns));
        columns.sort_unstable();
        columns.dedup();
        columns.join(", ")
    }

    fn size(&self, of: &str) -> String {
        match self.top_by {
            TopBy::Requests => format!("countIf({STARTED} AND {of})"),
            TopBy::Errors => format!("countIf(status >= 400 AND {STARTED} AND {of})"),
            TopBy::Tokens => format!(
                "sumIf(input_tokens + output_tokens + cache_read_tokens + cache_write_tokens, {of})"
            ),
            TopBy::Cost => format!("sumIf(cost, {of})"),
        }
    }
}

#[derive(Clone, Debug, Row, Deserialize)]
struct Listed {
    split: String,
    part: String,
    groups: u64,
    parts: u64,
}

#[derive(Clone, Debug, Row, Deserialize)]
struct LogPart {
    start_unix: i64,
    // Places in the lists of groups and of parts, counted from 1; 0 for all others.
    split: u32,
    part: u32,
    requests: u64,
    errors: u64,
    input_tokens: u64,
    output_tokens: u64,
    cache_read_tokens: u64,
    cache_write_tokens: u64,
    cost: i128,
    unpriced: u64,
}

// One text for a part of a group: neither key holds a zero byte.
fn path(split: &str, part: &str) -> String {
    format!("{split}\0{part}")
}

const PATH: &str = "concat(split, char(0), part)";

/// The instants a split of the log reads: the period, the stretch before it, and when each step of
/// both begins, in order.
#[derive(Clone, Debug)]
pub struct LogSpans {
    pub from: OffsetDateTime,
    pub end: OffsetDateTime,
    pub before: Option<(OffsetDateTime, OffsetDateTime)>,
    pub starts: Vec<OffsetDateTime>,
}

/// What a step of one group holds, by the instant the step began.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogStep {
    pub start: OffsetDateTime,
    pub part: SplitPart,
}

/// The request log split by the steps asked for and by group; costs are in dollars. What a group is made
/// of is decided first, so that what is read afterwards has a bound, however many there are.
pub async fn split(
    ch: &ClickHouse,
    org: Uuid,
    project: Option<Uuid>,
    spans: &LogSpans,
    split: LogSplit,
    filter: &UsageFilter,
) -> Result<Vec<LogStep>, StoreError> {
    let first = spans.before.map_or(spans.from, |(from, _)| from);
    let before_end = spans.before.map_or(spans.from, |(_, end)| end);
    let (from, end) = (spans.from, spans.end);
    let of = Timeline {
        project,
        filter: filter.clone(),
        ..Timeline::default()
    };
    let inside = |sql: &mut String, binds: &mut Vec<Bind>| {
        timeline_where(org, first, end, &of, sql, binds);
        sql.push_str(
            " AND (started_at >= fromUnixTimestamp64Milli(?) OR started_at < fromUnixTimestamp64Milli(?))",
        );
        binds.extend([Bind::Millis(from), Bind::Millis(before_end)]);
    };
    let now = "started_at >= fromUnixTimestamp64Milli(?)";
    let mut sql = format!(
        "SELECT split, part, groups, parts FROM (SELECT split, part, \
         uniqExact(split) OVER () AS groups, count() OVER (PARTITION BY split) AS parts, \
         dense_rank() OVER (ORDER BY has(?, split) DESC, size DESC, split) AS place, \
         row_number() OVER (PARTITION BY split ORDER BY greatest(size_now, size_before) DESC, part) AS part_place \
         FROM (SELECT split, part, size_now, size_before, greatest(sum(size_now) OVER (PARTITION BY split), \
         sum(size_before) OVER (PARTITION BY split)) AS size FROM (SELECT {keys}, sum(n) AS size_now, \
         sum(b) AS size_before FROM (SELECT {columns}, {size_now} AS n, {size_before} AS b",
        keys = split.keys(),
        columns = split.columns(),
        size_now = split.size(now),
        size_before = split.size(&format!("NOT ({now})")),
    );
    let mut binds = vec![
        Bind::Strs(split.also.iter().cloned().collect()),
        Bind::Millis(from),
        Bind::Millis(from),
    ];
    inside(&mut sql, &mut binds);
    sql.push_str(&format!(
        " GROUP BY {}) GROUP BY split, part))) WHERE place <= ? AND part_place <= ?",
        split.columns()
    ));
    binds.push(Bind::I64(i64::from(split.top)));
    binds.push(Bind::I64(i64::from(split.then_top)));
    let mut q = ch.client().query(&sql);
    for b in binds {
        q = b.bind(q);
    }
    let listed = q.fetch_all::<Listed>().bounded(ch).await?;
    let mut groups: Vec<String> = listed.iter().map(|l| l.split.clone()).collect();
    groups.sort_unstable();
    groups.dedup();
    let paths: Vec<String> = listed.iter().map(|l| path(&l.split, &l.part)).collect();
    let parts: HashMap<&String, u64> = listed.iter().map(|l| (&l.split, l.parts)).collect();

    let mut sql = format!(
        "SELECT start_unix, toUInt32(indexOf(?, k.split)) AS split, toUInt32(indexOf(?, k.path)) AS part, \
         sum(n) AS requests, sum(e) AS errors, sum(i) AS input_tokens, sum(o) AS output_tokens, \
         sum(cr) AS cache_read_tokens, sum(cw) AS cache_write_tokens, sum(c) AS cost, sum(u) AS unpriced \
         FROM (SELECT start_unix, {keys}, {PATH} AS path, n, e, i, o, cr, cw, c, u FROM (SELECT \
         toInt64(roundDown(toInt64(toUnixTimestamp(started_at)), ?)) AS start_unix, \
         {columns}, countIf({STARTED}) AS n, countIf(status >= 400 AND {STARTED}) AS e, \
         sum(input_tokens) AS i, sum(output_tokens) AS o, sum(cache_read_tokens) AS cr, \
         sum(cache_write_tokens) AS cw, sum(cost) AS c, countIf(NOT cost_known) AS u",
        keys = split.keys(),
        columns = split.columns(),
    );
    let mut binds = vec![
        Bind::Strs(groups.clone()),
        Bind::Strs(paths),
        Bind::I64s(spans.starts.iter().map(|s| s.unix_timestamp()).collect()),
    ];
    inside(&mut sql, &mut binds);
    sql.push_str(&format!(
        " GROUP BY start_unix, {})) AS k GROUP BY start_unix, split, part",
        split.columns()
    ));
    let mut q = ch.client().query(&sql);
    for b in binds {
        q = b.bind(q);
    }
    let read = q.fetch_all::<LogPart>().bounded(ch).await?;
    let place = |n: u32| usize::try_from(n).ok()?.checked_sub(1);
    let whole = |n: u64| i64::try_from(n).unwrap_or(i64::MAX);
    Ok(read
        .into_iter()
        .filter_map(|r| {
            let start = OffsetDateTime::from_unix_timestamp(r.start_unix).ok()?;
            let group = place(r.split).and_then(|n| groups.get(n)).cloned();
            // Which of the periods it is of, and whether it is over, the steps say.
            let part = SplitPart {
                at: time::PrimitiveDateTime::new(start.date(), start.time()),
                now: start >= from,
                open: false,
                part: place(r.part)
                    .and_then(|n| listed.get(n))
                    .map(|l| l.part.clone()),
                groups: listed.first().map_or(0, |l| whole(l.groups)),
                parts: group
                    .as_ref()
                    .and_then(|g| parts.get(g))
                    .copied()
                    .map(whole),
                split: group,
                requests: whole(r.requests),
                errors: whole(r.errors),
                input_tokens: whole(r.input_tokens),
                output_tokens: whole(r.output_tokens),
                cache_read_tokens: whole(r.cache_read_tokens),
                cache_write_tokens: whole(r.cache_write_tokens),
                cost: kaeso_core::cost::cost_from_raw(r.cost),
                cost_usd: kaeso_core::cost::cost_from_raw(r.cost),
                unpriced: whole(r.unpriced),
            };
            Some(LogStep { start, part })
        })
        .collect())
}

/// Whose answers took how long: all of them, those of a group, or those of one of its parts, each
/// `None` standing for all others.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TimesOf {
    All,
    Group(Option<String>),
    Part(String, Option<String>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Times {
    pub requests: u64,
    pub median_ms: f64,
    pub p95_ms: f64,
}

#[derive(Clone, Debug, Row, Deserialize)]
struct TimesRow {
    split: u32,
    part: u32,
    // Which of the two were summed over, as the bits of `grouping`.
    over: u64,
    requests: u64,
    times: Vec<f64>,
}

/// How long the answered requests from `from` up to `end` took, by the groups and parts listed.
pub async fn split_times(
    ch: &ClickHouse,
    org: Uuid,
    project: Option<Uuid>,
    (from, end): (OffsetDateTime, OffsetDateTime),
    split: LogSplit,
    listed: &[(String, Vec<String>)],
    filter: &UsageFilter,
) -> Result<Vec<(TimesOf, Times)>, StoreError> {
    let groups: Vec<String> = listed.iter().map(|(g, _)| g.clone()).collect();
    let parts: Vec<(&String, &String)> = listed
        .iter()
        .flat_map(|(g, parts)| parts.iter().map(move |p| (g, p)))
        .collect();
    let paths: Vec<String> = parts.iter().map(|(g, p)| path(g, p)).collect();
    let mut sql = format!(
        "SELECT g AS split, p AS part, toUInt64(grouping(g, p)) AS over, sum(n) AS requests, \
         quantilesMerge(0.5, 0.95)(t) AS times FROM (SELECT toUInt32(indexOf(?, split)) AS g, \
         toUInt32(indexOf(?, {PATH})) AS p, n, t FROM (SELECT {keys}, n, t FROM (SELECT {columns}, \
         count() AS n, quantilesState(0.5, 0.95)(duration_ms) AS t",
        keys = split.keys(),
        columns = split.columns(),
    );
    let mut binds = vec![Bind::Strs(groups.clone()), Bind::Strs(paths)];
    let of = Timeline {
        project,
        filter: filter.clone(),
        failed: Some(false),
        ..Timeline::default()
    };
    timeline_where(org, from, end, &of, &mut sql, &mut binds);
    sql.push_str(&format!(
        " AND {STARTED} AND {TIMED} GROUP BY {}))) GROUP BY GROUPING SETS ((g, p), (g), ())",
        split.columns()
    ));
    let mut q = ch.client().query(&sql);
    for b in binds {
        q = b.bind(q);
    }
    let read = q.fetch_all::<TimesRow>().bounded(ch).await?;
    Ok(read
        .into_iter()
        .filter_map(|r| {
            let place = |n: u32| usize::try_from(n).ok()?.checked_sub(1);
            let group = place(r.split).and_then(|n| groups.get(n)).cloned();
            let of = match (r.over, group) {
                (0, Some(group)) => {
                    let part = place(r.part).and_then(|n| parts.get(n));
                    TimesOf::Part(group, part.map(|(_, p)| (*p).clone()))
                }
                (1, group) => TimesOf::Group(group),
                (3, _) => TimesOf::All,
                _ => return None,
            };
            let [median_ms, p95_ms] = r.times[..] else {
                return None;
            };
            Some((
                of,
                Times {
                    requests: r.requests,
                    median_ms,
                    p95_ms,
                },
            ))
        })
        .collect())
}

/// How long answered requests took: in the last hour, and in the 24 hours before it.
#[derive(Clone, Copy, Debug, PartialEq, Row, Deserialize)]
pub struct AnswerTimes {
    pub requests: u64,
    pub median_ms: f64,
    pub p95_ms: f64,
    pub before: u64,
    pub before_median_ms: f64,
}

pub async fn answer_times(
    ch: &ClickHouse,
    org: Uuid,
    project: Option<Uuid>,
    now: OffsetDateTime,
) -> Result<AnswerTimes, StoreError> {
    let last = "started_at >= fromUnixTimestamp64Milli(?)";
    let of_project = if project.is_some() {
        " AND project_id = ?"
    } else {
        ""
    };
    // The median and the 95th percentile are one read of the hour's durations.
    let sql = format!(
        "SELECT requests, times[1] AS median_ms, times[2] AS p95_ms, before, before_median_ms FROM ( \
         SELECT countIf({last}) AS requests, quantilesIf(0.5, 0.95)(duration_ms, {last}) AS times, \
         countIf(NOT ({last})) AS before, quantileIf(0.5)(duration_ms, NOT ({last})) AS before_median_ms \
         FROM request_log WHERE org_id = ?{of_project} AND started_at >= fromUnixTimestamp64Milli(?) \
         AND started_at <= fromUnixTimestamp64Milli(?) AND status < 400 AND {STARTED} AND {TIMED})"
    );
    let hour_ago = now - time::Duration::HOUR;
    let mut binds: Vec<Bind> = (0..4).map(|_| Bind::Millis(hour_ago)).collect();
    binds.push(Bind::Uuid(org));
    binds.extend(project.map(Bind::Uuid));
    binds.push(Bind::Millis(hour_ago - time::Duration::DAY));
    binds.push(Bind::Millis(now));
    let mut q = ch.client().query(&sql);
    for b in binds {
        q = b.bind(q);
    }
    q.fetch_one::<AnswerTimes>().bounded(ch).await
}

/// What [`client_groups`] groups a client's requests by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientGroupBy {
    Session,
    /// The requests a session sent for no prompt, such as session titles, form one group.
    Prompt,
    /// The requests of a session's main agent form one group.
    Agent,
}

/// The order of the groups of [`client_groups`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientGroupOrder {
    /// Latest request first.
    Recent,
    /// Earliest first request first.
    Started,
    /// Most expensive first.
    Cost,
}

/// The requests of one session, prompt or agent of a client app.
#[derive(Clone, Debug, PartialEq, Row, Deserialize)]
pub struct ClientGroup {
    /// The id the group shares; empty for a session's requests without a prompt, or for its main
    /// agent's.
    pub key: String,
    /// The session the group belongs to: prompts and agents are grouped within their session,
    /// since a teammate agent's id, built from its name, can come back in another one.
    pub session_id: String,
    pub requests: u64,
    pub failed: u64,
    /// Of `requests`, those a source reported, which never passed through Kaeso.
    pub observed: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
    pub reasoning_tokens: u64,
    pub cost: i128,
    /// How many of its requests have a cost Kaeso doesn't know, so `cost` leaves them out.
    pub cost_unknown: u64,
    #[serde(with = "clickhouse::serde::time::datetime64::millis")]
    pub first_at: OffsetDateTime,
    #[serde(with = "clickhouse::serde::time::datetime64::millis")]
    pub last_at: OffsetDateTime,
    /// When its last request to finish ended: the latest start plus duration.
    #[serde(with = "clickhouse::serde::time::datetime64::millis")]
    pub ended_at: OffsetDateTime,
    /// The agent's type, such as `Explore`; empty for other groups and agents without one.
    pub agent_type: String,
    /// The agent that started the agent; empty for other groups and agents not nested.
    pub parent_agent_id: String,
    /// The kinds of request in the group, such as `main` and `compaction`, in alphabetical order.
    pub request_classes: Vec<String>,
    /// Up to five models that answered, in alphabetical order.
    pub models: Vec<String>,
    /// Up to three of the client apps Kaeso knows that sent its requests, such as `opencode`,
    /// named as [`super::clients::client_of`] names them, in alphabetical order.
    pub clients: Vec<String>,
    /// Up to ten user agents of the clients Kaeso doesn't know that sent its requests, in
    /// alphabetical order.
    pub other_user_agents: Vec<String>,
    /// The repositories its requests came from, in alphabetical order; up to three.
    pub repositories: Vec<String>,
    /// The branches they came from, in alphabetical order; up to three.
    pub branches: Vec<String>,
}

/// The requests the filter keeps that a client app put into sessions, grouped by session,
/// prompt or agent.
pub async fn client_groups(
    ch: &ClickHouse,
    org: Uuid,
    project: Uuid,
    f: &Filter,
    by: ClientGroupBy,
    order: ClientGroupOrder,
    limit: u32,
) -> Result<Vec<ClientGroup>, StoreError> {
    // The grouping column and the order come from the enums, never from input; values are bound.
    let key = match by {
        ClientGroupBy::Session => "client_session_id",
        ClientGroupBy::Prompt => "client_prompt_id",
        ClientGroupBy::Agent => "client_agent_id",
    };
    let agent = by == ClientGroupBy::Agent;
    let (agent_type, parent) = if agent {
        (
            "anyIf(client_agent_type, client_agent_type != '')",
            "any(client_parent_agent_id)",
        )
    } else {
        ("''", "''")
    };
    let mut sql = format!(
        "SELECT {key} AS key, client_session_id AS session_id, \
         countIf({STARTED}) AS requests, countIf(status >= 400 AND {STARTED}) AS failed, \
         countIf(source = 'observed' AND {STARTED}) AS observed, \
         sum(input_tokens) AS input_tokens, sum(output_tokens) AS output_tokens, \
         sum(cache_read_tokens) AS cache_read_tokens, sum(cache_write_tokens) AS cache_write_tokens, \
         sum(reasoning_tokens) AS reasoning_tokens, sum(cost) AS cost, \
         countIf(NOT cost_known) AS cost_unknown, min(started_at) AS first_at, \
         max(started_at) AS last_at, max(started_at + toIntervalMillisecond(duration_ms)) AS ended_at, \
         {agent_type} AS agent_type, {parent} AS parent_agent_id, \
         arraySort(groupUniqArrayIf(client_request_class, client_request_class != '')) AS request_classes, \
         arraySort(groupUniqArrayIf(5)(resolved_model, resolved_model != '')) AS models, \
         arraySort(groupUniqArrayIf(3)({client}, {client} NOT IN ('', 'other'))) AS clients, \
         arraySort(groupUniqArrayIf(10)(user_agent, {client} = 'other')) AS other_user_agents, \
         arraySort(groupUniqArrayIf(3)(repository, repository != '')) AS repositories, \
         arraySort(groupUniqArrayIf(3)(branch, branch != '')) AS branches \
         FROM (SELECT * FROM request_log WHERE org_id = ? AND project_id = ? AND client_session_id != ''",
        client = CLIENT_SQL.as_str()
    );
    let mut binds: Vec<Bind> = vec![Bind::Uuid(org), Bind::Uuid(project)];
    filter_sql(f, org, project, &mut sql, &mut binds);
    // The filter reads columns, such as `cost`, that the outer query's sums are named after.
    sql.push(')');
    let order = match order {
        ClientGroupOrder::Recent => "last_at DESC, key",
        ClientGroupOrder::Started => "first_at, key",
        ClientGroupOrder::Cost => "cost DESC, last_at DESC, key",
    };
    sql.push_str(&format!(
        " GROUP BY session_id, key ORDER BY {order}, session_id LIMIT ?"
    ));
    binds.push(Bind::I64(i64::from(limit)));
    let mut q = ch.client().query(&sql);
    for b in binds {
        q = b.bind(q);
    }
    q.fetch_all::<ClientGroup>().bounded(ch).await
}

/// Whether the project's log holds a request of the client's session, started at `since` or
/// later, that an app sent through the model API: the only requests of a session Kaeso can stop.
/// A source's reports don't count.
pub async fn session_through_api(
    ch: &ClickHouse,
    org: Uuid,
    project: Uuid,
    session: &str,
    since: OffsetDateTime,
) -> Result<bool, StoreError> {
    #[derive(Row, Deserialize)]
    struct Found {
        found: u8,
    }
    Ok(ch
        .client()
        .query(
            "SELECT toUInt8(1) AS found FROM request_log WHERE org_id = ? AND project_id = ? \
             AND started_at >= fromUnixTimestamp64Milli(?) AND client_session_id = ? \
             AND source = 'api' LIMIT 1",
        )
        .bind(org)
        .bind(project)
        .bind(i64::try_from(since.unix_timestamp_nanos() / 1_000_000).unwrap_or(0))
        .bind(session)
        .fetch_optional::<Found>()
        .bounded(ch)
        .await?
        .is_some_and(|f| f.found == 1))
}

// A request id is a UUIDv7 made as the request starts, so a day either side of its time lets the
// primary key find the row; the id's bloom filter alone reads every part of the project.
const AROUND_ID: i64 = 24 * 60 * 60 * 1000;

fn around(id: Uuid) -> Option<(i64, i64)> {
    if id.get_version_num() != 7 {
        return None;
    }
    let (seconds, nanos) = id.get_timestamp()?.to_unix();
    let millis = i64::try_from(seconds)
        .ok()?
        .checked_mul(1000)?
        .saturating_add(i64::from(nanos / 1_000_000));
    Some((
        millis.saturating_sub(AROUND_ID),
        millis.saturating_add(AROUND_ID),
    ))
}

pub async fn get(
    ch: &ClickHouse,
    org: Uuid,
    project: Uuid,
    id: Uuid,
) -> Result<Option<LogRow>, StoreError> {
    const BY_ID: &str =
        "SELECT ?fields FROM request_log WHERE org_id = ? AND project_id = ? AND request_id = ?";
    if let Some((from, to)) = around(id) {
        let near = ch
            .client()
            .query(&format!(
                "{BY_ID} AND started_at >= fromUnixTimestamp64Milli(?) AND started_at < fromUnixTimestamp64Milli(?) LIMIT 1"
            ))
            .bind(org)
            .bind(project)
            .bind(id)
            .bind(from)
            .bind(to)
            .fetch_optional::<LogRow>()
            .bounded(ch)
            .await?;
        if near.is_some() {
            return Ok(near);
        }
    }
    // A row written far from its id's time, or an id of another version, is found without bounds.
    ch.client()
        .query(&format!("{BY_ID} LIMIT 1"))
        .bind(org)
        .bind(project)
        .bind(id)
        .fetch_optional::<LogRow>()
        .bounded(ch)
        .await
}

// A content row is written with its log row's start time, so the primary key finds it within the
// times of the log rows asked about; the ids' bloom filter alone reads every part of the project.
pub async fn contents(
    ch: &ClickHouse,
    org: Uuid,
    project: Uuid,
    logged: &[(Uuid, OffsetDateTime)],
) -> Result<Vec<ContentRow>, StoreError> {
    let (Some(from), Some(to)) = (
        logged.iter().map(|(_, at)| *at).min(),
        logged.iter().map(|(_, at)| *at).max(),
    ) else {
        return Ok(Vec::new());
    };
    let ids: Vec<Uuid> = logged.iter().map(|(id, _)| *id).collect();
    let mut rows = ch
        .client()
        .query(
            "SELECT ?fields FROM request_content WHERE org_id = ? AND project_id = ? AND request_id IN ? \
             AND started_at >= fromUnixTimestamp64Milli(?) AND started_at <= fromUnixTimestamp64Milli(?)",
        )
        .bind(org)
        .bind(project)
        .bind(&ids)
        .bind(millis(from))
        .bind(millis(to))
        .fetch_all::<ContentRow>()
        .bounded(ch)
        .await?;
    let wanted: Vec<parts::Hash> = rows
        .iter()
        .filter(|r| r.request_parts > 0)
        .flat_map(|r| parts::hashes(&r.request_body))
        .collect();
    if wanted.is_empty() {
        return Ok(rows);
    }
    let found = parts::bodies(ch, org, project, &wanted).await?;
    for row in rows.iter_mut().filter(|r| r.request_parts > 0) {
        let missing = parts::hashes(&row.request_body)
            .iter()
            .filter(|h| !found.contains_key(*h))
            .count();
        if missing > 0 {
            tracing::warn!(request_id = %row.request_id, missing, "parts of a logged request body are gone; it reads with their placeholders");
        }
        row.request_body = parts::splice(&row.request_body, &found);
        row.request_parts = 0;
    }
    Ok(rows)
}

#[derive(Clone, Debug, PartialEq, Eq, Row, Deserialize)]
pub struct ProjectStorage {
    #[serde(with = "clickhouse::serde::uuid")]
    pub project_id: Uuid,
    pub entries: u64,
    pub with_content: u64,
    pub logical_bytes: u64,
}

pub async fn storage(ch: &ClickHouse, org: Uuid) -> Result<Vec<ProjectStorage>, StoreError> {
    ch
        .client()
        .query(
            "SELECT project_id, count() AS entries, countIf(has_content) AS with_content, sum(logical_bytes) AS logical_bytes \
             FROM request_log WHERE org_id = ? GROUP BY project_id ORDER BY project_id",
        )
        .bind(org)
        .fetch_all::<ProjectStorage>()
        .bounded(ch)
        .await
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Row, Deserialize)]
pub struct TableSize {
    pub rows: u64,
    pub bytes_on_disk: u64,
    pub compressed: u64,
    pub uncompressed: u64,
}

pub async fn table_size(ch: &ClickHouse, table: &str) -> Result<TableSize, StoreError> {
    Ok(ch
        .client()
        .query(
            "SELECT toUInt64(sum(rows)) AS rows, toUInt64(sum(bytes_on_disk)) AS bytes_on_disk, \
             toUInt64(sum(data_compressed_bytes)) AS compressed, toUInt64(sum(data_uncompressed_bytes)) AS uncompressed \
             FROM system.parts WHERE active AND database = ? AND table = ?",
        )
        .bind(ch.database())
        .bind(table)
        .fetch_optional::<TableSize>()
        .bounded(ch)
        .await?
        .unwrap_or_default())
}

/// All content as received the log holds, over every org: what the content tables' size on
/// disk is compared with.
pub async fn logical_total(ch: &ClickHouse) -> Result<u64, StoreError> {
    #[derive(Row, Deserialize)]
    struct Total {
        bytes: u64,
    }
    Ok(ch
        .client()
        .query("SELECT toUInt64(sum(logical_bytes)) AS bytes FROM request_log")
        .fetch_one::<Total>()
        .bounded(ch)
        .await?
        .bytes)
}

/// Brings the expiry of an organization's entries down to `days` after they started, where it is
/// later, so no entry outlives a retention that was shortened after it was written. ClickHouse
/// recalculates the TTL of the parts the mutation rewrites, so they expire by the new value.
pub async fn shorten_expiry(
    ch: &ClickHouse,
    org: Uuid,
    days: u32,
    content_only: bool,
) -> Result<(), StoreError> {
    let tables: &[&str] = if content_only {
        &["request_content", "tool_call_content"]
    } else {
        &[
            "request_log",
            "request_content",
            "tool_calls",
            "tool_call_content",
            "request_feedback",
        ]
    };
    for table in tables {
        ch.client()
            .query(
                "ALTER TABLE ? UPDATE expires_at = toDateTime(started_at) + toIntervalDay(?) \
                 WHERE org_id = ? AND expires_at > toDateTime(started_at) + toIntervalDay(?)",
            )
            .with_setting("mutations_sync", "0")
            .bind(clickhouse::sql::Identifier(table))
            .bind(days)
            .bind(org)
            .bind(days)
            .execute()
            .bounded(ch)
            .await?;
    }
    Ok(())
}

pub async fn delete_range(
    ch: &ClickHouse,
    org: Uuid,
    project: Option<Uuid>,
    from: OffsetDateTime,
    to: OffsetDateTime,
    content_only: bool,
) -> Result<(), StoreError> {
    let tables: &[&str] = if content_only {
        &["request_content", "tool_call_content"]
    } else {
        &[
            "request_log",
            "request_content",
            "tool_calls",
            "tool_call_content",
            "request_feedback",
        ]
    };
    for table in tables {
        let mut sql = String::from(
            "DELETE FROM ? WHERE org_id = ? AND started_at >= fromUnixTimestamp64Milli(?) AND started_at < fromUnixTimestamp64Milli(?)",
        );
        if project.is_some() {
            sql.push_str(" AND project_id = ?");
        }
        let millis =
            |t: OffsetDateTime| i64::try_from(t.unix_timestamp_nanos() / 1_000_000).unwrap_or(0);
        let mut q = ch
            .client()
            .query(&sql)
            .with_setting("lightweight_deletes_sync", "0")
            .bind(clickhouse::sql::Identifier(table))
            .bind(org)
            .bind(millis(from))
            .bind(millis(to));
        if let Some(p) = project {
            q = q.bind(p);
        }
        q.execute().bounded(ch).await?;
    }
    delete_parts(ch, org, project, from, to).await
}

// A part goes with a range only when every request that may rely on it does: one that started
// between the part's `first_at` and its `last_at` plus the rewrite interval.
async fn delete_parts(
    ch: &ClickHouse,
    org: Uuid,
    project: Option<Uuid>,
    from: OffsetDateTime,
    to: OffsetDateTime,
) -> Result<(), StoreError> {
    let mut sql = String::from(
        "DELETE FROM request_content_part WHERE org_id = ? AND first_at >= fromUnixTimestamp64Milli(?) AND last_at < fromUnixTimestamp64Milli(?)",
    );
    if project.is_some() {
        sql.push_str(" AND project_id = ?");
    }
    let rewrite = time::Duration::try_from(parts::REWRITE_EVERY).unwrap_or(time::Duration::HOUR);
    let mut q = ch
        .client()
        .query(&sql)
        .with_setting("lightweight_deletes_sync", "0")
        .bind(org)
        .bind(millis(from))
        .bind(millis(to - rewrite));
    if let Some(p) = project {
        q = q.bind(p);
    }
    q.execute().bounded(ch).await?;
    Ok(())
}

fn millis(t: OffsetDateTime) -> i64 {
    i64::try_from(t.unix_timestamp_nanos() / 1_000_000).unwrap_or(0)
}

const ORG_TABLES: &[&str] = &[
    "request_log",
    "request_content",
    "request_content_part",
    "tool_calls",
    "tool_call_content",
    "request_feedback",
];

pub async fn delete_org(ch: &ClickHouse, org: Uuid) -> Result<(), StoreError> {
    for table in ORG_TABLES {
        ch.client()
            .query("DELETE FROM ? WHERE org_id = ?")
            .bind(clickhouse::sql::Identifier(table))
            .bind(org)
            .execute()
            .bounded(ch)
            .await?;
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Row, Deserialize)]
pub struct Disk {
    pub bytes: u64,
    pub rows: u64,
}

pub async fn disk(ch: &ClickHouse) -> Result<Disk, StoreError> {
    ch.client()
        .query(
            "SELECT sum(bytes_on_disk) AS bytes, sumIf(rows, table = 'request_log') AS rows \
             FROM system.parts WHERE active AND database = currentDatabase()",
        )
        .fetch_one::<Disk>()
        .bounded(ch)
        .await
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelineGroup {
    Project,
    Model,
    Provider,
    Key,
    Member,
    Route,
    ErrorKind,
    /// The client app the user agent names; empty without one.
    Client,
    /// Empty for requests that named a model.
    Alias,
    Endpoint,
    Status,
    /// `hit`, `miss` or `bypass`; empty where the response cache was off.
    ResponseCache,
    /// The source that reported observed requests, the nil id for the gateway's own.
    Source,
    /// The provider key that paid, the nil id for requests no provider was sent.
    BilledTo,
    /// The client app's session, such as Claude Code's; empty for requests without one.
    ClientSession,
    /// The repository a coding tool worked in; empty for requests without one.
    Repository,
    /// The branch, as `repository:branch`; empty for requests without a branch.
    Branch,
    /// The groups the member who sent it was in: a request counts toward each of them, and
    /// toward the empty key when there were none.
    Group,
}

impl TimelineGroup {
    fn key(self) -> &'static str {
        match self {
            TimelineGroup::Client => CLIENT_SQL.as_str(),
            TimelineGroup::Project => "toString(project_id)",
            TimelineGroup::Model => "concat(provider, '/', resolved_model)",
            TimelineGroup::Provider => "provider",
            TimelineGroup::Key => {
                "if(source_id = toUUID('00000000-0000-0000-0000-000000000000'), toString(key_id), \
                 concat('source:', toString(source_id)))"
            }
            TimelineGroup::Member => "concat(principal_kind, ':', toString(principal_id))",
            TimelineGroup::Route => "concat(ingress_dialect, ':', egress_dialect, ':', provider)",
            TimelineGroup::ErrorKind => "error_kind",
            TimelineGroup::Alias => "alias",
            TimelineGroup::Endpoint => "endpoint",
            TimelineGroup::Status => "toString(status)",
            TimelineGroup::ResponseCache => "response_cache",
            TimelineGroup::Source => "toString(source_id)",
            TimelineGroup::BilledTo => "toString(credential_id)",
            TimelineGroup::ClientSession => "client_session_id",
            TimelineGroup::Repository => "repository",
            TimelineGroup::Branch => "if(branch = '', '', concat(repository, ':', branch))",
            TimelineGroup::Group => "arrayJoin(if(empty(groups), [''], groups))",
        }
    }

    /// What `key` is made of.
    fn columns(self) -> &'static [&'static str] {
        match self {
            TimelineGroup::Client => &["source", "user_agent"],
            TimelineGroup::Project => &["project_id"],
            TimelineGroup::Model => &["provider", "resolved_model"],
            TimelineGroup::Provider => &["provider"],
            TimelineGroup::Key => &["key_id", "source_id"],
            TimelineGroup::Member => &["principal_id", "principal_kind"],
            TimelineGroup::Route => &["egress_dialect", "ingress_dialect", "provider"],
            TimelineGroup::ErrorKind => &["error_kind"],
            TimelineGroup::Alias => &["alias"],
            TimelineGroup::Endpoint => &["endpoint"],
            TimelineGroup::Status => &["status"],
            TimelineGroup::ResponseCache => &["response_cache"],
            TimelineGroup::Source => &["source_id"],
            TimelineGroup::BilledTo => &["credential_id"],
            TimelineGroup::ClientSession => &["client_session_id"],
            TimelineGroup::Repository => &["repository"],
            TimelineGroup::Branch => &["branch", "repository"],
            TimelineGroup::Group => &["groups"],
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Timeline {
    pub project: Option<Uuid>,
    pub filter: UsageFilter,
    pub failed: Option<bool>,
    pub group: Option<TimelineGroup>,
    pub top: Option<u32>,
    /// How many seconds the clocks are ahead of UTC whose hours are counted: in some zones an hour
    /// begins at half past or a quarter to.
    pub ahead: i32,
}

#[derive(Clone, Debug, PartialEq, Row, Deserialize)]
pub struct TimelineRow {
    pub start_unix: i64,
    pub key: String,
    pub requests: u64,
    pub errors: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
    pub reasoning_tokens: u64,
    pub cost: i128,
    pub duration: Vec<f64>,
    pub duration_max: u32,
    /// How many of its requests have a measured duration.
    pub timed: u64,
    pub ttfb: Vec<f64>,
    pub with_ttfb: u64,
}

fn timeline_where(
    org: Uuid,
    from: OffsetDateTime,
    to: OffsetDateTime,
    t: &Timeline,
    sql: &mut String,
    binds: &mut Vec<Bind>,
) {
    sql.push_str(" FROM request_log WHERE org_id = ?");
    binds.push(Bind::Uuid(org));
    if let Some(p) = t.project {
        sql.push_str(" AND project_id = ?");
        binds.push(Bind::Uuid(p));
    }
    sql.push_str(" AND started_at >= fromUnixTimestamp64Milli(?) AND started_at < fromUnixTimestamp64Milli(?)");
    binds.push(Bind::Millis(from));
    binds.push(Bind::Millis(to));
    let f = &t.filter;
    if let Some(p) = &f.provider {
        sql.push_str(" AND provider = ?");
        binds.push(Bind::Str(p.clone()));
    }
    if let Some(m) = &f.model {
        sql.push_str(" AND resolved_model = ?");
        binds.push(Bind::Str(m.id.clone()));
        if let Some(p) = &m.provider {
            sql.push_str(" AND provider = ?");
            binds.push(Bind::Str(p.clone()));
        }
    }
    if let Some(k) = f.key {
        sql.push_str(
            " AND key_id = ? AND source_id = toUUID('00000000-0000-0000-0000-000000000000')",
        );
        binds.push(Bind::Uuid(k));
    }
    if let Some(s) = f.source {
        sql.push_str(" AND source_id = ?");
        binds.push(Bind::Uuid(s));
    }
    if let Some(m) = f.member {
        let (kind, id) = match m {
            Member::User(u) => ("user", u),
            Member::ServiceAccount(s) => ("service_account", s),
        };
        sql.push_str(" AND principal_kind = ? AND principal_id = ?");
        binds.push(Bind::Str(kind.to_owned()));
        binds.push(Bind::Uuid(id));
    }
    if let Some(r) = &f.route {
        sql.push_str(" AND ingress_dialect = ? AND egress_dialect = ? AND provider = ?");
        binds.push(Bind::Str(r.ingress_dialect.clone()));
        binds.push(Bind::Str(r.egress_dialect.clone()));
        binds.push(Bind::Str(r.provider.clone()));
    }
    if let Some(failed) = t.failed {
        sql.push_str(if failed {
            " AND status >= 400"
        } else {
            " AND status < 400"
        });
    }
}

// The row written when a video job or an image generation finishes carries the job's cost and
// tokens, but the job is the request that started it, and the row has no duration of its own.
const STARTED: &str = "endpoint NOT IN ('videos/completed', 'flows/image/completed')";

/// The rows whose duration was measured: a source that sends no timing, such as Antigravity's
/// transcript, leaves an observed request at 0 ms, which isn't how long it took.
pub const TIMED: &str = "(source != 'observed' OR duration_ms > 0)";

pub async fn timeline(
    ch: &ClickHouse,
    org: Uuid,
    from: OffsetDateTime,
    to: OffsetDateTime,
    step_seconds: u32,
    t: &Timeline,
) -> Result<Vec<TimelineRow>, StoreError> {
    // The grouping expression comes from the enum above, never from input; the values are bound.
    let key = t.group.map_or("''", TimelineGroup::key);
    let mut sql = format!(
        "SELECT toInt64(toUnixTimestamp(toStartOfInterval(started_at + toIntervalSecond(?), toIntervalSecond(?)))) - ? AS start_unix, \
         {key} AS key, countIf({STARTED}) AS requests, countIf(status >= 400 AND {STARTED}) AS errors, \
         sum(input_tokens) AS input_tokens, sum(output_tokens) AS output_tokens, \
         sum(cache_read_tokens) AS cache_read_tokens, sum(cache_write_tokens) AS cache_write_tokens, \
         sum(reasoning_tokens) AS reasoning_tokens, sum(cost) AS cost, \
         quantilesIf(0.5, 0.95)(duration_ms, {STARTED} AND {TIMED}) AS duration, \
         maxIf(duration_ms, {STARTED} AND {TIMED}) AS duration_max, countIf({STARTED} AND {TIMED}) AS timed, \
         quantilesIf(0.5, 0.95)(assumeNotNull(ttfb_ms), isNotNull(ttfb_ms) AND {STARTED}) AS ttfb, \
         countIf(isNotNull(ttfb_ms) AND {STARTED}) AS with_ttfb"
    );
    let step = i64::from(step_seconds);
    let into_step = i64::from(t.ahead).rem_euclid(step);
    let mut binds: Vec<Bind> = vec![Bind::I64(into_step), Bind::I64(step), Bind::I64(into_step)];
    timeline_where(org, from, to, t, &mut sql, &mut binds);
    // A request counts toward several groups, so the busiest groups are picked after grouping.
    let busiest_groups = matches!(t.group, Some(TimelineGroup::Group)) && t.top.is_some();
    if let (Some(group), Some(top)) = (t.group, t.top)
        && !busiest_groups
    {
        let key = group.key();
        sql.push_str(&format!(" AND {key} IN (SELECT {key} AS top_key"));
        timeline_where(org, from, to, t, &mut sql, &mut binds);
        sql.push_str(" GROUP BY top_key ORDER BY count() DESC, top_key LIMIT ?)");
        binds.push(Bind::I64(i64::from(top)));
    }
    sql.push_str(" GROUP BY start_unix, key");
    if let (true, Some(top)) = (busiest_groups, t.top) {
        let key = TimelineGroup::Group.key();
        sql.push_str(&format!(" HAVING key IN (SELECT {key} AS top_key"));
        timeline_where(org, from, to, t, &mut sql, &mut binds);
        sql.push_str(" GROUP BY top_key ORDER BY count() DESC, top_key LIMIT ?)");
        binds.push(Bind::I64(i64::from(top)));
    }
    sql.push_str(" ORDER BY start_unix, key");
    let mut q = ch.client().query(&sql);
    for b in binds {
        q = b.bind(q);
    }
    q.fetch_all::<TimelineRow>().bounded(ch).await
}

/// How often a client app called a model.
#[derive(Clone, Debug, PartialEq, Eq, Row, Deserialize)]
pub struct ModelClient {
    pub provider: String,
    pub model: String,
    /// Empty for requests without a user agent.
    pub client: String,
    pub requests: u64,
}

/// The client apps that called a project's `models`, each a provider and its model, in one
/// query however many models there are.
pub async fn clients_of_models(
    ch: &ClickHouse,
    org: Uuid,
    project: Uuid,
    from: OffsetDateTime,
    to: OffsetDateTime,
    models: &[(&str, &str)],
) -> Result<Vec<ModelClient>, StoreError> {
    if models.is_empty() {
        return Ok(Vec::new());
    }
    let mut sql = format!(
        "SELECT provider, resolved_model AS model, {} AS client, countIf({STARTED}) AS requests",
        CLIENT_SQL.as_str()
    );
    let mut binds = Vec::new();
    let t = Timeline {
        project: Some(project),
        ..Timeline::default()
    };
    timeline_where(org, from, to, &t, &mut sql, &mut binds);
    sql.push_str(" AND (provider, resolved_model) IN (");
    for (i, (provider, model)) in models.iter().enumerate() {
        sql.push_str(if i == 0 { "(?, ?)" } else { ", (?, ?)" });
        binds.push(Bind::Str((*provider).to_owned()));
        binds.push(Bind::Str((*model).to_owned()));
    }
    sql.push_str(") GROUP BY provider, model, client");
    let mut q = ch.client().query(&sql);
    for b in binds {
        q = b.bind(q);
    }
    q.fetch_all::<ModelClient>().bounded(ch).await
}
