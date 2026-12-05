use std::sync::LazyLock;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use kaeso_crypto::proof::{self, ProofError, Work};
use kaeso_crypto::signing::{Ed25519Signer, PUBLIC_KEY_LEN};
use kaeso_crypto::{CryptoError, ExposeSecret, Sealed};
use kaeso_store::StoreError;
use kaeso_store::pg::kaeso_feedback::{self as store, Row, SealedKey};
use reqwest::StatusCode;
use reqwest::header::{CONTENT_TYPE, RETRY_AFTER};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use tokio::sync::Semaphore;
use utoipa::ToSchema;

use crate::config::Config;
use crate::state::AppState;

pub const SCHEMA: u8 = 1;
pub const MAX_MESSAGE: usize = 2000;
pub const MAX_REPLY_TO: usize = 254;
pub const MAX_PAGE: usize = 160;
pub const MAX_PAGE_SEGMENTS: usize = 12;
pub const KINDS: [&str; 3] = ["problem", "idea", "other"];
pub const SYSTEMS: [&str; 7] = [
    "iPadOS", "iOS", "Android", "ChromeOS", "Windows", "macOS", "Linux",
];
pub const KEYS_PATH: &str = "/v1/feedback/keys";
pub const CHALLENGE_PATH: &str = "/v1/feedback/challenge";
pub const FEEDBACK_PATH: &str = "/v1/feedback";
const SEED_AAD: &[u8] = b"kaeso-feedback-key";
const TAG: &str = "kaeso-feedback";
const PROOF_TIME: Duration = Duration::from_secs(30);
const MAX_ANSWER: usize = 16 << 10;

// One proof at a time per gateway: each takes a core and 8 MiB for about a second, and the
// gateway's per-user and per-install limits already keep the queue short.
static PROOFS: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(1));

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(
    description = "Feedback for Kaeso's maintainers, exactly as the gateway forwards it to the release server: no logs, keys, prompts, names, ids or addresses."
)]
pub struct Feedback {
    #[doc = "The format: `1`."]
    #[schema(example = 1)]
    pub schema: u8,
    #[doc = "`problem`, `idea` or `other`."]
    #[schema(example = "problem")]
    pub kind: String,
    #[doc = "What the person wrote: 1 to 2,000 characters."]
    #[schema(example = "The request log stays empty after I added a key.")]
    pub message: String,
    #[doc = "Where Kaeso's maintainers may answer, only when the person ticked it; `null` otherwise."]
    #[schema(example = "owner@example.com")]
    pub reply_to: Option<String>,
    #[doc = "Technical details, only when the person attached them; `null` otherwise."]
    pub details: Option<Details>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(
    description = "The technical details a person may attach: never more than these five values."
)]
pub struct Details {
    #[doc = "The Kaeso version this gateway runs."]
    #[schema(example = json!(env!("CARGO_PKG_VERSION")))]
    pub version: String,
    #[doc = "How Kaeso runs, as in the usage report: `compose`, `helm`, `kubernetes`, `cloud-run`, `ecs`, `fly`, `render`, `railway`, `azure-container-apps` or `other`."]
    #[schema(example = "compose")]
    pub deploy: String,
    #[doc = "The browser and its major version, such as `Firefox 140`; `null` when the console can't tell."]
    #[schema(example = "Firefox 140")]
    pub browser: Option<String>,
    #[doc = "The operating system: `iPadOS`, `iOS`, `Android`, `ChromeOS`, `Windows`, `macOS` or `Linux`; `null` when the console can't tell."]
    #[schema(example = "macOS")]
    pub system: Option<String>,
    #[doc = "The console page as its route, with `$org`, `$project` and the like where ids stand, and no query."]
    #[schema(example = "/orgs/$org/projects/$project/logs")]
    pub page: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invalid {
    pub param: &'static str,
    pub message: &'static str,
}

const fn invalid(param: &'static str, message: &'static str) -> Invalid {
    Invalid { param, message }
}

fn unsendable(c: char) -> bool {
    (c.is_control() && c != '\n' && c != '\t') || matches!(c, '\u{2028}' | '\u{2029}')
}

fn email(text: &str) -> bool {
    let Some((local, domain)) = text.split_once('@') else {
        return false;
    };
    let plain = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| !c.is_whitespace() && !c.is_control() && !"@<>()[]\",;:\\".contains(c))
    };
    text.chars().count() <= MAX_REPLY_TO
        && plain(local)
        && plain(domain)
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

