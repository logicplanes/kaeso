mod answer;
pub mod clients;
mod encode;
pub mod feedback;
pub mod logs;
pub mod parts;
pub mod prompts;
pub mod tool_calls;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use clickhouse::Compression;
use clickhouse::insert_formatted::CompressedData;
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use url::Url;

pub use answer::{MissingRight, OtherAnswer};
pub(crate) use answer::{says_disk_full, says_password_refused};
use encode::{Described, Table};

use crate::StoreError;
use crate::pg::{locks, with_advisory_lock};

struct Migration {
    version: u32,
    name: &'static str,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "request_log",
        sql: include_str!("../../migrations/clickhouse/0001_request_log.sql"),
    },
    Migration {
        version: 2,
        name: "usage_rollups",
        sql: include_str!("../../migrations/clickhouse/0002_usage_rollups.sql"),
    },
    Migration {
        version: 3,
        name: "gateway_overhead",
        sql: include_str!("../../migrations/clickhouse/0003_gateway_overhead.sql"),
    },
    Migration {
        version: 4,
        name: "cache_by_route",
        sql: include_str!("../../migrations/clickhouse/0004_cache_by_route.sql"),
    },
    Migration {
        version: 5,
        name: "request_upload",
        sql: include_str!("../../migrations/clickhouse/0005_request_upload.sql"),
    },
    Migration {
        version: 6,
        name: "response_cache",
        sql: include_str!("../../migrations/clickhouse/0006_response_cache.sql"),
    },
    Migration {
        version: 7,
        name: "usage_in_postgres",
        sql: include_str!("../../migrations/clickhouse/0007_usage_in_postgres.sql"),
    },
    Migration {
        version: 8,
        name: "alias_routes",
        sql: include_str!("../../migrations/clickhouse/0008_alias_routes.sql"),
    },
    Migration {
        version: 9,
        name: "tool_calls",
        sql: include_str!("../../migrations/clickhouse/0009_tool_calls.sql"),
    },
    Migration {
        version: 10,
        name: "media_units",
        sql: include_str!("../../migrations/clickhouse/0010_media_units.sql"),
    },
    Migration {
        version: 11,
        name: "cost_known",
        sql: include_str!("../../migrations/clickhouse/0011_cost_known.sql"),
    },
    Migration {
        version: 12,
        name: "cost_basis",
        sql: include_str!("../../migrations/clickhouse/0012_cost_basis.sql"),
    },
    Migration {
        version: 13,
        name: "microsecond_timings",
        sql: include_str!("../../migrations/clickhouse/0013_microsecond_timings.sql"),
    },
    // An agent sends its whole conversation again with every turn, so a project's consecutive request
    // bodies are nearly the same. ClickHouse compresses each block on its own, and at its default of
    // at most 1 MiB a block held about one body. Blocks of 16 to 32 MiB hold a run of turns, which
    // stores agent sessions several times smaller, read as fast. Parts written before compress this
    // way when ClickHouse next merges them.
    Migration {
        version: 14,
        name: "content_blocks",
        sql: include_str!("../../migrations/clickhouse/0014_content_blocks.sql"),
    },
    // What an app tags its requests with in `kaeso-tags`, with the metadata and not the content.
    Migration {
        version: 15,
        name: "request_tags",
        sql: include_str!("../../migrations/clickhouse/0015_request_tags.sql"),
    },
    // The guardrails a request passed through, with their verdicts, and the actions alone so
    // the log can filter by them.
    Migration {
        version: 16,
        name: "guardrails",
        sql: include_str!("../../migrations/clickhouse/0016_guardrails.sql"),
    },
    // An agent resends its conversation every turn; its long messages and tools are stored once
    // per project in `request_content_part`, and `request_parts` counts the placeholders a
    // request body holds for them. Bodies written before stay whole (0).
    Migration {
        version: 17,
        name: "content_parts",
        sql: include_str!("../../migrations/clickhouse/0017_content_parts.sql"),
    },
    // Which provider key paid for each request, so a log entry names it; the nil id for requests
    // no provider was sent and for those logged before.
    Migration {
        version: 18,
        name: "billed_to",
        sql: include_str!("../../migrations/clickhouse/0018_billed_to.sql"),
    },
    // The model line a request named, such as `claude-opus-latest`, beside the model it reached.
    Migration {
        version: 19,
        name: "model_lines",
        sql: include_str!("../../migrations/clickhouse/0019_model_lines.sql"),
    },
    // Requests and tool calls a source reported instead of the gateway making them name it; the
    // nil id for everything the gateway made itself.
    Migration {
        version: 20,
        name: "sources",
        sql: include_str!("../../migrations/clickhouse/0020_sources.sql"),
    },
    Migration {
        version: 21,
        name: "source_skip",
        sql: include_str!("../../migrations/clickhouse/0021_source_skip.sql"),
    },
    // The reasoning effort a request asked its model for, such as `high`; empty when it named
    // none or for requests logged before.
    Migration {
        version: 22,
        name: "reasoning_effort",
        sql: include_str!("../../migrations/clickhouse/0022_reasoning_effort.sql"),
    },
    Migration {
        version: 23,
        name: "request_feedback",
        sql: include_str!("../../migrations/clickhouse/0023_request_feedback.sql"),
    },
    // What each `best` step of an alias's route chose and the numbers it chose by, as JSON;
    // empty for a route without such a step and for requests logged before.
    Migration {
        version: 24,
        name: "route_choices",
        sql: include_str!("../../migrations/clickhouse/0024_route_choices.sql"),
    },
    // The prompt from the project's library a request was filled in from, with its version; the
    // nil id, an empty name and version 0 for requests without one and those logged before.
    Migration {
        version: 25,
        name: "prompts",
        sql: include_str!("../../migrations/clickhouse/0025_prompts.sql"),
    },
    // The values a request gave its prompt's variables, as JSON; kept with the content, so a
    // dataset item copied from the request can fill the prompt in again. Empty for requests
    // without a prompt, those logged before and those whose content isn't kept.
    Migration {
        version: 26,
        name: "prompt_variables",
        sql: include_str!("../../migrations/clickhouse/0026_prompt_variables.sql"),
    },
    // The eval run a request was part of; nil for every other request.
    Migration {
        version: 27,
        name: "eval_runs",
        sql: include_str!("../../migrations/clickhouse/0027_eval_runs.sql"),
    },
    // The session, prompt and agent a client such as Claude Code says a request belongs to;
    // empty for other requests and those logged before.
    Migration {
        version: 28,
        name: "client_sessions",
        sql: include_str!("../../migrations/clickhouse/0028_client_sessions.sql"),
    },
    // The labels an alias route's `classify` steps gave a request, what each decided as JSON,
    // and for a decision request such a step sent, the request it labelled; empty, or the nil
    // id, for other requests and those logged before.
    Migration {
        version: 29,
        name: "route_labels",
        sql: include_str!("../../migrations/clickhouse/0029_route_labels.sql"),
    },
    // The repository and branch a coding tool worked in, such as `git.example.com/acme/shop`
    // and `main`; empty for other requests and those logged before.
    Migration {
        version: 30,
        name: "request_repository",
        sql: include_str!("../../migrations/clickhouse/0030_request_repository.sql"),
    },
    // The rules of its project's agent protection a request's session tripped with it, by name
    // for filters and with their counts and actions as JSON; empty for every other request.
    Migration {
        version: 31,
        name: "agent_tripped",
        sql: include_str!("../../migrations/clickhouse/0031_agent_tripped.sql"),
    },
    // The groups the member who sent a request was in, by their public ids; empty for service
    // accounts, people in no group and requests logged before.
    Migration {
        version: 32,
        name: "groups",
        sql: include_str!("../../migrations/clickhouse/0032_groups.sql"),
    },
    // Where a request's prices came from (`kpmr`, `project`, `provider`, `source`), the project
    // price version that set them, and its token prices as JSON; empty, or the nil id, for
    // requests logged before.
    Migration {
        version: 33,
        name: "price_source",
        sql: include_str!("../../migrations/clickhouse/0033_price_source.sql"),
    },
    // The searches Kaeso capped a web search the app left uncapped at because a spend budget
    // applied; 0 for every other request and those logged before.
    Migration {
        version: 34,
        name: "search_cap",
        sql: include_str!("../../migrations/clickhouse/0034_search_cap.sql"),
    },
    // The model a provider's router, such as `openrouter/auto`, chose for the request; empty for
    // every other request and those logged before.
    Migration {
        version: 35,
        name: "chosen_model",
        sql: include_str!("../../migrations/clickhouse/0035_chosen_model.sql"),
    },
];

