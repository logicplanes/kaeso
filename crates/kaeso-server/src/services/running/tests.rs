use std::time::{Duration, Instant};

use kaeso_core::id::RequestId;
use uuid::Uuid;

use super::*;
use crate::model_api::hooks::Caller;
use crate::model_api::pipeline::blank_outcome;

fn outcome(org: Uuid, project: Uuid) -> Outcome {
    let mut o = blank_outcome(RequestId::new());
    o.caller = Some(Caller {
        org_id: org,
        project_id: project,
        key_id: Some(Uuid::now_v7()),
        user_id: Some(Uuid::now_v7()),
        service_account_id: None,
    });
    o.started_at = OffsetDateTime::now_utc();
    o.user_agent = Some("claude-cli/2.1.30 (external, cli)".into());
    o
}

fn ids(snaps: &[Snap]) -> Vec<Uuid> {
    snaps.iter().map(|s| s.id).collect()
}

#[test]
fn a_request_is_running_until_its_live_is_dropped_and_then_says_how_it_ended() {
    let running = Running::default();
    let _watcher = running.watch();
    let (org, project) = (Uuid::now_v7(), Uuid::now_v7());
    let o = outcome(org, project);
    let started = Instant::now();
    let live = running.start(&o, started).unwrap();
    let now = started + Duration::from_millis(1500);
    let snaps = running.project(org, project, now);
    assert_eq!(ids(&snaps), [o.request_id.uuid()]);
    let s = &snaps[0];
    assert_eq!(
        (s.phase, s.tries, s.status, s.elapsed_ms),
        (Phase::Starting, 0, None, 1500)
    );
    assert_eq!(
        (
            s.client.as_str(),
            s.client_name.as_deref(),
            s.client_version.as_deref()
        ),
        ("claude-code", Some("Claude Code"), Some("2.1.30"))
    );
    assert!(!running.is_empty());

    live.end(200);
    assert!(running.is_empty());
    let snaps = running.project(org, project, Instant::now());
    assert_eq!(snaps.len(), 1);
    assert_eq!(snaps[0].status, Some(200));
    assert!(snaps[0].ended() && snaps[0].duration_ms.is_some());
}

#[test]
fn a_request_dropped_without_an_end_counts_as_the_app_leaving() {
    let running = Running::default();
    let _watcher = running.watch();
    let (org, project) = (Uuid::now_v7(), Uuid::now_v7());
    drop(running.start(&outcome(org, project), Instant::now()));
    let snaps = running.project(org, project, Instant::now());
    assert_eq!(snaps[0].status, Some(499));
    assert!(running.is_empty());
}

#[test]
fn a_request_without_a_caller_belongs_to_no_project() {
    let running = Running::default();
    assert!(
        running
            .start(&blank_outcome(RequestId::new()), Instant::now())
            .is_none()
    );
    assert!(running.is_empty());
}

#[test]
fn ended_requests_are_forgotten_after_a_while_and_never_pile_up() {
    let running = Running::default();
    let _watcher = running.watch();
    let (org, project) = (Uuid::now_v7(), Uuid::now_v7());
    let started = Instant::now();
    for _ in 0..(ENDED_PER_SHARD * SHARDS + 500) {
        running
            .start(&outcome(org, project), started)
            .unwrap()
            .end(200);
    }
    let kept = running.project(org, project, Instant::now()).len();
    assert!(kept <= ENDED_PER_SHARD * SHARDS, "{kept}");
    let later = Instant::now() + ENDED_FOR + Duration::from_secs(1);
    assert!(running.project(org, project, later).is_empty());
    assert!(running.projects(later).is_empty());
}

#[test]
fn ended_requests_are_kept_only_while_a_console_watches_here_or_elsewhere() {
    let running = Running::default();
    let (org, project) = (Uuid::now_v7(), Uuid::now_v7());
    let end = |running: &Running| {
        running
            .start(&outcome(org, project), Instant::now())
            .unwrap()
            .end(200)
    };
    end(&running);
    assert!(running.project(org, project, Instant::now()).is_empty());
    assert!(running.projects(Instant::now()).is_empty());

    let watcher = running.watch();
    end(&running);
    assert_eq!(running.project(org, project, Instant::now()).len(), 1);
    drop(watcher);
    end(&running);
    assert_eq!(running.project(org, project, Instant::now()).len(), 1);

    running.watched_elsewhere(true);
    end(&running);
    assert_eq!(running.project(org, project, Instant::now()).len(), 2);
    running.watched_elsewhere(false);
    end(&running);
    assert_eq!(running.project(org, project, Instant::now()).len(), 2);
}

#[test]
fn a_project_sees_only_its_own_requests_newest_first() {
    let running = Running::default();
    let (org, project, other) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    let mut first = outcome(org, project);
    first.started_at -= time::Duration::seconds(5);
    let second = outcome(org, project);
    let elsewhere = outcome(org, other);
    let lives = [
        running.start(&first, Instant::now()),
        running.start(&second, Instant::now()),
        running.start(&elsewhere, Instant::now()),
    ];
    assert_eq!(
        ids(&running.project(org, project, Instant::now())),
        [second.request_id.uuid(), first.request_id.uuid()]
    );
    assert!(
        running
            .project(Uuid::now_v7(), project, Instant::now())
            .is_empty()
    );
    assert_eq!(
        running.projects(Instant::now()),
        HashSet::from([(org, project), (org, other)])
    );
    drop(lives);
}

