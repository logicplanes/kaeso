use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use futures::future::BoxFuture;
use kaeso_server::jobs::{Job, JobError, Ran, run_once};
use kaeso_server::state::AppState;
use tokio::sync::watch;

use super::{Stores, env_through, within};

static OPEN: OnceLock<watch::Sender<bool>> = OnceLock::new();
static STARTED: AtomicUsize = AtomicUsize::new(0);

fn open() -> &'static watch::Sender<bool> {
    OPEN.get_or_init(|| watch::channel(false).0)
}

fn held_until_opened(_: AppState) -> BoxFuture<'static, Result<Ran, JobError>> {
    Box::pin(async {
        STARTED.fetch_add(1, Ordering::SeqCst);
        let _ = open().subscribe().wait_for(|o| *o).await;
        Ok(Ran::worked("held"))
    })
}

const HELD: Job = Job {
    name: "held",
    every: Duration::from_secs(60),
    lock: 900,
    run: held_until_opened,
};

// PostgreSQL ends the session that holds a job's lock (a restart, a failover, a network cut):
// the lock is free for another gateway, and the gateway whose job lost it neither hangs nor
// keeps the lock.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_job_whose_lock_session_ends_mid_run_frees_the_lock_and_never_hangs() {
    let stores = Stores::start().await;
    let env = env_through(&stores, &[]).await;
    let state = env.app.state.clone();
    let first = {
        let state = state.clone();
        tokio::spawn(async move { run_once(&state, HELD).await })
    };
    crate::common::eventually("the first run holds the lock", || async {
        STARTED.load(Ordering::SeqCst) == 1
    })
    .await;
    assert!(
        run_once(&state, HELD).await.unwrap().is_none(),
        "the lock is held"
    );
    stores.postgres.break_open_connections();
    let second = {
        let state = state.clone();
        tokio::spawn(async move {
            loop {
                match run_once(&state, HELD).await {
                    // Until PostgreSQL has noticed that the session is gone.
                    Ok(None) => tokio::time::sleep(Duration::from_millis(10)).await,
                    ran => break ran,
                }
            }
        })
    };
    crate::common::eventually("another run takes the freed lock", || async {
        STARTED.load(Ordering::SeqCst) == 2
    })
    .await;
    open().send_replace(true);
    let _ = within(Duration::from_secs(10), "the first run", first)
        .await
        .unwrap();
    assert!(
        within(Duration::from_secs(10), "the second run", second)
            .await
            .unwrap()
            .unwrap()
            .is_some()
    );
    assert!(
        within(
            Duration::from_secs(10),
            "a third run",
            run_once(&state, HELD)
        )
        .await
        .unwrap()
        .is_some(),
        "no lock was left behind"
    );
}