// ClickHouse's client sets no timeouts of its own. A server that stops answering without closing
// the connection (a hung process, a network that drops packets) would hold a read, and the
// request waiting on it, until the kernel gives the connection up, or for good.
pub const READ_WAIT: std::time::Duration = std::time::Duration::from_secs(120);

// The migrations' first query. A network that drops its packets answers nothing for minutes, and
// the wait for ClickHouse to start only says so after an attempt ends.
const FIRST_ANSWER_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

#[derive(Clone)]
pub struct ClickHouse {
    client: clickhouse::Client,
    address: Url,
    user: String,
    password: Option<SecretString>,
    // Made on first use, as a gateway whose ClickHouse answers never needs it.
    asking: std::sync::Arc<std::sync::OnceLock<Option<reqwest::Client>>>,
    database: String,
    read_wait: std::time::Duration,
    // Set once ClickHouse refused to write around its queue of inserts.
    queues: std::sync::Arc<AtomicBool>,
    // The tables rows were written to, as they were when they were first read.
    tables: Arc<Mutex<HashMap<String, Arc<Table>>>>,
}

// Rows are packed and sent in pieces of about this size.
const PIECE: usize = 254 * 1024;

const QUEUE: &str = "async_insert";
// `READONLY` and `SETTING_CONSTRAINT_VIOLATION`.
const FIXED_SETTING: [&str; 2] = ["Code: 164.", "Code: 452."];

