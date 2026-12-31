use std::sync::OnceLock;
use std::time::Duration;

use kaeso_crypto::signature::PublicKey;
use kaeso_store::StoreError;
use kaeso_store::pg::announcements::{self as store, New, Picture};
use kaeso_update::announcement::{
    self, Announcement, Document, Language, List, MAX_LIST_BYTES, MAX_LISTED, MAX_PICTURE_BYTES,
    Refused, Withdrawal, Words,
};
use reqwest::StatusCode;
use reqwest::header::{ETAG, IF_NONE_MATCH};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::config::Config;
use crate::platform::avatars::sniff;
use crate::services::{kaeso_feedback, updates};
use crate::state::AppState;
use crate::telemetry::Said;

const LIST_PATH: &str = "/v1/announcements.json";
/// For the list and every new picture together. An announcement whose pictures aren't all here by
/// then waits for a later check; the others, and what was taken back, don't wait for it.
const AT_MOST: Duration = Duration::from_secs(60);
const PICTURES_PATH: &str = "/v1/announcements/pictures/";

/// Whose announcements this gateway believes: the keys it was built with, and nobody else's. No
/// setting adds one, so neither a mirror nor a configuration can speak for Kaeso.
#[derive(Debug, Default)]
pub struct Keys(OnceLock<Vec<PublicKey>>);

impl Keys {
    fn get(&self) -> &[PublicKey] {
        self.0.get_or_init(announcement::built_in_keys)
    }

