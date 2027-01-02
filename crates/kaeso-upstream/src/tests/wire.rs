// What a provider sees of a call, byte by byte, and what becomes of one it doesn't answer.
// Nothing here may change with the HTTP client underneath.

use std::convert::Infallible;
use std::io::{Read as _, Write as _};
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt as _, Full};
use hyper::body::Incoming;
use hyper_util::rt::{TokioExecutor, TokioIo};
use kaeso_codecs::HeaderList;
use kaeso_core::provider::AuthStyle;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use secrecy::SecretString;
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use url::Url;

use crate::{Call, Guard, Outgoing, ResponseBody, Timeouts, Upstream, UpstreamError};

const WAIT: Duration = Duration::from_secs(10);

pub(crate) type Log<T> = Arc<Mutex<Vec<T>>>;

fn keep<T>(log: &Log<T>, seen: T) {
    log.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(seen);
}

fn upstream() -> Upstream {
    Upstream::new(WAIT, "kaeso-test")
}

pub(crate) fn request(
    method: &'static str,
    path: &str,
    headers: &[(&str, &str)],
    body: &'static str,
) -> Outgoing {
    let headers: HeaderList = headers
        .iter()
        .map(|(n, v)| ((*n).to_owned(), (*v).to_owned()))
        .collect();
    Outgoing {
        method,
        path: path.into(),
        headers,
        body: Bytes::from_static(body.as_bytes()),
    }
}

async fn send(
    upstream: &Upstream,
    base: &Url,
    auth: Option<AuthStyle>,
    request: Outgoing,
) -> Result<(u16, Bytes), UpstreamError> {
    send_guarded(upstream, base, Guard::Off, auth, request).await
}

pub(crate) async fn send_guarded(
    upstream: &Upstream,
    base: &Url,
    guard: Guard,
    auth: Option<AuthStyle>,
    request: Outgoing,
) -> Result<(u16, Bytes), UpstreamError> {
    let credential = SecretString::from("sk-test");
    let answer = upstream
        .send(Call {
            base_url: base,
            auth,
            guard,
            credential: &credential,
            sigv4: None,
            request,
            stream: false,
            timeouts: Timeouts {
                request: WAIT,
                first_byte: WAIT,
                idle: WAIT,
            },
            max_body: 1024,
        })
        .await?;
    let ResponseBody::Full(body) = answer.body else {
        unreachable!()
    };
    Ok((answer.status, body))
}

// A provider that answers every HTTP/1.1 request with `ok` and keeps what each connection sent.
pub(crate) async fn http1() -> (Url, Log<(usize, String)>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let seen = Log::default();
    let log = seen.clone();
    tokio::spawn(async move {
        let mut connections = 0;
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let (connection, log) = (connections, log.clone());
            connections += 1;
            tokio::spawn(async move {
                let mut got = Vec::new();
                while socket.read_buf(&mut got).await.is_ok_and(|n| n > 0) {
                    let text = String::from_utf8(got.clone()).unwrap();
                    let Some((head, body)) = text.split_once("\r\n\r\n") else {
                        continue;
                    };
                    let length = head
                        .lines()
                        .find_map(|l| l.strip_prefix("content-length: "))
                        .map_or(0, |l| l.parse().unwrap());
                    if body.len() < length {
                        continue;
                    }
                    got.clear();
                    keep(
                        &log,
                        (connection, text.replace(&addr.to_string(), "{addr}")),
                    );
                    let answer = b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nok";
                    socket.write_all(answer).await.unwrap();
                }
            });
        }
    });
    (Url::parse(&format!("http://{addr}")).unwrap(), seen)
}

