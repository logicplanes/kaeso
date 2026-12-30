#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use std::sync::{Arc, Mutex};

use common::*;
use kaeso_update::Version;
use kaeso_update::manifest::{Image, Service};
use kaeso_update::protocol::{Job, JobState, Reason, Step};
use kaeso_updater::files::{Phase, Saved, StateFile, Switched};

const HANDS_OVER: &str = "app.kaeso.hands-over";

fn old(service: &str) -> String {
    format!("{:0<64}", format!("{service}old"))
}

async fn update(world: &World) -> Job {
    let to = Version::parse(TO).unwrap();
    world.engine.begin(JOB.into(), to).unwrap();
    world.finished().await
}

fn behind_caddy(hands_over: Option<&str>) -> Daemon {
    let mut daemon = Daemon::behind_caddy();
    for c in &mut daemon.containers {
        if c.id == old("gateway") {
            c.stop_timeout = Some(40);
            if let Some(seconds) = hands_over {
                c.labels.insert(HANDS_OVER.into(), seconds.into());
            }
        }
    }
    daemon
}

// Whether Caddy turned requests away when each new container started.
fn watched(daemon: &mut Daemon, dir: &std::path::Path) -> Arc<Mutex<Vec<bool>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (flag, saw) = (dir.join("maintenance").join("active"), seen.clone());
    daemon.on_start = Some(Box::new(move || saw.lock().unwrap().push(flag.exists())));
    seen
}

fn stops_of(world: &World, id: &str) -> Vec<String> {
    let daemon = world.daemon.lock().unwrap();
    let of = |path: &String| path.contains(id);
    let stops = daemon.stops.iter().filter(|(path, _)| of(path));
    stops.map(|(_, seconds)| seconds.clone()).collect()
}

fn whole(world: &World) {
    assert_eq!(
        world.names(),
        ["kaeso-console-1", "kaeso-gateway-1", "kaeso-updater-1"]
    );
    assert_eq!(world.running("kaeso-gateway-1").image, "sha256:new-gateway");
    assert_eq!(world.compose(), release_compose(TO));
    assert!(!world.maintenance());
}

#[tokio::test]
async fn the_old_gateway_serves_until_the_new_one_does_and_then_hands_over() {
    let dir = fresh("beside");
    let mut daemon = behind_caddy(Some("600"));
    let turned_away = watched(&mut daemon, &dir);
    let world = World::with(dir, daemon, Releases::standard(), Verifier::default()).await;
    let job = update(&world).await;
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
    whole(&world);
    assert_eq!(*turned_away.lock().unwrap(), [false, false]);
    let new = world.running("kaeso-gateway-1").id;
    let daemon = world.daemon.lock().unwrap();
    assert_eq!(daemon.beside, [1], "the old one ran as the new one started");
    assert_eq!(daemon.signals, [(old("gateway"), "SIGUSR1".to_owned())]);
    let at = |call: String| daemon.calls.iter().position(|c| *c == call).unwrap();
    let stopped = at(format!("POST containers/{}/stop", old("gateway")));
    let looked = at(format!("GET containers/{new}/json"));
    assert!(looked < stopped, "healthy first: {:?}", daemon.calls);
    drop(daemon);
    let waits = ["640".to_owned()];
    assert_eq!(
        stops_of(&world, &old("gateway")),
        waits,
        "its 600 s and the usual 40"
    );
}

#[tokio::test]
async fn a_gateway_that_does_not_know_the_signal_is_stopped_as_usual_once_the_new_one_serves() {
    let world = World::new("beside-older", behind_caddy(None), Verifier::default()).await;
    let job = update(&world).await;
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
    whole(&world);
    assert_eq!(stops_of(&world, &old("gateway")), ["40"]);
    let daemon = world.daemon.lock().unwrap();
    assert_eq!((daemon.beside.clone(), daemon.signals.len()), (vec![1], 0));
}

