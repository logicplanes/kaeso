use std::path::PathBuf;
use std::time::Duration;

use axum::http::StatusCode;
use uuid::Uuid;

use super::{Isolated, env, usage_requests};
use crate::common::v1::{call_app, messages};

struct Spool(PathBuf);

impl Spool {
    fn new() -> Spool {
        Spool(std::env::temp_dir().join(format!("kaeso-stability-spool-{}", Uuid::now_v7())))
    }

    fn path(&self) -> &str {
        self.0.to_str().unwrap()
    }

    // Lines in every file of the spool and the folders in it.
    fn lines(&self) -> usize {
        let mut lines = 0;
        let mut dirs = vec![self.0.clone()];
        while let Some(dir) = dirs.pop() {
            let Ok(entries) = std::fs::read_dir(dir) else {
                continue;
            };
            for path in entries.map(|e| e.unwrap().path()) {
                if path.is_dir() {
                    dirs.push(path);
                } else if path.extension().is_some_and(|e| e == "jsonl") {
                    lines += std::fs::read_to_string(&path)
                        .unwrap_or_default()
                        .lines()
                        .count();
                }
            }
        }
        lines
    }
}

impl Drop for Spool {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// Polls without failing, so a gateway that keeps nothing fails on the usage it lost below.
async fn until(bound: Duration, mut check: impl AsyncFnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + bound;
    while !check().await && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

// A gateway killed by SIGKILL or the kernel's OOM killer does no shutdown work: the usage it
// counted since its last write to PostgreSQL is only in its memory and its journal.
#[tokio::test]
async fn usage_a_killed_gateway_counted_but_had_not_written_is_written_once_by_the_next() {
    let spool = Spool::new();
    let spooling = [("KAESO_USAGE_SPOOL_DIR", spool.path())];
    let env = env(&spooling).await;
    let mut killed = Isolated::beside(&env).await;
    for text in ["One", "Two", "Three"] {
        let (app, key) = (killed.app.clone(), env.key.clone());
        let answer = killed
            .spawn(async move {
                call_app(
                    &app,
                    "/v1/messages",
                    Some(&key),
                    true,
                    Some(messages("claude-haiku-4-5", text)),
                )
                .await
                .status
            })
            .await
            .unwrap();
        assert_eq!(answer, StatusCode::OK);
    }
    killed.app.state.in_flight.settled().await;
    until(Duration::from_secs(5), async || spool.lines() >= 3).await;
    killed.crash();
    assert_eq!(usage_requests(&env).await, 0, "written before the kill");

    let next = env.app.second_instance_with(&env.services, &spooling).await;
    // The killed gateway lets go of its journal as its runtime winds down.
    until(Duration::from_secs(5), async || {
        kaeso_server::services::usage::spool::replay(&next.state).await > 0
    })
    .await;
    kaeso_server::services::usage::flush(&next.state)
        .await
        .unwrap();
    assert_eq!(
        usage_requests(&env).await,
        3,
        "the usage the killed gateway counted, once"
    );
    assert_eq!(spool.lines(), 0, "its journal is gone once it is written");

    let after = env.app.second_instance_with(&env.services, &spooling).await;
    assert_eq!(
        kaeso_server::services::usage::spool::replay(&after.state).await,
        0
    );
    assert_eq!(usage_requests(&env).await, 3);
}
