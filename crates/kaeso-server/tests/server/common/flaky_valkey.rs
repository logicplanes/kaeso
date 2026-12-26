use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

pub struct FlakyValkey {
    pub url: String,
    up: watch::Sender<bool>,
    unanswered: Unanswered,
    refused: Refused,
}

// What the commands that never reach Valkey name.
type Refused = Arc<Mutex<Option<String>>>;

// What the command that gets no answer names, until it was sent.
type Unanswered = Arc<Mutex<Option<String>>>;

impl FlakyValkey {
    pub async fn start() -> FlakyValkey {
        let upstream = kaeso_testkit::services::valkey_url();
        let upstream = upstream.trim_start_matches("redis://").to_owned();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr: SocketAddr = listener.local_addr().unwrap();
        let (up, watcher) = watch::channel(true);
        let unanswered = Unanswered::default();
        let armed = unanswered.clone();
        let refused = Refused::default();
        let refusing = refused.clone();
        tokio::spawn(async move {
            loop {
                let Ok((client, _)) = listener.accept().await else {
                    return;
                };
                if !*watcher.borrow() {
                    continue;
                }
                let upstream = upstream.clone();
                let watcher = watcher.clone();
                let armed = armed.clone();
                let refusing = refusing.clone();
                tokio::spawn(async move {
                    let Ok(server) = TcpStream::connect(upstream).await else {
                        return;
                    };
                    relay(client, server, watcher, armed, refusing).await;
                });
            }
        });
        FlakyValkey {
            url: format!("redis://{addr}"),
            up,
            unanswered,
            refused,
        }
    }

    pub fn cut(&self) {
        self.up.send_replace(false);
    }

    pub fn restore(&self) {
        self.up.send_replace(true);
    }

    /// From now on, no command that names `part` reaches Valkey: its connection ends.
    pub fn refuse(&self, part: &str) {
        *self.refused.lock().unwrap() = Some(part.to_owned());
    }

    /// Valkey runs the next command that names `part`, but its connection ends without the answer.
    /// The gateway sends commands of its own at any time, such as a PING, and those are answered.
    pub fn drop_reply_to(&self, part: &str) {
        *self.unanswered.lock().unwrap() = Some(part.to_owned());
    }
}

async fn relay(
    client: TcpStream,
    server: TcpStream,
    mut watcher: watch::Receiver<bool>,
    unanswered: Unanswered,
    refused: Refused,
) {
    let (mut from_client, mut to_client) = client.into_split();
    let (mut from_server, mut to_server) = server.into_split();
    let (silent, silenced) = watch::channel(false);
    let upstream = async move {
        let mut buf = [0_u8; 16 * 1024];
        while let Ok(n) = from_client.read(&mut buf).await {
            if names(&buf[..n], &unanswered) {
                silent.send_replace(true);
            }
            let refuses =
                |part: &String| buf[..n].windows(part.len()).any(|w| w == part.as_bytes());
            if refused.lock().unwrap().as_ref().is_some_and(refuses) {
                return;
            }
            if n == 0 || to_server.write_all(&buf[..n]).await.is_err() {
                return;
            }
        }
    };
    let downstream = async move {
        let mut buf = [0_u8; 16 * 1024];
        while let Ok(n) = from_server.read(&mut buf).await {
            if n == 0 || *silenced.borrow() {
                return;
            }
            if to_client.write_all(&buf[..n]).await.is_err() {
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

fn names(sent: &[u8], unanswered: &Unanswered) -> bool {
    unanswered
        .lock()
        .unwrap()
        .take_if(|part| sent.windows(part.len()).any(|w| w == part.as_bytes()))
        .is_some()
}