pub(crate) trait Bounded<T> {
    fn bounded<'a>(self, ch: &ClickHouse) -> futures::future::BoxFuture<'a, Result<T, StoreError>>
    where
        Self: 'a,
        T: 'a;
}

impl<T: Send, F> Bounded<T> for F
where
    F: std::future::Future<Output = Result<T, clickhouse::error::Error>> + Send,
{
    fn bounded<'a>(self, ch: &ClickHouse) -> futures::future::BoxFuture<'a, Result<T, StoreError>>
    where
        Self: 'a,
        T: 'a,
    {
        let wait = ch.read_wait;
        Box::pin(async move {
            match tokio::time::timeout(wait, self).await {
                Ok(read) => Ok(read?),
                Err(_) => Err(StoreError::ClickHouse(clickhouse::error::Error::TimedOut)),
            }
        })
    }
}

impl std::fmt::Debug for ClickHouse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClickHouse")
            .field("database", &self.database)
            .finish_non_exhaustive()
    }
}

impl ClickHouse {
    pub fn new(url: &SecretString, database: &str) -> Result<ClickHouse, StoreError> {
        let mut parsed = Url::parse(url.expose_secret())
            .map_err(|_| StoreError::Config("KAESO_CLICKHOUSE_URL is not a valid URL".into()))?;
        let user = percent_decode(parsed.username());
        let password = parsed.password().map(percent_decode);
        let _ = parsed.set_username("");
        let _ = parsed.set_password(None);
        let mut client = clickhouse::Client::default()
            .with_url(parsed.as_str().trim_end_matches('/'))
            .with_database(database)
            .with_setting("wait_end_of_query", "1");
        if !user.is_empty() {
            client = client.with_user(user.as_str());
        }
        if let Some(password) = &password {
            client = client.with_password(password.as_str());
        }
        parsed.set_query(None);
        Ok(ClickHouse {
            client,
            address: parsed,
            user,
            password: password.map(SecretString::from),
            asking: std::sync::Arc::default(),
            database: database.to_owned(),
            read_wait: READ_WAIT,
            queues: std::sync::Arc::default(),
            tables: Arc::default(),
        })
    }

    /// How long a read waits for ClickHouse before it fails as unavailable.
    #[must_use]
    pub fn with_read_wait(mut self, wait: std::time::Duration) -> ClickHouse {
        self.read_wait = wait;
        self
    }

    pub fn client(&self) -> &clickhouse::Client {
        &self.client
    }