fn browser(text: &str) -> bool {
    let Some((name, major)) = text.rsplit_once(' ') else {
        return false;
    };
    let mut letters = name.chars();
    letters.next().is_some_and(|c| c.is_ascii_alphabetic())
        && letters.all(|c| c.is_ascii_alphabetic() || c == ' ')
        && name.len() <= 31
        && (1..=4).contains(&major.len())
        && major.bytes().all(|b| b.is_ascii_digit())
}

pub fn page(text: &str) -> bool {
    if text == "/" {
        return true;
    }
    let Some(rest) = text.strip_prefix('/') else {
        return false;
    };
    let segments: Vec<&str> = rest.split('/').collect();
    text.len() <= MAX_PAGE
        && segments.len() <= MAX_PAGE_SEGMENTS
        && segments.iter().all(|s| match s.strip_prefix('$') {
            Some(param) => param.bytes().all(|b| b.is_ascii_alphabetic()),
            None => {
                s.bytes()
                    .next()
                    .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
                    && s.bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            }
        })
}

impl Feedback {
    // `version` and `deploy` are this gateway's, so attached details are always true.
    pub fn check(&self, version: &str, deploy: &str) -> Result<(), Invalid> {
        if self.schema != SCHEMA {
            return Err(invalid("schema", "The feedback's schema must be 1."));
        }
        if !KINDS.contains(&self.kind.as_str()) {
            return Err(invalid(
                "kind",
                "Choose problem, idea or other as the kind.",
            ));
        }
        if self.message.trim().is_empty() {
            return Err(invalid("message", "Write a message."));
        }
        if self.message.chars().count() > MAX_MESSAGE {
            return Err(invalid(
                "message",
                "A message has at most 2,000 characters.",
            ));
        }
        if self.message.chars().any(unsendable) {
            return Err(invalid(
                "message",
                "The message holds a character that can't be sent; remove it.",
            ));
        }
        if let Some(to) = &self.reply_to
            && !email(to)
        {
            return Err(invalid(
                "reply_to",
                "Enter an email address Kaeso can answer at, such as ada@example.com.",
            ));
        }
        let Some(d) = &self.details else {
            return Ok(());
        };
        if d.version != version || d.deploy != deploy {
            return Err(invalid(
                "details",
                "The details no longer match this gateway; open the dialog again.",
            ));
        }
        if d.browser.as_deref().is_some_and(|b| !browser(b)) {
            return Err(invalid(
                "details.browser",
                "The browser must be a name and a major version, such as Firefox 140.",
            ));
        }
        if d.system.as_deref().is_some_and(|s| !SYSTEMS.contains(&s)) {
            return Err(invalid(
                "details.system",
                "The system must be iPadOS, iOS, Android, ChromeOS, Windows, macOS or Linux.",
            ));
        }
        if !page(&d.page) {
            return Err(invalid(
                "details.page",
                "The page must be a console route without ids, such as /orgs/$org/logs.",
            ));
        }
        Ok(())
    }

    pub fn body(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoppedBy {
    Config,
    Admin,
    UpdateChecks,
    ReleaseServer,
    Demo,
}

impl StoppedBy {
    pub fn as_str(self) -> &'static str {
        match self {
            StoppedBy::Config => "config",
            StoppedBy::Admin => "admin",
            StoppedBy::UpdateChecks => "update_checks",
            StoppedBy::ReleaseServer => "release_server",
            StoppedBy::Demo => "demo",
        }
    }
}

// Feedback stands on its own: each one is sent by a person who pressed Send, so the usage report
// being off doesn't stop it. Only its own switches, a gateway that talks to no release server, and
// a demo install do.
pub fn stopped_by(config: &Config, enabled: bool) -> Option<StoppedBy> {
    if !config.feedback {
        Some(StoppedBy::Config)
    } else if config.auth.demo_user().is_some() {
        Some(StoppedBy::Demo)
    } else if !config.updates.check {
        Some(StoppedBy::UpdateChecks)
    } else if endpoint(config, FEEDBACK_PATH).is_none() {
        Some(StoppedBy::ReleaseServer)
    } else if !enabled {
        Some(StoppedBy::Admin)
    } else {
        None
    }
}

pub async fn offered(state: &AppState) -> Result<bool, StoreError> {
    if !state.config.feedback {
        return Ok(false);
    }
    Ok(stopped_by(&state.config, store::enabled(&state.pg).await?).is_none())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Ready,
    Offline,
    Closed(OffsetDateTime),
}

impl Reach {
    pub fn as_str(self) -> &'static str {
        match self {
            Reach::Ready => "ready",
            Reach::Offline => "offline",
            Reach::Closed(_) => "closed",
        }
    }
}

