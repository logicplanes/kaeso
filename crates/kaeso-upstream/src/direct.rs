use std::error::Error;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use bytes::Bytes;
use http_body_util::Full;
use hyper::body::Incoming;
use hyper::header::{ACCEPT, HeaderValue, USER_AGENT};
use hyper::{Request, Response, Uri};
use hyper_rustls::{HttpsConnector, MaybeHttpsStream};
use hyper_util::client::legacy;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::client::legacy::connect::dns::{GaiResolver, Name};
use hyper_util::rt::{TokioExecutor, TokioIo, TokioTimer};
use rustls::crypto::CryptoProvider;
use rustls::{ClientConfig, RootCertStore};
use rustls_pki_types::CertificateDer;
use tokio::net::TcpStream;
use tower::Service;

use crate::client::BoxError;
use crate::guard::GuardedResolver;

// How often a request goes out again that a provider refused unread.
const REPEATS: usize = 2;

type Later<T> = Pin<Box<dyn Future<Output = Result<T, BoxError>> + Send>>;

// Where a provider's name may lead. A client can't be built without saying so.
#[derive(Clone, Debug)]
pub(crate) enum Names {
    // A built-in provider's own base URL.
    Anywhere,
    // An address somebody chose: only where the guard allows.
    Guarded(Arc<GuardedResolver>),
}

