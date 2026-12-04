use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Notify, watch};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Pass,
    Refuse,
    Pause,
    Delay(Duration),
    Trickle { bytes: usize, every: Duration },
}

#[derive(Default)]
struct Counters {
    accepted: AtomicUsize,
    turned_away: AtomicUsize,
    open: AtomicUsize,
    broken: AtomicUsize,
    holding: AtomicUsize,
    stalled: AtomicUsize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lose {
    // The connection breaks when the server's first byte after the request arrives, so the server
    // did the work and the client never hears about it.
    Break,
    // The answer never comes and the connection stays open.
    Freeze,
    // The proxy passes the request on and then stops reading what the client sends, as a server
    // that hangs does: its receive window closes and stays closed.
    Stall,
}

// What happens once the client has sent bytes containing `needle`.
struct LostAnswer {
    needle: Vec<u8>,
    remaining: usize,
    lose: Lose,
}

struct Shared {
    mode: watch::Sender<Mode>,
    counters: Counters,
    lose_answers: Mutex<Vec<LostAnswer>>,
    lost: AtomicUsize,
    lost_notify: Notify,
    break_all: watch::Sender<u64>,
    // Connections numbered below this hold every byte for good, as connections to a server
    // that failed over do while new ones reach its replacement.
    frozen_below: watch::Sender<u64>,
    next_connection: std::sync::atomic::AtomicU64,
}

pub struct FaultProxy {
    pub addr: SocketAddr,
    upstream: String,
    shared: Arc<Shared>,
    stopped: Arc<AtomicBool>,
}

impl FaultProxy {
    pub async fn start(upstream: &str) -> FaultProxy {
        let target = host_port(upstream);
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .unwrap_or_else(|e| panic!("fault proxy: cannot bind: {e}"));
        let addr = listener
            .local_addr()
            .unwrap_or_else(|e| panic!("fault proxy: no address: {e}"));
        let (mode, _) = watch::channel(Mode::Pass);
        let (break_all, _) = watch::channel(0);
        let (frozen_below, _) = watch::channel(0);
        let shared = Arc::new(Shared {
            mode,
            counters: Counters::default(),
            lose_answers: Mutex::new(Vec::new()),
            lost: AtomicUsize::new(0),
            lost_notify: Notify::new(),
            break_all,
            frozen_below,
            next_connection: std::sync::atomic::AtomicU64::new(0),
        });
        let stopped = Arc::new(AtomicBool::new(false));
        let (s, t, stop) = (shared.clone(), target.clone(), stopped.clone());
        tokio::spawn(async move {
            loop {
                let Ok((client, _)) = listener.accept().await else {
                    return;
                };
                if stop.load(Ordering::SeqCst) {
                    return;
                }
                s.counters.accepted.fetch_add(1, Ordering::SeqCst);
                if *s.mode.borrow() == Mode::Refuse {
                    s.counters.turned_away.fetch_add(1, Ordering::SeqCst);
                    drop(client);
                    continue;
                }
                let (s, t) = (s.clone(), t.clone());
                tokio::spawn(async move { serve(s, client, t).await });
            }
        });
        FaultProxy {
            addr,
            upstream: target,
            shared,
            stopped,
        }
    }

    pub fn url(&self, url: &str) -> String {
        match url::Url::parse(url) {
            Ok(mut u) if u.host_str().is_some() => {
                let _ = u.set_host(Some("127.0.0.1"));
                let _ = u.set_port(Some(self.addr.port()));
                let s = u.to_string();
                // `Url` adds a `/` to a URL without a path; settings compare the rest as written.
                if url.ends_with('/') || u.path() != "/" {
                    s
                } else {
                    s.trim_end_matches('/').to_owned()
                }
            }
            _ => self.addr.to_string(),
        }
    }

    pub fn upstream(&self) -> &str {
        &self.upstream
    }

    pub fn mode(&self) -> Mode {
        *self.shared.mode.borrow()
    }

    pub fn set(&self, mode: Mode) {
        self.shared.mode.send_replace(mode);
    }

    pub fn pass(&self) {
        self.set(Mode::Pass);
    }

    pub fn refuse(&self) {
        self.set(Mode::Refuse);
    }

    pub fn pause(&self) {
        self.set(Mode::Pause);
    }

    pub fn delay(&self, by: Duration) {
        self.set(Mode::Delay(by));
    }

    pub fn trickle(&self, bytes: usize, every: Duration) {
        self.set(Mode::Trickle { bytes, every });
    }

    pub fn break_open_connections(&self) {
        self.shared.break_all.send_modify(|n| *n += 1);
    }