#[tokio::test]
async fn a_call_over_http1_keeps_its_bytes() {
    let (base, seen) = http1().await;
    let upstream = upstream();
    let json = ("content-type", "application/json");
    let post = request(
        "POST",
        "/v1/messages?beta=true",
        &[json, ("x-one", "1"), ("x-two", "2"), ("x-one", "3")],
        "{}",
    );
    let key = Some(AuthStyle::XApiKey);
    send(&upstream, &base, key, post).await.unwrap();
    let get = request("GET", "/v1/models", &[], "");
    send(&upstream, &base, Some(AuthStyle::Bearer), get)
        .await
        .unwrap();
    let own = [("user-agent", "agent/1"), ("accept", "text/event-stream")];
    let empty = request("POST", "/v1/files/a%20b", &own, "");
    send(&upstream, &base, None, empty).await.unwrap();
    let delete = request("DELETE", "/v1/files/1", &[], "");
    send(&upstream, &base, None, delete).await.unwrap();

    let defaults = "accept: */*\r\nuser-agent: kaeso-test\r\nhost: {addr}\r\n";
    let want = [
        format!(
            "POST /v1/messages?beta=true HTTP/1.1\r\ncontent-type: application/json\r\nx-one: 1\r\nx-one: 3\r\nx-two: 2\r\nx-api-key: sk-test\r\n{defaults}content-length: 2\r\n\r\n{{}}"
        ),
        format!("GET /v1/models HTTP/1.1\r\nauthorization: Bearer sk-test\r\n{defaults}\r\n"),
        "POST /v1/files/a%20b HTTP/1.1\r\nuser-agent: agent/1\r\naccept: text/event-stream\r\nhost: {addr}\r\n\r\n".to_owned(),
        format!("DELETE /v1/files/1 HTTP/1.1\r\n{defaults}\r\n"),
    ];
    let seen = seen.lock().unwrap();
    for (got, want) in seen.iter().zip(&want) {
        assert_eq!(&got.1, want);
    }
    assert_eq!(seen.len(), want.len());
    assert!(
        seen.iter().all(|(connection, _)| *connection == 0),
        "calls that follow each other share a connection"
    );
}

#[tokio::test]
async fn a_connection_unused_for_90_seconds_is_not_used_again() {
    let (base, seen) = http1().await;
    let upstream = upstream();
    for unused in [0, 80, 100] {
        tokio::time::pause();
        tokio::time::advance(Duration::from_secs(unused)).await;
        tokio::time::resume();
        let get = request("GET", "/v1/models", &[], "");
        send(&upstream, &base, None, get).await.unwrap();
    }
    let seen = seen.lock().unwrap();
    let connections: Vec<usize> = seen.iter().map(|(connection, _)| *connection).collect();
    assert_eq!(connections, [0, 0, 1]);
}

