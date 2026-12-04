use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use socket2::{SockRef, TcpKeepalive};
use sqlx::postgres::PgConnectOptions;
use sqlx::{ConnectOptions, PgPool};
use tokio::net::{TcpSocket, TcpStream, UnixListener, UnixStream};

use super::pool::Tcp;

// sqlx 0.9 sets no TCP options on its sockets but TCP_NODELAY and has no hook to set them
// (https://github.com/launchbadge/sqlx/issues/3540), so the gateway dials PostgreSQL itself and
// hands each connection to sqlx through an abstract Unix socket, which needs no writable folder.
const CONNECT_WAIT: Duration = Duration::from_secs(10);
const BUFFER: usize = 32 * 1024;
const ACCEPT_PAUSE: Duration = Duration::from_millis(100);
// With the user timeout off, keepalive alone closes a silent connection after this many probes.
const PROBES: u32 = 3;

#[derive(Debug)]
struct Target {
    host: String,
    port: u16,
    tcp: Tcp,
}

pub(crate) struct Serving(Option<(UnixListener, Arc<Target>)>);

impl Serving {
    pub(crate) fn bind(options: PgConnectOptions, tcp: Tcp) -> (PgConnectOptions, Serving) {
        let Some((host, port)) = target(&options) else {
            return (options, Serving(None));
        };
        if tcp == Tcp::default() || tokio::runtime::Handle::try_current().is_err() {
            return (options, Serving(None));
        }
        let folder = format!("\0kaeso-postgres-{}", uuid::Uuid::now_v7().simple());
        // sqlx connects to `<socket>/.s.PGSQL.<port>`, as libpq does.
        match UnixListener::bind(format!("{folder}/.s.PGSQL.{port}")) {
            Ok(listener) => {
                let target = Arc::new(Target { host, port, tcp });
                (options.socket(folder), Serving(Some((listener, target))))
            }
            Err(e) => {
                tracing::warn!(error = %e, "cannot open the socket that hands PostgreSQL connections to the pool; they go without TCP keepalive and the user timeout");
                (options, Serving(None))
            }
        }
    }

    pub(crate) fn serve(self, pool: &PgPool) {
        let Some((listener, target)) = self.0 else {
            return;
        };
        let closed = pool.close_event();
        tokio::spawn(async move {
            tokio::pin!(closed);
            loop {
                tokio::select! {
                    () = &mut closed => return,
                    accepted = listener.accept() => match accepted {
                        Ok((local, _)) if from_this_process(&local) => {
                            tokio::spawn(relay(local, target.clone()));
                        }
                        Ok(_) => tracing::warn!("another process tried to reach PostgreSQL through the gateway's socket; it was turned away"),
                        Err(e) => {
                            tracing::warn!(error = %e, "cannot take a PostgreSQL connection from the pool");
                            tokio::time::sleep(ACCEPT_PAUSE).await;
                        }
                    },
                }
            }
        });
    }
}

// The URL's server, unless it is a Unix socket already.
fn target(options: &PgConnectOptions) -> Option<(String, u16)> {
    if options.get_socket().is_some() || options.get_host().starts_with('/') {
        return None;
    }
    let host = options
        .to_url_lossy()
        .query_pairs()
        .find(|(k, _)| k == "hostaddr")
        .map(|(_, v)| v.into_owned())
        .unwrap_or_else(|| options.get_host().to_owned());
    let host = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_owned();
    Some((host, options.get_port()))
}

// Any process in the gateway's network namespace can find an abstract socket.
fn from_this_process(local: &UnixStream) -> bool {
    local
        .peer_cred()
        .is_ok_and(|peer| peer.pid() == i32::try_from(std::process::id()).ok())
}

// A connection that can't reach the server ends at once, so sqlx fails the connect at once
// instead of trying a refused one again until the acquire times out; either is a 503.
async fn relay(mut local: UnixStream, target: Arc<Target>) {
    let mut remote = match tokio::time::timeout(CONNECT_WAIT, dial(&target)).await {
        Ok(Ok(remote)) => remote,
        Ok(Err(e)) => {
            tracing::debug!(error = %e, "cannot connect to PostgreSQL");
            return;
        }
        Err(_) => {
            tracing::debug!("connecting to PostgreSQL timed out");
            return;
        }
    };
    match tokio::io::copy_bidirectional_with_sizes(&mut local, &mut remote, BUFFER, BUFFER).await {
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::TimedOut => tracing::warn!(
            "a PostgreSQL connection stopped answering; the gateway closed it and the statement on it failed"
        ),
        Err(e) => tracing::debug!(error = %e, "a PostgreSQL connection ended"),
    }
}