    pub fn freeze_open_connections(&self) {
        let next = self.shared.next_connection.load(Ordering::SeqCst);
        self.shared.frozen_below.send_replace(next);
    }

    pub fn lose_answers_to(&self, needle: impl Into<Vec<u8>>, times: usize) {
        self.shared
            .lose_answers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(LostAnswer {
                needle: needle.into(),
                remaining: times,
                lose: Lose::Break,
            });
    }

    pub fn freeze_answers_to(&self, needle: impl Into<Vec<u8>>, times: usize) {
        self.shared
            .lose_answers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(LostAnswer {
                needle: needle.into(),
                remaining: times,
                lose: Lose::Freeze,
            });
    }

    pub fn stall_after(&self, needle: impl Into<Vec<u8>>, times: usize) {
        self.shared
            .lose_answers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(LostAnswer {
                needle: needle.into(),
                remaining: times,
                lose: Lose::Stall,
            });
    }

    pub async fn wait_for_lost_answers(&self, n: usize) {
        loop {
            let notified = self.shared.lost_notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if self.shared.lost.load(Ordering::SeqCst) >= n {
                return;
            }
            notified.await;
        }
    }

    pub fn lost_answers(&self) -> usize {
        self.shared.lost.load(Ordering::SeqCst)
    }

    pub fn accepted(&self) -> usize {
        self.shared.counters.accepted.load(Ordering::SeqCst)
    }

    pub fn turned_away(&self) -> usize {
        self.shared.counters.turned_away.load(Ordering::SeqCst)
    }

    pub fn open(&self) -> usize {
        self.shared.counters.open.load(Ordering::SeqCst)
    }

    pub fn holding(&self) -> usize {
        self.shared.counters.holding.load(Ordering::SeqCst)
    }

    pub fn broken(&self) -> usize {
        self.shared.counters.broken.load(Ordering::SeqCst)
    }

    pub fn stalled(&self) -> usize {
        self.shared.counters.stalled.load(Ordering::SeqCst)
    }
}

impl Drop for FaultProxy {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.shared.mode.send_replace(Mode::Refuse);
    }
}

fn host_port(upstream: &str) -> String {
    match url::Url::parse(upstream) {
        Ok(u) if u.host_str().is_some() => format!(
            "{}:{}",
            u.host_str().unwrap_or("127.0.0.1"),
            u.port_or_known_default().unwrap_or(80)
        ),
        _ => upstream.to_owned(),
    }
}

struct Open(Arc<Shared>);

impl Drop for Open {
    fn drop(&mut self) {
        self.0.counters.open.fetch_sub(1, Ordering::SeqCst);
    }
}