// The last scheduled release check tells whether the release server can be reached at all.
pub fn reach(
    row: &Row,
    updates: &kaeso_store::pg::updates::Settings,
    now: OffsetDateTime,
) -> Reach {
    if let Some(until) = row.closed_until.filter(|u| *u > now) {
        return Reach::Closed(until);
    }
    if updates.last_checked_at.is_some() && updates.last_error.is_some() {
        return Reach::Offline;
    }
    Reach::Ready
}

// The release server is the origin of the release list; GitHub's API, which an install may read
// releases from instead, takes no feedback.
pub fn endpoint(config: &Config, path: &str) -> Option<url::Url> {
    let releases = &config.updates.releases_url;
    if releases.host_str() == Some("api.github.com") {
        return None;
    }
    let mut url = releases.clone();
    url.set_path(path);
    url.set_query(None);
    url.set_fragment(None);
    Some(url)
}

pub fn host(config: &Config) -> String {
    endpoint(config, FEEDBACK_PATH)
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_else(|| "the release server".to_owned())
}

pub fn deploy(state: &AppState) -> &'static str {
    crate::services::usage_report::deploy_kind(
        state.config.updates.installed_with,
        crate::services::updater::of(state).is_some(),
        |name| std::env::var(name).ok(),
    )
}

pub fn keyid(public: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(public)
}