impl Service<Name> for Names {
    type Response = std::vec::IntoIter<SocketAddr>;
    type Error = BoxError;
    type Future = Later<Self::Response>;

    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), BoxError>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, name: Name) -> Self::Future {
        match self {
            Names::Anywhere => {
                let found = GaiResolver::new().call(name);
                Box::pin(async move { Ok(found.await?.collect::<Vec<_>>().into_iter()) })
            }
            Names::Guarded(guard) => {
                let guard = guard.clone();
                Box::pin(async move { Ok(guard.addresses(name.as_str()).await?.into_iter()) })
            }
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("no connection in time")]
pub(crate) struct NoConnection;

// Opens a connection, TLS and all, within one time limit.
#[derive(Clone, Debug)]
struct Connector {
    names: Names,
    tls: HttpsConnector<HttpConnector<Names>>,
    timeout: Duration,
}

impl Connector {
    fn new(
        names: Names,
        roots: &[CertificateDer<'static>],
        h2_only: bool,
        timeout: Duration,
    ) -> Result<Connector, BoxError> {
        let mut tcp = HttpConnector::new_with_resolver(names.clone());
        tcp.enforce_http(false);
        tcp.set_nodelay(true);
        tcp.set_connect_timeout(Some(timeout));
        // A peer that is gone is noticed after 75 seconds: three probes, 15 seconds apart, after 30.
        tcp.set_keepalive(Some(Duration::from_secs(30)));
        tcp.set_keepalive_interval(Some(Duration::from_secs(15)));
        tcp.set_keepalive_retries(Some(3));
        #[cfg(target_os = "linux")]
        tcp.set_tcp_user_timeout(Some(Duration::from_secs(30)));
        Ok(Connector {
            names,
            tls: HttpsConnector::from((tcp, tls(roots, h2_only)?)),
            timeout,
        })
    }
}

impl Service<Uri> for Connector {
    type Response = MaybeHttpsStream<TokioIo<TcpStream>>;
    type Error = BoxError;
    type Future = Later<Self::Response>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), BoxError>> {
        self.tls.poll_ready(cx)
    }

    fn call(&mut self, to: Uri) -> Self::Future {
        // An address written as digits never reaches a resolver, so it is checked here.
        if let Names::Guarded(guard) = &self.names
            && let Err(refused) = guard.check(to.host().unwrap_or_default())
        {
            return Box::pin(async { Err(refused.into()) });
        }
        let connecting = tokio::time::timeout(self.timeout, self.tls.call(to));
        Box::pin(async { connecting.await.map_err(|_| NoConnection)? })
    }
}

fn tls(roots: &[CertificateDer<'static>], h2_only: bool) -> Result<ClientConfig, BoxError> {
    let provider = CryptoProvider::get_default()
        .cloned()
        .unwrap_or_else(|| Arc::new(kaeso_crypto::tls::provider()));
    let config = ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()?;
    let config = if roots.is_empty() {
        let system = rustls_platform_verifier::Verifier::new(provider)?;
        config
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(system))
    } else {
        let mut store = RootCertStore::empty();
        for root in roots {
            store.add(root.clone())?;
        }
        config.with_root_certificates(store)
    };
    let mut config = config.with_no_client_auth();
    config.alpn_protocols = match h2_only {
        true => vec![b"h2".to_vec()],
        false => vec![b"h2".to_vec(), b"http/1.1".to_vec()],
    };
    Ok(config)
}

// hyper's client, for the providers no proxy stands before. It follows no redirect, keeps no
// cookie and unpacks nothing: an answer is handed on as it came.
#[derive(Debug)]
pub(crate) struct Direct {
    http: legacy::Client<Connector, Full<Bytes>>,
    user_agent: HeaderValue,
}

impl Direct {
    pub(crate) fn new(
        names: Names,
        roots: &[CertificateDer<'static>],
        h2_only: bool,
        connect_timeout: Duration,
        user_agent: &str,
    ) -> Result<Direct, BoxError> {
        let connector = Connector::new(names, roots, h2_only, connect_timeout)?;
        let http = legacy::Client::builder(TokioExecutor::new())
            .timer(TokioTimer::new())
            .pool_timer(TokioTimer::new())
            .pool_idle_timeout(Duration::from_secs(90))
            .pool_max_idle_per_host(usize::MAX)
            .http2_only(h2_only)
            .build(connector);
        Ok(Direct {
            http,
            user_agent: HeaderValue::from_str(user_agent)?,
        })
    }

    pub(crate) async fn send(
        &self,
        mut request: Request<Bytes>,
    ) -> Result<Response<Incoming>, BoxError> {
        let headers = request.headers_mut();
        if !headers.contains_key(ACCEPT) {
            headers.try_insert(ACCEPT, HeaderValue::from_static("*/*"))?;
        }
        if !headers.contains_key(USER_AGENT) {
            headers.try_insert(USER_AGENT, self.user_agent.clone())?;
        }
        // Only HTTP/2 says that a request was refused unread, and only TLS leads to HTTP/2 here.
        let mut repeats = match request.uri().scheme_str() {
            Some("https") => REPEATS,
            _ => 0,
        };
        let mut request = request.map(Full::new);
        loop {
            let again = (repeats > 0).then(|| request.clone());
            match (self.http.request(request).await, again) {
                (Err(e), Some(again)) if refused_unread(&e) => {
                    repeats -= 1;
                    request = again;
                }
                (answer, _) => return Ok(answer?),
            }
        }
    }
}

// RFC 9113 §8.7: a stream reset with REFUSED_STREAM, or one that a GOAWAY without an error left
// out, wasn't processed, so any request may be sent again.
fn refused_unread(e: &legacy::Error) -> bool {
    e.source()
        .and_then(Error::source)
        .and_then(|e| e.downcast_ref::<h2::Error>())
        .filter(|e| e.is_remote())
        .is_some_and(|e| match e.reason() {
            Some(h2::Reason::REFUSED_STREAM) => e.is_reset(),
            Some(h2::Reason::NO_ERROR) => e.is_go_away(),
            _ => false,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_connection_sends_at_once_and_notices_a_peer_that_is_gone() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let to = format!("http://{}", listener.local_addr().unwrap());
        let wait = Duration::from_secs(10);
        let mut connector = Connector::new(Names::Anywhere, &[], false, wait).unwrap();
        let connection = connector.call(to.parse().unwrap()).await.unwrap();
        let MaybeHttpsStream::Http(tcp) = connection else {
            unreachable!()
        };
        let socket = socket2::SockRef::from(tcp.inner());
        assert!(socket.tcp_nodelay().unwrap());
        assert!(socket.keepalive().unwrap());
        let seconds = Duration::from_secs;
        assert_eq!(socket.tcp_keepalive_time().unwrap(), seconds(30));
        assert_eq!(socket.tcp_keepalive_interval().unwrap(), seconds(15));
        assert_eq!(socket.tcp_keepalive_retries().unwrap(), 3);
        #[cfg(target_os = "linux")]
        assert_eq!(socket.tcp_user_timeout().unwrap(), Some(seconds(30)));
    }
}
