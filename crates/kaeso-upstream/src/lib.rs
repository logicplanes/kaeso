#![forbid(unsafe_code)]

mod client;
mod direct;
pub mod guard;
pub mod mcp;
pub mod memory;
pub mod sigv4;
pub mod tls;
pub mod ws;

use std::collections::HashMap;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, PoisonError, RwLock};
use std::task::{Context, Poll};
use std::time::Duration;

use bytes::Bytes;
use futures::Stream;
use http_body_util::{BodyDataStream, BodyExt as _};
use hyper::body::Body as _;
use kaeso_codecs::{EncodedRequest, HeaderList};
use kaeso_core::provider::AuthStyle;
use secrecy::{ExposeSecret, SecretString};
use std::future::Future as _;
use url::Url;

use crate::client::Client;
use crate::direct::{Direct, Names};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timeouts {
    pub request: Duration,
    pub first_byte: Duration,
    pub idle: Duration,
}

impl Timeouts {
    #[must_use]
    pub fn with_model_override(mut self, seconds: Option<u32>) -> Timeouts {
        if let Some(s) = seconds {
            let d = Duration::from_secs(u64::from(s));
            self.request = d;
            self.first_byte = d;
        }
        self
    }

    pub fn with_step_override(mut self, seconds: Option<u32>, streamed: bool) -> Timeouts {
        if let Some(s) = seconds {
            let d = Duration::from_secs(u64::from(s));
            self.first_byte = d;
            if !streamed {
                self.request = d;
            }
        }
        self
    }

    /// The `kaeso-timeout` a request sent: it lowers the wait for the first byte, and for the
    /// whole answer when it isn't streamed, but never raises either. A stream's idle timeout
    /// stays as configured.
    #[must_use]
    pub fn shortened_to(mut self, seconds: Option<u32>, streamed: bool) -> Timeouts {
        if let Some(s) = seconds {
            let d = Duration::from_secs(u64::from(s));
            self.first_byte = self.first_byte.min(d);
            if !streamed {
                self.request = self.request.min(d);
            }
        }
        self
    }
}

#[cfg(test)]
mod timeout_tests {
    use super::*;

    #[test]
    fn a_requested_timeout_only_shortens() {
        let base = Timeouts {
            request: Duration::from_secs(600),
            first_byte: Duration::from_secs(60),
            idle: Duration::from_secs(30),
        };
        let short = base.shortened_to(Some(5), false);
        assert_eq!(
            (short.request, short.first_byte, short.idle),
            (Duration::from_secs(5), Duration::from_secs(5), base.idle)
        );
        let streamed = base.shortened_to(Some(5), true);
        assert_eq!(
            (streamed.request, streamed.first_byte, streamed.idle),
            (base.request, Duration::from_secs(5), base.idle),
            "a stream keeps its request and idle timeouts"
        );
        assert_eq!(base.shortened_to(Some(3600), false), base, "never longer");
        assert_eq!(
            base.with_model_override(Some(10))
                .shortened_to(Some(20), false),
            base.with_model_override(Some(10)),
            "nor longer than the model's"
        );
        assert_eq!(base.shortened_to(None, false), base);
    }
}

#[derive(Debug, thiserror::Error)]
pub enum UpstreamError {
    #[error("cannot reach the provider")]
    Connect(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("the provider did not answer in time ({0})")]
    Timeout(&'static str),
    #[error("the connection to the provider failed")]
    Transfer(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("the provider's response is larger than {0} bytes")]
    TooLarge(usize),
    #[error("cannot set up the HTTP client for providers")]
    Client(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("`{0}` is not an HTTP method")]
    Method(&'static str),
    #[error("the provider's address is one this install does not allow")]
    Refused(#[source] guard::Refused),
    #[error("the path has a segment a URL parser would resolve away")]
    Path,
    #[error("no memory is free to read the provider's answer")]
    Busy,
}

#[derive(Debug)]
pub struct Outgoing {
    pub method: &'static str,
    pub path: String,
    pub headers: HeaderList,
    pub body: Bytes,
}

impl From<EncodedRequest> for Outgoing {
    fn from(e: EncodedRequest) -> Outgoing {
        Outgoing {
            method: e.method,
            path: e.path,
            headers: e.headers,
            body: Bytes::from(e.body),
        }
    }
}

pub struct UpstreamResponse {
    pub status: u16,
    pub headers: HeaderList,
    pub body: ResponseBody,
}

impl std::fmt::Debug for UpstreamResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpstreamResponse")
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

pub enum ResponseBody {
    Full(Bytes),
    Stream(ByteStream),
}

/// Which addresses a call may reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Guard {
    /// A built-in provider's own base URL: wherever it resolves.
    Off,
    /// A custom provider: public addresses, and the private networks the install opened for
    /// custom providers.
    Install,
    /// A link a provider named on another host: public addresses only, whatever the install
    /// opened, since the provider chose the address.
    PublicOnly,
}

#[derive(Debug)]
pub struct Call<'a> {
    pub base_url: &'a Url,
    pub auth: Option<AuthStyle>,
    pub guard: Guard,
    pub credential: &'a SecretString,
    /// Signs the request with AWS Signature Version 4 after its URL and headers are final, in
    /// place of `auth`.
    pub sigv4: Option<sigv4::SigV4>,
    pub request: Outgoing,
    pub stream: bool,
    pub timeouts: Timeouts,
    pub max_body: usize,
}

const STREAMS_PER_CONNECTION: usize = 25;
const CONNECTIONS_PER_PROVIDER: usize = 32;
const MAX_IDLE_ORIGINS: usize = 256;

// What names a conversation at its provider, so no trace of a request shows it.
const PRIVATE_HEADERS: [&str; 2] = ["session-id", "x-codex-turn-state"];

#[derive(Debug)]
pub struct Upstream {
    connect_timeout: Duration,
    origins: RwLock<Origins>,
    building: tokio::sync::Mutex<()>,
    user_agent: String,
    roots: Vec<rustls_pki_types::CertificateDer<'static>>,
    reach: guard::Reach,
    lookup: guard::Lookup,
    answers: Option<memory::AnswerMemory>,
}

#[derive(Debug)]
struct Origin {
    negotiated: Connection,
    multiplexed: Vec<Connection>,
    speaks_h2: Arc<AtomicBool>,
}

impl Origin {
    fn busy(&self) -> bool {
        std::iter::once(&self.negotiated)
            .chain(&self.multiplexed)
            .any(|c| c.in_flight.load(Ordering::Relaxed) > 0)
    }

