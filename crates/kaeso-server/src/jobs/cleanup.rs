use time::Duration;

use crate::auth::agents::UNUSED_LIFETIME;
use crate::auth::sessions::IDLE_LIFETIME;
use crate::jobs::{JobError, Ran};
use crate::state::AppState;

const AGENT_ACTIVITY_KEPT: Duration = Duration::days(90);
const UNUSED_CLIENTS_KEPT: Duration = Duration::days(1);
const ENDED_PORTAL_TOKENS_KEPT: Duration = Duration::days(1);

pub async fn run(state: AppState) -> Result<Ran, JobError> {
    let now = state.clock.now();
    let sessions =
        kaeso_store::pg::sessions::delete_stale(&state.pg, now, now - IDLE_LIFETIME).await?;
    let tokens = kaeso_store::pg::tokens::delete_stale(&state.pg, now).await?;
    let invites = kaeso_store::pg::invites::delete_stale(&state.pg, now).await?;
    let agents =
        kaeso_store::pg::agents::revoke_unused(&state.pg, now - UNUSED_LIFETIME, now).await?;
    kaeso_store::pg::shared_links::forget_revoked(&state.pg).await?;
    // Where they are off nobody hears that one was taken back, so none shows again by itself.
    if crate::services::announcements::stopped_by(&state.config).is_some() {
        kaeso_store::pg::announcements::forget_list(&state.pg).await?;
    }
    let announcements = kaeso_store::pg::announcements::delete_ended(&state.pg, now).await?;
    let mut conn = state
        .pg
        .acquire()
        .await
        .map_err(kaeso_store::StoreError::from)?;
    let swept = kaeso_store::pg::agents::sweep(
        &mut conn,
        now,
        now - AGENT_ACTIVITY_KEPT,
        now - UNUSED_CLIENTS_KEPT,
    )
    .await?;
    let portal_tokens =
        kaeso_store::pg::portal_grants::sweep(&mut conn, now - ENDED_PORTAL_TOKENS_KEPT).await?;
    let deliveries =
        kaeso_store::pg::webhooks::prune(&mut *conn, now - crate::services::webhooks::KEEP).await?;
    let quarters = kaeso_store::pg::limits::prune_quarters(
        &mut conn,
        now - kaeso_store::pg::limits::QUARTERS_KEPT,
    )
    .await?;
    let results = kaeso_store::pg::batches::prune_recorded(&mut *conn).await?;
    let writes = kaeso_store::pg::limits::prune_usage_writes(
        &mut *conn,
        now - kaeso_store::pg::limits::WRITES_KEPT,
    )
    .await?;
    drop(conn);
    let limits = crate::services::keys::sweep_limits(&state).await?;
    let responses = kaeso_store::pg::stored_responses::prune(&state.pg, now).await?;
    let any = sessions
        + tokens
        + invites
        + agents
        + swept.requests
        + swept.tokens
        + swept.clients
        + swept.activity
        + portal_tokens
        + deliveries
        + quarters
        + results
        + responses
        + writes
        + limits
        + announcements
        > 0;
    Ok(Ran::of(
        format!(
            "deleted {sessions} sessions, {tokens} tokens, {invites} invites; revoked {agents} agents; \
             deleted {} agent requests, {} agent tokens, {} agent clients, {} agent tool calls, \
             {portal_tokens} portal tokens, {deliveries} webhook deliveries, {quarters} quarter hours of usage and window alerts, \
             {results} notes of recorded batch results, {responses} stored responses, {writes} ids of usage writes, {limits} limits of archived keys, {announcements} announcements",
            swept.requests, swept.tokens, swept.clients, swept.activity
        ),
        any,
    ))
}