// The provider closes a connection nobody uses. The next call still finds it in the pool, because
// the connection's own task hasn't run since, and has to go out again over a new one.
#[tokio::test]
async fn a_connection_the_provider_closed_while_it_was_unused_costs_no_call() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    let (close, closing) = std::sync::mpsc::channel();
    let (close_done, closed) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for socket in listener.incoming() {
            let mut socket = socket.unwrap();
            let _ = socket.read(&mut [0; 1024]);
            let answer = b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nok";
            socket.write_all(answer).unwrap();
            if closing.recv().is_err() {
                break;
            }
            drop(socket);
            close_done.send(()).unwrap();
        }
    });
    let upstream = upstream();
    for _ in 0..3 {
        let post = request("POST", "/v1/messages", &[], "{}");
        let (status, _) = send(&upstream, &base, None, post).await.unwrap();
        assert_eq!(status, 200);
        // The connection goes back to the pool. Then this thread waits, and with it every task,
        // until the provider has closed it, and the turn after that only learns of it.
        tokio::task::yield_now().await;
        close.send(()).unwrap();
        closed.recv().unwrap();
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn a_user_and_password_in_the_base_url_become_basic_authentication() {
    let (base, seen) = http1().await;
    let mut with_user = base.clone();
    with_user.set_username("us er").unwrap();
    with_user.set_password(Some("p:ss")).unwrap();
    let get = request("GET", "/v1/models", &[], "");
    send(&upstream(), &with_user, None, get).await.unwrap();
    let want = "GET /v1/models HTTP/1.1\r\nauthorization: Basic dXMgZXI6cDpzcw==\r\naccept: */*\r\nuser-agent: kaeso-test\r\nhost: {addr}\r\n\r\n";
    assert_eq!(seen.lock().unwrap()[0].1, want);
}

#[tokio::test]
async fn an_address_that_is_not_http_gets_no_call() {
    let (mut base, seen) = http1().await;
    base.set_scheme("ftp").unwrap();
    let get = request("GET", "/v1/models", &[], "");
    send(&upstream(), &base, None, get).await.unwrap_err();
    assert!(seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn an_answer_is_handed_on_packed_as_it_came_and_its_cookies_are_not_kept() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    let provider = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut heads = Vec::new();
        for _ in 0..2 {
            let mut got = Vec::new();
            while !got.ends_with(b"\r\n\r\n") {
                assert_ne!(socket.read_buf(&mut got).await.unwrap(), 0);
            }
            heads.push(String::from_utf8(got).unwrap());
            let answer = b"HTTP/1.1 200 OK\r\ncontent-encoding: gzip\r\nset-cookie: a=b\r\ncontent-length: 4\r\n\r\n\x1f\x8bok";
            socket.write_all(answer).await.unwrap();
        }
        heads
    });
    let upstream = upstream();
    for _ in 0..2 {
        let get = request("GET", "/v1/models", &[], "");
        let (_, body) = send(&upstream, &base, None, get).await.unwrap();
        assert_eq!(body, b"\x1f\x8bok".as_slice());
    }
    let heads = provider.await.unwrap();
    assert_eq!(heads[0], heads[1]);
    assert!(!heads[1].contains("cookie"));
}

// Keeps what the peer sends.
struct Recorded<T> {
    inner: T,
    sent: Log<u8>,
}

impl<T: AsyncRead + Unpin> AsyncRead for Recorded<T> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let before = buf.filled().len();
        let read = Pin::new(&mut self.inner).poll_read(cx, buf);
        let mut sent = self.sent.lock().unwrap_or_else(PoisonError::into_inner);
        sent.extend_from_slice(&buf.filled()[before..]);
        read
    }
}

impl<T: AsyncWrite + Unpin> AsyncWrite for Recorded<T> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

#[derive(Debug, PartialEq)]
struct Frame {
    kind: u8,
    flags: u8,
    stream: u32,
    payload: Vec<u8>,
}

const DATA: u8 = 0;
const HEADERS: u8 = 1;
const SETTINGS: u8 = 4;
const WINDOW_UPDATE: u8 = 8;

// The whole frames a client sent after the preface, without its acknowledgements.
fn frames(sent: &[u8]) -> Vec<Frame> {
    let preface = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n".as_slice();
    let mut rest = sent.strip_prefix(preface).unwrap_or_default();
    let mut frames = Vec::new();
    while let Some((head, after)) = rest.split_first_chunk::<9>() {
        let length = u32::from_be_bytes([0, head[0], head[1], head[2]]) as usize;
        let Some((payload, after)) = after.split_at_checked(length) else {
            break;
        };
        let (kind, flags) = (head[3], head[4]);
        if kind != SETTINGS || flags & 1 == 0 {
            frames.push(Frame {
                kind,
                flags,
                stream: u32::from_be_bytes([head[5], head[6], head[7], head[8]]),
                payload: payload.to_vec(),
            });
        }
        rest = after;
    }
    frames
}

// A request's method and address, its headers and its body.
pub(crate) type Got = (String, Vec<(String, String)>, Bytes);

// What one TLS connection offered in its handshake, and what came over it.
#[derive(Clone, Default)]
pub(crate) struct Visit {
    name: Option<String>,
    protocols: Vec<String>,
    sent: Log<u8>,
    pub(crate) requests: Log<Got>,
}