#[tokio::test]
async fn a_new_gateway_that_does_not_get_healthy_leaves_the_old_one_as_it_was() {
    let mut daemon = behind_caddy(Some("600"));
    let unhealthy = daemon
        .new_health
        .insert("gateway".into(), Health::Unhealthy);
    assert_eq!(unhealthy, None);
    let world = World::new("beside-unhealthy", daemon, Verifier::default()).await;
    let job = update(&world).await;
    assert_eq!(job.state, JobState::RolledBack, "{job:?}");
    assert_eq!(job.reason, Some(Reason::Unhealthy));
    assert_eq!(world.running("kaeso-gateway-1").id, old("gateway"));
    assert_eq!(stops_of(&world, &old("gateway")), Vec::<String>::new());
    assert_eq!(
        world.names(),
        ["kaeso-console-1", "kaeso-gateway-1", "kaeso-updater-1"]
    );
}

#[tokio::test]
async fn every_new_replica_serves_before_an_old_one_hands_over() {
    let mut daemon = behind_caddy(Some("600"));
    daemon.add_gateway_replica(2);
    let world = World::new("beside-replicas", daemon, Verifier::default()).await;
    let job = update(&world).await;
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
    for name in ["kaeso-gateway-1", "kaeso-gateway-2"] {
        assert_eq!(world.running(name).image, "sha256:new-gateway");
    }
    let daemon = world.daemon.lock().unwrap();
    assert_eq!(daemon.beside, [2, 2]);
    assert_eq!(daemon.signals.len(), 2);
}

fn migrating(runs_beside: Option<&str>) -> Releases {
    let mut releases = Releases::standard();
    let shape = Shape {
        postgres: "20261101000000_next",
        runs_beside,
        ..Shape::default()
    };
    releases.add(TO, &shape);
    releases
}

#[tokio::test]
async fn a_release_that_migrates_stops_the_old_gateway_first_unless_that_one_runs_beside_it() {
    let cases = [
        (None, false),
        (Some("40.2.1-rc.1"), false),
        (Some(FROM), true),
        (Some("40.1.9"), true),
    ];
    for (runs_beside, beside) in cases {
        let dir = fresh(&format!("beside-migrates-{runs_beside:?}"));
        let mut daemon = behind_caddy(Some("600"));
        let turned_away = watched(&mut daemon, &dir);
        let releases = migrating(runs_beside);
        let world = World::with(dir, daemon, releases, Verifier::default()).await;
        let job = update(&world).await;
        assert_eq!(job.state, JobState::Succeeded, "{runs_beside:?}: {job:?}");
        whole(&world);
        assert_eq!(*turned_away.lock().unwrap(), [!beside, !beside]);
        let daemon = world.daemon.lock().unwrap();
        let ran = usize::from(beside);
        assert_eq!(
            (daemon.beside.clone(), daemon.signals.len()),
            (vec![ran], ran)
        );
    }
}

#[tokio::test]
async fn an_old_gateway_serves_on_when_the_new_one_migrated_and_failed() {
    let mut daemon = behind_caddy(Some("600"));
    daemon
        .new_health
        .insert("gateway".into(), Health::Unhealthy);
    let dir = fresh("beside-migrated-unhealthy");
    let world = World::with(dir, daemon, migrating(Some(FROM)), Verifier::default()).await;
    let job = update(&world).await;
    assert_eq!(job.state, JobState::NeedsAttention, "{job:?}");
    assert_eq!(job.reason, Some(Reason::Migrated));
    let detail = job.detail.unwrap();
    let says = "the previous ones are kaeso-console-1-previous and kaeso-gateway-1-previous";
    assert!(detail.ends_with(says), "{detail}");
    let new = world.container("kaeso-gateway-1").unwrap();
    assert!(!new.running, "it would get a part of the requests");
    assert_eq!(world.running("kaeso-gateway-1-previous").id, old("gateway"));
    assert_eq!(stops_of(&world, &old("gateway")), Vec::<String>::new());
    assert!(!world.maintenance());
}

#[tokio::test]
async fn an_update_waits_for_the_old_gateway_also_when_the_call_that_stops_it_breaks_off() {
    let mut daemon = behind_caddy(Some("600"));
    daemon.gives_up_on_signals = true;
    let world = World::new("beside-breaks-off", daemon, Verifier::default()).await;
    let job = update(&world).await;
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
    whole(&world);
    let calls = world.calls(&format!("GET containers/{}/json", old("gateway")));
    let after = world.calls("");
    let stop = after
        .iter()
        .position(|c| c.ends_with("/stop") && c.contains(&old("gateway")));
    let looks = after[stop.unwrap()..]
        .iter()
        .filter(|c| calls.contains(c))
        .count();
    assert!(looks >= 5, "it is looked at until it has ended: {after:?}");
    let signals = world.daemon.lock().unwrap().signals.len();
    assert!(signals > 1, "and asked again: {signals}");
}

