use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

// PostgreSQL behind a proxy that can be cut: open connections break, and new ones are closed as
// soon as they are accepted, as when PostgreSQL restarts or the network drops.
pub struct FlakyPostgres {
    pub url: String,
    up: watch::Sender<bool>,
    turned_away: Arc<AtomicUsize>,
    freeze: Arc<Mutex<Option<Vec<u8>>>>,
    frozen: Arc<AtomicUsize>,
}

impl FlakyPostgres {
    pub async fn start(database_url: &str) -> FlakyPostgres {
        let mut url = url::Url::parse(database_url).unwrap();
        let upstream = format!("{}:{}", url.host_str().unwrap(), url.port().unwrap_or(5432));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        url.set_host(Some("127.0.0.1")).unwrap();
        url.set_port(Some(listener.local_addr().unwrap().port()))
            .unwrap();
        let (up, watcher) = watch::channel(true);
        let turned_away = Arc::new(AtomicUsize::new(0));
        let counted = turned_away.clone();
        let freeze: Arc<Mutex<Option<Vec<u8>>>> = Arc::new(Mutex::new(None));
        let frozen = Arc::new(AtomicUsize::new(0));
        let (armed, froze) = (freeze.clone(), frozen.clone());
        tokio::spawn(async move {
            loop {
                let Ok((client, _)) = listener.accept().await else {
                    return;
                };
                if !*watcher.borrow() {
                    counted.fetch_add(1, Ordering::SeqCst);
                    continue;
                }
                let upstream = upstream.clone();
                let watcher = watcher.clone();
                let (armed, froze) = (armed.clone(), froze.clone());
                tokio::spawn(async move {
                    let Ok(server) = TcpStream::connect(upstream).await else {
                        return;
                    };
                    relay(client, server, watcher, armed, froze).await;
                });
            }
        });
        FlakyPostgres {
            url: url.to_string(),
            up,
            turned_away,
            freeze,
            frozen,
        }
    }

    // The next request whose bytes contain `needle` reaches PostgreSQL, and its answer never
    // comes while the connection stays open, as when the server failed over right after it.
    pub fn freeze_the_answer_to(&self, needle: &[u8]) {
        *self.freeze.lock().unwrap() = Some(needle.to_vec());
    }

    pub fn frozen(&self) -> usize {
        self.frozen.load(Ordering::SeqCst)
    }

    pub fn cut(&self) {
        self.up.send_replace(false);
    }

    pub fn restore(&self) {
        self.up.send_replace(true);
    }

    pub fn turned_away(&self) -> usize {
        self.turned_away.load(Ordering::SeqCst)
    }
}

async fn relay(
    client: TcpStream,
    server: TcpStream,
    mut watcher: watch::Receiver<bool>,
    freeze: Arc<Mutex<Option<Vec<u8>>>>,
    frozen: Arc<AtomicUsize>,
) {
    let (mut from_client, mut to_client) = client.into_split();
    let (mut from_server, mut to_server) = server.into_split();
    let silent = Arc::new(AtomicBool::new(false));
    let upstream = {
        let silent = silent.clone();
        async move {
            let mut buf = [0_u8; 16 * 1024];
            while let Ok(n) = from_client.read(&mut buf).await {
                let chunk = buf.get(..n).unwrap_or_default();
                {
                    let mut armed = freeze.lock().unwrap();
                    if armed
                        .as_ref()
                        .is_some_and(|needle| chunk.windows(needle.len()).any(|w| w == needle))
                    {
                        *armed = None;
                        silent.store(true, Ordering::SeqCst);
                        frozen.fetch_add(1, Ordering::SeqCst);
                    }
                }
                if n == 0 || to_server.write_all(chunk).await.is_err() {
                    return;
                }
            }
        }
    };
    let downstream = async move {
        let mut buf = [0_u8; 16 * 1024];
        while let Ok(n) = from_server.read(&mut buf).await {
            if silent.load(Ordering::SeqCst) {
                std::future::pending::<()>().await;
            }
            if n == 0
                || to_client
                    .write_all(buf.get(..n).unwrap_or_default())
                    .await
                    .is_err()
            {
                return;
            }
        }
    };
    tokio::select! {
        () = upstream => {}
        () = downstream => {}
        _ = watcher.wait_for(|up| !*up) => {}
    }
}