pub(crate) fn identity() -> (CertificateDer<'static>, rustls::ServerConfig) {
    let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
    let cert = rcgen::CertificateParams::new(vec!["localhost".to_owned()])
        .unwrap()
        .self_signed(&key)
        .unwrap();
    let der = cert.der().clone();
    let key = PrivateKeyDer::Pkcs8(key.serialize_der().into());
    let config = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_no_client_auth()
    .with_single_cert(vec![der.clone()], key)
    .unwrap();
    (der, config)
}

async fn local() -> (TcpListener, Url) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let base = Url::parse(&format!("https://localhost:{port}")).unwrap();
    (listener, base)
}

// A provider behind TLS that speaks `protocol` and keeps every connection's `Visit`.
pub(crate) async fn tls(protocol: &'static str) -> (Url, CertificateDer<'static>, Log<Visit>) {
    let (root, mut config) = identity();
    config.alpn_protocols = vec![protocol.as_bytes().to_vec()];
    let config = Arc::new(config);
    let (listener, base) = local().await;
    let visits = Log::default();
    let log: Log<Visit> = visits.clone();
    tokio::spawn(async move {
        loop {
            let (tcp, _) = listener.accept().await.unwrap();
            let (log, config) = (log.clone(), config.clone());
            tokio::spawn(async move {
                let acceptor = tokio_rustls::LazyConfigAcceptor::new(Default::default(), tcp);
                let start = acceptor.await.unwrap();
                let hello = start.client_hello();
                let visit = Visit {
                    name: hello.server_name().map(str::to_owned),
                    protocols: hello
                        .alpn()
                        .into_iter()
                        .flatten()
                        .map(|p| String::from_utf8_lossy(p).into_owned())
                        .collect(),
                    ..Visit::default()
                };
                keep(&log, visit.clone());
                // A client that doesn't trust the certificate ends the handshake.
                let Ok(inner) = start.into_stream(config).await else {
                    return;
                };
                let sent = visit.sent;
                let io = TokioIo::new(Recorded { inner, sent });
                let requests = visit.requests;
                let service = hyper::service::service_fn(move |req: hyper::Request<Incoming>| {
                    let requests = requests.clone();
                    async move {
                        let line = format!("{} {}", req.method(), req.uri());
                        let headers = req
                            .headers()
                            .iter()
                            .map(|(n, v)| (n.to_string(), v.to_str().unwrap().to_owned()))
                            .collect();
                        let body = req.into_body().collect().await.unwrap().to_bytes();
                        keep(&requests, (line, headers, body));
                        Ok::<_, Infallible>(hyper::Response::new(Full::new(Bytes::from("ok"))))
                    }
                });
                let _ = hyper_util::server::conn::auto::Builder::new(TokioExecutor::new())
                    .serve_connection(io, service)
                    .await;
            });
        }
    });
    (base, root, visits)
}