async fn dial(target: &Target) -> io::Result<TcpStream> {
    let mut last = None;
    for addr in tokio::net::lookup_host((target.host.as_str(), target.port)).await? {
        match connect(addr, target.tcp).await {
            Ok(stream) => return Ok(stream),
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or_else(|| {
        io::Error::new(
            io::ErrorKind::AddrNotAvailable,
            "the PostgreSQL host resolved to no address",
        )
    }))
}

async fn connect(addr: SocketAddr, tcp: Tcp) -> io::Result<TcpStream> {
    let socket = if addr.is_ipv4() {
        TcpSocket::new_v4()?
    } else {
        TcpSocket::new_v6()?
    };
    configure(&SockRef::from(&socket), tcp)?;
    let stream = socket.connect(addr).await?;
    stream.set_nodelay(true)?;
    Ok(stream)
}

fn configure(socket: &SockRef<'_>, tcp: Tcp) -> io::Result<()> {
    if let Some(idle) = tcp.keepalive {
        socket.set_tcp_keepalive(
            &TcpKeepalive::new()
                .with_time(idle)
                .with_interval(idle)
                .with_retries(PROBES),
        )?;
    }
    // Also bounds the keepalive probes: Linux closes a connection whose probes go unanswered
    // this long, whatever their count (tcp(7), TCP_USER_TIMEOUT).
    socket.set_tcp_user_timeout(tcp.user_timeout)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    #[test]
    fn the_target_is_the_urls_host_unless_it_is_a_unix_socket() {
        let parsed = |url: &str| target(&url.parse::<PgConnectOptions>().unwrap());
        assert_eq!(
            parsed("postgres://u:p@db.example.com:6543/kaeso"),
            Some(("db.example.com".into(), 6543))
        );
        assert_eq!(
            parsed("postgres://u:p@[::1]/kaeso"),
            Some(("::1".into(), 5432))
        );
        assert_eq!(
            parsed("postgres://u:p@db.example.com/kaeso?hostaddr=192.0.2.7"),
            Some(("192.0.2.7".into(), 5432))
        );
        assert_eq!(
            parsed("postgres://u:p@localhost/kaeso?host=/var/run/postgresql"),
            None
        );
    }

    #[tokio::test]
    async fn without_keepalive_or_a_user_timeout_sqlx_connects_directly() {
        let options: PgConnectOptions = "postgres://u:p@db.example.com:6543/kaeso".parse().unwrap();
        let (options, serving) = Serving::bind(options, Tcp::default());
        assert!(options.get_socket().is_none());
        assert!(serving.0.is_none());
        let only_keepalive = Tcp {
            keepalive: Some(Duration::from_secs(10)),
            user_timeout: None,
        };
        let (options, serving) = Serving::bind(options, only_keepalive);
        assert!(options.get_socket().is_some());
        assert!(serving.0.is_some());
    }

    #[tokio::test]
    async fn a_dialled_connection_carries_keepalive_and_the_user_timeout() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let tcp = Tcp {
            keepalive: Some(Duration::from_secs(7)),
            user_timeout: Some(Duration::from_secs(11)),
        };
        let stream = connect(listener.local_addr().unwrap(), tcp).await.unwrap();
        let socket = SockRef::from(&stream);
        assert!(socket.keepalive().unwrap());
        assert_eq!(socket.tcp_keepalive_time().unwrap(), Duration::from_secs(7));
        assert_eq!(
            socket.tcp_keepalive_interval().unwrap(),
            Duration::from_secs(7)
        );
        assert_eq!(socket.tcp_keepalive_retries().unwrap(), PROBES);
        assert_eq!(
            socket.tcp_user_timeout().unwrap(),
            Some(Duration::from_secs(11))
        );
        assert!(stream.nodelay().unwrap());

        let off = connect(listener.local_addr().unwrap(), Tcp::default())
            .await
            .unwrap();
        let socket = SockRef::from(&off);
        assert!(!socket.keepalive().unwrap());
        assert_eq!(socket.tcp_user_timeout().unwrap(), None);
    }

    #[tokio::test]
    async fn the_pools_socket_reaches_the_server() {
        let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = server.local_addr().unwrap().port();
        let options: PgConnectOptions = format!("postgres://u:p@127.0.0.1:{port}/kaeso")
            .parse()
            .unwrap();
        let tcp = Tcp {
            keepalive: Some(Duration::from_secs(10)),
            user_timeout: None,
        };
        let (options, serving) = Serving::bind(options, tcp);
        let path = format!(
            "{}/.s.PGSQL.{port}",
            options.get_socket().unwrap().display()
        );
        let pool = sqlx::pool::PoolOptions::<sqlx::Postgres>::new().connect_lazy_with(options);
        serving.serve(&pool);
        let mut local = UnixStream::connect(&path).await.unwrap();
        let (mut accepted, _) = server.accept().await.unwrap();
        local.write_all(b"ping").await.unwrap();
        let mut got = [0_u8; 4];
        accepted.read_exact(&mut got).await.unwrap();
        assert_eq!(&got, b"ping");
        accepted.write_all(b"pong").await.unwrap();
        local.read_exact(&mut got).await.unwrap();
        assert_eq!(&got, b"pong");
    }
}