    fn lease(&self) -> Result<Lease, Missing> {
        if !self.speaks_h2.load(Ordering::Relaxed) {
            return Ok(Lease::take(&self.negotiated, &self.speaks_h2, false));
        }
        let loads = self
            .multiplexed
            .iter()
            .map(|c| c.in_flight.load(Ordering::Relaxed));
        match pick(loads) {
            Pick::Use(i) => self
                .multiplexed
                .get(i)
                .map(|c| Lease::take(c, &self.speaks_h2, true))
                .ok_or(Missing::Multiplexed),
            Pick::Open => Err(Missing::Multiplexed),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Missing {
    Origin,
    Multiplexed,
}

#[derive(Debug, Default)]
struct Origins {
    open: HashMap<String, Origin>,
    guarded: HashMap<String, Origin>,
    public: HashMap<String, Origin>,
}

impl Origins {
    fn of(&mut self, guard: Guard) -> &mut HashMap<String, Origin> {
        match guard {
            Guard::Off => &mut self.open,
            Guard::Install => &mut self.guarded,
            Guard::PublicOnly => &mut self.public,
        }
    }

    fn get(&self, base: &str, guard: Guard) -> Option<&Origin> {
        match guard {
            Guard::Off => self.open.get(base),
            Guard::Install => self.guarded.get(base),
            Guard::PublicOnly => self.public.get(base),
        }
    }

    fn len(&self) -> usize {
        self.open.len() + self.guarded.len() + self.public.len()
    }

    fn let_go_of_idle(&mut self) {
        self.open.retain(|_, o| o.busy());
        self.guarded.retain(|_, o| o.busy());
        self.public.retain(|_, o| o.busy());
    }
}

#[derive(Debug)]
struct Connection {
    client: Client,
    in_flight: Arc<AtomicUsize>,
}

impl Connection {
    fn new(client: Client) -> Connection {
        Connection {
            client,
            in_flight: Arc::new(AtomicUsize::new(0)),
        }
    }
}

#[derive(Debug)]
struct Lease {
    client: Client,
    in_flight: Arc<AtomicUsize>,
    speaks_h2: Arc<AtomicBool>,
    multiplexed: bool,
}

impl Lease {
    fn take(c: &Connection, speaks_h2: &Arc<AtomicBool>, multiplexed: bool) -> Lease {
        c.in_flight.fetch_add(1, Ordering::Relaxed);
        Lease {
            client: c.client.clone(),
            in_flight: c.in_flight.clone(),
            speaks_h2: speaks_h2.clone(),
            multiplexed,
        }
    }

    fn answered(&self, version: hyper::Version) {
        if !self.multiplexed {
            self.speaks_h2
                .store(version == hyper::Version::HTTP_2, Ordering::Relaxed);
        }
    }

    fn failed(&self, e: &UpstreamError) {
        if self.multiplexed && matches!(e, UpstreamError::Connect(_) | UpstreamError::Transfer(_)) {
            self.speaks_h2.store(false, Ordering::Relaxed);
        }
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.in_flight.fetch_sub(1, Ordering::Relaxed);
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Pick {
    Use(usize),
    Open,
}

fn pick(in_flight: impl ExactSizeIterator<Item = usize>) -> Pick {
    let open = in_flight.len();
    match in_flight.enumerate().min_by_key(|&(_, n)| n) {
        Some((i, n)) if n < STREAMS_PER_CONNECTION || open >= CONNECTIONS_PER_PROVIDER => {
            Pick::Use(i)
        }
        _ => Pick::Open,
    }
}

impl Upstream {
    pub fn new(connect_timeout: Duration, user_agent: impl Into<String>) -> Upstream {
        Upstream {
            connect_timeout,
            origins: RwLock::default(),
            building: tokio::sync::Mutex::new(()),
            user_agent: user_agent.into(),
            roots: Vec::new(),
            reach: guard::Reach::public_only(),
            lookup: guard::Lookup::default(),
            answers: None,
        }
    }

    pub fn answers(&self) -> Option<&memory::AnswerMemory> {
        self.answers.as_ref()
    }

    #[must_use]
    pub fn holding_answers_in(mut self, memory: memory::AnswerMemory) -> Upstream {
        self.answers = Some(memory);
        self
    }

    #[must_use]
    pub fn guarding(mut self, reach: guard::Reach) -> Upstream {
        self.reach = reach;
        self
    }

    #[must_use]
    pub fn resolving_with(mut self, lookup: guard::Lookup) -> Upstream {
        self.lookup = lookup;
        self
    }

    pub fn reach(&self) -> &guard::Reach {
        &self.reach
    }

    pub fn lookup(&self) -> &guard::Lookup {
        &self.lookup
    }

    pub fn reach_for(&self, base: &Url) -> guard::Reach {
        if base.scheme() == "https" {
            self.reach.clone()
        } else {
            self.reach.without_public()
        }
    }

    fn reach_of(&self, base: &Url, guard: Guard) -> Option<guard::Reach> {
        match guard {
            Guard::Off => None,
            Guard::Install => Some(self.reach_for(base)),
            Guard::PublicOnly if base.scheme() == "https" => Some(guard::Reach::public_only()),
            Guard::PublicOnly => Some(guard::Reach::public_only().without_public()),
        }
    }

    #[cfg(test)]
    fn trusting(mut self, root: rustls_pki_types::CertificateDer<'static>) -> Upstream {
        self.roots.push(root);
        self
    }

    fn connection(
        &self,
        base: &Url,
        h2_only: bool,
        reach: Option<guard::Reach>,
    ) -> Result<Connection, UpstreamError> {
        let names = match reach {
            // A proxy would resolve the name itself, past the guard.
            Some(reach) => Names::Guarded(Arc::new(guard::GuardedResolver::new(
                reach,
                self.lookup.clone(),
            ))),
            None if client::proxied(base) => {
                return Ok(Connection::new(Client::Proxied(self.proxied(h2_only)?)));
            }
            None => Names::Anywhere,
        };
        let client = Direct::new(
            names,
            &self.roots,
            h2_only,
            self.connect_timeout,
            &self.user_agent,
        )
        .map_err(UpstreamError::Client)?;
        Ok(Connection::new(Client::Direct(Arc::new(client))))
    }

    fn proxied(&self, h2_only: bool) -> Result<reqwest::Client, UpstreamError> {
        let mut builder = reqwest::Client::builder();
        if !self.roots.is_empty() {
            let roots: Result<Vec<_>, _> = self
                .roots
                .iter()
                .map(|root| reqwest::Certificate::from_der(root))
                .collect();
            builder = builder.tls_certs_only(roots.map_err(|e| UpstreamError::Client(e.into()))?);
        }
        if h2_only {
            builder = builder.http2_prior_knowledge();
        }
        builder
            .connect_timeout(self.connect_timeout)
            .redirect(reqwest::redirect::Policy::none())
            .pool_idle_timeout(Duration::from_secs(90))
            .tcp_keepalive(Duration::from_secs(30))
            .tcp_nodelay(true)
            .user_agent(self.user_agent.clone())
            .build()
            .map_err(|e| UpstreamError::Client(e.without_url().into()))
    }

    fn leased(&self, key: &str, guard: Guard) -> Result<Lease, Missing> {
        let origins = self.origins.read().unwrap_or_else(PoisonError::into_inner);
        origins
            .get(key, guard)
            .map_or(Err(Missing::Origin), Origin::lease)
    }

    // Every provider call leases, so leasing only reads the map. Building a client reads the
    // system's certificates; one call builds at a time while the others wait without a thread.
    async fn lease(&self, base: &Url, guard: Guard) -> Result<Lease, UpstreamError> {
        let key = base.as_str();
        loop {
            if let Ok(lease) = self.leased(key, guard) {
                return Ok(lease);
            }
            let _building = self.building.lock().await;
            let missing = match self.leased(key, guard) {
                Ok(lease) => return Ok(lease),
                Err(missing) => missing,
            };
            let reach = self.reach_of(base, guard);
            let fresh = self.connection(base, missing == Missing::Multiplexed, reach)?;
            let mut origins = self.origins.write().unwrap_or_else(PoisonError::into_inner);
            match (missing, origins.of(guard).get_mut(key)) {
                (Missing::Multiplexed, Some(origin)) => {
                    let lease = Lease::take(&fresh, &origin.speaks_h2, true);
                    origin.multiplexed.push(fresh);
                    return Ok(lease);
                }
                (Missing::Origin, None) => {
                    if origins.len() >= MAX_IDLE_ORIGINS {
                        origins.let_go_of_idle();
                    }
                    let origin = Origin {
                        negotiated: fresh,
                        multiplexed: Vec::new(),
                        speaks_h2: Arc::new(AtomicBool::new(false)),
                    };
                    let lease = Lease::take(&origin.negotiated, &origin.speaks_h2, false);
                    origins.of(guard).insert(key.to_owned(), origin);
                    return Ok(lease);
                }
                _ => {}
            }
        }
    }

    pub async fn send(&self, call: Call<'_>) -> Result<UpstreamResponse, UpstreamError> {
        if !path_stays_put(&call.request.path) {
            return Err(UpstreamError::Path);
        }
        if let Some(reach) = self.reach_of(call.base_url, call.guard) {
            guard::check_literal(call.base_url, &reach).map_err(UpstreamError::Refused)?;
        }
        let lease = self.lease(call.base_url, call.guard).await?;
        let url = join(call.base_url, &call.request.path);
        let method = hyper::Method::from_bytes(call.request.method.as_bytes())
            .map_err(|_| UpstreamError::Method(call.request.method))?;
        let signed = call.sigv4.as_ref().map(|s| {
            let target = url.as_ref().map_or_else(String::as_str, Url::as_str);
            sign(s, call.request.method, target, &call.request)
        });
        let secrets = signed.into_iter().flatten().chain(call.auth.map(|style| {
            let value = style.header_value(call.credential.expose_secret());
            (style.header_name(), value)
        }));
        let request = url
            .map_err(|_| client::NotHttp.into())
            .and_then(|url| client::request(method, url, call.request, &PRIVATE_HEADERS, secrets));
        let answer = async {
            let answered = match request {
                Ok(request) => lease.client.send(request).await,
                Err(e) => Err(e),
            };
            answered
                .map_err(|e| classify(e, call.base_url.host_str()))
                .inspect_err(|e| lease.failed(e))
        };
        if call.stream {
            let resp = tokio::time::timeout(call.timeouts.first_byte, answer)
                .await
                .map_err(|_| UpstreamError::Timeout("time to first byte"))??;
            lease.answered(resp.version());
            Ok(UpstreamResponse {
                status: resp.status().as_u16(),
                headers: headers_of(resp.headers()),
                body: ResponseBody::Stream(ByteStream::new(resp, call.timeouts.idle, lease)),
            })
        } else {
            let whole = async {
                let resp = answer.await?;
                lease.answered(resp.version());
                let status = resp.status().as_u16();
                let headers = headers_of(resp.headers());
                let body = read_capped(resp, call.max_body, self.answers.as_ref()).await?;
                Ok::<_, UpstreamError>((status, headers, body))
            };
            let (status, headers, body) = tokio::time::timeout(call.timeouts.request, whole)
                .await
                .map_err(|_| UpstreamError::Timeout("request"))??;
            Ok(UpstreamResponse {
                status,
                headers,
                body: ResponseBody::Full(body),
            })
        }
    }
}

async fn read_capped(
    resp: hyper::Response<client::Body>,
    max: usize,
    memory: Option<&memory::AnswerMemory>,
) -> Result<Bytes, UpstreamError> {
    let mut answer = resp.into_body();
    let announced = answer
        .size_hint()
        .exact()
        .map(|len| usize::try_from(len).unwrap_or(usize::MAX));
    if announced.is_some_and(|len| len > max) {
        return Err(UpstreamError::TooLarge(max));
    }
    let mut charge = memory.map(memory::AnswerMemory::charge);
    let mut body = Vec::new();
    if let Some(len) = announced {
        if let Some(c) = &mut charge {
            c.cover(len).await.map_err(|_| UpstreamError::Busy)?;
        }
        body.reserve_exact(len);
    }
    while let Some(frame) = answer.frame().await {
        let Ok(chunk) = frame.map_err(|e| classify(e, None))?.into_data() else {
            continue;
        };
        let needed = body.len() + chunk.len();
        if needed > max {
            return Err(UpstreamError::TooLarge(max));
        }
        // Charged before it grows, so the buffer never holds more than it paid for.
        if needed > body.capacity() {
            let grown = needed.max(body.capacity().saturating_mul(2)).min(max);
            if let Some(c) = &mut charge {
                c.cover(grown).await.map_err(|_| UpstreamError::Busy)?;
            }
            body.reserve_exact(grown - body.len());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(match charge {
        Some(c) => c.hold(body),
        None => Bytes::from(body),
    })
}

// The path goes after the base URL as written, and URL parsing resolves `.` and `..` segments,
// percent-encoded ones too (WHATWG URL), and reads `\` as `/` and `#` as the end of the path. A
// path with any of them could leave the provider's base path, so no call sends one.
fn path_stays_put(path: &str) -> bool {
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    (path.is_empty() || path.starts_with('/'))
        && !path.contains(['\\', '#'])
        && path.split('/').all(|segment| {
            let lower = segment.to_ascii_lowercase().replace("%2e", ".");
            lower != "." && lower != ".."
        })
        && !query.contains('#')
}

// The headers that sign a call, over the URL it goes to, its `content-type` and its body.
fn sign(s: &sigv4::SigV4, method: &str, url: &str, req: &Outgoing) -> Vec<(&'static str, String)> {
    let parsed = Url::parse(url).ok();
    let host = parsed.as_ref().map_or(String::new(), |u| {
        let h = u.host_str().unwrap_or_default();
        match u.port() {
            Some(p) => format!("{h}:{p}"),
            None => h.to_owned(),
        }
    });
    let path = parsed.as_ref().map_or("/", Url::path);
    let query = parsed.as_ref().and_then(Url::query).unwrap_or_default();
    let content_type = req.headers.get("content-type");
    let headers: Vec<(&str, &str)> = content_type
        .map(|v| ("content-type", v))
        .into_iter()
        .collect();
    s.sign(&sigv4::Request {
        method,
        host: &host,
        path,
        query,
        headers: &headers,
        body: &req.body,
    })
    .headers
}

// The URL a call goes to, the base URL with the request's path appended. The path is read on its
// own against the parsed base, which saves parsing the host again on every call; one that could
// name another host (`//…`) or join a base's query goes through the whole parse.
fn join(base: &Url, path: &str) -> Result<Url, String> {
    let on_base = format!("{}{}", base.path().trim_end_matches('/'), path);
    if base.query().is_none()
        && base.fragment().is_none()
        && on_base.starts_with('/')
        && !on_base.starts_with("//")
        && let Ok(url) = Url::options().base_url(Some(base)).parse(&on_base)
    {
        return Ok(url);
    }
    let whole = format!("{}{}", base.as_str().trim_end_matches('/'), path);
    Url::parse(&whole).map_err(|_| whole)
}

fn causes<'a>(
    e: &'a (dyn std::error::Error + 'static),
) -> impl Iterator<Item = &'a (dyn std::error::Error + 'static)> {
    std::iter::successors(Some(e), |&e| e.source())
}

fn timed_out(e: &(dyn std::error::Error + 'static)) -> bool {
    if let Some(e) = e.downcast_ref::<reqwest::Error>() {
        e.is_timeout()
    } else if let Some(e) = e.downcast_ref::<hyper::Error>() {
        e.is_timeout()
    } else {
        e.is::<direct::NoConnection>()
            || e.downcast_ref::<std::io::Error>()
                .is_some_and(|e| e.kind() == std::io::ErrorKind::TimedOut)
    }
}

fn not_connected(e: &(dyn std::error::Error + 'static)) -> bool {
    e.downcast_ref::<hyper_util::client::legacy::Error>()
        .is_some_and(hyper_util::client::legacy::Error::is_connect)
}

fn classify(e: client::BoxError, host: Option<&str>) -> UpstreamError {
    if guard::refused_in(&*e) {
        let host = host.unwrap_or_default().to_owned();
        UpstreamError::Refused(guard::Refused { host })
    } else if causes(&*e).any(timed_out) {
        UpstreamError::Timeout("connect")
    } else if causes(&*e).any(not_connected) {
        UpstreamError::Connect(e)
    } else {
        UpstreamError::Transfer(e)
    }
}

fn later(from: tokio::time::Instant, by: Duration) -> tokio::time::Instant {
    from.checked_add(by).unwrap_or_else(|| far_future(from))
}

fn far_future(from: tokio::time::Instant) -> tokio::time::Instant {
    from.checked_add(Duration::from_secs(86_400 * 365 * 30))
        .unwrap_or(from)
}

fn headers_of(headers: &hyper::HeaderMap) -> HeaderList {
    headers
        .iter()
        .filter_map(|(n, v)| {
            v.to_str()
                .ok()
                .map(|v| (n.as_str().to_owned(), v.to_owned()))
        })
        .collect()
}

pub struct ByteStream {
    inner: Pin<Box<dyn Stream<Item = Result<Bytes, client::BoxError>> + Send>>,
    idle: Duration,
    last: tokio::time::Instant,
    sleep: Pin<Box<tokio::time::Sleep>>,
    done: bool,
    lease: Option<Lease>,
    // Chunks a reader looked at and put back, and the error that followed them; they come first.
    put_back: std::collections::VecDeque<Bytes>,
    put_back_error: Option<UpstreamError>,
    change: Option<Change>,
}

/// What a stream's readers get of each chunk, and with `None` of what was held back until its end.
/// What is held back when the stream breaks is dropped: no reader takes a part of a line.
pub type Change = Box<dyn FnMut(Option<Bytes>) -> Bytes + Send>;

impl ByteStream {
    fn new(resp: hyper::Response<client::Body>, idle: Duration, lease: Lease) -> ByteStream {
        let mut s = ByteStream::from_stream(Box::pin(BodyDataStream::new(resp.into_body())), idle);
        s.lease = Some(lease);
        s
    }

    fn from_stream(
        inner: Pin<Box<dyn Stream<Item = Result<Bytes, client::BoxError>> + Send>>,
        idle: Duration,
    ) -> ByteStream {
        let now = tokio::time::Instant::now();
        ByteStream {
            inner,
            idle,
            last: now,
            sleep: Box::pin(tokio::time::sleep_until(later(now, idle))),
            done: false,
            lease: None,
            put_back: std::collections::VecDeque::new(),
            put_back_error: None,
            change: None,
        }
    }

    /// Changes the bytes as they come from the provider, before anyone reads them.
    pub fn changed(mut self, change: Change) -> ByteStream {
        self.change = Some(change);
        self
    }

    /// Puts chunks already read back in front, in their order, and the error that ended the
    /// stream after them, so a reader that looked at the start of the stream can hand it on
    /// whole.
    pub fn put_back(&mut self, read: Vec<Bytes>, then: Option<UpstreamError>) {
        for chunk in read.into_iter().rev() {
            self.put_back.push_front(chunk);
        }
        if then.is_some() {
            self.put_back_error = then;
        }
    }

    /// A stream of chunks already read, such as a reply held back until it was checked.
    pub fn replay(chunks: Vec<Bytes>) -> ByteStream {
        ByteStream::from_stream(
            Box::pin(futures::stream::iter(chunks.into_iter().map(Ok))),
            Duration::MAX,
        )
    }

    fn finish(&mut self) {
        self.done = true;
        self.lease = None;
    }
}

impl Stream for ByteStream {
    type Item = Result<Bytes, UpstreamError>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        if let Some(chunk) = self.put_back.pop_front() {
            return Poll::Ready(Some(Ok(chunk)));
        }
        if let Some(e) = self.put_back_error.take() {
            return Poll::Ready(Some(Err(e)));
        }
        if self.done {
            return Poll::Ready(None);
        }
        loop {
            match self.inner.as_mut().poll_next(cx) {
                Poll::Ready(Some(Ok(bytes))) => {
                    self.last = tokio::time::Instant::now();
                    let Some(change) = &mut self.change else {
                        return Poll::Ready(Some(Ok(bytes)));
                    };
                    let bytes = change(Some(bytes));
                    if !bytes.is_empty() {
                        return Poll::Ready(Some(Ok(bytes)));
                    }
                }
                Poll::Ready(Some(Err(e))) => {
                    self.finish();
                    return Poll::Ready(Some(Err(classify(e, None))));
                }
                Poll::Ready(None) => {
                    self.finish();
                    let held = self.change.as_mut().map(|change| change(None));
                    return Poll::Ready(held.filter(|h| !h.is_empty()).map(Ok));
                }
                Poll::Pending => loop {
                    match self.sleep.as_mut().poll(cx) {
                        Poll::Pending => return Poll::Pending,
                        Poll::Ready(()) => {
                            let due = later(self.last, self.idle);
                            if due > tokio::time::Instant::now() {
                                self.sleep.as_mut().reset(due);
                                continue;
                            }
                            self.finish();
                            return Poll::Ready(Some(Err(UpstreamError::Timeout("idle stream"))));
                        }
                    }
                },
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/load.rs"]
mod load;

#[cfg(test)]
#[path = "tests/post_quantum.rs"]
mod post_quantum;

#[cfg(test)]
#[path = "tests/wire.rs"]
mod wire;

#[cfg(test)]
#[path = "tests/proxies.rs"]
mod proxies;

#[cfg(test)]
mod tests {
    use super::*;

    fn built(
        base: &str,
        headers: HeaderList,
        secret: (&'static str, String),
    ) -> Result<hyper::HeaderMap, client::BoxError> {
        let call = Outgoing {
            method: "POST",
            path: "/v1/messages".into(),
            headers,
            body: Bytes::new(),
        };
        let url = Url::parse(base).unwrap();
        let secrets = [secret].into_iter();
        client::request(hyper::Method::POST, url, call, &PRIVATE_HEADERS, secrets)
            .map(|request| request.into_parts().0.headers)
    }

    #[test]
    fn credentials_are_marked_sensitive() {
        for style in [
            AuthStyle::Bearer,
            AuthStyle::XApiKey,
            AuthStyle::XGoogApiKey,
            AuthStyle::XiApiKey,
            AuthStyle::ApiKey,
            AuthStyle::Key,
            AuthStyle::Token,
        ] {
            let mut headers = HeaderList::new();
            headers.push("accept", "sk-not");
            for name in PRIVATE_HEADERS {
                headers.push(name, "sk-x");
            }
            let secret = (style.header_name(), style.header_value("sk-x"));
            let sent = built("https://sk-user:sk-x@api.example.com", headers, secret).unwrap();
            for (name, value) in &sent {
                assert_eq!(value.is_sensitive(), name != "accept", "{name}");
            }
            assert!(!format!("{sent:?}").contains("sk-x"));
            let basic = sent.get_all("authorization").iter().next().unwrap();
            assert!(basic.to_str().unwrap().starts_with("Basic "));
        }
        let broken = ("x-api-key", "bad\nvalue".to_owned());
        assert!(built("https://api.example.com", HeaderList::new(), broken).is_err());
    }

    fn joined(base: &str, path: &str) -> String {
        let base = Url::parse(base).unwrap_or_else(|_| unreachable!());
        match join(&base, path) {
            Ok(url) => url.into(),
            Err(unparsed) => format!("unparsed {unparsed}"),
        }
    }

    #[test]
    fn paths_join_without_double_slashes() {
        assert_eq!(
            joined("https://api.example.com/", "/v1/messages"),
            "https://api.example.com/v1/messages"
        );
        assert_eq!(
            joined("http://127.0.0.1:9/proxy", "/v1/responses"),
            "http://127.0.0.1:9/proxy/v1/responses"
        );
    }

    #[test]
    fn a_joined_url_is_the_one_the_whole_address_parses_to() {
        let bases = [
            "https://api.example.com",
            "https://api.example.com/",
            "https://api.example.com/v1",
            "https://api.example.com/v1//",
            "http://127.0.0.1:9/proxy",
            "http://[::1]:8080/a/b/",
            "https://user:secret@example.com:8443/x",
            "https://bücher.example/v1",
            "https://example.com/a%20b/",
            "https://example.com/v1?api-version=1",
            "https://example.com/v1#part",
        ];
        let paths = [
            "",
            "/",
            "/v1/messages",
            "/v1beta/models/gemini-2.5-pro:streamGenerateContent?alt=sse",
            "?key=1",
            "/a b/c",
            "/café/ü",
            "/x?y=a b&z='q'&e=%20",
            "/v1/models/a%2Fb",
            "/x\t/y",
            "/tab\tline\n",
            "/end ",
            "//other.example/x",
        ];
        for base in bases {
            for path in paths {
                let whole = format!("{}{}", base.trim_end_matches('/'), path);
                let expected =
                    Url::parse(&whole).map_or_else(|_| format!("unparsed {whole}"), String::from);
                assert_eq!(joined(base, path), expected, "{base} + {path:?}");
            }
        }
    }

    #[test]
    fn a_path_that_reads_as_another_host_stays_on_the_base() {
        let url = joined("https://api.example.com/", "//other.example/v1");
        assert_eq!(url, "https://api.example.com//other.example/v1");
    }

    #[tokio::test(start_paused = true)]
    async fn the_idle_timeout_counts_from_the_last_chunk() {
        use futures::StreamExt;
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Bytes>();
        let inner = futures::stream::unfold(rx, |mut rx| async move {
            rx.recv().await.map(|b| (Ok::<_, client::BoxError>(b), rx))
        });
        let mut s = ByteStream::from_stream(Box::pin(inner), Duration::from_secs(10));
        for _ in 0..5 {
            tokio::time::advance(Duration::from_secs(6)).await;
            assert!(tx.send(Bytes::from_static(b"data: x\n\n")).is_ok());
            assert!(matches!(s.next().await, Some(Ok(_))));
        }
        let quiet = tokio::time::Instant::now();
        assert!(matches!(
            s.next().await,
            Some(Err(UpstreamError::Timeout("idle stream")))
        ));
        assert_eq!(quiet.elapsed(), Duration::from_secs(10));
        assert!(s.next().await.is_none());
        drop(tx);
    }

    // Passes whole lines on.
    fn by_line() -> Change {
        let mut held = Vec::new();
        Box::new(move |bytes| {
            held.extend_from_slice(bytes.as_deref().unwrap_or_default());
            let end = match (held.iter().rposition(|b| *b == b'\n'), &bytes) {
                (Some(last), Some(_)) => last + 1,
                (None, Some(_)) => 0,
                (_, None) => held.len(),
            };
            held.drain(..end).collect::<Vec<u8>>().into()
        })
    }

    #[tokio::test]
    async fn a_changed_streams_readers_get_what_the_change_passes_on() {
        use futures::StreamExt;
        for (came, want) in [
            (vec!["a", "\nb\nc", "d"], vec!["a\nb\n", "cd"]),
            (vec!["a\n", "b\n"], vec!["a\n", "b\n"]),
            (vec![], vec![]),
        ] {
            let chunks = came.into_iter().map(Bytes::from).collect();
            let mut s = ByteStream::replay(chunks).changed(by_line());
            let mut got = Vec::new();
            while let Some(chunk) = s.next().await {
                got.push(chunk.unwrap());
            }
            assert_eq!(got, want);
            assert!(s.next().await.is_none());
        }
    }

    #[tokio::test]
    async fn a_line_that_an_error_breaks_off_is_not_passed_on() {
        use futures::StreamExt;
        let came = vec![Ok(Bytes::from_static(b"a\nb")), Err("broken off".into())];
        let inner = Box::pin(futures::stream::iter(came));
        let mut s = ByteStream::from_stream(inner, Duration::MAX).changed(by_line());
        assert_eq!(s.next().await.unwrap().unwrap(), "a\n");
        assert!(matches!(s.next().await, Some(Err(_))));
        assert!(s.next().await.is_none());
    }

    async fn serve_once(response: Vec<u8>) -> Url {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 4096];
            let _ = socket.read(&mut buf).await;
            let _ = socket.write_all(&response).await;
            let _ = socket.shutdown().await;
        });
        Url::parse(&format!("http://{addr}")).unwrap()
    }

    async fn fetch(base: &Url, max_body: usize) -> Result<UpstreamResponse, UpstreamError> {
        let upstream = Upstream::new(Duration::from_secs(5), "kaeso-test");
        let request = EncodedRequest::post_json("/v1/messages", HeaderList::new(), Vec::new());
        let credential = SecretString::from("sk-test");
        upstream
            .send(Call {
                base_url: base,
                auth: Some(AuthStyle::Bearer),
                guard: Guard::Off,
                credential: &credential,
                sigv4: None,
                request: request.into(),
                stream: false,
                timeouts: Timeouts {
                    request: Duration::from_secs(5),
                    first_byte: Duration::from_secs(5),
                    idle: Duration::from_secs(5),
                },
                max_body,
            })
            .await
    }

    #[tokio::test]
    async fn non_streaming_bodies_stop_at_the_limit() {
        let declared =
            b"HTTP/1.1 200 OK\r\ncontent-length: 11\r\nconnection: close\r\n\r\nhello world"
                .to_vec();
        let base = serve_once(declared.clone()).await;
        assert!(matches!(
            fetch(&base, 10).await,
            Err(UpstreamError::TooLarge(10))
        ));
        let base = serve_once(declared).await;
        let ok = fetch(&base, 11).await.unwrap();
        assert!(matches!(ok.body, ResponseBody::Full(b) if b.as_ref() == b"hello world"));
        let chunked = b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n6\r\nhello \r\n5\r\nworld\r\n0\r\n\r\n".to_vec();
        let base = serve_once(chunked).await;
        assert!(matches!(
            fetch(&base, 8).await,
            Err(UpstreamError::TooLarge(8))
        ));
    }

    #[tokio::test]
    async fn answers_read_whole_hold_their_memory_until_dropped_and_wait_for_room() {
        let memory = memory::AnswerMemory::new(64 * 1024, 4, Duration::ZERO);
        let upstream =
            Upstream::new(Duration::from_secs(5), "kaeso-test").holding_answers_in(memory.clone());
        let call = |base: &Url| {
            let base = base.clone();
            let upstream = &upstream;
            async move {
                let credential = SecretString::from("sk-test");
                upstream
                    .send(Call {
                        base_url: &base,
                        auth: None,
                        guard: Guard::Off,
                        credential: &credential,
                        sigv4: None,
                        request: EncodedRequest::post_json("/v1", HeaderList::new(), Vec::new())
                            .into(),
                        stream: false,
                        timeouts: Timeouts {
                            request: Duration::from_secs(5),
                            first_byte: Duration::from_secs(5),
                            idle: Duration::from_secs(5),
                        },
                        max_body: 1 << 20,
                    })
                    .await
            }
        };
        let answer = |len: usize| {
            let mut r =
                format!("HTTP/1.1 200 OK\r\ncontent-length: {len}\r\nconnection: close\r\n\r\n")
                    .into_bytes();
            r.extend(std::iter::repeat_n(b'a', len));
            r
        };
        let first = call(&serve_once(answer(8 * 1024)).await).await.unwrap();
        assert_eq!(
            memory.free(),
            32 * 1024,
            "8 KiB read whole holds four times that"
        );
        let second = call(&serve_once(answer(10 * 1024)).await).await;
        assert!(matches!(second, Err(UpstreamError::Busy)), "{second:?}");
        drop(first);
        assert_eq!(memory.free(), 64 * 1024);
        let huge = call(&serve_once(answer(100 * 1024)).await).await.unwrap();
        assert!(matches!(&huge.body, ResponseBody::Full(b) if b.len() == 100 * 1024));
        assert_eq!(
            memory.free(),
            0,
            "one answer larger than the budget takes all of it"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn an_idle_timeout_beyond_the_clock_never_fires() {
        use futures::StreamExt;
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Bytes>();
        let inner = futures::stream::unfold(rx, |mut rx| async move {
            rx.recv().await.map(|b| (Ok::<_, client::BoxError>(b), rx))
        });
        let mut s = ByteStream::from_stream(Box::pin(inner), Duration::MAX);
        tokio::time::advance(Duration::from_secs(86_400 * 365)).await;
        assert!(tx.send(Bytes::from_static(b"data: x\n\n")).is_ok());
        assert!(matches!(s.next().await, Some(Ok(_))));
        drop(tx);
        assert!(s.next().await.is_none());
    }

    #[tokio::test]
    async fn transport_errors_keep_their_cause_and_hide_the_url() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = Url::parse(&format!(
            "http://{}/secret-path",
            listener.local_addr().unwrap()
        ))
        .unwrap();
        drop(listener);
        let err = fetch(&base, 10).await.unwrap_err();
        assert!(matches!(err, UpstreamError::Connect(_)), "{err:?}");
        assert_eq!(err.to_string(), "cannot reach the provider");
        let cause = std::error::Error::source(&err).unwrap();
        assert!(!cause.to_string().contains("secret-path"), "{cause}");
        assert!(std::error::Error::source(cause).is_some(), "{cause:?}");
    }

    #[tokio::test]
    async fn a_bad_method_is_refused_before_anything_is_sent() {
        let upstream = Upstream::new(Duration::from_secs(5), "kaeso-test");
        let base = Url::parse("http://127.0.0.1:9").unwrap();
        let credential = SecretString::from("sk-test");
        let timeouts = Timeouts {
            request: Duration::from_secs(5),
            first_byte: Duration::from_secs(5),
            idle: Duration::from_secs(5),
        };
        let err = upstream
            .send(Call {
                base_url: &base,
                auth: Some(AuthStyle::XApiKey),
                guard: Guard::Off,
                credential: &credential,
                sigv4: None,
                request: Outgoing {
                    method: "NOT A METHOD",
                    path: "/v1/messages".into(),
                    headers: HeaderList::new(),
                    body: Bytes::new(),
                },
                stream: false,
                timeouts,
                max_body: 10,
            })
            .await
            .unwrap_err();
        assert!(
            matches!(err, UpstreamError::Method("NOT A METHOD")),
            "{err:?}"
        );
    }

    #[test]
    fn new_streams_go_to_the_least_busy_connection_until_it_is_full() {
        assert_eq!(pick([].into_iter()), Pick::Open);
        assert_eq!(pick([0].into_iter()), Pick::Use(0));
        assert_eq!(pick([STREAMS_PER_CONNECTION - 1].into_iter()), Pick::Use(0));
        assert_eq!(pick([STREAMS_PER_CONNECTION].into_iter()), Pick::Open);
        assert_eq!(
            pick([STREAMS_PER_CONNECTION, 3, 1, 1].into_iter()),
            Pick::Use(2)
        );
        assert_eq!(
            pick([STREAMS_PER_CONNECTION, STREAMS_PER_CONNECTION + 1].into_iter()),
            Pick::Open
        );
        let mut full = [STREAMS_PER_CONNECTION * 4; CONNECTIONS_PER_PROVIDER];
        assert_eq!(pick(full.iter().copied()), Pick::Use(0));
        full[5] -= 1;
        assert_eq!(pick(full.iter().copied()), Pick::Use(5));
    }

    fn connection_of(upstream: &Upstream, base: &Url) -> (Arc<AtomicUsize>, Vec<Arc<AtomicUsize>>) {
        let origins = upstream.origins.read().unwrap();
        let origin = &origins.open[base.as_str()];
        (
            origin.negotiated.in_flight.clone(),
            origin
                .multiplexed
                .iter()
                .map(|c| c.in_flight.clone())
                .collect(),
        )
    }

    #[tokio::test]
    async fn idle_origins_are_let_go_once_there_are_many_and_busy_ones_are_kept() {
        let upstream = Upstream::new(Duration::from_secs(5), "kaeso-test");
        let busy = Url::parse("https://busy.example.com").unwrap();
        let held = upstream.lease(&busy, Guard::Install).await.unwrap();
        for i in 1..MAX_IDLE_ORIGINS {
            let idle = Url::parse(&format!("https://probe-{i}.example.com/v1")).unwrap();
            drop(upstream.lease(&idle, Guard::Install).await.unwrap());
        }
        assert_eq!(upstream.origins.read().unwrap().len(), MAX_IDLE_ORIGINS);
        let next = Url::parse("https://next.example.com").unwrap();
        drop(upstream.lease(&next, Guard::Install).await.unwrap());
        let origins = upstream.origins.read().unwrap();
        assert_eq!(origins.len(), 2);
        assert!(origins.guarded.contains_key(busy.as_str()));
        assert!(origins.guarded.contains_key(next.as_str()));
        drop(origins);
        drop(held);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn calls_that_reach_a_new_origin_together_share_one_client() {
        let upstream = Arc::new(Upstream::new(Duration::from_secs(5), "kaeso-test"));
        let base = Url::parse("https://together.example.com").unwrap();
        let calls: Vec<_> = (0..32)
            .map(|_| {
                let (upstream, base) = (upstream.clone(), base.clone());
                tokio::spawn(async move { upstream.lease(&base, Guard::Off).await.unwrap() })
            })
            .collect();
        let mut leases = Vec::new();
        for call in calls {
            leases.push(call.await.unwrap());
        }
        let (negotiated, multiplexed) = connection_of(&upstream, &base);
        assert!(multiplexed.is_empty());
        assert_eq!(negotiated.load(Ordering::Relaxed), 32);
        assert!(
            leases
                .iter()
                .all(|l| Arc::ptr_eq(&l.in_flight, &negotiated))
        );
    }

    #[tokio::test]
    async fn an_origin_keeps_one_client_until_it_answers_over_http2() {
        let upstream = Upstream::new(Duration::from_secs(5), "kaeso-test");
        let a = Url::parse("https://a.example.com").unwrap();
        let b = Url::parse("http://127.0.0.1:9").unwrap();
        let mut leases = Vec::new();
        for _ in 0..STREAMS_PER_CONNECTION * 3 {
            leases.push(upstream.lease(&a, Guard::Off).await.unwrap());
        }
        let plain = upstream.lease(&b, Guard::Off).await.unwrap();
        let (negotiated, multiplexed) = connection_of(&upstream, &a);
        assert!(multiplexed.is_empty());
        assert_eq!(
            negotiated.load(Ordering::Relaxed),
            STREAMS_PER_CONNECTION * 3
        );
        assert!(
            leases
                .iter()
                .all(|l| Arc::ptr_eq(&l.in_flight, &negotiated))
        );
        assert!(!Arc::ptr_eq(&plain.in_flight, &negotiated));
        plain.answered(hyper::Version::HTTP_11);
        drop(leases);
        assert_eq!(negotiated.load(Ordering::Relaxed), 0);
        assert!(connection_of(&upstream, &b).1.is_empty());
    }

    #[tokio::test]
    async fn streams_to_an_http2_origin_spread_over_more_connections_as_they_fill() {
        let upstream = Upstream::new(Duration::from_secs(5), "kaeso-test");
        let base = Url::parse("https://api.example.com").unwrap();
        upstream
            .lease(&base, Guard::Off)
            .await
            .unwrap()
            .answered(hyper::Version::HTTP_2);
        let mut leases = Vec::new();
        for _ in 0..STREAMS_PER_CONNECTION {
            leases.push(upstream.lease(&base, Guard::Off).await.unwrap());
        }
        let (negotiated, multiplexed) = connection_of(&upstream, &base);
        assert_eq!(negotiated.load(Ordering::Relaxed), 0);
        assert_eq!(multiplexed.len(), 1);
        assert_eq!(
            multiplexed[0].load(Ordering::Relaxed),
            STREAMS_PER_CONNECTION
        );
        leases.push(upstream.lease(&base, Guard::Off).await.unwrap());
        leases.push(upstream.lease(&base, Guard::Off).await.unwrap());
        let (_, multiplexed) = connection_of(&upstream, &base);
        assert_eq!(multiplexed.len(), 2);
        assert_eq!(multiplexed[1].load(Ordering::Relaxed), 2);
        leases.truncate(10);
        leases.push(upstream.lease(&base, Guard::Off).await.unwrap());
        assert_eq!(
            multiplexed
                .iter()
                .map(|c| c.load(Ordering::Relaxed))
                .collect::<Vec<_>>(),
            [10, 1]
        );
        leases[0].failed(&UpstreamError::Transfer("broken off".into()));
        let probe = upstream.lease(&base, Guard::Off).await.unwrap();
        assert!(Arc::ptr_eq(&probe.in_flight, &negotiated));
        assert_eq!(connection_of(&upstream, &base).1.len(), 2);
        drop(leases);
        drop(probe);
        assert!(multiplexed.iter().all(|c| c.load(Ordering::Relaxed) == 0));
    }

    #[tokio::test]
    async fn a_streamed_reply_holds_its_connection_until_it_ends() {
        use futures::StreamExt;
        let base = serve_once(
            b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n9\r\ndata: x\n\n\r\n0\r\n\r\n".to_vec(),
        )
        .await;
        let upstream = Upstream::new(Duration::from_secs(5), "kaeso-test");
        let credential = SecretString::from("sk-test");
        let resp = upstream
            .send(Call {
                base_url: &base,
                auth: Some(AuthStyle::Bearer),
                guard: Guard::Off,
                credential: &credential,
                sigv4: None,
                request: EncodedRequest::post_json("/v1/messages", HeaderList::new(), Vec::new())
                    .into(),
                stream: true,
                timeouts: Timeouts {
                    request: Duration::from_secs(5),
                    first_byte: Duration::from_secs(5),
                    idle: Duration::from_secs(5),
                },
                max_body: 10,
            })
            .await
            .unwrap();
        let (in_flight, _) = connection_of(&upstream, &base);
        assert_eq!(in_flight.load(Ordering::Relaxed), 1);
        let ResponseBody::Stream(mut body) = resp.body else {
            unreachable!()
        };
        assert_eq!(body.next().await.unwrap().unwrap().as_ref(), b"data: x\n\n");
        assert!(body.next().await.is_none());
        assert_eq!(in_flight.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn model_overrides_replace_the_long_timeouts() {
        let t = Timeouts {
            request: Duration::from_secs(600),
            first_byte: Duration::from_secs(60),
            idle: Duration::from_secs(300),
        };
        assert_eq!(t.with_model_override(None), t);
        let o = t.with_model_override(Some(30));
        assert_eq!(
            (o.request, o.first_byte, o.idle),
            (
                Duration::from_secs(30),
                Duration::from_secs(30),
                Duration::from_secs(300)
            )
        );
    }

    async fn serve_counting(response: &'static [u8]) -> (Url, Arc<AtomicUsize>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let accepted = Arc::new(AtomicUsize::new(0));
        let count = accepted.clone();
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                count.fetch_add(1, Ordering::SeqCst);
                let mut buf = [0u8; 4096];
                let _ = socket.read(&mut buf).await;
                let _ = socket.write_all(response).await;
                let _ = socket.shutdown().await;
            }
        });
        (Url::parse(&format!("http://{addr}")).unwrap(), accepted)
    }

    const OK_CLOSE: &[u8] = b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\nok";

    async fn guarded(upstream: &Upstream, base: &Url) -> Result<UpstreamResponse, UpstreamError> {
        call(upstream, base, Guard::Install, "/v1/chat/completions").await
    }

    async fn call(
        upstream: &Upstream,
        base: &Url,
        guard: Guard,
        path: &str,
    ) -> Result<UpstreamResponse, UpstreamError> {
        let credential = SecretString::from("sk-test");
        upstream
            .send(Call {
                base_url: base,
                auth: None,
                guard,
                credential: &credential,
                sigv4: None,
                request: EncodedRequest::post_json(path, HeaderList::new(), Vec::new()).into(),
                stream: false,
                timeouts: Timeouts {
                    request: Duration::from_secs(5),
                    first_byte: Duration::from_secs(5),
                    idle: Duration::from_secs(5),
                },
                max_body: 1024,
            })
            .await
    }

    fn loopback() -> guard::Reach {
        guard::Reach::networks(vec![
            "127.0.0.0/8".parse().unwrap(),
            "::1/128".parse().unwrap(),
        ])
    }

    #[tokio::test]
    async fn a_guarded_call_never_reaches_a_loopback_address_the_install_does_not_allow() {
        let (base, accepted) = serve_counting(OK_CLOSE).await;
        let upstream = Upstream::new(Duration::from_secs(5), "kaeso-test");
        let err = guarded(&upstream, &base).await.unwrap_err();
        assert!(matches!(err, UpstreamError::Refused(_)), "{err:?}");
        let named = Url::parse(&format!("http://localhost:{}", base.port().unwrap())).unwrap();
        let err = guarded(&upstream, &named).await.unwrap_err();
        assert!(matches!(err, UpstreamError::Refused(_)), "{err:?}");
        assert_eq!(accepted.load(Ordering::SeqCst), 0);

        let allowed = Upstream::new(Duration::from_secs(5), "kaeso-test").guarding(loopback());
        assert_eq!(guarded(&allowed, &base).await.unwrap().status, 200);
        assert_eq!(guarded(&allowed, &named).await.unwrap().status, 200);
        assert_eq!(accepted.load(Ordering::SeqCst), 2);
        assert_eq!(
            fetch(&base, 10).await.unwrap().status,
            200,
            "built-in providers are not guarded"
        );
    }

    #[tokio::test]
    async fn a_guarded_client_opens_no_connection_to_an_address_the_install_does_not_allow() {
        let (base, accepted) = serve_counting(OK_CLOSE).await;
        let to = |host: &str| format!("http://{host}:{}/", base.port().unwrap());
        for (reach, to, allowed) in [
            (guard::Reach::public_only(), to("127.0.0.1"), false),
            (guard::Reach::public_only(), to("[::1]"), false),
            (guard::Reach::public_only(), to("[::ffff:127.0.0.1]"), false),
            (loopback(), to("127.0.0.1"), true),
        ] {
            let guard = guard::GuardedResolver::new(reach, guard::Lookup::default());
            let names = Names::Guarded(Arc::new(guard));
            let client = Direct::new(names, &[], false, Duration::from_secs(5), "kaeso-test");
            let mut request = hyper::Request::new(Bytes::new());
            *request.uri_mut() = to.parse().unwrap();
            match client.unwrap().send(request).await {
                Ok(_) => assert!(allowed, "{to}"),
                Err(e) => assert!(!allowed && guard::refused_in(&*e), "{to}: {e:?}"),
            }
        }
        assert_eq!(accepted.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_name_that_moves_to_a_refused_address_is_refused_on_the_next_connection() {
        let (base, accepted) = serve_counting(OK_CLOSE).await;
        let port = base.port().unwrap();
        let flips = Arc::new(AtomicUsize::new(0));
        let seen = flips.clone();
        let lookup = guard::Lookup::new(move |_, p| {
            let ip = if seen.fetch_add(1, Ordering::SeqCst) == 0 {
                "127.0.0.1"
            } else {
                "10.0.0.7"
            };
            let addr = std::net::SocketAddr::new(ip.parse().unwrap(), p);
            Box::pin(async move { Ok(vec![addr]) })
        });
        let upstream = Upstream::new(Duration::from_secs(5), "kaeso-test")
            .guarding(loopback())
            .resolving_with(lookup);
        let named = Url::parse(&format!("http://vllm.internal.example:{port}")).unwrap();
        assert_eq!(guarded(&upstream, &named).await.unwrap().status, 200);
        let err = guarded(&upstream, &named).await.unwrap_err();
        assert!(matches!(err, UpstreamError::Refused(_)), "{err:?}");
        assert_eq!(flips.load(Ordering::SeqCst), 2);
        assert_eq!(accepted.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_redirect_is_handed_back_and_never_followed() {
        let (target, reached) = serve_counting(OK_CLOSE).await;
        let redirect: &'static [u8] = Box::leak(
            format!(
                "HTTP/1.1 307 Temporary Redirect\r\nlocation: {target}v1/chat/completions\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
            )
            .into_bytes()
            .into_boxed_slice(),
        );
        let (base, _) = serve_counting(redirect).await;
        let upstream = Upstream::new(Duration::from_secs(5), "kaeso-test").guarding(loopback());
        let resp = guarded(&upstream, &base).await.unwrap();
        assert_eq!(resp.status, 307);
        assert_eq!(reached.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn plain_http_to_a_public_address_is_refused_even_with_an_allowlist() {
        let upstream = Upstream::new(Duration::from_secs(5), "kaeso-test").guarding(loopback());
        let err = guarded(&upstream, &Url::parse("http://1.1.1.1").unwrap())
            .await
            .unwrap_err();
        assert!(matches!(err, UpstreamError::Refused(_)), "{err:?}");
        let metadata = Url::parse("https://169.254.169.254/latest/meta-data").unwrap();
        assert!(matches!(
            guarded(&upstream, &metadata).await,
            Err(UpstreamError::Refused(_))
        ));
    }

    #[tokio::test]
    async fn a_link_on_another_host_reaches_public_addresses_only_whatever_the_install_opened() {
        let (base, accepted) = serve_counting(OK_CLOSE).await;
        let port = base.port().unwrap();
        let lookup = guard::Lookup::new(|_, p| {
            let addr = std::net::SocketAddr::new("127.0.0.1".parse().unwrap(), p);
            Box::pin(async move { Ok(vec![addr]) })
        });
        let upstream = Upstream::new(Duration::from_secs(5), "kaeso-test")
            .guarding(loopback())
            .resolving_with(lookup);
        let named = Url::parse(&format!("https://cdn.example.com:{port}")).unwrap();
        let err = call(&upstream, &named, Guard::PublicOnly, "/v.mp4")
            .await
            .unwrap_err();
        assert!(matches!(err, UpstreamError::Refused(_)), "{err:?}");
        let err = call(&upstream, &base, Guard::PublicOnly, "/v.mp4")
            .await
            .unwrap_err();
        assert!(matches!(err, UpstreamError::Refused(_)), "{err:?}");
        let plain = Url::parse("http://1.1.1.1").unwrap();
        let err = call(&upstream, &plain, Guard::PublicOnly, "/v.mp4")
            .await
            .unwrap_err();
        assert!(matches!(err, UpstreamError::Refused(_)), "{err:?}");
        assert_eq!(accepted.load(Ordering::SeqCst), 0);
        assert_eq!(guarded(&upstream, &base).await.unwrap().status, 200);
    }

    #[tokio::test]
    async fn a_path_that_would_leave_the_base_path_is_never_sent() {
        let (base, accepted) = serve_counting(OK_CLOSE).await;
        let upstream = Upstream::new(Duration::from_secs(5), "kaeso-test");
        for path in [
            "/v1/text-to-speech/x/../../../v1/user",
            "/v1/videos/..",
            "/v1/videos/%2E%2e/delete",
            "/v1/videos/.%2E",
            "/v1/videos/./x",
            "/v1/text-to-speech/x#",
            "/v1/text-to-speech/x?a=#",
            "/v1\\..\\user",
            "v1/user",
        ] {
            let err = call(&upstream, &base, Guard::Off, path).await.unwrap_err();
            assert!(matches!(err, UpstreamError::Path), "{path}: {err:?}");
        }
        assert_eq!(accepted.load(Ordering::SeqCst), 0);
        for path in ["/v1/videos/a.b", "/v1/files?id=..", "", "/v1/x...y/%2Ex"] {
            assert!(path_stays_put(path), "{path}");
        }
    }
}