pub fn fingerprint(public: &[u8]) -> String {
    Sha256::digest(public)
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub struct Request<'a> {
    pub path: &'a str,
    pub body: &'a [u8],
    pub proof: Option<(&'a str, u64)>,
    pub created: i64,
    pub nonce: [u8; 16],
}

// RFC 9421 with RFC 9530's Content-Digest, in the one profile the receiver takes: the method,
// the path and the body's digest, plus the challenge and the proof on a feedback.
pub fn signature_headers(
    signer: &Ed25519Signer,
    req: &Request<'_>,
) -> Result<Vec<(&'static str, String)>, CryptoError> {
    let digest = format!("sha-256=:{}:", STANDARD.encode(Sha256::digest(req.body)));
    let mut components = vec!["\"@method\"", "\"@path\"", "\"content-digest\""];
    let mut lines = vec![
        "\"@method\": POST".to_owned(),
        format!("\"@path\": {}", req.path),
        format!("\"content-digest\": {digest}"),
    ];
    let mut headers = vec![("content-digest", digest.clone())];
    if let Some((challenge, nonce)) = req.proof {
        components.extend(["\"kaeso-challenge\"", "\"kaeso-proof\""]);
        lines.push(format!("\"kaeso-challenge\": {challenge}"));
        lines.push(format!("\"kaeso-proof\": {nonce}"));
        headers.push(("kaeso-challenge", challenge.to_owned()));
        headers.push(("kaeso-proof", nonce.to_string()));
    }
    let params = format!(
        "({});created={};nonce=\"{}\";keyid=\"{}\";alg=\"ed25519\";tag=\"{TAG}\"",
        components.join(" "),
        req.created,
        URL_SAFE_NO_PAD.encode(req.nonce),
        keyid(&signer.public_key()),
    );
    lines.push(format!("\"@signature-params\": {params}"));
    let signature = signer.sign(lines.join("\n").as_bytes())?;
    headers.push(("signature-input", format!("kaeso={params}")));
    headers.push((
        "signature",
        format!("kaeso=:{}:", STANDARD.encode(signature)),
    ));
    Ok(headers)
}

#[derive(Debug, thiserror::Error)]
pub enum SendError {
    #[error("feedback is off: {}", .0.as_str())]
    Off(StoppedBy),
    #[error("release server {0} cannot be reached")]
    Unreachable(String),
    #[error("release server {0} isn't taking feedback")]
    Closed(String, Option<u64>),
    #[error("release server {0} takes no more feedback from this install for now")]
    Limited(String, u64),
    #[error("release server {0} refuses this install's feedback")]
    Blocked(String),
    #[error("release server {0} refused the feedback: {1} {2}")]
    Refused(String, u16, String),
    #[error("the proof of work failed: {0}")]
    Proof(#[from] ProofError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Crypto(#[from] CryptoError),
}

#[derive(Debug)]
struct Answer {
    status: StatusCode,
    code: String,
    body: Vec<u8>,
    retry_after: Option<u64>,
}

#[derive(Deserialize)]
struct Refusal {
    code: String,
}

#[derive(Deserialize)]
struct Challenge {
    challenge: String,
    algorithm: String,
    salt: String,
    memory_kib: u32,
    passes: u32,
    bits: u32,
}

#[derive(Deserialize)]
struct Received {
    id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent {
    pub id: String,
    pub host: String,
}

struct Identity {
    signer: Ed25519Signer,
    registered: bool,
}

fn seal_seed(state: &AppState, seed: &[u8]) -> Result<Sealed, CryptoError> {
    kaeso_crypto::seal(&state.keyring, seed, SEED_AAD)
}

fn open_seed(state: &AppState, row: &Row) -> Result<Option<Ed25519Signer>, CryptoError> {
    let (Some(ciphertext), Some(nonce), Some(wrapped_key), Some(key_id)) = (
        row.ciphertext.clone(),
        row.nonce.clone(),
        row.wrapped_key.clone(),
        row.key_id.clone(),
    ) else {
        return Ok(None);
    };
    let sealed = Sealed {
        ciphertext,
        nonce,
        wrapped_key,
        key_id,
    };
    let seed = kaeso_crypto::open(&state.keyring, &sealed, SEED_AAD)?;
    Ok(Some(Ed25519Signer::from_seed_bytes(seed.expose_secret())?))
}

// The key is all the release server knows the install by. It is made at the first feedback, which
// a person sends on purpose, and nothing else on the install refers to it.
async fn identity(state: &AppState) -> Result<Identity, SendError> {
    for _ in 0..2 {
        let row = store::get(&state.pg).await?;
        if let Some(signer) = open_seed(state, &row)? {
            return Ok(Identity {
                signer,
                registered: row.registered_at.is_some(),
            });
        }
        let seed = kaeso_crypto::signing::new_seed();
        let signer = Ed25519Signer::from_seed(&seed)?;
        let public = signer.public_key();
        let sealed = seal_seed(state, seed.expose_secret().as_slice())?;
        let key = SealedKey {
            public_key: &public,
            ciphertext: &sealed.ciphertext,
            nonce: &sealed.nonce,
            wrapped_key: &sealed.wrapped_key,
            key_id: &sealed.key_id,
        };
        if store::set_key(&state.pg, row.public_key.as_deref(), &key).await? {
            return Ok(Identity {
                signer,
                registered: false,
            });
        }
    }
    Err(SendError::Store(StoreError::Corrupt(
        "the feedback key changed twice while it was read".into(),
    )))
}

async fn post(
    state: &AppState,
    signer: &Ed25519Signer,
    path: &str,
    body: &[u8],
    proof: Option<(&str, u64)>,
) -> Result<Answer, SendError> {
    let host = host(&state.config);
    let url = endpoint(&state.config, path).ok_or(SendError::Off(StoppedBy::ReleaseServer))?;
    let client =
        crate::services::updates::client().ok_or_else(|| SendError::Unreachable(host.clone()))?;
    let req = Request {
        path,
        body,
        proof,
        created: state.clock.now().unix_timestamp(),
        nonce: kaeso_crypto::random_bytes::<16>(),
    };
    let mut builder = client.post(url).body(body.to_vec());
    if !body.is_empty() {
        builder = builder.header(CONTENT_TYPE, "application/json");
    }
    for (name, value) in signature_headers(signer, &req)? {
        builder = builder.header(name, value);
    }
    let resp = builder
        .send()
        .await
        .map_err(|_| SendError::Unreachable(host.clone()))?;
    let status = resp.status();
    let retry_after = resp
        .headers()
        .get(RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok());
    let bytes = resp
        .bytes()
        .await
        .map_err(|_| SendError::Unreachable(host.clone()))?;
    let body = bytes
        .get(..MAX_ANSWER.min(bytes.len()))
        .unwrap_or_default()
        .to_vec();
    let code = if status.is_success() {
        String::new()
    } else {
        serde_json::from_slice::<Refusal>(&body)
            .map(|r| r.code)
            .unwrap_or_default()
    };
    Ok(Answer {
        status,
        code,
        body,
        retry_after,
    })
}

// What every endpoint may answer, before its own refusals.
fn refused(state: &AppState, a: &Answer) -> SendError {
    let host = host(&state.config);
    match (a.status.as_u16(), a.code.as_str()) {
        (503, _) | (_, "feedback_closed" | "feedback_full") => {
            SendError::Closed(host, a.retry_after)
        }
        (429, _) => SendError::Limited(host, a.retry_after.unwrap_or(3600)),
        (403, _) => SendError::Blocked(host),
        (status, code) => SendError::Refused(host, status, code.to_owned()),
    }
}

async fn register(state: &AppState, id: &Identity) -> Result<(), SendError> {
    let body = serde_json::to_vec(&serde_json::json!({ "schema": SCHEMA }))
        .map_err(|e| StoreError::Corrupt(e.to_string()))?;
    let answer = post(state, &id.signer, KEYS_PATH, &body, None).await?;
    if !answer.status.is_success() {
        return Err(refused(state, &answer));
    }
    store::set_registered(&state.pg, &id.signer.public_key(), Some(state.clock.now())).await?;
    Ok(())
}

enum Attempt {
    Sent(String),
    Unregistered,
    Again,
}

async fn attempt(state: &AppState, id: &Identity, body: &[u8]) -> Result<Attempt, SendError> {
    let answer = post(state, &id.signer, CHALLENGE_PATH, &[], None).await?;
    if answer.code == "unknown_key" {
        return Ok(Attempt::Unregistered);
    }
    if !answer.status.is_success() {
        return Err(refused(state, &answer));
    }
    let host = host(&state.config);
    let challenge: Challenge = serde_json::from_slice(&answer.body).map_err(|_| {
        SendError::Refused(host.clone(), answer.status.as_u16(), "challenge".into())
    })?;
    let salt = URL_SAFE_NO_PAD
        .decode(&challenge.salt)
        .map_err(|_| SendError::Proof(ProofError::Invalid))?;
    if challenge.algorithm != "argon2id" {
        return Err(SendError::Proof(ProofError::Invalid));
    }
    let work = Work {
        memory_kib: challenge.memory_kib,
        passes: challenge.passes,
        bits: challenge.bits,
    };
    let nonce = {
        let _one = PROOFS
            .acquire()
            .await
            .map_err(|_| SendError::Proof(ProofError::TimedOut))?;
        let token = challenge.challenge.clone();
        let owned = body.to_vec();
        let deadline = Instant::now() + PROOF_TIME;
        tokio::task::spawn_blocking(move || proof::solve(work, &salt, &token, &owned, deadline))
            .await
            .map_err(|_| SendError::Proof(ProofError::TimedOut))??
    };
    let answer = post(
        state,
        &id.signer,
        FEEDBACK_PATH,
        body,
        Some((&challenge.challenge, nonce)),
    )
    .await?;
    match answer.code.as_str() {
        "unknown_key" => return Ok(Attempt::Unregistered),
        "challenge_invalid" | "challenge_expired" | "challenge_used" => return Ok(Attempt::Again),
        _ => {}
    }
    if !answer.status.is_success() {
        return Err(refused(state, &answer));
    }
    let received: Received = serde_json::from_slice(&answer.body)
        .map_err(|_| SendError::Refused(host, answer.status.as_u16(), "answer".into()))?;
    Ok(Attempt::Sent(received.id))
}

// Never on a model request's path: only this endpoint's own request waits for it.
pub async fn send(state: &AppState, feedback: &Feedback) -> Result<Sent, SendError> {
    if let Some(stopped) = stopped_by(&state.config, store::enabled(&state.pg).await?) {
        return Err(SendError::Off(stopped));
    }
    let now = state.clock.now();
    if let Some(until) = store::get(&state.pg)
        .await?
        .closed_until
        .filter(|u| *u > now)
    {
        let wait = (until - now).whole_seconds().max(1);
        return Err(SendError::Closed(
            host(&state.config),
            u64::try_from(wait).ok(),
        ));
    }
    let body = feedback
        .body()
        .map_err(|e| StoreError::Corrupt(e.to_string()))?;
    let mut id = identity(state).await?;
    let outcome = async {
        for _ in 0..3 {
            if !id.registered {
                register(state, &id).await?;
                id.registered = true;
            }
            match attempt(state, &id, &body).await? {
                Attempt::Sent(received) => return Ok(received),
                Attempt::Unregistered => {
                    store::set_registered(&state.pg, &id.signer.public_key(), None).await?;
                    id.registered = false;
                }
                Attempt::Again => {}
            }
        }
        Err(SendError::Refused(
            host(&state.config),
            409,
            "challenge".to_owned(),
        ))
    }
    .await;
    match outcome {
        Ok(received) => {
            store::sent(&state.pg, state.clock.now()).await?;
            Ok(Sent {
                id: received,
                host: host(&state.config),
            })
        }
        Err(SendError::Closed(host, retry)) => {
            let wait = time::Duration::seconds(
                i64::try_from(retry.unwrap_or(3600).min(7 * 86_400)).unwrap_or(3600),
            );
            store::set_closed(&state.pg, Some(state.clock.now().saturating_add(wait))).await?;
            Err(SendError::Closed(host, retry))
        }
        Err(e) => Err(e),
    }
}

pub fn public_key(row: &Row) -> Option<[u8; PUBLIC_KEY_LEN]> {
    row.public_key.as_deref().and_then(|k| k.try_into().ok())
}

#[cfg(test)]
mod tests;