#[tokio::test]
async fn a_new_gateway_taken_away_while_the_old_one_hands_over_comes_back_at_once() {
    let mut daemon = behind_caddy(Some("600"));
    daemon.gives_up_on_signals = true;
    daemon.loses_the_new_gateway = true;
    let previous = daemon.find(&old("gateway")).unwrap();
    previous.ends_after = Some(300);
    let world = World::new("beside-taken", daemon, Verifier::default()).await;
    let job = update(&world).await;
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
    whole(&world);
    let beside = world.daemon.lock().unwrap().beside.clone();
    assert_eq!(beside, [1, 1], "the old one still served when it came back");
}

fn interrupted(step: Step, new: Option<&str>) -> Saved {
    let mut saved = Saved::new(Job {
        id: JOB.into(),
        from: FROM.into(),
        to: TO.into(),
        state: JobState::Running,
        step,
        reason: None,
        rate_limited: false,
        detail: None,
        started_at: time::OffsetDateTime::UNIX_EPOCH,
        finished_at: None,
    });
    saved.switched = vec![Switched {
        service: Service::Gateway,
        name: "kaeso-gateway-1".into(),
        old_id: old("gateway"),
        new_id: new.map(str::to_owned),
        phase: if new.is_some() {
            Phase::Started
        } else {
            Phase::Creating
        },
        stop_seconds: None,
    }];
    saved.project = Some("kaeso".into());
    saved.migrates = false;
    saved.beside = true;
    let image = |s: &Service| Image {
        name: s.image().into(),
        digest: digest_of(*s),
    };
    saved.images = Service::ALL.iter().map(image).collect();
    saved
}

async fn restarted(name: &str, step: Step, with_new: bool) -> World {
    let mut daemon = behind_caddy(Some("600"));
    let old_one = daemon
        .containers
        .iter_mut()
        .find(|c| c.id == old("gateway"));
    let old_one = old_one.unwrap();
    old_one.name = "kaeso-gateway-1-previous".into();
    let mut new = old_one.clone();
    let new_id = format!("{:0<64}", "new7");
    new.id = new_id.clone();
    new.name = "kaeso-gateway-1".into();
    new.image = "sha256:new-gateway".into();
    if with_new {
        daemon.containers.push(new);
    }
    let dir = fresh(name);
    let state = StateFile::new(dir.join("state"));
    state.keep_compose(&compose_text(FROM)).unwrap();
    let new_id = with_new.then_some(new_id.as_str());
    state.save(&interrupted(step, new_id)).unwrap();
    let world = World::with(dir, daemon, Releases::default(), Verifier::default()).await;
    world.engine.recover().await;
    world
}

#[tokio::test]
async fn an_updater_that_restarts_beside_two_gateways_finishes_the_handover() {
    for step in [Step::Migrating, Step::Online] {
        let world = restarted(&format!("beside-restart-{step:?}"), step, true).await;
        let job = world.engine.last().unwrap();
        assert_eq!(job.state, JobState::Succeeded, "{step:?}: {job:?}");
        assert_eq!(world.running("kaeso-gateway-1").image, "sha256:new-gateway");
        assert!(world.container("kaeso-gateway-1-previous").is_none());
        let signals = world.daemon.lock().unwrap().signals.clone();
        assert_eq!(
            signals,
            [(old("gateway"), "SIGUSR1".to_owned())],
            "{step:?}"
        );
    }
}

#[tokio::test]
async fn an_updater_that_restarts_before_the_new_gateway_started_keeps_the_old_one() {
    let world = restarted("beside-restart-early", Step::Switching, false).await;
    let job = world.engine.last().unwrap();
    assert_eq!(job.state, JobState::RolledBack, "{job:?}");
    assert_eq!(world.running("kaeso-gateway-1").id, old("gateway"));
    assert_eq!(stops_of(&world, &old("gateway")), Vec::<String>::new());
}