#[test]
fn a_request_tells_its_phases_tries_and_output_as_it_goes() {
    let running = Running::default();
    let (org, project) = (Uuid::now_v7(), Uuid::now_v7());
    let mut o = outcome(org, project);
    let started = Instant::now();
    let live = running.start(&o, started).unwrap();
    o.requested_model = Some("fast".into());
    o.alias = Some("fast".into());
    o.model_id = Some("claude-haiku-4-5".into());
    o.provider = Some("anthropic");
    o.stream = true;
    live.sending(&o, Phase::Waiting, 1200);
    live.streaming(Phase::Waiting);
    live.first_output(started + Duration::from_millis(340));
    live.streaming(Phase::Thinking);
    live.output_tokens(41);
    let s = running.project(org, project, Instant::now()).remove(0);
    assert_eq!(s.phase, Phase::Thinking);
    assert_eq!(
        (s.tries, s.first_output_ms, s.input_tokens, s.output_tokens),
        (1, Some(340), Some(1200), 41)
    );
    assert_eq!(s.model.as_deref(), Some("claude-haiku-4-5"));
    assert_eq!(s.provider.as_deref(), Some("anthropic"));
    assert_eq!(s.alias.as_deref(), Some("fast"));
    assert!(s.stream);
    let look = s.look();

    live.output_tokens(90);
    let s = running.project(org, project, Instant::now()).remove(0);
    assert_eq!(
        (s.output_tokens, s.look()),
        (90, look),
        "progress alone keeps the look"
    );

    o.custom_provider = Some("local".into());
    o.model_id = Some("qwen-3".into());
    live.sending(&o, Phase::FallingBack, 1200);
    let s = running.project(org, project, Instant::now()).remove(0);
    assert_eq!(
        (s.phase, s.tries, s.first_output_ms, s.output_tokens),
        (Phase::FallingBack, 2, None, 0)
    );
    assert_eq!(s.provider.as_deref(), Some("local"));
    assert_ne!(s.look(), look);
}

#[test]
fn watchers_are_capped_and_counted_back_when_they_leave() {
    let running = Running::default();
    let all: Vec<_> = (0..MAX_WATCHERS)
        .map(|_| running.watch().unwrap())
        .collect();
    assert!(running.watch().is_none());
    drop(all);
    assert!(running.watch().is_some());
}

#[test]
fn phases_survive_their_number() {
    for p in Phase::ALL {
        assert_eq!(Phase::of(p as u8), p);
    }
    assert_eq!(Phase::of(200), Phase::Starting);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn requests_from_many_threads_at_once_all_leave() {
    let running = Running::default();
    let (org, project) = (Uuid::now_v7(), Uuid::now_v7());
    let tasks: Vec<_> = (0..64)
        .map(|n| {
            let running = running.clone();
            tokio::spawn(async move {
                for i in 0..200u64 {
                    let live = running
                        .start(&outcome(org, project), Instant::now())
                        .unwrap();
                    live.output_tokens(i);
                    if (n + i) % 3 == 0 {
                        live.end(200);
                    } else {
                        tokio::task::yield_now().await;
                        drop(live);
                    }
                }
            })
        })
        .collect();
    let watcher = {
        let running = running.clone();
        tokio::spawn(async move {
            for _ in 0..200 {
                let _ = running.project(org, project, Instant::now());
                tokio::task::yield_now().await;
            }
        })
    };
    for t in tasks {
        t.await.unwrap();
    }
    watcher.await.unwrap();
    assert!(running.is_empty());
}

#[tokio::test]
async fn a_request_whose_work_panics_leaves() {
    let running = Running::default();
    let _watcher = running.watch();
    let (org, project) = (Uuid::now_v7(), Uuid::now_v7());
    let o = outcome(org, project);
    let held = running.clone();
    let task = tokio::spawn(async move {
        let _live = held.start(&o, Instant::now());
        tokio::task::yield_now().await;
        panic!("a bug in the request's work");
    });
    assert!(task.await.unwrap_err().is_panic());
    assert!(running.is_empty());
    assert_eq!(
        running.project(org, project, Instant::now())[0].status,
        Some(499)
    );
}

#[tokio::test]
async fn a_request_whose_app_hangs_up_leaves() {
    let running = Running::default();
    let (org, project) = (Uuid::now_v7(), Uuid::now_v7());
    let o = outcome(org, project);
    let held = running.clone();
    let (sent, waiting) = tokio::sync::oneshot::channel::<()>();
    let work = tokio::spawn(async move {
        let _live = held.start(&o, Instant::now());
        let _ = sent.send(());
        std::future::pending::<()>().await;
    });
    waiting.await.unwrap();
    assert!(!running.is_empty());
    work.abort();
    assert!(work.await.unwrap_err().is_cancelled());
    assert!(running.is_empty());
}
