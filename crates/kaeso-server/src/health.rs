use std::time::Duration;

use axum::Json;
use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use kaeso_store::StoreError;
use serde::Serialize;

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
}

#[derive(Serialize)]
struct Health {
    status: &'static str,
}

async fn healthz() -> Json<Health> {
    Json(Health { status: "ok" })
}

/// Why ClickHouse is down, as far as its own answers say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickHouseTrouble {
    DiskFull,
    PasswordRefused,
}

#[derive(Debug, Serialize)]
pub struct Readiness {
    pub status: &'static str,
    pub postgres: &'static str,
    pub valkey: &'static str,
    pub clickhouse: &'static str,
    /// Why ClickHouse is down, when something else answers at its address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clickhouse_reason: Option<String>,
    /// For the System page only, as anyone may read this answer.
    #[serde(skip)]
    pub clickhouse_trouble: Option<ClickHouseTrouble>,
}

pub async fn check(state: &AppState) -> Readiness {
    let timeout = Duration::from_secs(2);
    let clickhouse = async {
        match &state.clickhouse {
            Some(ch) => Some(tokio::time::timeout(timeout, ch.ping()).await),
            None => None,
        }
    };
    let (pg, valkey, clickhouse) = tokio::join!(
        tokio::time::timeout(timeout, kaeso_store::pg::ping(&state.pg)),
        tokio::time::timeout(timeout, state.valkey.ping()),
        clickhouse,
    );
    // Anyone may ask, so what answered stays in the gateway's log, which names the server.
    let clickhouse_reason = match &clickhouse {
        Some(Ok(Err(e @ StoreError::ClickHouseIntercepted(answer)))) => {
            if !state.note_clickhouse_intercepted(true) {
                tracing::warn!(error = %e, "ClickHouse is not reachable");
            }
            let status = answer
                .status()
                .map_or_else(String::new, |s| format!(" {s}"));
            Some(format!(
                "something between Kaeso and ClickHouse answered{status}; the gateway's log says what"
            ))
        }
        _ => {
            state.note_clickhouse_intercepted(false);
            None
        }
    };
    // Its disk is full for writes alone, which this check makes none of.
    let clickhouse_trouble = match &clickhouse {
        Some(Ok(Err(e))) if e.is_clickhouse_password_refused() => {
            Some(ClickHouseTrouble::PasswordRefused)
        }
        Some(_) if state.logs.disk_full() => Some(ClickHouseTrouble::DiskFull),
        _ => None,
    };
    let up = |r: Result<Result<(), StoreError>, _>| matches!(r, Ok(Ok(())));
    let (pg, valkey) = (up(pg), up(valkey));
    let clickhouse =
        clickhouse.map(|r| up(r) && state.clickhouse_migrated() && !state.logs.failing());
    let word = |ok: bool| if ok { "ok" } else { "down" };
    Readiness {
        status: match (pg && valkey, clickhouse) {
            (false, _) => "not_ready",
            (true, Some(false)) => "degraded",
            (true, Some(true) | None) => "ready",
        },
        postgres: word(pg),
        valkey: word(valkey),
        clickhouse: clickhouse.map_or("off", word),
        clickhouse_reason,
        clickhouse_trouble,
    }
}

async fn readyz(State(state): State<AppState>) -> (StatusCode, Json<Readiness>) {
    let r = check(&state).await;
    let status = if r.status == "not_ready" {
        StatusCode::SERVICE_UNAVAILABLE
    } else {
        StatusCode::OK
    };
    (status, Json(r))
}