    // Since 26.3 ClickHouse queues every insert for its asynchronous buffer by default and answers
    // once the buffer is flushed, up to 200 ms later. A batch the gateway gathered itself gains
    // nothing there, and its rows wait in the gateway's memory meanwhile.
    pub(crate) async fn insert_batch<'a, T>(
        &self,
        table: &str,
        rows: impl IntoIterator<Item = &'a T>,
    ) -> Result<(), StoreError>
    where
        T: clickhouse::Row + Serialize + Sync + 'a,
    {
        let rows: Vec<&T> = rows.into_iter().collect();
        if rows.is_empty() {
            return Ok(());
        }
        let written = self.insert_rows(table, &rows).await;
        if written.as_ref().is_err_and(|e| self.keeps_its_queue(e)) {
            return Ok(self.insert_rows(table, &rows).await?);
        }
        Ok(written?)
    }

    async fn insert_rows<T>(&self, table: &str, rows: &[&T]) -> Result<(), clickhouse::error::Error>
    where
        T: clickhouse::Row + Serialize + Sync,
    {
        let table = self.table::<T>(table).await?;
        let mut insert = self.client.insert_formatted_with(table.insert.as_str());
        if !self.queues.load(Ordering::Relaxed) {
            insert = insert.with_setting(QUEUE, "0");
        }
        let mut piece = Vec::with_capacity(PIECE + 2048);
        piece.extend_from_slice(&table.header);
        for row in rows {
            table.encode(row, &mut piece)?;
            if piece.len() >= PIECE {
                insert
                    .send_compressed(CompressedData::new(&piece, Compression::Lz4)?)
                    .await?;
                piece.clear();
            }
        }
        if !piece.is_empty() {
            insert
                .send_compressed(CompressedData::new(&piece, Compression::Lz4)?)
                .await?;
        }
        insert.end().await
    }

    async fn table<T: clickhouse::Row>(
        &self,
        name: &str,
    ) -> Result<Arc<Table>, clickhouse::error::Error> {
        let known = self.known_tables().get(name).cloned();
        if let Some(table) = known {
            debug_assert!(table.is_for::<T>(), "{name} takes rows of one type");
            return Ok(table);
        }
        let columns = self
            .client
            .query("DESCRIBE TABLE ?")
            .bind(clickhouse::sql::Identifier(name))
            .with_setting("describe_include_subcolumns", "0")
            .fetch_all::<Described>()
            .await?;
        let table = Arc::new(Table::of::<T>(name, &columns)?);
        self.known_tables().insert(name.to_owned(), table.clone());
        Ok(table)
    }

    fn known_tables(&self) -> std::sync::MutexGuard<'_, HashMap<String, Arc<Table>>> {
        self.tables.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads each table's columns again before the next rows are written to it, as a migration may
    /// have changed them.
    pub async fn forget_columns(&self) {
        self.known_tables().clear();
        self.client.clear_cached_metadata().await;
    }

    // Whether ClickHouse refused an insert for the setting alone, as for a user whose admin fixed
    // it. Every later insert then leaves the setting as it is.
    fn keeps_its_queue(&self, e: &clickhouse::error::Error) -> bool {
        let refused = matches!(e, clickhouse::error::Error::BadResponse(said)
            if said.contains(QUEUE) && FIXED_SETTING.iter().any(|code| said.contains(code)));
        if refused {
            self.queues.store(true, Ordering::Relaxed);
        }
        refused
    }

    async fn record_migration(
        &self,
        migration: &Migration,
    ) -> Result<(), clickhouse::error::Error> {
        let mut query = self
            .client
            .query("INSERT INTO kaeso_migrations (version, name) VALUES (?, ?)");
        if !self.queues.load(Ordering::Relaxed) {
            query = query.with_setting(QUEUE, "0");
        }
        query
            .bind(migration.version)
            .bind(migration.name)
            .execute()
            .await
    }

    pub fn database(&self) -> &str {
        &self.database
    }

    pub async fn ping(&self) -> Result<(), StoreError> {
        // Reads the 1, as a sign-in page in ClickHouse's place answers 200 too.
        match self.client.query("SELECT 1").fetch_one::<u8>().await {
            Ok(_) => Ok(()),
            Err(e) => Err(self.explain(e.into()).await),
        }
    }

    /// Migrates the database, and says who refused when something did ([`ClickHouse::explain`]).
    pub async fn migrate(&self, pg: &PgPool) -> Result<(), StoreError> {
        with_advisory_lock(pg, locks::CLICKHOUSE_MIGRATIONS, || async {
            match self.migrate_locked().await {
                Ok(()) => Ok(()),
                Err(e) => Err(self.explain(e).await),
            }
        })
        .await
    }

    // `CREATE DATABASE IF NOT EXISTS` needs the right to create one even when it is there, which a
    // user whose admin made the database may not have.
    async fn database_exists(&self, server: &clickhouse::Client) -> Result<bool, StoreError> {
        let found = server
            .query("SELECT count() FROM system.databases WHERE name = ?")
            .bind(&self.database)
            .fetch_one::<u64>();
        match tokio::time::timeout(FIRST_ANSWER_WAIT, found).await {
            Ok(count) => Ok(count? > 0),
            Err(_) => Err(clickhouse::error::Error::TimedOut.into()),
        }
    }

    async fn migrate_locked(&self) -> Result<(), StoreError> {
        let server = self.client.clone().with_database("default");
        if !self.database_exists(&server).await? {
            server
                .query("CREATE DATABASE IF NOT EXISTS ?")
                .bind(clickhouse::sql::Identifier(&self.database))
                .execute()
                .await?;
        }
        self.client
            .query(
                "CREATE TABLE IF NOT EXISTS kaeso_migrations \
                 (version UInt32, name String, applied_at DateTime('UTC') DEFAULT now()) \
                 ENGINE = MergeTree ORDER BY version",
            )
            .execute()
            .await?;
        #[derive(clickhouse::Row, Deserialize)]
        struct Applied {
            version: u32,
        }
        let applied: Vec<u32> = self
            .client
            .query("SELECT version FROM kaeso_migrations ORDER BY version")
            .fetch_all::<Applied>()
            .await?
            .into_iter()
            .map(|a| a.version)
            .collect();
        if let Some(unknown) = applied
            .iter()
            .find(|v| !MIGRATIONS.iter().any(|m| m.version == **v))
        {
            return Err(StoreError::ClickHouseMigrate(format!(
                "the database was migrated by a newer version of Kaeso (migration {unknown} is unknown to this version); run that version or newer"
            )));
        }
        for migration in MIGRATIONS.iter().filter(|m| !applied.contains(&m.version)) {
            for statement in statements(migration.sql) {
                let Err(e) = self.client.query(&statement).execute().await else {
                    continue;
                };
                return Err(match self.explain(e.into()).await {
                    e if e.is_unavailable() || e.is_clickhouse_disk_full() => e,
                    StoreError::ClickHouse(e) => StoreError::ClickHouseMigrate(format!(
                        "migration {} ({}) failed: {e}",
                        migration.version, migration.name
                    )),
                    e => e,
                });
            }
            // Queued, each of these would wait for the asynchronous buffer, a second or more over
            // a new database's migrations, while request logs wait in memory for the tables.
            let recorded = self.record_migration(migration).await;
            if recorded.as_ref().is_err_and(|e| self.keeps_its_queue(e)) {
                self.record_migration(migration).await?;
            } else {
                recorded?;
            }
            tracing::info!(
                version = migration.version,
                name = migration.name,
                "applied ClickHouse migration"
            );
        }
        Ok(())
    }
}

