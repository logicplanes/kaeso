//! A stopping gateway answers every connection a client already has. A proxy sends a request to another
//! gateway only when it got no connection at all, so one that is reset is a lost request.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::Router;
use axum::routing::{get, post};
use kaeso_server::serve::{Connections, serve_until};
use tokio::sync::Notify;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

const REQUEST: &[u8] = b"POST / HTTP/1.1\r\nhost: kaeso.test\r\ncontent-length: 2\r\n\r\n{}";

struct Gateway {
    addr: SocketAddr,
    shutdown: CancellationToken,
    server: JoinHandle<std::io::Result<()>>,
}

impl Gateway {
    async fn start(max: usize, router: Router) -> Gateway {
        Gateway::with(max, Duration::from_secs(30), router).await
    }

    async fn with(max: usize, header_read_timeout: Duration, router: Router) -> Gateway {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let shutdown = CancellationToken::new();
        let limits = Connections {
            header_read_timeout,
            idle_timeout: Duration::from_secs(600),
            max,
            metered: false,
        };
        let server = tokio::spawn(serve_until(
            listener,
            router,
            shutdown.clone(),
            Duration::from_secs(10),
            limits,
            CancellationToken::new(),
        ));
        Gateway {
            addr,
            shutdown,
            server,
        }
    }

    async fn stopped(self) -> Duration {
        let began = Instant::now();
        self.server.await.unwrap().unwrap();
        began.elapsed()
    }

    // Blocks the only thread of the test's runtime, so the gateway gets no turn: the kernel makes the
    // connection, and it waits for the gateway to take it.
    fn connect(&self) -> TcpStream {
        let stream = TcpStream::connect(self.addr).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        stream
    }
}

fn hello() -> Router {
    Router::new().route("/", post(|| async { "hi" }))
}

// All a client reads until the gateway closes the connection.
async fn read_to_end(mut stream: TcpStream) -> std::io::Result<String> {
    tokio::task::spawn_blocking(move || {
        let mut answer = String::new();
        stream.read_to_string(&mut answer).map(|_| answer)
    })
    .await
    .unwrap()
}

fn assert_last_answer(answer: &std::io::Result<String>) {
    let answer = answer.as_ref().expect("an answer, not a reset");
    assert!(answer.starts_with("HTTP/1.1 200 OK"), "{answer:?}");
    assert!(answer.ends_with("hi"), "{answer:?}");
    assert!(
        answer.contains("connection: close"),
        "the client is told not to use the connection again: {answer:?}"
    );
}

#[tokio::test]
async fn connections_the_gateway_has_not_taken_yet_are_answered() {
    let gateway = Gateway::start(4096, hello()).await;
    let waiting: Vec<TcpStream> = (0..20)
        .map(|_| {
            let mut stream = gateway.connect();
            stream.write_all(REQUEST).unwrap();
            stream
        })
        .collect();
    gateway.shutdown.cancel();
    for stream in waiting {
        assert_last_answer(&read_to_end(stream).await);
    }
    gateway.stopped().await;
}

#[tokio::test]
async fn a_connection_whose_request_is_on_its_way_is_answered() {
    let gateway = Gateway::start(4096, hello()).await;
    let mut stream = gateway.connect();
    // The gateway takes the connection, and nothing comes yet.
    tokio::time::sleep(Duration::from_millis(50)).await;
    gateway.shutdown.cancel();
    tokio::time::sleep(Duration::from_millis(10)).await;
    stream.write_all(REQUEST).unwrap();
    assert_last_answer(&read_to_end(stream).await);
    gateway.stopped().await;
}