async fn serve(shared: Arc<Shared>, client: TcpStream, upstream: String) {
    let number = shared.next_connection.fetch_add(1, Ordering::SeqCst);
    shared.counters.open.fetch_add(1, Ordering::SeqCst);
    let _open = Open(shared.clone());
    let mut mode = shared.mode.subscribe();
    let mut broken = shared.break_all.subscribe();
    broken.mark_unchanged();
    // A paused proxy holds a new connection before it reaches the server, as a server that
    // accepts but never answers.
    if !flowing(&mut mode).await {
        shared.counters.broken.fetch_add(1, Ordering::SeqCst);
        return;
    }
    let Ok(server) = TcpStream::connect(&upstream).await else {
        return;
    };
    let _ = client.set_nodelay(true);
    let _ = server.set_nodelay(true);
    let (mut from_client, mut to_client) = client.into_split();
    let (mut from_server, mut to_server) = server.into_split();
    let asked = Arc::new(Mutex::new(Vec::<u8>::new()));
    let lose_next: Arc<std::sync::atomic::AtomicU8> =
        Arc::new(std::sync::atomic::AtomicU8::new(LOSE_NONE));
    let up = {
        let (shared, asked, lose_next) = (shared.clone(), asked.clone(), lose_next.clone());
        let mut mode = shared.mode.subscribe();
        let mut frozen = shared.frozen_below.subscribe();
        async move {
            let mut buf = vec![0_u8; 16 * 1024];
            loop {
                let n = match from_client.read(&mut buf).await {
                    Ok(0) | Err(_) => {
                        let _ = flowing(&mut mode).await;
                        return;
                    }
                    Ok(n) => n,
                };
                let chunk = buf.get(..n).unwrap_or_default();
                let lose = loses_answer(&shared, &asked, chunk);
                match lose {
                    Some(Lose::Break) => lose_next.store(LOSE_BREAK, Ordering::SeqCst),
                    Some(Lose::Freeze) => lose_next.store(LOSE_FREEZE, Ordering::SeqCst),
                    Some(Lose::Stall) | None => {}
                }
                thaw(&mut frozen, number).await;
                if !held_while_paused(&shared, pace(&mut mode)).await
                    || to_server.write_all(chunk).await.is_err()
                {
                    return;
                }
                if lose == Some(Lose::Stall) {
                    shared.counters.stalled.fetch_add(1, Ordering::SeqCst);
                    std::future::pending::<()>().await;
                }
            }
        }
    };
    let down = {
        let shared = shared.clone();
        let mut mode = shared.mode.subscribe();
        let mut frozen = shared.frozen_below.subscribe();
        async move {
            let mut buf = vec![0_u8; 16 * 1024];
            loop {
                let n = match from_server.read(&mut buf).await {
                    Ok(0) | Err(_) => {
                        let _ = flowing(&mut mode).await;
                        return;
                    }
                    Ok(n) => n,
                };
                let lose = lose_next.swap(LOSE_NONE, Ordering::SeqCst);
                if lose != LOSE_NONE {
                    shared.lost.fetch_add(1, Ordering::SeqCst);
                    shared.lost_notify.notify_waiters();
                    if lose == LOSE_FREEZE {
                        std::future::pending::<()>().await;
                    }
                    shared.counters.broken.fetch_add(1, Ordering::SeqCst);
                    return;
                }
                let chunk = buf.get(..n).unwrap_or_default();
                thaw(&mut frozen, number).await;
                if !held_while_paused(&shared, write_paced(&mut mode, &mut to_client, chunk)).await
                {
                    return;
                }
            }
        }
    };
    let refused = {
        let mut mode = shared.mode.subscribe();
        async move {
            let _ = mode.wait_for(|m| *m == Mode::Refuse).await;
        }
    };
    tokio::select! {
        () = up => {}
        () = down => {}
        () = refused => { shared.counters.broken.fetch_add(1, Ordering::SeqCst); }
        _ = broken.changed() => { shared.counters.broken.fetch_add(1, Ordering::SeqCst); }
    }
}

const LOSE_NONE: u8 = 0;
const LOSE_BREAK: u8 = 1;
const LOSE_FREEZE: u8 = 2;