fn statements(sql: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for line in sql.lines() {
        let trimmed = line.trim_end();
        if let Some(body) = trimmed.strip_suffix(';') {
            current.push_str(body);
            if !current.trim().is_empty() {
                out.push(std::mem::take(&mut current).trim().to_owned());
            }
            current.clear();
        } else {
            current.push_str(trimmed);
            current.push('\n');
        }
    }
    if !current.trim().is_empty() {
        out.push(current.trim().to_owned());
    }
    out
}

fn percent_decode(s: &str) -> String {
    percent_encoding::percent_decode_str(s)
        .decode_utf8_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_files_split_into_statements() {
        let all: Vec<String> = MIGRATIONS.iter().flat_map(|m| statements(m.sql)).collect();
        assert_eq!(all.len(), 69);
        assert!(all.iter().all(|s| s.starts_with("CREATE ")
            || s.starts_with("ALTER TABLE ")
            || s.starts_with("DROP ")));
        assert!(all.iter().all(|s| !s.contains("--")));
        assert!(
            all.iter().all(|s| s.contains(" IF NOT EXISTS ")
                || s.contains(" IF EXISTS ")
                || s.contains(" MODIFY QUERY")
                || s.contains(" MODIFY SETTING ")),
            "every statement can run again after a migration stopped halfway"
        );
    }

    #[test]
    fn versions_are_ordered_and_unique() {
        let versions: Vec<u32> = MIGRATIONS.iter().map(|m| m.version).collect();
        let mut sorted = versions.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(versions, sorted);
    }
}