#[tokio::test]
async fn a_call_over_http2_keeps_its_frames() {
    let (base, root, visits) = tls("h2").await;
    let upstream = upstream().trusting(root);
    let authority = format!("localhost:{}", base.port().unwrap());
    let headers = [
        ("content-type", "application/json"),
        ("x-one", "1"),
        ("x-two", "2"),
        ("x-one", "3"),
    ];
    let post = || request("POST", "/v1/messages?beta=true", &headers, "{}");
    let key = Some(AuthStyle::XApiKey);
    // The first finds out that the provider speaks HTTP/2, the second opens a connection for it.
    send(&upstream, &base, key, post()).await.unwrap();
    send(&upstream, &base, key, post()).await.unwrap();
    let get = request("GET", "/v1/models", &[], "");
    send(&upstream, &base, None, get).await.unwrap();

    let visits = visits.lock().unwrap();
    assert_eq!(visits.len(), 2);
    assert!(
        visits
            .iter()
            .all(|v| v.name.as_deref() == Some("localhost"))
    );
    assert_eq!(visits[0].protocols, ["h2", "http/1.1"]);
    assert_eq!(visits[1].protocols, ["h2"]);
    let said = |name: &str, value: &str| (name.to_owned(), value.to_owned());
    for visit in visits.iter() {
        let requests = visit.requests.lock().unwrap();
        let (line, got, body) = &requests[0];
        assert_eq!(
            line,
            &format!("POST https://{authority}/v1/messages?beta=true")
        );
        let want = [
            said("content-type", "application/json"),
            said("x-one", "1"),
            said("x-one", "3"),
            said("x-two", "2"),
            said("x-api-key", "sk-test"),
            said("accept", "*/*"),
            said("user-agent", "kaeso-test"),
            said("content-length", "2"),
        ];
        assert_eq!(got, &want);
        assert_eq!(body, "{}");
        let sent = frames(&visit.sent.lock().unwrap());
        // No push, and the sizes of a stream's window, a frame and a header list.
        let settings = [
            (2u16, 0u32),
            (4, 2 * 1024 * 1024),
            (5, 16 * 1024),
            (6, 16 * 1024),
        ]
        .iter()
        .flat_map(|(id, value)| [&id.to_be_bytes()[..], &value.to_be_bytes()[..]].concat())
        .collect();
        let frame = |kind, flags, stream, payload| Frame {
            kind,
            flags,
            stream,
            payload,
        };
        assert_eq!(sent[0], frame(SETTINGS, 0, 0, settings));
        let window = (5 * 1024 * 1024 - 65_535_u32).to_be_bytes().to_vec();
        assert_eq!(sent[1], frame(WINDOW_UPDATE, 0, 0, window));
        assert_eq!(
            (sent[2].kind, sent[2].flags, sent[2].stream),
            (HEADERS, 4, 1)
        );
        assert_eq!(sent[3], frame(DATA, 1, 1, b"{}".to_vec()));
    }
    let requests = visits[1].requests.lock().unwrap();
    assert_eq!(requests[1].0, format!("GET https://{authority}/v1/models"));
    assert_eq!(
        requests[1].1,
        [said("accept", "*/*"), said("user-agent", "kaeso-test")]
    );
}

#[tokio::test]
async fn a_provider_without_http2_is_called_over_http1_behind_tls() {
    let (base, root, visits) = tls("http/1.1").await;
    let get = request("GET", "/v1/models", &[], "");
    send(&upstream().trusting(root), &base, None, get)
        .await
        .unwrap();
    let visits = visits.lock().unwrap();
    assert_eq!(visits[0].protocols, ["h2", "http/1.1"]);
    let sent = String::from_utf8(visits[0].sent.lock().unwrap().clone()).unwrap();
    let port = base.port().unwrap();
    assert_eq!(
        sent,
        format!(
            "GET /v1/models HTTP/1.1\r\naccept: */*\r\nuser-agent: kaeso-test\r\nhost: localhost:{port}\r\n\r\n"
        )
    );
}

#[derive(Clone, Copy)]
enum Refusal {
    Stream(h2::Reason),
    Connection,
}

fn say_ok(respond: &mut h2::server::SendResponse<Bytes>) {
    let ok = hyper::Response::new(());
    let mut body = respond.send_response(ok, false).unwrap();
    body.send_data(Bytes::from("ok"), true).unwrap();
}

async fn answer_all(tls: impl AsyncRead + AsyncWrite + Unpin) {
    let mut connection = h2::server::handshake(tls).await.unwrap();
    while let Some(Ok((_, mut respond))) = connection.accept().await {
        say_ok(&mut respond);
    }
}