// Notes what the client sent on this connection; once it holds a needle that still has answers
// to lose, takes one from it and says what happens.
fn loses_answer(shared: &Shared, asked: &Mutex<Vec<u8>>, chunk: &[u8]) -> Option<Lose> {
    let mut wanted = shared
        .lose_answers
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if wanted.iter().all(|w| w.remaining == 0) {
        return None;
    }
    let mut seen = asked.lock().unwrap_or_else(PoisonError::into_inner);
    seen.extend_from_slice(chunk);
    let hit = wanted
        .iter_mut()
        .find(|w| w.remaining > 0 && contains(&seen, &w.needle))?;
    hit.remaining -= 1;
    seen.clear();
    Some(hit.lose)
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

async fn held_while_paused(shared: &Shared, work: impl std::future::Future<Output = bool>) -> bool {
    let paused = *shared.mode.borrow() == Mode::Pause;
    if paused {
        shared.counters.holding.fetch_add(1, Ordering::SeqCst);
    }
    let out = work.await;
    if paused {
        shared.counters.holding.fetch_sub(1, Ordering::SeqCst);
    }
    out
}

// Never returns for a frozen connection.
async fn thaw(frozen: &mut watch::Receiver<u64>, number: u64) {
    if number < *frozen.borrow() {
        std::future::pending::<()>().await;
    }
}

// Waits while the proxy is paused; false once it refuses.
async fn flowing(mode: &mut watch::Receiver<Mode>) -> bool {
    match mode.wait_for(|m| *m != Mode::Pause).await {
        Ok(m) => *m != Mode::Refuse,
        Err(_) => false,
    }
}

async fn pace(mode: &mut watch::Receiver<Mode>) -> bool {
    if !flowing(mode).await {
        return false;
    }
    let current = *mode.borrow();
    if let Mode::Delay(d) = current {
        tokio::time::sleep(d).await;
    }
    true
}

async fn write_paced(
    mode: &mut watch::Receiver<Mode>,
    to: &mut tokio::net::tcp::OwnedWriteHalf,
    chunk: &[u8],
) -> bool {
    let mut rest = chunk;
    while !rest.is_empty() {
        if !flowing(mode).await {
            return false;
        }
        let current = *mode.borrow();
        let take = match current {
            Mode::Delay(d) => {
                tokio::time::sleep(d).await;
                rest.len()
            }
            Mode::Trickle { bytes, every } => {
                tokio::time::sleep(every).await;
                bytes.clamp(1, rest.len())
            }
            _ => rest.len(),
        };
        let (now, later) = rest.split_at(take);
        if to.write_all(now).await.is_err() {
            return false;
        }
        rest = later;
    }
    true
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    async fn echo() -> SocketAddr {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                tokio::spawn(async move {
                    let mut buf = [0_u8; 1024];
                    while let Ok(n) = s.read(&mut buf).await {
                        if n == 0 || s.write_all(&buf[..n]).await.is_err() {
                            return;
                        }
                    }
                });
            }
        });
        addr
    }

    async fn ask(addr: SocketAddr, what: &[u8]) -> std::io::Result<Vec<u8>> {
        let mut s = TcpStream::connect(addr).await?;
        s.write_all(what).await?;
        let mut got = vec![0_u8; what.len()];
        s.read_exact(&mut got).await?;
        Ok(got)
    }

    #[tokio::test]
    async fn passes_holds_refuses_and_loses_answers() {
        let proxy = FaultProxy::start(&echo().await.to_string()).await;
        assert_eq!(ask(proxy.addr, b"hello").await.unwrap(), b"hello");

        proxy.pause();
        let mut held = tokio::spawn(ask(proxy.addr, b"later"));
        assert!(
            tokio::time::timeout(Duration::from_millis(50), &mut held)
                .await
                .is_err(),
            "a paused proxy answers nothing"
        );
        proxy.pass();
        assert_eq!(held.await.unwrap().unwrap(), b"later");

        proxy.refuse();
        assert!(ask(proxy.addr, b"no").await.is_err());
        assert_eq!(proxy.turned_away(), 1);
        proxy.pass();

        proxy.lose_answers_to(*b"INSERT", 1);
        assert!(ask(proxy.addr, b"INSERT 1").await.is_err());
        assert_eq!(proxy.lost_answers(), 1);
        assert_eq!(ask(proxy.addr, b"INSERT 2").await.unwrap(), b"INSERT 2");
    }

    #[tokio::test]
    async fn a_stalled_connection_takes_in_nothing_after_the_request_and_new_ones_pass() {
        let proxy = FaultProxy::start(&echo().await.to_string()).await;
        proxy.stall_after(*b"BIG", 1);
        let mut stalled = TcpStream::connect(proxy.addr).await.unwrap();
        stalled.write_all(b"BIG").await.unwrap();
        let mut echoed = [0_u8; 3];
        stalled.read_exact(&mut echoed).await.unwrap();
        assert_eq!(&echoed, b"BIG", "the request itself reaches the server");
        assert_eq!(proxy.stalled(), 1);
        let more = vec![b'x'; 64 * 1024 * 1024];
        assert!(
            tokio::time::timeout(Duration::from_millis(500), stalled.write_all(&more))
                .await
                .is_err(),
            "nothing more is taken in"
        );
        assert_eq!(ask(proxy.addr, b"BIG again").await.unwrap(), b"BIG again");
    }

    #[tokio::test]
    async fn trickles_answers_and_breaks_open_connections() {
        let proxy = FaultProxy::start(&echo().await.to_string()).await;
        proxy.trickle(2, Duration::from_millis(5));
        assert_eq!(ask(proxy.addr, b"slowly").await.unwrap(), b"slowly");
        proxy.pass();

        let mut open = TcpStream::connect(proxy.addr).await.unwrap();
        open.write_all(b"x").await.unwrap();
        let mut one = [0_u8; 1];
        open.read_exact(&mut one).await.unwrap();
        proxy.break_open_connections();
        let mut rest = Vec::new();
        assert_eq!(open.read_to_end(&mut rest).await.unwrap_or(0), 0);

        let mut old = TcpStream::connect(proxy.addr).await.unwrap();
        old.write_all(b"a").await.unwrap();
        old.read_exact(&mut one).await.unwrap();
        proxy.freeze_open_connections();
        old.write_all(b"b").await.unwrap();
        assert!(
            tokio::time::timeout(Duration::from_millis(50), old.read_exact(&mut one))
                .await
                .is_err(),
            "a frozen connection answers nothing"
        );
        assert_eq!(ask(proxy.addr, b"new").await.unwrap(), b"new");
        assert_eq!(
            proxy.url("postgres://u:p@db.example.com:5432/kaeso"),
            format!("postgres://u:p@127.0.0.1:{}/kaeso", proxy.addr.port())
        );
    }
}