#[tokio::test]
async fn a_kept_connection_answers_the_request_that_met_the_signal() {
    for late in [Duration::ZERO, Duration::from_millis(10)] {
        let gateway = Gateway::start(4096, hello()).await;
        let mut stream = gateway.connect();
        stream.write_all(REQUEST).unwrap();
        let reader = stream.try_clone().unwrap();
        let first = tokio::task::spawn_blocking(move || {
            let mut buf = [0; 1024];
            let n = (&reader).read(&mut buf).unwrap();
            String::from_utf8_lossy(&buf[..n]).into_owned()
        });
        let first = first.await.unwrap();
        assert!(first.ends_with("hi") && !first.contains("connection: close"));
        // The gateway is back to waiting for the next request.
        tokio::time::sleep(Duration::from_millis(50)).await;
        if late.is_zero() {
            stream.write_all(REQUEST).unwrap();
            gateway.shutdown.cancel();
        } else {
            gateway.shutdown.cancel();
            tokio::time::sleep(late).await;
            stream.write_all(REQUEST).unwrap();
        }
        assert_last_answer(&read_to_end(stream).await);
        gateway.stopped().await;
    }
}

#[tokio::test]
async fn connections_that_wait_for_a_full_gateway_are_answered_once_there_is_room() {
    let (started, finish) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
    let slow = {
        let (started, finish) = (started.clone(), finish.clone());
        get(move || {
            let (started, finish) = (started.clone(), finish.clone());
            async move {
                started.notify_one();
                finish.notified().await;
                "slow"
            }
        })
    };
    let gateway = Gateway::start(1, hello().route("/slow", slow)).await;
    let mut first = gateway.connect();
    first
        .write_all(b"GET /slow HTTP/1.1\r\nhost: kaeso.test\r\n\r\n")
        .unwrap();
    started.notified().await;
    // Those that say nothing keep no place from those that ask.
    let silent: Vec<TcpStream> = (0..20).map(|_| gateway.connect()).collect();
    let waiting: Vec<TcpStream> = (0..3)
        .map(|_| {
            let mut stream = gateway.connect();
            stream.write_all(REQUEST).unwrap();
            stream
        })
        .collect();
    gateway.shutdown.cancel();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!gateway.server.is_finished());
    finish.notify_one();
    let answer = read_to_end(first).await.unwrap();
    assert!(answer.ends_with("slow"), "{answer:?}");
    for stream in waiting {
        assert_last_answer(&read_to_end(stream).await);
    }
    let rest = gateway.stopped().await;
    assert!(rest < Duration::from_secs(1), "{rest:?}");
    for stream in silent {
        assert_eq!(read_to_end(stream).await.unwrap(), "");
    }
}

#[tokio::test]
async fn a_first_request_that_never_finishes_keeps_its_deadline_while_the_gateway_stops() {
    let gateway = Gateway::with(4096, Duration::from_secs(1), hello()).await;
    let mut half = gateway.connect();
    half.write_all(b"POST / HTTP/1.1\r\nhost: ka").unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    gateway.shutdown.cancel();
    let stop = gateway.stopped().await;
    assert!(stop < Duration::from_secs(4), "{stop:?}");
}

#[tokio::test]
async fn an_http2_connection_answers_the_request_that_met_the_signal() {
    let gateway = Gateway::start(4096, hello()).await;
    let client = reqwest::Client::builder()
        .http2_prior_knowledge()
        .build()
        .unwrap();
    let url = format!("http://{}/", gateway.addr);
    let ask = || async { client.post(&url).send().await?.text().await };
    assert_eq!(ask().await.unwrap(), "hi");
    let (answer, ()) = tokio::join!(ask(), async { gateway.shutdown.cancel() });
    assert_eq!(answer.unwrap(), "hi");
    gateway.stopped().await;
}

#[tokio::test]
async fn a_stop_without_requests_takes_no_time_to_speak_of() {
    let gateway = Gateway::start(4096, hello()).await;
    gateway.shutdown.cancel();
    let alone = gateway.stopped().await;
    assert!(alone < Duration::from_millis(500), "{alone:?}");

    // With connections nobody uses, one of which never sent anything.
    let gateway = Gateway::start(4096, hello()).await;
    let silent = gateway.connect();
    let mut kept = gateway.connect();
    kept.write_all(REQUEST).unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    gateway.shutdown.cancel();
    let idle = gateway.stopped().await;
    assert!(idle < Duration::from_secs(1), "{idle:?}");
    assert_eq!(read_to_end(silent).await.unwrap(), "");
    assert!(read_to_end(kept).await.unwrap().ends_with("hi"));
}