    /// For tests, before anything was read.
    #[doc(hidden)]
    pub fn trust(&self, keys: Vec<PublicKey>) {
        let _ = self.0.set(keys);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoppedBy {
    Config,
    Demo,
    UpdateChecks,
    ReleaseServer,
}

impl StoppedBy {
    pub fn as_str(self) -> &'static str {
        match self {
            StoppedBy::Config => "config",
            StoppedBy::Demo => "demo",
            StoppedBy::UpdateChecks => "update_checks",
            StoppedBy::ReleaseServer => "release_server",
        }
    }
}

/// What stops them whatever the instance admins' switch says.
pub fn stopped_by(config: &Config) -> Option<StoppedBy> {
    if !config.announcements {
        Some(StoppedBy::Config)
    } else if config.auth.demo_user().is_some() {
        Some(StoppedBy::Demo)
    } else if !config.updates.check {
        Some(StoppedBy::UpdateChecks)
    } else if kaeso_feedback::endpoint(config, LIST_PATH).is_none() {
        Some(StoppedBy::ReleaseServer)
    } else {
        None
    }
}

pub async fn shown(state: &AppState) -> Result<bool, StoreError> {
    Ok(stopped_by(&state.config).is_none() && store::settings(&state.pg).await?.enabled)
}

#[derive(Clone, Debug)]
pub struct Unseen {
    pub id: Uuid,
    pub picture: Option<String>,
    pub words: Words,
}

/// What this person hasn't seen, newest first, in one language.
pub async fn unseen(
    state: &AppState,
    user: Uuid,
    language: Language,
) -> Result<Vec<Unseen>, StoreError> {
    if !shown(state).await? {
        return Ok(Vec::new());
    }
    let running = updates::running();
    let rows = store::unseen(&state.pg, user, state.clock.now()).await?;
    Ok(rows
        .into_iter()
        .filter(|r| announcement::is_for(&r.from_version, &running))
        .filter_map(|r| {
            let words = serde_json::from_value::<announcement::AllWords>(r.words)
                .inspect_err(
                    |e| tracing::warn!(id = %r.id, error = %e, "a kept announcement doesn't read"),
                )
                .ok()?;
            Some(Unseen {
                id: r.id,
                picture: r.picture,
                words: words.of(language).clone(),
            })
        })
        .collect())
}

#[derive(Debug, thiserror::Error)]
enum FetchError {
    #[error("there is no HTTP client")]
    Client,
    #[error("the release server cannot be reached: {0}")]
    Unreachable(reqwest::Error),
    #[error("the release server answered {0}")]
    Status(u16),
    #[error("the release server takes too long")]
    TooSlow,
    #[error("the answer is too large")]
    TooLarge,
    #[error("the list doesn't parse: {0}")]
    Parse(serde_json::Error),
    #[error("a picture is not the one that was signed")]
    Picture,
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Whether there is anything this person hasn't seen, without its words.
pub async fn any_unseen(state: &AppState, user: Uuid) -> Result<bool, StoreError> {
    if !shown(state).await? {
        return Ok(false);
    }
    let running = updates::running();
    let versions = store::unseen_versions(&state.pg, user, state.clock.now()).await?;
    Ok(versions
        .iter()
        .any(|from| announcement::is_for(from, &running)))
}

/// Reads the list right after a release check, over the same connection. Whatever goes wrong leaves
/// what is kept as it is: an announcement is never worth a failed check.
pub async fn refresh(state: &AppState) {
    match read_list(state).await {
        Ok(()) => {}
        Err(e @ FetchError::Store(_)) => tracing::warn!(error = %e, "cannot keep announcements"),
        Err(e) => tracing::debug!(error = %e, "the announcements weren't read; they are later"),
    }
}

async fn read_list(state: &AppState) -> Result<(), FetchError> {
    let settings = store::settings(&state.pg).await?;
    let keys = state.announcement_keys.get();
    if !settings.enabled || stopped_by(&state.config).is_some() || keys.is_empty() {
        return Ok(());
    }
    let now = state.clock.now();
    let read_by = read_by(keys);
    let etag = settings
        .etag
        .filter(|_| settings.read_by.as_deref() == Some(read_by.as_str()));
    let deadline = tokio::time::Instant::now() + AT_MOST;
    let list = in_time(deadline, fetch_list(state, etag.as_deref())).await?;
    let Some((etag, list)) = list else {
        return Ok(());
    };
    let known = store::known(&state.pg).await?;
    let mut listed = Vec::new();
    let mut new = Vec::new();
    let mut withdrawn = Vec::new();
    let mut complete = true;
    for signed in list.iter().take(MAX_LISTED) {
        let document = match announcement::open(signed, keys) {
            Ok(document) => document,
            Err(Refused::Later) => continue,
            Err(e) => {
                tracing::warn!(error = %Said(&e.to_string()), "left out an announcement");
                continue;
            }
        };
        let Ok(id) = document.id().parse::<Uuid>() else {
            continue;
        };
        listed.push(id);
        match document {
            Document::Withdrawal(w) => withdrawn.push((id, w)),
            // A mirror may still list one that has ended.
            Document::Announcement(a) if a.until <= now => {}
            Document::Announcement(a) if !known.contains(&id) => {
                match in_time(deadline, pictures(state, &a)).await {
                    Ok(pictures) => new.push(row(id, *a, pictures)?),
                    Err(e) => {
                        tracing::debug!(%id, error = %e, "an announcement waits for its pictures");
                        complete = false;
                    }
                }
            }
            Document::Announcement(_) => {}
        }
    }
    let mut tx = state.pg.begin().await.map_err(StoreError::from)?;
    // Somebody may have turned them off meanwhile.
    if store::is_on(&mut *tx).await? {
        keep(&mut tx, &listed, &new, &withdrawn).await?;
        // Without its tag, the same list is read again until everything in it is here.
        let etag = etag.as_deref().filter(|_| complete);
        store::set_read(&mut *tx, etag, &read_by).await?;
    }
    tx.commit().await.map_err(StoreError::from)?;
    Ok(())
}

async fn in_time<T>(
    deadline: tokio::time::Instant,
    fetch: impl Future<Output = Result<T, FetchError>>,
) -> Result<T, FetchError> {
    tokio::time::timeout_at(deadline, fetch)
        .await
        .unwrap_or(Err(FetchError::TooSlow))
}

async fn keep(
    tx: &mut sqlx::PgConnection,
    listed: &[Uuid],
    new: &[New],
    withdrawn: &[(Uuid, Withdrawal)],
) -> Result<(), StoreError> {
    for n in new {
        store::insert(&mut *tx, n).await?;
    }
    // After what is new, so a list that names one both ways takes it back.
    for (id, w) in withdrawn {
        store::withdraw(&mut *tx, *id, w.until).await?;
    }
    store::set_listed(&mut *tx, listed).await
}

fn row(id: Uuid, a: Announcement, pictures: Vec<Picture>) -> Result<New, StoreError> {
    Ok(New {
        id,
        starts_at: a.from,
        ends_at: a.until,
        from_version: a.from_version.to_string(),
        picture: a.picture,
        words: serde_json::to_value(&a.words).map_err(|e| StoreError::Corrupt(e.to_string()))?,
        pictures,
    })
}

// Another version may know more kinds, and other keys may open what these don't.
fn read_by(keys: &[PublicKey]) -> String {
    let ids: Vec<&str> = keys.iter().map(PublicKey::id).collect();
    format!("{} {}", updates::running(), ids.join(","))
}

type Listed = (Option<String>, Vec<announcement::Signed>);

/// `None` when nothing changed since the tag.
async fn fetch_list(state: &AppState, etag: Option<&str>) -> Result<Option<Listed>, FetchError> {
    let Some(url) = kaeso_feedback::endpoint(&state.config, LIST_PATH) else {
        return Ok(None);
    };
    let mut request = updates::client().ok_or(FetchError::Client)?.get(url);
    if let Some(tag) = etag {
        request = request.header(IF_NONE_MATCH, tag);
    }
    let answer = request.send().await.map_err(FetchError::Unreachable)?;
    match answer.status() {
        StatusCode::NOT_MODIFIED => return Ok(None),
        // A mirror that holds releases alone: it announces nothing.
        StatusCode::NOT_FOUND => return Ok(Some((None, Vec::new()))),
        StatusCode::OK => {}
        other => return Err(FetchError::Status(other.as_u16())),
    }
    let etag = answer
        .headers()
        .get(ETAG)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let body = read_capped(answer, MAX_LIST_BYTES).await?;
    let list: List = serde_json::from_slice(&body).map_err(FetchError::Parse)?;
    Ok(Some((etag, list.announcements)))
}

async fn read_capped(mut answer: reqwest::Response, most: usize) -> Result<Vec<u8>, FetchError> {
    let mut body = Vec::new();
    while let Some(chunk) = answer.chunk().await.map_err(FetchError::Unreachable)? {
        if body.len() + chunk.len() > most {
            return Err(FetchError::TooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

async fn pictures(state: &AppState, a: &Announcement) -> Result<Vec<Picture>, FetchError> {
    let client = updates::client().ok_or(FetchError::Client)?;
    let mut out = Vec::with_capacity(a.pictures.len());
    for p in &a.pictures {
        let path = format!("{PICTURES_PATH}{}", p.sha256);
        let url = kaeso_feedback::endpoint(&state.config, &path).ok_or(FetchError::Client)?;
        let answer = client
            .get(url)
            .send()
            .await
            .map_err(FetchError::Unreachable)?;
        if answer.status() != StatusCode::OK {
            return Err(FetchError::Status(answer.status().as_u16()));
        }
        let data = read_capped(answer, MAX_PICTURE_BYTES as usize).await?;
        // The document is signed and names each picture by its bytes: these are them, or none.
        let is_it = crate::cache::hex(&Sha256::digest(&data)) == p.sha256
            && u32::try_from(data.len()).is_ok_and(|n| n == p.bytes)
            && sniff(&data) == Some(p.content_type.as_str());
        if !is_it {
            return Err(FetchError::Picture);
        }
        out.push(Picture {
            hash: p.sha256.clone(),
            content_type: p.content_type.clone(),
            data,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_release_server_that_never_ends_its_answer_is_left_after_a_minute() {
        let began = tokio::time::Instant::now();
        let fetched = in_time(began + AT_MOST, std::future::pending::<Result<(), _>>()).await;
        assert!(matches!(fetched, Err(FetchError::TooSlow)));
        assert_eq!(began.elapsed(), AT_MOST);
    }
}
