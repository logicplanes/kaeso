use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use kaeso_store::pg::limits::{MediaSums, UsageRow};
use kaeso_store::pg::usage::ToolUsageRow;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

use super::Taken;
use crate::state::AppState;

// One JSON object per line, one line per write: what a gateway of this version writes and every
// later version reads.
const VERSION: u32 = 1;
const PREFIX: &str = "usage-";
const SUFFIX: &str = ".jsonl";
// A file is written under a name no reader lists and renamed once it is complete; one left behind
// by a gateway that was killed while writing is this old at the least.
const UNFINISHED_KEPT: Duration = Duration::from_secs(600);

time::serde::format_description!(day, Date, "[year]-[month]-[day]");

#[derive(Debug, Deserialize)]
struct Head {
    version: u32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Line {
    version: u32,
    id: Uuid,
    usage: Vec<Row>,
    tools: Vec<Tool>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    #[serde(with = "day")]
    day: Date,
    #[serde(with = "time::serde::rfc3339::option")]
    quarter: Option<OffsetDateTime>,
    org_id: Uuid,
    project_id: Uuid,
    user_id: Option<Uuid>,
    service_account_id: Option<Uuid>,
    api_key_id: Option<Uuid>,
    catalogue_model_id: Option<Uuid>,
    model_id: String,
    provider: String,
    ingress_dialect: String,
    egress_dialect: String,
    credential_id: Option<Uuid>,
    source_id: Option<Uuid>,
    requests: i64,
    errors: i64,
    input_tokens: i64,
    output_tokens: i64,
    cache_read_tokens: i64,
    cache_write_tokens: i64,
    reasoning_tokens: i64,
    cost: Decimal,
    unpriced: i64,
    images: i64,
    characters: i64,
    audio_ms: i64,
    videos: i64,
    video_ms: i64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Tool {
    #[serde(with = "day")]
    day: Date,
    org_id: Uuid,
    project_id: Uuid,
    server_id: Uuid,
    calls: i64,
    errors: i64,
}

impl From<&UsageRow> for Row {
    fn from(r: &UsageRow) -> Row {
        Row {
            day: r.day,
            quarter: r.quarter,
            org_id: r.org_id,
            project_id: r.project_id,
            user_id: r.user_id,
            service_account_id: r.service_account_id,
            api_key_id: r.api_key_id,
            catalogue_model_id: r.catalogue_model_id,
            model_id: r.model_id.clone(),
            provider: r.provider.clone(),
            ingress_dialect: r.ingress_dialect.clone(),
            egress_dialect: r.egress_dialect.clone(),
            credential_id: r.credential_id,
            source_id: r.source_id,
            requests: r.requests,
            errors: r.errors,
            input_tokens: r.input_tokens,
            output_tokens: r.output_tokens,
            cache_read_tokens: r.cache_read_tokens,
            cache_write_tokens: r.cache_write_tokens,
            reasoning_tokens: r.reasoning_tokens,
            cost: r.cost,
            unpriced: r.media.unpriced,
            images: r.media.images,
            characters: r.media.characters,
            audio_ms: r.media.audio_ms,
            videos: r.media.videos,
            video_ms: r.media.video_ms,
        }
    }
}

impl From<Row> for UsageRow {
    fn from(r: Row) -> UsageRow {
        UsageRow {
            day: r.day,
            quarter: r.quarter,
            org_id: r.org_id,
            project_id: r.project_id,
            user_id: r.user_id,
            service_account_id: r.service_account_id,
            api_key_id: r.api_key_id,
            catalogue_model_id: r.catalogue_model_id,
            model_id: r.model_id,
            provider: r.provider,
            ingress_dialect: r.ingress_dialect,
            egress_dialect: r.egress_dialect,
            credential_id: r.credential_id,
            source_id: r.source_id,
            requests: r.requests,
            errors: r.errors,
            input_tokens: r.input_tokens,
            output_tokens: r.output_tokens,
            cache_read_tokens: r.cache_read_tokens,
            cache_write_tokens: r.cache_write_tokens,
            reasoning_tokens: r.reasoning_tokens,
            cost: r.cost,
            media: MediaSums {
                unpriced: r.unpriced,
                images: r.images,
                characters: r.characters,
                audio_ms: r.audio_ms,
                videos: r.videos,
                video_ms: r.video_ms,
            },
        }
    }
}

impl From<&ToolUsageRow> for Tool {
    fn from(t: &ToolUsageRow) -> Tool {
        Tool {
            day: t.day,
            org_id: t.org_id,
            project_id: t.project_id,
            server_id: t.server_id,
            calls: t.calls,
            errors: t.errors,
        }
    }
}

impl From<Tool> for ToolUsageRow {
    fn from(t: Tool) -> ToolUsageRow {
        ToolUsageRow {
            day: t.day,
            org_id: t.org_id,
            project_id: t.project_id,
            server_id: t.server_id,
            calls: t.calls,
            errors: t.errors,
        }
    }
}

fn encode(taken: &Taken) -> serde_json::Result<String> {
    serde_json::to_string(&Line {
        version: VERSION,
        id: taken.id,
        usage: taken.rows.iter().map(Row::from).collect(),
        tools: taken.tools.iter().map(Tool::from).collect(),
    })
}

#[derive(Debug, thiserror::Error)]
enum Unreadable {
    #[error("written by a newer Kaeso (spool version {0})")]
    Newer(u32),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

fn decode(line: &str, from: &Arc<PathBuf>) -> Result<Taken, Unreadable> {
    let head: Head = serde_json::from_str(line)?;
    if head.version != VERSION {
        return Err(Unreadable::Newer(head.version));
    }
    let line: Line = serde_json::from_str(line)?;
    Ok(Taken {
        id: line.id,
        rows: line.usage.into_iter().map(UsageRow::from).collect(),
        tools: line.tools.into_iter().map(ToolUsageRow::from).collect(),
        from: Some(from.clone()),
    })
}

/// Writes `batches` to a new file in `dir`, on disk before it returns, under a name readers list
/// only once the file is complete.
pub async fn write(dir: &Path, batches: &[Taken]) -> std::io::Result<PathBuf> {
    tokio::fs::create_dir_all(dir).await?;
    let mut text = String::new();
    for taken in batches {
        text.push_str(&encode(taken)?);
        text.push('\n');
    }
    let name = format!("{PREFIX}{}{SUFFIX}", Uuid::now_v7());
    let unfinished = dir.join(format!(".{name}.tmp"));
    let path = dir.join(name);
    let mut file = tokio::fs::File::create(&unfinished).await?;
    file.write_all(text.as_bytes()).await?;
    file.sync_all().await?;
    drop(file);
    tokio::fs::rename(&unfinished, &path).await?;
    // The rename is only durable once the folder is synced too.
    tokio::fs::File::open(dir).await?.sync_all().await?;
    Ok(path)
}

pub(super) async fn remove(file: &Path) {
    match tokio::fs::remove_file(file).await {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            tracing::warn!(error = %e, file = %file.display(), "cannot remove a spool file whose usage is written; the next start skips its usage");
        }
    }
}

// The files `batches` were read from, now that a newer file holds what was left of them.
pub(super) async fn remove_read(batches: &[Taken]) {
    let mut files: Vec<&Arc<PathBuf>> = batches.iter().filter_map(|t| t.from.as_ref()).collect();
    files.sort();
    files.dedup();
    for file in files {
        remove(file).await;
    }
}

/// Starts writing what earlier gateways left in the spool, in the background.
pub fn spawn_replay(state: AppState) {
    tokio::spawn(async move {
        replay(&state).await;
    });
}

/// Reads what earlier gateways left in the spool into the usage waiting to be written, and tries
/// to write it; the number of rows read. Each file is removed once all of its usage is written.
pub async fn replay(state: &AppState) -> usize {
    let Some(dir) = state.config.usage.spool() else {
        return 0;
    };
    if let Err(e) = writable(&dir).await {
        tracing::warn!(error = %e, dir = %dir.display(), "the usage spool folder can't be written: usage PostgreSQL can't take while the gateway stops would be lost; set KAESO_USAGE_SPOOL_DIR to a folder on a volume");
    }
    let read = read_all(&dir).await;
    let rows: usize = read.iter().map(Taken::len).sum();
    if rows == 0 {
        return 0;
    }
    tracing::info!(
        rows,
        "usage an earlier gateway left in the spool is being written"
    );
    state.usage.restore(read);
    if let Err(e) = super::flush(state).await {
        tracing::warn!(error = %e, "cannot write the usage from the spool yet; retrying");
    }
    rows
}

async fn writable(dir: &Path) -> std::io::Result<()> {
    tokio::fs::create_dir_all(dir).await?;
    let probe = dir.join(format!(".probe-{}", Uuid::now_v7()));
    tokio::fs::write(&probe, b"").await?;
    tokio::fs::remove_file(&probe).await
}

async fn read_all(dir: &Path) -> Vec<Taken> {
    let mut entries = match tokio::fs::read_dir(dir).await {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(e) => {
            tracing::warn!(error = %e, dir = %dir.display(), "cannot read the usage spool folder");
            return Vec::new();
        }
    };
    let mut files = Vec::new();
    loop {
        match entries.next_entry().await {
            Ok(Some(entry)) => files.push(entry.path()),
            Ok(None) => break,
            Err(e) => {
                tracing::warn!(error = %e, dir = %dir.display(), "cannot read the usage spool folder");
                break;
            }
        }
    }
    files.sort();
    let mut read = Vec::new();
    for path in files {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with(&format!(".{PREFIX}")) {
            remove_unfinished(&path).await;
            continue;
        }
        if !(name.starts_with(PREFIX) && name.ends_with(SUFFIX)) {
            continue;
        }
        let from = Arc::new(path.clone());
        let text = match tokio::fs::read_to_string(&path).await {
            Ok(text) => text,
            Err(e) => {
                tracing::warn!(error = %e, file = %path.display(), "cannot read a usage spool file; it is kept");
                continue;
            }
        };
        match text
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| decode(l, &from))
            .collect::<Result<Vec<Taken>, Unreadable>>()
        {
            Ok(batches) if batches.is_empty() => remove(&path).await,
            Ok(batches) => read.extend(batches),
            Err(e) => {
                tracing::error!(error = %e, file = %path.display(), "a usage spool file can't be read; it is kept and its usage isn't counted");
            }
        }
    }
    read
}

async fn remove_unfinished(path: &Path) {
    let old = tokio::fs::metadata(path)
        .await
        .and_then(|m| m.modified())
        .ok()
        .and_then(|at| SystemTime::now().duration_since(at).ok())
        .is_some_and(|age| age >= UNFINISHED_KEPT);
    if old {
        remove(path).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn batch() -> Taken {
        Taken {
            id: Uuid::now_v7(),
            rows: vec![UsageRow {
                day: time::macros::date!(2026 - 12 - 03),
                quarter: Some(time::macros::datetime!(2026-12-03 09:45 UTC)),
                org_id: Uuid::now_v7(),
                project_id: Uuid::now_v7(),
                user_id: Some(Uuid::now_v7()),
                service_account_id: None,
                api_key_id: Some(Uuid::now_v7()),
                catalogue_model_id: Some(Uuid::now_v7()),
                model_id: "claude-haiku-4-5".into(),
                provider: "anthropic".into(),
                ingress_dialect: "openai_chat".into(),
                egress_dialect: "anthropic_messages".into(),
                credential_id: Some(Uuid::now_v7()),
                source_id: None,
                requests: 3,
                errors: 1,
                input_tokens: 1200,
                output_tokens: 340,
                cache_read_tokens: 64,
                cache_write_tokens: 8,
                reasoning_tokens: 100,
                cost: "0.012345678901234".parse().unwrap(),
                media: MediaSums {
                    unpriced: 1,
                    images: 2,
                    characters: 3,
                    audio_ms: 4,
                    videos: 5,
                    video_ms: 6,
                },
            }],
            tools: vec![ToolUsageRow {
                day: time::macros::date!(2026 - 12 - 02),
                org_id: Uuid::now_v7(),
                project_id: Uuid::now_v7(),
                server_id: Uuid::now_v7(),
                calls: 7,
                errors: 2,
            }],
            from: None,
        }
    }

    #[test]
    fn a_spooled_write_reads_back_as_it_was_with_its_id() {
        let taken = batch();
        let from = Arc::new(PathBuf::from("/spool/usage-1.jsonl"));
        let line = encode(&taken).unwrap();
        let read = decode(&line, &from).unwrap();
        assert_eq!(
            read,
            Taken {
                from: Some(from),
                ..taken
            }
        );
        assert!(line.contains(r#""day":"2026-12-03""#), "{line}");
        assert!(line.contains(r#""cost":"0.012345678901234""#), "{line}");
    }

    #[test]
    fn a_spool_file_of_a_newer_version_or_with_unknown_fields_is_not_read() {
        let from = Arc::new(PathBuf::from("/spool/usage-1.jsonl"));
        let line = encode(&batch()).unwrap();
        let newer = line.replacen(r#""version":1"#, r#""version":2"#, 1);
        assert!(matches!(decode(&newer, &from), Err(Unreadable::Newer(2))));
        let unknown = line.replacen(r#""version":1"#, r#""version":1,"more":true"#, 1);
        assert!(matches!(decode(&unknown, &from), Err(Unreadable::Json(_))));
    }
}