// An HTTP/2 provider that refuses its first `times` requests, and how many it got.
async fn refusing(
    times: usize,
    refusal: Refusal,
) -> (Url, CertificateDer<'static>, Arc<AtomicUsize>) {
    let (root, mut config) = identity();
    config.alpn_protocols = vec![b"h2".to_vec()];
    let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(config));
    let (listener, base) = local().await;
    let got = Arc::new(AtomicUsize::new(0));
    let count = got.clone();
    let serve = move |tcp: TcpStream| {
        let (acceptor, count) = (acceptor.clone(), count.clone());
        async move {
            let mut tls = acceptor.accept(tcp).await.unwrap();
            let Refusal::Stream(reason) = refusal else {
                if count.fetch_add(1, Ordering::SeqCst) < times {
                    let mut got = Vec::new();
                    while !frames(&got).iter().any(|f| f.kind == HEADERS) {
                        assert!(tls.read_buf(&mut got).await.unwrap() > 0);
                    }
                    // Empty SETTINGS, then GOAWAY without an error, and no stream was taken up.
                    let settings = b"\0\0\0\x04\0\0\0\0\0";
                    let go_away = b"\0\0\x08\x07\0\0\0\0\0\0\0\0\0\0\0\0\0";
                    tls.write_all(&[&settings[..], &go_away[..]].concat())
                        .await
                        .unwrap();
                    while tls.read_buf(&mut got).await.is_ok_and(|n| n > 0) {}
                    return;
                }
                return answer_all(tls).await;
            };
            let mut connection = h2::server::handshake(tls).await.unwrap();
            while let Some(Ok((_, mut respond))) = connection.accept().await {
                if count.fetch_add(1, Ordering::SeqCst) >= times {
                    say_ok(&mut respond);
                } else {
                    respond.send_reset(reason);
                }
            }
        }
    };
    tokio::spawn(async move {
        loop {
            let (tcp, _) = listener.accept().await.unwrap();
            tokio::spawn(serve(tcp));
        }
    });
    (base, root, got)
}

#[tokio::test]
async fn a_request_an_http2_provider_refused_unread_is_sent_again_twice_at_most() {
    let refused = Refusal::Stream(h2::Reason::REFUSED_STREAM);
    let failed = Refusal::Stream(h2::Reason::INTERNAL_ERROR);
    for (times, refusal, sent, answered) in [
        (2, refused, 3, true),
        (3, refused, 3, false),
        (1, Refusal::Connection, 2, true),
        (1, failed, 1, false),
    ] {
        let (base, root, got) = refusing(times, refusal).await;
        let post = request("POST", "/v1/messages", &[], "{}");
        let answer = send(&upstream().trusting(root), &base, None, post).await;
        match &answer {
            Ok((status, body)) => assert!(answered && *status == 200 && body == "ok"),
            Err(e) => assert!(
                !answered && matches!(e, UpstreamError::Transfer(_)),
                "{e:?}"
            ),
        }
        assert_eq!(got.load(Ordering::SeqCst), sent);
    }
}

#[tokio::test]
async fn a_handshake_that_never_ends_runs_into_the_connect_timeout() {
    let (_listener, base) = local().await;
    let upstream = Upstream::new(Duration::from_millis(200), "kaeso-test");
    let get = request("GET", "/v1/models", &[], "");
    let e = send(&upstream, &base, None, get).await.unwrap_err();
    assert!(matches!(e, UpstreamError::Timeout("connect")), "{e:?}");
}

#[tokio::test]
async fn an_answer_that_breaks_off_is_a_failed_transfer() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let _ = socket.read(&mut [0; 1024]).await;
        let part = b"HTTP/1.1 200 OK\r\ncontent-length: 20\r\n\r\nhalf of";
        socket.write_all(part).await.unwrap();
    });
    let get = request("GET", "/v1/models", &[], "");
    let e = send(&upstream(), &base, None, get).await.unwrap_err();
    assert!(matches!(e, UpstreamError::Transfer(_)), "{e:?}");
}
