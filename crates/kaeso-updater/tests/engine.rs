#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use std::path::{Path, PathBuf};

use std::time::Duration;

use common::*;
use kaeso_update::Version;
use kaeso_update::manifest::{Image, Service};
use kaeso_update::protocol::{Job, JobState, Reason, Step};
use kaeso_updater::docker::{Docker, Timeouts};
use kaeso_updater::engine::{BeginError, Settings};
use kaeso_updater::files::{Applying, Phase, Saved, StateFile, Switched};
use kaeso_updater::verify::{Limit, VerifyError};
use time::OffsetDateTime;

fn v(s: &str) -> Version {
    Version::parse(s).unwrap()
}

async fn update(world: &World, to: &str) -> Job {
    world.engine.begin(JOB.into(), v(to)).unwrap();
    world.finished().await
}

fn migrating_releases() -> Releases {
    let mut releases = Releases::standard();
    releases.add(
        TO,
        &Shape {
            postgres: "20261101000000_next",
            ..Shape::default()
        },
    );
    releases
}

#[tokio::test]
async fn an_update_switches_both_services_writes_compose_and_cleans_up() {
    let world = World::new("happy", Daemon::install(), Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
    assert_eq!((job.from.as_str(), job.to.as_str()), (FROM, TO));
    assert_eq!(job.step, Step::Online);
    assert_eq!(job.reason, None);
    assert!(job.finished_at.is_some());
    for service in ["gateway", "console"] {
        let c = world.running(&format!("kaeso-{service}-1"));
        assert_eq!(c.image, format!("sha256:new-{service}"));
        assert!(c.reference.contains("@sha256:"), "{}", c.reference);
        assert_eq!(c.labels["com.docker.compose.project"], "kaeso");
        assert!(c.env.contains(&"KAESO_DOMAIN=kaeso.example.com".to_owned()));
    }
    assert_eq!(
        world.names(),
        ["kaeso-console-1", "kaeso-gateway-1", "kaeso-updater-1"]
    );
    assert_eq!(world.compose(), release_compose(TO));
    assert!(!world.maintenance());
    assert_eq!(world.calls("POST images/create").len(), 3);
    assert_eq!(world.calls("POST images/").len() - 3, 3, "three tags");
    let seen = world.verifier.seen.lock().unwrap().clone();
    assert_eq!(
        seen,
        [
            "release.json",
            Service::Gateway.image(),
            Service::Console.image(),
            Service::Updater.image(),
            "release.json",
        ]
    );
    let stops: Vec<String> = world
        .calls("POST containers/")
        .into_iter()
        .filter(|c| c.ends_with("/stop"))
        .collect();
    assert_eq!(stops.len(), 2);
    assert!(
        stops[0].contains("consoleold"),
        "the console switches first: {stops:?}"
    );
    let saved = StateFile::new(world.dir.join("state")).load().unwrap();
    assert_eq!(saved.job, job);
    assert!(!saved.migrates);
    assert_eq!(saved.images.len(), 3);
    assert_eq!(
        StateFile::new(world.dir.join("state")).kept_compose(),
        Some(compose_text(FROM))
    );
    let created = world.daemon.lock().unwrap().created.clone();
    let gateway = created
        .iter()
        .find(|s| s["Labels"]["com.docker.compose.service"] == "gateway")
        .unwrap();
    assert_eq!(
        gateway["Healthcheck"]["StartPeriod"], 400_000_000u64,
        "the health check waits as long as the migrations may take"
    );
    let console = created
        .iter()
        .find(|s| s["Labels"]["com.docker.compose.service"] == "console")
        .unwrap();
    assert!(console.get("Healthcheck").is_none());
}

#[tokio::test]
async fn a_gateway_unhealthy_while_it_migrates_is_waited_for() {
    let mut daemon = Daemon::install();
    daemon.new_health.insert("gateway".into(), Health::Slow);
    let world = World::new("slow", daemon, Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
    assert_eq!(world.running("kaeso-gateway-1").image, "sha256:new-gateway");
}

const HOW: [ByHand; 3] = [
    ByHand::StartsPrevious,
    ByHand::KeepsPrevious,
    ByHand::MakesAnother,
];

fn only_the_new_ones(world: &World, gateways: usize) {
    let mut names: Vec<String> = (1..=gateways)
        .map(|n| format!("kaeso-gateway-{n}"))
        .collect();
    names.insert(0, "kaeso-console-1".to_owned());
    names.push("kaeso-updater-1".to_owned());
    assert_eq!(world.names(), names);
    for name in names.iter().filter(|n| !n.contains("updater")) {
        let image = world.running(name).image;
        assert!(image.starts_with("sha256:new-"), "{name}: {image}");
    }
    let beside = world.daemon.lock().unwrap().beside.clone();
    assert!(
        beside.iter().all(|n| *n == 0),
        "no earlier gateway runs when a new one starts: {beside:?}"
    );
}

#[tokio::test]
async fn an_update_puts_back_what_docker_compose_up_by_hand_removed() {
    for how in HOW {
        for (name, by_hand, gateways) in [
            ("console", vec![("console", (1, how))], 1),
            ("gateway", vec![("gateway", (1, how))], 1),
            (
                "twice",
                vec![("console", (1, how)), ("gateway", (2, how))],
                1,
            ),
            ("replicas", vec![("gateway", (1, how))], 2),
        ] {
            // The mock makes only one container of a service anew.
            if how == ByHand::MakesAnother && gateways == 2 {
                continue;
            }
            let case = format!("hand-{name}-{how:?}");
            let mut daemon = Daemon::install();
            if gateways == 2 {
                daemon.add_gateway_replica(2);
            }
            daemon.up_by_hand = by_hand.into_iter().collect();
            let started = std::time::Instant::now();
            let dir = fresh(&case);
            let world = World::with(dir, daemon, migrating_releases(), Verifier::default()).await;
            let job = update(&world, TO).await;
            assert_eq!(job.state, JobState::Succeeded, "{case}: {job:?}");
            only_the_new_ones(&world, gateways);
            assert_eq!(world.compose(), release_compose(TO), "{case}");
            assert!(!world.maintenance());
            assert!(
                started.elapsed().as_secs() < 5,
                "it doesn't wait for what is gone"
            );
        }
    }
}

#[tokio::test]
async fn containers_that_keep_being_removed_end_the_update_with_the_reason() {
    for how in HOW {
        let mut daemon = Daemon::install();
        daemon.up_by_hand = [("console", (50, how))].into_iter().collect();
        let name = format!("hand-forever-{how:?}");
        let world = World::new(&name, daemon, Verifier::default()).await;
        let job = update(&world, TO).await;
        let detail = job.detail.clone().unwrap();
        assert!(
            detail.contains("was removed by another command, such as `docker compose up -d`"),
            "{detail}"
        );
        assert_eq!(world.running("kaeso-console-1").image, "sha256:old-console");
        let gateway = world.running("kaeso-gateway-1").image;
        if how == ByHand::MakesAnother {
            // Nothing of the earlier release is left for the gateway.
            assert_eq!(job.state, JobState::RollbackFailed, "{job:?}");
            assert!(detail.contains("so the new one stays"), "{detail}");
            assert_eq!(gateway, "sha256:new-gateway");
        } else {
            assert_eq!(job.state, JobState::RolledBack, "{job:?}");
            assert_eq!(gateway, "sha256:old-gateway");
        }
    }
}

#[tokio::test]
async fn containers_that_keep_being_removed_after_a_migration_are_left_for_a_person() {
    for service in ["gateway", "console"] {
        let mut daemon = Daemon::install();
        daemon.up_by_hand = [(service, (50, ByHand::StartsPrevious))]
            .into_iter()
            .collect();
        let dir = fresh(&format!("hand-migrated-{service}"));
        let world = World::with(dir, daemon, migrating_releases(), Verifier::default()).await;
        let job = update(&world, TO).await;
        assert_eq!(job.state, JobState::NeedsAttention, "{job:?}");
        assert_eq!(job.reason, Some(Reason::Migrated));
        let detail = job.detail.unwrap();
        assert!(
            detail.contains("was removed by another command")
                && detail.contains("run the installer again, or `kaeso up`"),
            "{detail}"
        );
        assert!(!detail.contains("left in place"), "not all is: {detail}");
    }
}

#[tokio::test]
async fn containers_recreated_before_the_switch_are_the_ones_switched() {
    for (service, at_start) in [("console", false), ("gateway", false), ("gateway", true)] {
        let mut daemon = Daemon::install();
        if at_start {
            daemon.recreated_at_start = Some(service);
        } else {
            daemon.recreated_in_pull = Some(service);
        }
        let name = format!("recreated-{service}-{at_start}");
        let world = World::new(&name, daemon, Verifier::default()).await;
        let job = update(&world, TO).await;
        assert_eq!(job.state, JobState::Succeeded, "{name}: {job:?}");
        only_the_new_ones(&world, 1);
    }
}

#[tokio::test]
async fn a_gateway_recreated_as_it_is_stopped_is_never_deleted() {
    let mut daemon = Daemon::install();
    daemon.recreated_at_stop = Some("gateway");
    let world = World::new("recreated-at-stop", daemon, Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::RolledBack, "{job:?}");
    for service in ["gateway", "console"] {
        let c = world.running(&format!("kaeso-{service}-1"));
        assert_eq!(c.image, format!("sha256:old-{service}"));
    }
}

// What `docker compose up -d` from before the update's end does to a new container after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Late {
    Removes,
    Kills,
    MakesAnEarlierOne,
}

fn late(world: &World, service: &str, how: Late) {
    let mut d = world.daemon.lock().unwrap();
    let name = format!("kaeso-{service}-1");
    match how {
        Late::Removes => d.containers.retain(|c| c.name != name),
        Late::Kills | Late::MakesAnEarlierOne => {
            let c = d.containers.iter_mut().find(|c| c.name == name).unwrap();
            if how == Late::Kills {
                c.running = false;
                c.exit_code = Some(137);
            } else {
                c.id = format!("{:0<64}", format!("{service}oldlate"));
                c.image = format!("sha256:old-{service}");
            }
        }
    }
}

fn watching(dir: &Path) -> Settings {
    Settings {
        settle: Duration::from_secs(8),
        ..settings(dir)
    }
}

async fn whole_again(world: &World, case: &str) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let new = |service: &str| {
            world
                .container(&format!("kaeso-{service}-1"))
                .is_some_and(|c| c.running && c.image == format!("sha256:new-{service}"))
        };
        let ended = world.engine.last().unwrap().state == JobState::Succeeded;
        if ended && new("gateway") && new("console") && !world.maintenance() {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "{case}: {:?}, {:?}",
            world.engine.last(),
            world.names()
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

#[tokio::test]
async fn a_new_container_taken_away_after_the_update_ended_comes_back() {
    for how in [Late::Removes, Late::Kills, Late::MakesAnEarlierOne] {
        let case = format!("late-{how:?}");
        let dir = fresh(&case);
        let settings = watching(&dir);
        let world = World::configured(
            dir,
            Daemon::install(),
            migrating_releases(),
            Verifier::default(),
            settings,
        )
        .await;
        let job = update(&world, TO).await;
        assert_eq!(job.state, JobState::Succeeded, "{job:?}");
        world.replaced().await;
        // Docker kills the console after 10 seconds and the gateway after 75.
        for service in ["console", "gateway"] {
            late(&world, service, how);
            whole_again(&world, &case).await;
        }
        only_the_new_ones(&world, 1);
        assert_eq!(world.compose(), release_compose(TO), "{case}");
        assert_eq!(world.engine.last().unwrap().id, job.id);
    }
}

#[tokio::test]
async fn a_new_gateway_that_compose_asked_to_stop_in_vain_is_replaced_once_docker_kills_it() {
    let dir = fresh("condemned");
    let settings = watching(&dir);
    let mut daemon = Daemon::install();
    daemon.grace = Duration::from_millis(1500);
    daemon.up_by_hand = [("gateway", (1, ByHand::AsksInVain))].into_iter().collect();
    let world = World::configured(
        dir,
        daemon,
        migrating_releases(),
        Verifier::default(),
        settings,
    )
    .await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
    let condemned = world.running("kaeso-gateway-1").id;
    assert_eq!(
        world.daemon.lock().unwrap().condemned[0].0,
        condemned,
        "nothing tells it from a healthy one when the update ends"
    );
    let deadline = tokio::time::Instant::now() + Duration::from_secs(6);
    while world
        .container("kaeso-gateway-1")
        .is_none_or(|c| c.id == condemned)
    {
        assert!(
            tokio::time::Instant::now() < deadline,
            "{:?}",
            world.names()
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    whole_again(&world, "condemned").await;
    only_the_new_ones(&world, 1);
}

// What a person does right after an update stays as they left it.
#[tokio::test]
async fn nothing_a_person_decided_after_the_update_is_undone() {
    for case in ["stop", "stop-all", "down", "scale", "earlier"] {
        let dir = fresh(&format!("person-{case}"));
        let settings = watching(&dir);
        let mut daemon = Daemon::install();
        if case == "scale" {
            daemon.add_gateway_replica(2);
        }
        let world = World::configured(
            dir,
            daemon,
            Releases::standard(),
            Verifier::default(),
            settings,
        )
        .await;
        let job = update(&world, TO).await;
        assert_eq!(job.state, JobState::Succeeded, "{case}: {job:?}");
        world.replaced().await;
        // Compose tells the updater before the gateway, which waits for Caddy to stop.
        if matches!(case, "stop-all" | "down") {
            world.engine.leave();
        }
        if case == "earlier" {
            std::fs::write(world.dir.join("compose.yaml"), compose_text(FROM)).unwrap();
        }
        {
            let mut d = world.daemon.lock().unwrap();
            match case {
                "scale" => d.containers.retain(|c| c.name != "kaeso-gateway-2"),
                "down" => d.containers.retain(|c| !c.name.contains("gateway")),
                _ => {}
            }
            for c in d
                .containers
                .iter_mut()
                .filter(|c| c.name.contains("gateway"))
            {
                match case {
                    "stop" | "stop-all" => {
                        c.running = false;
                        // Docker kills one that takes too long to stop.
                        c.exit_code = Some(if case == "stop" { 0 } else { 137 });
                    }
                    "earlier" => c.image = "sha256:old-gateway".into(),
                    _ => {}
                }
            }
            d.calls.clear();
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        let calls = world.calls("");
        assert!(
            calls.iter().all(|c| c.starts_with("GET ")),
            "{case}: it only looks: {calls:?}"
        );
        assert_eq!(world.engine.last().unwrap(), job, "{case}");
        assert!(!world.maintenance());
    }
}

#[tokio::test]
async fn a_new_container_that_was_only_stopped_during_the_update_is_started_again() {
    // `docker compose up -d` cut short with Ctrl-C between the stop and the removal.
    let mut daemon = Daemon::install();
    daemon.up_by_hand = [("gateway", (1, ByHand::CutShort))].into_iter().collect();
    let dir = fresh("cut-both");
    let world = World::with(dir, daemon, migrating_releases(), Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
    only_the_new_ones(&world, 1);
    for service in ["console", "gateway"] {
        let dir = fresh(&format!("cut-{service}"));
        let mut daemon = Daemon::install();
        ended(&dir, &mut daemon, JobState::Running, Duration::ZERO);
        let name = format!("kaeso-{service}-1");
        let c = daemon.containers.iter_mut().find(|c| c.name == name);
        let c = c.unwrap();
        c.running = false;
        c.exit_code = Some(0);
        let world = replaced_updater("cut", daemon, dir).await;
        let job = world.engine.last().unwrap();
        assert_eq!(job.state, JobState::Succeeded, "{job:?}");
        only_the_new_ones(&world, 1);
    }
}

#[tokio::test]
async fn an_update_right_after_another_one_ends_the_look_for_what_went_away() {
    let dir = fresh("late-next");
    let settings = watching(&dir);
    let world = World::configured(
        dir,
        Daemon::install(),
        Releases::standard(),
        Verifier::default(),
        settings,
    )
    .await;
    update(&world, TO).await;
    world.replaced().await;
    let next = "upd_00000000000000000000000002".to_owned();
    world.engine.begin(next.clone(), v("99.0.0")).unwrap();
    let job = world.finished().await;
    assert_eq!((job.id, job.state), (next, JobState::Failed));
    late(&world, "gateway", Late::Removes);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(world.container("kaeso-gateway-1").is_none());
}

// The updater was replaced after the update, and the containers from before it are gone.
fn ended(dir: &Path, daemon: &mut Daemon, state: JobState, ago: Duration) {
    std::fs::write(dir.join("compose.yaml"), release_compose(TO)).unwrap();
    let files = StateFile::new(dir.join("state"));
    files.keep_compose(&compose_text(FROM)).unwrap();
    let mut all = Vec::new();
    for service in [Service::Console, Service::Gateway] {
        daemon.add_pulled_image(service);
        let name = format!("kaeso-{}-1", service.as_str());
        let c = daemon.containers.iter_mut().find(|c| c.name == name);
        let c = c.unwrap();
        let old = std::mem::replace(
            &mut c.id,
            format!("{:0<64}", format!("new{}", service.as_str())),
        );
        c.image = format!("sha256:new-{}", service.as_str());
        all.push(switched(service, old, Some(&c.id), Phase::Started));
    }
    let mut saved = interrupted(Step::Online, all);
    saved.images = release_images();
    saved.job.state = state;
    if state != JobState::Running {
        saved.job.finished_at = Some(time::OffsetDateTime::now_utc() - ago);
    }
    files.save(&saved).unwrap();
}

async fn replaced_updater(case: &str, daemon: Daemon, dir: PathBuf) -> World {
    let settings = Settings {
        settle: Duration::from_secs(1),
        ..settings(&dir)
    };
    let world = World::configured(
        dir,
        daemon,
        Releases::default(),
        Verifier::default(),
        settings,
    )
    .await;
    let recovered = tokio::time::timeout(Duration::from_secs(10), world.engine.recover()).await;
    assert!(recovered.is_ok(), "{case}");
    world
}

#[tokio::test]
async fn the_updater_that_replaced_the_other_puts_back_what_went_away() {
    for gone in [&["gateway"][..], &["gateway", "console"]] {
        for state in [JobState::Succeeded, JobState::Running] {
            let case = format!("late-replaced-{}-{state:?}", gone.len());
            let dir = fresh(&case);
            let mut daemon = Daemon::install();
            ended(&dir, &mut daemon, state, Duration::ZERO);
            daemon
                .containers
                .retain(|c| !gone.iter().any(|s| c.name == format!("kaeso-{s}-1")));
            let world = replaced_updater(&case, daemon, dir).await;
            let job = world.engine.last().unwrap();
            assert_eq!(job.state, JobState::Succeeded, "{case}: {job:?}");
            only_the_new_ones(&world, 1);
            assert!(!world.maintenance());
            let ran = world.ran();
            assert_eq!(ran.iter().filter(|t| *t == "mend").count(), 1, "{ran:?}");
        }
    }
}

#[tokio::test]
async fn containers_that_go_away_long_after_an_update_are_none_of_its_business() {
    let dir = fresh("late-old");
    let mut daemon = Daemon::install();
    ended(
        &dir,
        &mut daemon,
        JobState::Succeeded,
        Duration::from_secs(3600),
    );
    daemon.containers.retain(|c| c.name != "kaeso-gateway-1");
    let world = replaced_updater("late-old", daemon, dir).await;
    assert!(world.ran().is_empty());
    assert!(world.container("kaeso-gateway-1").is_none());
}

#[tokio::test]
async fn a_container_another_command_has_just_created_is_left_to_it() {
    let dir = fresh("late-created");
    let mut daemon = Daemon::install();
    ended(&dir, &mut daemon, JobState::Succeeded, Duration::ZERO);
    let gateway = daemon
        .containers
        .iter_mut()
        .find(|c| c.name == "kaeso-gateway-1")
        .unwrap();
    gateway.id = format!("{:0<64}", "newbyhand");
    gateway.running = false;
    gateway.started = false;
    let world = replaced_updater("late-created", daemon, dir).await;
    assert!(world.ran().is_empty());
    assert!(!world.container("kaeso-gateway-1").unwrap().running);
}

#[tokio::test]
async fn what_cannot_be_put_back_after_the_update_is_left_for_a_person() {
    for case in ["late-fails", "late-changed"] {
        let dir = fresh(case);
        let mut daemon = Daemon::install();
        let state = if case == "late-fails" {
            JobState::Succeeded
        } else {
            JobState::Running
        };
        ended(&dir, &mut daemon, state, Duration::ZERO);
        daemon.containers.retain(|c| c.name != "kaeso-gateway-1");
        daemon
            .runners
            .insert("mend", Outcome::Exit(1, "no space left on device\n"));
        if case == "late-changed" {
            std::fs::write(dir.join("compose.yaml"), compose_text(FROM)).unwrap();
        }
        let world = replaced_updater(case, daemon, dir).await;
        let job = world.engine.last().unwrap();
        assert_eq!(job.state, JobState::NeedsAttention, "{job:?}");
        let detail = job.detail.unwrap();
        assert!(detail.contains("run the installer again, or `kaeso up`"));
        if case == "late-changed" {
            assert_eq!(job.reason, Some(Reason::ComposeChanged));
            assert!(world.ran().is_empty(), "the earlier release never starts");
        } else {
            assert!(
                detail.contains("`docker compose up` failed: no space left"),
                "{detail}"
            );
        }
        assert!(!world.maintenance());
    }
}

fn with_stop_timeout(seconds: u32) -> Daemon {
    let mut daemon = Daemon::install();
    daemon
        .containers
        .iter_mut()
        .find(|c| c.name == "kaeso-gateway-1")
        .unwrap()
        .stop_timeout = Some(seconds);
    daemon
}

fn stops(world: &World) -> Vec<(String, String)> {
    world.daemon.lock().unwrap().stops.clone()
}

#[tokio::test]
async fn a_container_gets_the_stop_timeout_compose_gave_it() {
    let world = World::new("stop-timeout", with_stop_timeout(75), Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
    let stops = stops(&world);
    assert_eq!(stops.len(), 2, "{stops:?}");
    assert!(stops[0].0.contains("consoleold"), "{stops:?}");
    assert_eq!(stops[0].1, "0", "the console has none, so the default");
    assert!(stops[1].0.contains("gatewayold"), "{stops:?}");
    assert_eq!(stops[1].1, "75");
    assert_eq!(world.running("kaeso-gateway-1").stop_timeout, Some(75));
}

#[tokio::test]
async fn a_new_gateway_rolled_back_gets_the_same_stop_timeout() {
    let mut daemon = with_stop_timeout(75);
    daemon
        .new_health
        .insert("gateway".into(), Health::Unhealthy);
    let world = World::new("stop-timeout-rollback", daemon, Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::RolledBack, "{job:?}");
    let stops = stops(&world);
    let new: Vec<&str> = stops
        .iter()
        .filter(|(path, _)| path.contains("containers/new"))
        .map(|(_, t)| t.as_str())
        .collect();
    assert!(new.contains(&"75"), "only the gateway has 75: {stops:?}");
}

#[tokio::test]
async fn every_gateway_replica_is_stopped_before_any_new_one_starts() {
    let mut daemon = Daemon::install();
    daemon.add_gateway_replica(2);
    let world = World::new("replicas", daemon, Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
    for name in ["kaeso-gateway-1", "kaeso-gateway-2"] {
        let c = world.running(name);
        assert_eq!(c.image, "sha256:new-gateway", "{name}");
        assert!(c.reference.contains("@sha256:"), "{}", c.reference);
    }
    assert_eq!(world.running("kaeso-console-1").image, "sha256:new-console");
    assert_eq!(
        world.names(),
        [
            "kaeso-console-1",
            "kaeso-gateway-1",
            "kaeso-gateway-2",
            "kaeso-updater-1"
        ]
    );
    world.replaced().await;
    let calls = world.calls("");
    let stops: Vec<usize> = calls
        .iter()
        .enumerate()
        .filter(|(_, c)| c.contains("gateway") && c.ends_with("/stop"))
        .map(|(i, _)| i)
        .collect();
    let creates: Vec<usize> = calls
        .iter()
        .enumerate()
        .filter(|(_, c)| c.ends_with("containers/create"))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(
        (stops.len(), creates.len()),
        (2, 4),
        "three clones, then the runner that replaces the updater: {calls:?}"
    );
    assert!(
        stops.iter().all(|s| *s < creates[1]),
        "both old gateways stop before the first new one is created: {calls:?}"
    );
    let saved = StateFile::new(world.dir.join("state")).load().unwrap();
    assert_eq!(saved.switched.len(), 3);
    assert!(saved.switched.iter().all(|w| w.phase == Phase::Started));
}

#[tokio::test]
async fn an_unhealthy_replica_rolls_every_gateway_back() {
    let mut daemon = Daemon::install();
    daemon.add_gateway_replica(2);
    daemon
        .new_health
        .insert("gateway".into(), Health::Unhealthy);
    let world = World::new("replicas-rollback", daemon, Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::RolledBack, "{job:?}");
    assert!(
        job.detail
            .as_deref()
            .unwrap()
            .contains("the new gateway was not healthy within"),
        "{job:?}"
    );
    assert!(job.detail.as_deref().unwrap().contains("(kaeso-gateway-1)"));
    for name in ["kaeso-gateway-1", "kaeso-gateway-2", "kaeso-console-1"] {
        let c = world.running(name);
        assert!(c.image.starts_with("sha256:old-"), "{name}: {}", c.image);
    }
    assert_eq!(
        world.names(),
        [
            "kaeso-console-1",
            "kaeso-gateway-1",
            "kaeso-gateway-2",
            "kaeso-updater-1"
        ]
    );
}

#[tokio::test]
async fn a_gateway_that_stays_unhealthy_rolls_back_when_nothing_migrates() {
    let mut daemon = Daemon::install();
    daemon
        .new_health
        .insert("gateway".into(), Health::Unhealthy);
    let world = World::new("unhealthy", daemon, Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::RolledBack, "{job:?}");
    assert_eq!(job.reason, Some(Reason::Unhealthy));
    assert_eq!(job.step, Step::Migrating);
    assert!(
        job.detail
            .unwrap()
            .contains("the new gateway was not healthy within")
    );
    for service in ["gateway", "console"] {
        let c = world.running(&format!("kaeso-{service}-1"));
        assert_eq!(c.image, format!("sha256:old-{service}"));
    }
    assert_eq!(
        world.names(),
        ["kaeso-console-1", "kaeso-gateway-1", "kaeso-updater-1"]
    );
    assert_eq!(world.compose(), compose_text(FROM));
    assert!(!world.maintenance());
}

#[tokio::test]
async fn a_gateway_that_crashes_or_restarts_is_rolled_back_at_once() {
    for health in [Health::Crash, Health::Restarting] {
        let mut daemon = Daemon::install();
        daemon.new_health.insert("gateway".into(), health);
        let world = World::new(&format!("{health:?}"), daemon, Verifier::default()).await;
        let job = update(&world, TO).await;
        assert_eq!(job.state, JobState::RolledBack, "{job:?}");
        let detail = job.detail.unwrap();
        assert!(
            detail.contains("restarted after a crash")
                || detail.contains("stopped with exit code 1"),
            "{detail}"
        );
    }
}

#[tokio::test]
async fn a_failed_gateway_that_may_have_migrated_is_left_for_a_person() {
    let mut daemon = Daemon::install();
    daemon.new_health.insert("gateway".into(), Health::Crash);
    let dir = fresh("needs-attention");
    let world = World::with(dir, daemon, migrating_releases(), Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::NeedsAttention, "{job:?}");
    assert_eq!(job.reason, Some(Reason::Migrated));
    let detail = job.detail.unwrap();
    assert!(
        detail.contains("may have migrated the database"),
        "{detail}"
    );
    assert!(detail.contains("kaeso-gateway-1-previous"), "{detail}");
    assert!(detail.contains("kaeso-console-1-previous"), "{detail}");
    assert_eq!(
        world.running("kaeso-console-1").image,
        "sha256:new-console",
        "the console stays with the gateway whose API it speaks"
    );
    assert_eq!(
        world.container("kaeso-gateway-1").unwrap().image,
        "sha256:new-gateway"
    );
    for service in ["gateway", "console"] {
        let previous = world
            .container(&format!("kaeso-{service}-1-previous"))
            .unwrap();
        assert!(
            !previous.running,
            "the previous {service} is not started again"
        );
    }
    assert_eq!(world.compose(), compose_text(FROM));
    assert!(!world.maintenance());
}

#[tokio::test]
async fn a_gateway_docker_started_though_the_start_call_failed_counts_as_started() {
    let mut daemon = Daemon::install();
    daemon.fail_new_start = Some("gateway".into());
    let world = World::with(
        fresh("start-broke"),
        daemon,
        migrating_releases(),
        Verifier::default(),
    )
    .await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::NeedsAttention, "{job:?}");
    assert_eq!(
        world.container("kaeso-gateway-1").unwrap().image,
        "sha256:new-gateway"
    );

    let mut daemon = Daemon::install();
    daemon.fail_new_start = Some("gateway".into());
    let world = World::new("start-broke-same", daemon, Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(
        job.state,
        JobState::RolledBack,
        "without new migrations it rolls back: {job:?}"
    );
    assert_eq!(world.running("kaeso-gateway-1").image, "sha256:old-gateway");
}

#[tokio::test]
async fn a_running_release_without_a_manifest_counts_as_migrating() {
    let mut daemon = Daemon::install();
    daemon.new_health.insert("gateway".into(), Health::Crash);
    let mut releases = Releases::standard();
    releases.by_version.remove(FROM);
    let world = World::with(fresh("no-from"), daemon, releases, Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::NeedsAttention, "{job:?}");
}

#[tokio::test]
async fn a_console_that_fails_is_rolled_back_before_the_gateway_is_touched() {
    let mut daemon = Daemon::install();
    daemon
        .new_health
        .insert("console".into(), Health::Unhealthy);
    let world = World::with(
        fresh("console"),
        daemon,
        migrating_releases(),
        Verifier::default(),
    )
    .await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::RolledBack, "{job:?}");
    assert_eq!(job.step, Step::Switching);
    assert!(world.calls("POST containers/gatewayold").is_empty());
    assert_eq!(world.running("kaeso-gateway-1").image, "sha256:old-gateway");
}

#[tokio::test]
async fn a_previous_version_that_does_not_come_back_is_reported() {
    let mut daemon = Daemon::install();
    daemon
        .new_health
        .insert("gateway".into(), Health::Unhealthy);
    daemon.old_health_after_restart = Some(Health::Crash);
    let world = World::new("rollback-failed", daemon, Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::RollbackFailed, "{job:?}");
    assert!(job.detail.unwrap().contains("rolling back failed"));
    assert!(!world.maintenance());
}

#[tokio::test]
async fn refusals_before_anything_changes() {
    type Change = Box<dyn Fn(&mut Daemon)>;
    let cases: Vec<(&str, &str, Change, Reason, &str)> = vec![
        ("major", "41.0.0", Box::new(|_| {}), Reason::Major, "major"),
        (
            "manual",
            "40.3.0",
            Box::new(|_| {}),
            Reason::ManualSteps,
            "(40.3.0)",
        ),
        (
            "crossed",
            "40.2.2",
            Box::new(|_| {}),
            Reason::ManualSteps,
            "(40.2.1)",
        ),
        ("same", FROM, Box::new(|_| {}), Reason::NotNewer, "runs"),
        (
            "missing",
            "40.9.9",
            Box::new(|_| {}),
            Reason::ManifestUnavailable,
            "40.9.9",
        ),
        (
            "pull",
            TO,
            Box::new(|d| d.fail_pull = true),
            Reason::PullFailed,
            "denied",
        ),
        (
            "label",
            TO,
            Box::new(|d| d.pulled_version = Some("40.1.9".into())),
            Reason::Unverified,
            "says it is 40.1.9",
        ),
        (
            "stale",
            TO,
            Box::new(|d| {
                let mut stale = d.container("kaeso-gateway-1").unwrap().clone();
                stale.id = format!("{:0<64}", "gatewaystale");
                stale.name = "kaeso-gateway-1-previous".into();
                stale.running = false;
                d.containers.push(stale);
            }),
            Reason::ServicesNotFound,
            "`docker rm kaeso-gateway-1-previous`",
        ),
    ];
    for (name, to, change, reason, says) in cases {
        let mut daemon = Daemon::install();
        change(&mut daemon);
        let world = World::new(name, daemon, Verifier::default()).await;
        let job = update(&world, to).await;
        assert_eq!(job.state, JobState::Failed, "{name}: {job:?}");
        assert_eq!(job.reason, Some(reason), "{name}: {job:?}");
        assert!(
            job.detail.as_deref().unwrap_or_default().contains(says),
            "{name}: {job:?}"
        );
        assert!(world.calls("POST containers/").is_empty(), "{name}");
        assert_eq!(world.compose(), compose_text(FROM), "{name}");
        assert!(!world.maintenance(), "{name}");
    }
}

#[tokio::test]
async fn one_off_containers_of_a_service_are_not_the_service() {
    let mut daemon = Daemon::install();
    let mut run = daemon.container("kaeso-gateway-1").unwrap().clone();
    run.id = format!("{:0<64}", "gatewayrun");
    run.name = "kaeso-gateway-run-1a2b3c".into();
    run.labels
        .insert("com.docker.compose.oneoff".into(), "True".into());
    daemon.containers.push(run);
    let world = World::new("oneoff", daemon, Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
}

#[tokio::test]
async fn an_image_without_the_release_workflows_signature_is_never_pulled() {
    for rejected in ["release.json", Service::Console.image()] {
        let verifier = Verifier {
            reject: Some(rejected.into()),
            ..Verifier::default()
        };
        let world = World::new("unverified", Daemon::install(), verifier).await;
        let job = update(&world, TO).await;
        assert_eq!(job.state, JobState::Failed);
        assert_eq!(job.reason, Some(Reason::Unverified));
        assert!(job.detail.unwrap().contains(rejected));
        assert!(world.calls("POST images/create").is_empty(), "{rejected}");
        assert!(world.calls("POST containers/").is_empty());
    }
}

fn used_up() -> VerifyError {
    VerifyError::Limited(Limit {
        until: OffsetDateTime::from_unix_timestamp(1_798_043_100).ok(),
    })
}

fn no_answer() -> VerifyError {
    VerifyError::Fetch("sha256:ebafa65".into(), "it timed out".into())
}

// Every check asks GitHub, so the limit or an outage can come at any of them. Neither says anything about the signatures.
#[tokio::test]
async fn attestations_github_does_not_hand_out_are_no_bad_signature() {
    type Error = fn() -> VerifyError;
    let cases: [(Error, Reason, &str); 2] = [
        (
            used_up,
            Reason::RateLimited,
            "GitHub answers no more requests from this address for now; it answers again at 2026-12-23T16:25:00Z",
        ),
        (
            no_answer,
            Reason::ManifestUnavailable,
            "the attestations of sha256:ebafa65 cannot be fetched: it timed out",
        ),
    ];
    for (error, reason, says) in cases {
        for after in 0..3 {
            let verifier = Verifier {
                fails_after: Some((after, error)),
                ..Verifier::default()
            };
            let name = format!("no-attestations-{reason:?}-{after}");
            let world = World::new(&name, Daemon::install(), verifier).await;
            let job = update(&world, TO).await;
            assert_eq!(job.state, JobState::Failed, "{name}: {job:?}");
            assert_eq!(job.why(), Some(reason), "{name}: {job:?}");
            assert_eq!(job.detail.as_deref(), Some(says), "{name}");
            assert!(world.calls("POST images/create").is_empty(), "{name}");
            assert!(world.calls("POST containers/").is_empty(), "{name}");
        }
    }
}

// The install's compose.yaml is compared with the running release's own. When GitHub doesn't hand that out, nothing is
// known about the file, so nobody is told to change it.
#[tokio::test]
async fn a_running_release_github_does_not_hand_out_says_nothing_about_the_compose_file() {
    type Error = fn() -> VerifyError;
    let cases: [(Error, Reason); 2] = [
        (used_up, Reason::RateLimited),
        (no_answer, Reason::ManifestUnavailable),
    ];
    for (error, reason) in cases {
        let verifier = Verifier {
            fails_after: Some((1, error)),
            ..Verifier::default()
        };
        let world = World::with(
            fresh(&format!("unanswered-compose-{reason:?}")),
            Daemon::install(),
            changing_releases(FROM_MIGRATIONS),
            verifier,
        )
        .await;
        let job = update(&world, TO).await;
        assert_eq!(job.state, JobState::Failed, "{job:?}");
        assert_eq!(job.why(), Some(reason), "{job:?}");
        assert_eq!(world.compose(), compose_text(FROM));
        assert!(world.ran().is_empty());
    }
}

#[tokio::test]
async fn an_image_the_registry_does_not_hand_out_is_a_failed_download_and_another_one_is_refused() {
    let cases = [
        (Index::Missing, Reason::PullFailed, "answered 503"),
        (
            Index::Another,
            Reason::Unverified,
            "does not match its digest",
        ),
    ];
    for (index, reason, says) in cases {
        let mut releases = Releases::standard();
        releases.index = index;
        let world = World::with(
            fresh(&format!("registry-{reason:?}")),
            Daemon::install(),
            releases,
            Verifier::default(),
        )
        .await;
        let job = update(&world, TO).await;
        assert_eq!(job.state, JobState::Failed, "{job:?}");
        assert_eq!(job.why(), Some(reason), "{job:?}");
        assert!(job.detail.as_deref().unwrap().contains(says), "{job:?}");
        assert!(world.calls("POST images/create").is_empty());
    }
}

#[tokio::test]
async fn once_release_keys_are_trusted_only_a_release_signed_with_both_of_them_is_applied() {
    let signer = ReleaseSigner::new(9);
    let other = ReleaseSigner::new(10);
    type Sign<'a> = Box<dyn Fn(&[u8]) -> Option<String> + 'a>;
    let cases: Vec<(&str, Sign<'_>, Option<&str>)> = vec![
        (
            "hybrid",
            Box::new(|m| Some(format!("{}, {}\n", signer.ed25519(m), signer.ml_dsa_87(m)))),
            None,
        ),
        (
            "unsigned",
            Box::new(|_| None),
            Some("release.json is refused: it is not signed"),
        ),
        (
            "classical-only",
            Box::new(|m| Some(signer.ed25519(m))),
            Some("it lacks the ML-DSA-87 signature of `kaeso-release-1`"),
        ),
        (
            "forged-ml-dsa",
            Box::new(|m| Some(format!("{}, {}", signer.ed25519(m), other.ml_dsa_87(m)))),
            Some("the ML-DSA-87 signature of `kaeso-release-1` does not match it"),
        ),
    ];
    for (name, sign, refused) in cases {
        let dir = std::env::temp_dir().join(format!(
            "kaeso-updater-signed-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("maintenance")).unwrap();
        std::fs::create_dir_all(dir.join("state")).unwrap();
        std::fs::write(dir.join("compose.yaml"), compose_text(FROM)).unwrap();
        let mut releases = Releases::standard();
        let release = releases.by_version.get_mut(TO).unwrap();
        release.signature = sign(&release.manifest).map(String::into_bytes);
        let mut settings = settings(&dir);
        settings.release_keys = signer.keys();
        let world = World::configured(
            dir,
            Daemon::install(),
            releases,
            Verifier::default(),
            settings,
        )
        .await;
        let job = update(&world, TO).await;
        match refused {
            None => assert_eq!(job.state, JobState::Succeeded, "{name}: {job:?}"),
            Some(why) => {
                assert_eq!(job.state, JobState::Failed, "{name}: {job:?}");
                assert_eq!(job.reason, Some(Reason::Unverified), "{name}");
                assert!(
                    job.detail.as_deref().unwrap_or_default().contains(why),
                    "{name}: {job:?}"
                );
                assert!(world.calls("POST images/create").is_empty(), "{name}");
                assert_eq!(world.compose(), compose_text(FROM), "{name}");
            }
        }
    }
}

#[tokio::test]
async fn without_trusted_release_keys_a_release_needs_no_signature_file() {
    let world = World::new("no-release-keys", Daemon::install(), Verifier::default()).await;
    assert!(
        world.releases.lock().unwrap().by_version[TO]
            .signature
            .is_none()
    );
    assert_eq!(update(&world, TO).await.state, JobState::Succeeded);
}

#[tokio::test]
async fn a_compose_file_pinned_to_the_running_release_is_pinned_to_the_new_one() {
    let world = World::new("pinned", Daemon::install(), Verifier::default()).await;
    let old = format!("sha256:{}", "0".repeat(64));
    let mut local = String::from_utf8(compose_text(FROM)).unwrap();
    for service in Service::ALL {
        let tag = format!("{}:{FROM}", service.image());
        local = local.replace(&tag, &format!("{tag}@{old}"));
    }
    std::fs::write(world.dir.join("compose.yaml"), &local).unwrap();
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
    assert_eq!(job.reason, None);
    assert_eq!(world.compose(), release_compose(TO));
}

#[tokio::test]
async fn a_changed_compose_file_is_never_overwritten() {
    let world = World::new("compose", Daemon::install(), Verifier::default()).await;
    let mut local = compose_text(FROM);
    local.extend_from_slice(b"  extra:\n    image: example\n");
    std::fs::write(world.dir.join("compose.yaml"), &local).unwrap();
    let job = update(&world, TO).await;
    assert_eq!(job.reason, Some(Reason::ComposeChanged));
    assert_eq!(world.compose(), local);
    assert!(world.calls("POST images/create").is_empty());
}

fn on_start(daemon: &mut Daemon, dir: &Path, f: fn(&Path)) {
    let dir = dir.to_path_buf();
    daemon.on_start = Some(Box::new(move || f(&dir)));
}

#[tokio::test]
async fn compose_changed_during_the_update_is_left_alone_and_said() {
    let dir = fresh("compose-during");
    let mut daemon = Daemon::install();
    on_start(&mut daemon, &dir, |dir| {
        let mut edited = compose_text(FROM);
        edited.extend_from_slice(b"  extra:\n    image: example\n");
        std::fs::write(dir.join("compose.yaml"), edited).unwrap();
    });
    let world = World::with(dir, daemon, Releases::standard(), Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
    assert_eq!(job.reason, Some(Reason::ComposeChanged));
    assert!(job.detail.unwrap().contains("changed during the update"));
    assert!(world.compose().ends_with(b"image: example\n"));
}

#[tokio::test]
async fn progress_that_cannot_be_saved_stops_before_the_next_container_is_touched() {
    let dir = fresh("state-lost");
    let mut daemon = Daemon::install();
    on_start(&mut daemon, &dir, |dir| {
        std::fs::remove_dir_all(dir.join("state")).unwrap();
    });
    let world = World::with(dir, daemon, Releases::standard(), Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::RolledBack, "{job:?}");
    assert_eq!(job.reason, Some(Reason::StateUnwritable));
    assert!(
        world
            .calls("POST containers/")
            .iter()
            .all(|c| !c.contains("gatewayold")),
        "the gateway is never stopped"
    );
    assert_eq!(world.running("kaeso-console-1").image, "sha256:old-console");
    assert_eq!(world.running("kaeso-gateway-1").image, "sha256:old-gateway");
}

#[tokio::test]
async fn a_previous_container_that_restarted_long_ago_still_comes_back() {
    let mut daemon = Daemon::install();
    daemon
        .new_health
        .insert("gateway".into(), Health::Unhealthy);
    for c in daemon.containers.iter_mut() {
        c.restarts = 2;
    }
    let world = World::new("old-restarts", daemon, Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::RolledBack, "{job:?}");
    assert_eq!(world.running("kaeso-gateway-1").image, "sha256:old-gateway");
}

#[tokio::test]
async fn a_previous_container_that_keeps_its_temporary_name_is_a_failed_rollback() {
    let mut daemon = Daemon::install();
    daemon
        .new_health
        .insert("gateway".into(), Health::Unhealthy);
    daemon.fail_rename_back = true;
    let world = World::new("rename-back", daemon, Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::RollbackFailed, "{job:?}");
    assert!(
        job.detail
            .unwrap()
            .contains("keeps its name kaeso-gateway-1-previous")
    );
}

#[tokio::test]
async fn previous_containers_that_cannot_be_removed_are_left_for_a_person() {
    let mut daemon = Daemon::install();
    daemon.fail_removals = 2;
    let world = World::new("cleanup-retry", daemon, Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(
        job.state,
        JobState::Succeeded,
        "a retry removes it: {job:?}"
    );

    let mut daemon = Daemon::install();
    daemon.fail_removals = u32::MAX;
    let world = World::new("cleanup-stuck", daemon, Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::NeedsAttention, "{job:?}");
    let detail = job.detail.unwrap();
    assert!(
        detail.contains("docker rm kaeso-console-1-previous kaeso-gateway-1-previous"),
        "{detail}"
    );
    assert_eq!(world.running("kaeso-gateway-1").image, "sha256:new-gateway");
}

#[tokio::test]
async fn no_container_is_touched_when_the_maintenance_flag_cannot_be_written() {
    let world = World::new("flag-unwritable", Daemon::install(), Verifier::default()).await;
    std::fs::remove_dir_all(world.dir.join("maintenance")).unwrap();
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::Failed, "{job:?}");
    assert_eq!(job.reason, Some(Reason::StateUnwritable));
    assert!(world.calls("POST containers/").is_empty());
    assert_eq!(world.compose(), compose_text(FROM));
}

#[tokio::test]
async fn a_maintenance_flag_that_stays_is_left_for_a_person() {
    let dir = fresh("flag-stuck");
    let mut daemon = Daemon::install();
    on_start(&mut daemon, &dir, |dir| {
        let flag = dir.join("maintenance/active");
        let _ = std::fs::remove_file(&flag);
        std::fs::create_dir_all(flag.join("stuck")).unwrap();
    });
    let world = World::with(dir, daemon, Releases::standard(), Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::NeedsAttention, "{job:?}");
    let detail = job.detail.unwrap();
    assert!(
        detail.contains("the maintenance flag could not be removed"),
        "{detail}"
    );
    assert_eq!(world.running("kaeso-gateway-1").image, "sha256:new-gateway");
}

#[cfg(unix)]
#[tokio::test]
async fn a_compose_file_that_cannot_be_written_at_the_end_is_a_warning() {
    use std::os::unix::fs::PermissionsExt;
    let dir = fresh("compose-readonly");
    let probe = dir.join("compose.yaml");
    std::fs::set_permissions(&probe, std::fs::Permissions::from_mode(0o444)).unwrap();
    if std::fs::OpenOptions::new().write(true).open(&probe).is_ok() {
        // Root writes through a read-only mode, so no file here can be made unwritable.
        eprintln!("skipped: this user can write to a read-only file");
        return;
    }
    std::fs::set_permissions(&probe, std::fs::Permissions::from_mode(0o644)).unwrap();
    let mut daemon = Daemon::install();
    on_start(&mut daemon, &dir, |dir| {
        std::fs::set_permissions(
            dir.join("compose.yaml"),
            std::fs::Permissions::from_mode(0o444),
        )
        .unwrap();
    });
    let world = World::with(dir, daemon, Releases::standard(), Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
    assert_eq!(job.reason, Some(Reason::ComposeUnwritable));
    assert!(job.detail.unwrap().contains("by hand"));
    assert_eq!(world.running("kaeso-gateway-1").image, "sha256:new-gateway");
}

#[tokio::test]
async fn a_second_update_while_one_runs_is_refused() {
    let mut daemon = Daemon::install();
    daemon.new_health.insert("gateway".into(), Health::Starting);
    let world = World::new("busy", daemon, Verifier::default()).await;
    world.engine.begin(JOB.into(), v(TO)).unwrap();
    assert!(matches!(
        world
            .engine
            .begin("upd_01k7a3f8m2xq4v9c5r6t8w0yz2".into(), v(TO)),
        Err(BeginError::Busy)
    ));
    assert_eq!(world.engine.job(JOB).unwrap().state, JobState::Running);
    assert!(world.engine.job("upd_01k7a3f8m2xq4v9c5r6t8w0yz2").is_none());
    world.finished().await;
    assert!(
        world
            .engine
            .begin("upd_01k7a3f8m2xq4v9c5r6t8w0yz3".into(), v(TO))
            .is_ok()
    );
    world.finished().await;
}

#[tokio::test]
async fn an_update_whose_state_cannot_be_saved_never_starts() {
    let world = World::new("no-state", Daemon::install(), Verifier::default()).await;
    std::fs::remove_dir_all(world.dir.join("state")).unwrap();
    let err = world.engine.begin(JOB.into(), v(TO)).unwrap_err();
    assert!(matches!(err, BeginError::State(_)), "{err}");
    assert_eq!(world.engine.last(), None);
    assert!(world.calls("").is_empty());
}

fn fresh(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kaeso-updater-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for sub in ["maintenance", "state"] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
    }
    std::fs::write(dir.join("compose.yaml"), compose_text(FROM)).unwrap();
    dir
}

fn interrupted(step: Step, switched: Vec<Switched>) -> Saved {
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
    saved.switched = switched;
    saved.project = Some("kaeso".into());
    saved.migrates = false;
    saved
}

fn release_images() -> Vec<Image> {
    Service::ALL
        .iter()
        .map(|s| Image {
            name: s.image().into(),
            digest: digest_of(*s),
        })
        .collect()
}

fn previous(daemon: &mut Daemon, service: &str) -> String {
    let old = daemon
        .containers
        .iter_mut()
        .find(|c| c.name == format!("kaeso-{service}-1"))
        .unwrap();
    old.name = format!("kaeso-{service}-1-previous");
    old.running = false;
    old.id.clone()
}

fn switched(service: Service, old_id: String, new_id: Option<&str>, phase: Phase) -> Switched {
    Switched {
        service,
        name: format!("kaeso-{}-1", service.as_str()),
        old_id,
        new_id: new_id.map(str::to_owned),
        phase,
        stop_seconds: None,
    }
}

#[tokio::test]
async fn an_update_interrupted_while_switching_is_rolled_back_at_start() {
    let mut daemon = Daemon::install();
    let old_id = previous(&mut daemon, "gateway");
    let dir = fresh("recover");
    std::fs::write(dir.join("maintenance/active"), b"{}").unwrap();
    StateFile::new(dir.join("state"))
        .save(&interrupted(
            Step::Migrating,
            vec![switched(Service::Gateway, old_id, None, Phase::Stopping)],
        ))
        .unwrap();
    let world = World::with(dir, daemon, Releases::default(), Verifier::default()).await;
    world.engine.recover().await;
    let job = world.engine.last().unwrap();
    assert_eq!(job.state, JobState::RolledBack, "{job:?}");
    assert_eq!(job.reason, Some(Reason::Interrupted));
    assert_eq!(world.running("kaeso-gateway-1").image, "sha256:old-gateway");
    assert!(!world.maintenance());
}

#[tokio::test]
async fn a_container_created_before_the_updater_saved_it_is_removed_on_rollback() {
    let mut daemon = Daemon::install();
    let old_id = previous(&mut daemon, "gateway");
    let mut stray = daemon.container("kaeso-console-1").unwrap().clone();
    stray.id = format!("{:0<64}", "new99");
    stray.name = "kaeso-gateway-1".into();
    stray
        .labels
        .insert("com.docker.compose.service".into(), "gateway".into());
    stray.running = false;
    daemon.containers.push(stray);
    let dir = fresh("stray");
    StateFile::new(dir.join("state"))
        .save(&interrupted(
            Step::Migrating,
            vec![switched(
                Service::Gateway,
                old_id.clone(),
                None,
                Phase::Creating,
            )],
        ))
        .unwrap();
    let world = World::with(dir, daemon, Releases::default(), Verifier::default()).await;
    world.engine.recover().await;
    let job = world.engine.last().unwrap();
    assert_eq!(job.state, JobState::RolledBack, "{job:?}");
    let gateway = world.running("kaeso-gateway-1");
    assert_eq!(gateway.id, old_id);
    assert_eq!(
        world.names(),
        ["kaeso-console-1", "kaeso-gateway-1", "kaeso-updater-1"]
    );
}

#[tokio::test]
async fn a_replica_the_restart_left_stopped_starts_once_the_new_gateway_is_healthy() {
    let mut daemon = Daemon::install();
    daemon.add_gateway_replica(2);
    let old_1 = previous(&mut daemon, "gateway");
    let old_2 = {
        let c = daemon
            .containers
            .iter_mut()
            .find(|c| c.name == "kaeso-gateway-2")
            .unwrap();
        c.name = "kaeso-gateway-2-previous".into();
        c.running = false;
        c.id.clone()
    };
    let mut new = daemon.container("kaeso-console-1").unwrap().clone();
    new.id = format!("{:0<64}", "new7");
    new.name = "kaeso-gateway-1".into();
    new.image = "sha256:new-gateway".into();
    new.labels
        .insert("com.docker.compose.service".into(), "gateway".into());
    new.started = true;
    daemon.containers.push(new);
    daemon.add_pulled_image(Service::Gateway);
    let dir = fresh("recover-replica");
    let state = StateFile::new(dir.join("state"));
    state.keep_compose(&compose_text(FROM)).unwrap();
    let mut saved = interrupted(
        Step::Migrating,
        vec![
            switched(
                Service::Gateway,
                old_1,
                Some(&format!("{:0<64}", "new7")),
                Phase::Started,
            ),
            Switched {
                service: Service::Gateway,
                name: "kaeso-gateway-2".into(),
                old_id: old_2,
                new_id: None,
                phase: Phase::Creating,
                stop_seconds: Some(1),
            },
        ],
    );
    saved.images = release_images();
    state.save(&saved).unwrap();
    let world = World::with(dir, daemon, Releases::default(), Verifier::default()).await;
    world.engine.recover().await;
    let job = world.engine.last().unwrap();
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
    let replica = world.running("kaeso-gateway-2");
    assert_eq!(replica.image, "sha256:new-gateway");
    assert_eq!(replica.stop_timeout, None);
    assert_eq!(
        world.names(),
        [
            "kaeso-console-1",
            "kaeso-gateway-1",
            "kaeso-gateway-2",
            "kaeso-updater-1"
        ]
    );
}

#[tokio::test]
async fn an_update_interrupted_while_the_gateway_migrates_finishes_when_it_turns_healthy() {
    for phase in [Phase::Started, Phase::Created] {
        interrupted_while_migrating(phase).await;
    }
}

async fn interrupted_while_migrating(phase: Phase) {
    let mut daemon = Daemon::install();
    let old_id = previous(&mut daemon, "gateway");
    let mut new = daemon.container("kaeso-console-1").unwrap().clone();
    new.id = format!("{:0<64}", "new7");
    new.name = "kaeso-gateway-1".into();
    new.image = "sha256:new-gateway".into();
    new.labels
        .insert("com.docker.compose.service".into(), "gateway".into());
    new.health = Health::Slow;
    new.started = true;
    daemon.containers.push(new);
    let dir = fresh(&format!("recover-forward-{phase:?}"));
    let state = StateFile::new(dir.join("state"));
    state.keep_compose(&compose_text(FROM)).unwrap();
    let mut saved = interrupted(
        Step::Migrating,
        vec![switched(
            Service::Gateway,
            old_id,
            Some(&format!("{:0<64}", "new7")),
            phase,
        )],
    );
    saved.images = release_images();
    state.save(&saved).unwrap();
    let world = World::with(dir, daemon, Releases::default(), Verifier::default()).await;
    world.engine.recover().await;
    let job = world.engine.last().unwrap();
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
    assert_eq!(world.compose(), release_compose(TO));
    assert!(world.container("kaeso-gateway-1-previous").is_none());
}

// `docker compose up -d` removed a new container, and the updater restarted before it was put back.
#[tokio::test]
async fn an_update_restarted_without_one_of_its_new_containers_puts_it_back() {
    for (gone, step) in [
        ("console", Step::Migrating),
        ("gateway", Step::Migrating),
        ("console", Step::Online),
    ] {
        let name = format!("recover-without-{gone}-{step:?}");
        let mut daemon = Daemon::install();
        let mut entries = Vec::new();
        for service in [Service::Console, Service::Gateway] {
            daemon.add_pulled_image(service);
            let which = service.as_str();
            let mut new = daemon
                .container(&format!("kaeso-{which}-1"))
                .unwrap()
                .clone();
            let old_id = previous(&mut daemon, which);
            new.id = format!("{:0<64}", format!("new9{which}"));
            new.image = format!("sha256:new-{which}");
            entries.push(switched(service, old_id, Some(&new.id), Phase::Started));
            if which != gone {
                daemon.containers.push(new);
            }
        }
        let dir = fresh(&name);
        let state = StateFile::new(dir.join("state"));
        let mut saved = interrupted(step, entries);
        saved.images = release_images();
        saved.migrates = true;
        state.save(&saved).unwrap();
        state.keep_compose(&compose_text(FROM)).unwrap();
        let world = World::with(dir, daemon, Releases::standard(), Verifier::default()).await;
        world.engine.recover().await;
        let job = world.engine.last().unwrap();
        assert_eq!(job.state, JobState::Succeeded, "{name}: {job:?}");
        only_the_new_ones(&world, 1);
    }
}

#[tokio::test]
async fn an_update_interrupted_when_online_is_finished_and_tagged_at_start() {
    let dir = fresh("online");
    let torn = compose_text(FROM)[..20].to_vec();
    std::fs::write(dir.join("compose.yaml"), &torn).unwrap();
    let state = StateFile::new(dir.join("state"));
    state.keep_compose(&compose_text(FROM)).unwrap();
    let mut saved = interrupted(Step::Online, Vec::new());
    saved.images = release_images();
    state.save(&saved).unwrap();
    let world = World::with(
        dir,
        Daemon::install(),
        Releases::default(),
        Verifier::default(),
    )
    .await;
    world.engine.recover().await;
    let job = world.engine.last().unwrap();
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
    assert_eq!(job.reason, None);
    assert_eq!(
        world.compose(),
        release_compose(TO),
        "a torn compose.yaml is restored"
    );
    let tags: Vec<String> = world
        .calls("POST images/")
        .into_iter()
        .filter(|c| c.ends_with("/tag"))
        .collect();
    assert_eq!(tags.len(), 3, "{tags:?}");
}

#[tokio::test]
async fn compose_yaml_edited_before_a_restart_is_left_alone() {
    let dir = fresh("online-edited");
    let mut edited = compose_text(FROM);
    edited.extend_from_slice(b"  extra:\n    image: example\n");
    std::fs::write(dir.join("compose.yaml"), &edited).unwrap();
    let state = StateFile::new(dir.join("state"));
    state.keep_compose(&compose_text(FROM)).unwrap();
    state.save(&interrupted(Step::Online, Vec::new())).unwrap();
    let world = World::with(
        dir,
        Daemon::install(),
        Releases::default(),
        Verifier::default(),
    )
    .await;
    world.engine.recover().await;
    let job = world.engine.last().unwrap();
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
    assert_eq!(job.reason, Some(Reason::ComposeChanged));
    assert_eq!(world.compose(), edited);
}

#[tokio::test]
async fn an_update_interrupted_before_switching_just_failed() {
    let dir = fresh("early");
    StateFile::new(dir.join("state"))
        .save(&interrupted(Step::Verifying, Vec::new()))
        .unwrap();
    let world = World::with(
        dir,
        Daemon::install(),
        Releases::default(),
        Verifier::default(),
    )
    .await;
    world.engine.recover().await;
    let job = world.engine.last().unwrap();
    assert_eq!(
        (job.state, job.reason),
        (JobState::Failed, Some(Reason::Interrupted))
    );
    world.engine.recover().await;
    assert_eq!(world.engine.last().unwrap(), job);
}

#[tokio::test]
async fn recovery_waits_for_docker_to_answer() {
    let mut daemon = Daemon::install();
    let old_id = previous(&mut daemon, "gateway");
    daemon.version_failures = 5;
    let dir = fresh("docker-late");
    StateFile::new(dir.join("state"))
        .save(&interrupted(
            Step::Switching,
            vec![switched(Service::Gateway, old_id, None, Phase::Stopping)],
        ))
        .unwrap();
    let world = World::with(dir, daemon, Releases::default(), Verifier::default()).await;
    world.engine.recover().await;
    let job = world.engine.last().unwrap();
    assert_eq!(job.state, JobState::RolledBack, "{job:?}");
    assert_eq!(world.calls("GET version").len(), 6);
}

#[tokio::test]
async fn recovery_without_docker_hands_over_to_a_person() {
    let mut daemon = Daemon::install();
    let old_id = previous(&mut daemon, "gateway");
    daemon.version_failures = u32::MAX;
    let dir = fresh("docker-gone");
    StateFile::new(dir.join("state"))
        .save(&interrupted(
            Step::Switching,
            vec![switched(Service::Gateway, old_id, None, Phase::Stopping)],
        ))
        .unwrap();
    let world = World::with(dir, daemon, Releases::default(), Verifier::default()).await;
    world.engine.recover().await;
    let job = world.engine.last().unwrap();
    assert_eq!(job.state, JobState::NeedsAttention, "{job:?}");
    assert_eq!(job.reason, Some(Reason::DockerUnavailable));
    assert!(world.calls("POST").is_empty());
}

#[tokio::test]
async fn the_status_reports_docker_and_the_last_job() {
    let world = World::new("status", Daemon::install(), Verifier::default()).await;
    let status = world.engine.status().await;
    assert!(status.docker);
    assert_eq!(status.protocol, kaeso_update::protocol::VERSION);
    assert_eq!(status.job, None);
}

fn short_timeouts() -> Timeouts {
    Timeouts {
        quick: Duration::from_millis(200),
        slow: Duration::from_secs(600),
        stop_grace: Duration::from_millis(200),
        pull_idle: Duration::from_millis(200),
    }
}

#[tokio::test]
async fn a_docker_call_that_hangs_ends_at_its_own_timeout() {
    let mut daemon = Daemon::install();
    daemon.hang = vec!["GET version", "GET containers/", "POST containers/"];
    daemon.stall_pull = true;
    let world = World::new("hang", daemon, Verifier::default()).await;
    let docker = Docker::with_timeouts(&world.docker_url, short_timeouts()).unwrap();
    let image = Image {
        name: Service::Gateway.image().into(),
        digest: digest_of(Service::Gateway),
    };
    let bound = Duration::from_secs(10);
    let version = tokio::time::timeout(bound, docker.version()).await;
    let inspect = tokio::time::timeout(bound, docker.inspect("gatewayold")).await;
    let stop = tokio::time::timeout(bound, docker.stop("gatewayold", 0)).await;
    let pull = tokio::time::timeout(bound, docker.pull(&image)).await;
    for (what, err) in [
        ("version", version.map(|r| r.map(|_| ()))),
        ("inspect", inspect.map(|r| r.map(|_| ()))),
        ("stop", stop),
        ("pull", pull),
    ] {
        let err = err
            .unwrap_or_else(|_| panic!("{what} waited past its timeout"))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "Docker cannot be reached (timed out)",
            "{what}"
        );
    }
    assert_eq!(world.calls("POST images/create").len(), 1);
}

#[tokio::test]
async fn a_new_gateway_docker_never_answers_for_is_unhealthy_at_the_deadline() {
    let mut daemon = Daemon::install();
    daemon.hang = vec!["GET containers/new"];
    let world = World::new("inspect-hangs", daemon, Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::RolledBack, "{job:?}");
    assert_eq!(job.reason, Some(Reason::Unhealthy));
    assert!(
        job.detail
            .as_deref()
            .is_some_and(|d| d.contains("the new console was not healthy within")),
        "{job:?}"
    );
    let c = world.running("kaeso-console-1");
    assert_eq!(c.image, "sha256:old-console");
}

#[tokio::test]
async fn recovery_stops_waiting_for_a_docker_that_hangs() {
    let mut daemon = Daemon::install();
    let old_id = previous(&mut daemon, "gateway");
    daemon.hang = vec!["GET version"];
    let dir = fresh("docker-hangs");
    StateFile::new(dir.join("state"))
        .save(&interrupted(
            Step::Switching,
            vec![switched(Service::Gateway, old_id, None, Phase::Stopping)],
        ))
        .unwrap();
    let world = World::with(dir, daemon, Releases::default(), Verifier::default()).await;
    tokio::time::timeout(Duration::from_secs(10), world.engine.recover())
        .await
        .expect("recovery waited past `docker_wait`");
    let job = world.engine.last().unwrap();
    assert_eq!(job.state, JobState::NeedsAttention, "{job:?}");
    assert_eq!(job.reason, Some(Reason::DockerUnavailable));
    assert_eq!(world.calls("GET version").len(), 1);
}

fn changing_releases(postgres: &'static str) -> Releases {
    let mut releases = Releases::standard();
    releases.add_changed(
        TO,
        &Shape {
            postgres,
            ..Shape::default()
        },
    );
    releases
}

async fn changing(name: &str, daemon: Daemon, postgres: &'static str) -> World {
    World::with(
        fresh(name),
        daemon,
        changing_releases(postgres),
        Verifier::default(),
    )
    .await
}

fn job_of(saved: &str) -> serde_json::Value {
    serde_json::from_str::<serde_json::Value>(saved).unwrap()["job"].clone()
}

#[tokio::test]
async fn a_release_that_changes_compose_yaml_is_applied_by_compose_runners() {
    let world = changing("apply", Daemon::install(), FROM_MIGRATIONS).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
    assert_eq!(job.reason, None);
    assert_eq!(job.step, Step::Online);
    assert_eq!(world.compose(), changed_compose(TO));
    world.replaced().await;
    assert_eq!(world.ran(), ["pull", "stop", "up", "replace"]);
    for service in ["gateway", "console"] {
        let c = world.running(&format!("kaeso-{service}-1"));
        assert_eq!(c.image, format!("sha256:new-{service}"));
    }
    assert!(!world.maintenance());
    assert!(world.container("kaeso-gateway-1-previous").is_none());
    let left: Vec<String> = world
        .daemon
        .lock()
        .unwrap()
        .runners()
        .iter()
        .filter_map(|c| c.task().map(str::to_owned))
        .collect();
    assert_eq!(
        left,
        ["replace"],
        "every runner the update waited for is removed"
    );
    let saw = world.daemon.lock().unwrap().replace_saw.clone().unwrap();
    assert_eq!(
        job_of(&saw)["state"],
        "succeeded",
        "the updater replaces itself only once the end is saved"
    );
    let created = world.daemon.lock().unwrap().created.clone();
    let up = created
        .iter()
        .find(|s| s["Labels"]["app.kaeso.updater.task"] == "up")
        .unwrap();
    assert_eq!(up["Cmd"], serde_json::json!(["compose", "up", "1"]));
    assert_eq!(
        up["Image"],
        format!(
            "{}@{}",
            Service::Updater.image(),
            digest_of(Service::Updater)
        )
    );
    assert_eq!(up["User"], "0:0");
    assert_eq!(up["WorkingDir"], INSTALL_DIR);
    assert_eq!(up["HostConfig"]["NetworkMode"], "kaeso_docker");
    assert_eq!(up["Labels"][RUNNER_LABEL], JOB);
    let saved = StateFile::new(world.dir.join("state")).load().unwrap();
    assert_eq!(saved.applying, Some(Applying::Starting));
}

#[tokio::test]
async fn an_applied_release_whose_gateway_fails_before_migrating_is_rolled_back() {
    let mut daemon = Daemon::install();
    daemon
        .new_health
        .insert("gateway".into(), Health::Unhealthy);
    let world = changing("apply-rollback", daemon, FROM_MIGRATIONS).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::RolledBack, "{job:?}");
    assert_eq!(job.reason, Some(Reason::Unhealthy));
    assert!(
        job.detail
            .as_deref()
            .unwrap()
            .contains("kaeso-gateway-1 is unhealthy"),
        "{job:?}"
    );
    assert_eq!(world.compose(), compose_text(FROM));
    assert_eq!(world.ran(), ["pull", "stop", "up", "stop", "up"]);
    assert_eq!(world.running("kaeso-gateway-1").image, "sha256:old-gateway");
    assert_eq!(world.running("kaeso-console-1").image, "sha256:old-console");
    assert!(!world.maintenance());
}

#[tokio::test]
async fn an_applied_release_whose_gateway_may_have_migrated_is_left_for_a_person() {
    let mut daemon = Daemon::install();
    daemon.new_health.insert("gateway".into(), Health::Crash);
    let world = changing("apply-migrated", daemon, "20261101000000_next").await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::NeedsAttention, "{job:?}");
    assert_eq!(job.reason, Some(Reason::Migrated));
    let detail = job.detail.unwrap();
    assert!(detail.contains("`docker compose logs gateway`"), "{detail}");
    assert!(detail.contains("`docker compose up -d --wait`"), "{detail}");
    assert_eq!(
        world.compose(),
        changed_compose(TO),
        "the new release stays"
    );
    assert_eq!(world.ran(), ["pull", "stop", "up"]);
    assert!(!world.maintenance());
}

#[tokio::test]
async fn a_runner_that_never_finishes_is_removed_at_its_deadline() {
    let mut daemon = Daemon::install();
    daemon.runners.insert("pull", Outcome::Hang);
    let world = changing("apply-hang", daemon, FROM_MIGRATIONS).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::Failed, "{job:?}");
    assert_eq!(job.reason, Some(Reason::PullFailed));
    assert!(
        job.detail
            .as_deref()
            .unwrap()
            .contains("`docker compose pull` did not finish within"),
        "{job:?}"
    );
    assert_eq!(world.compose(), compose_text(FROM));
    assert!(world.daemon.lock().unwrap().runners().is_empty());
    assert_eq!(world.ran(), ["pull"]);
    assert!(!world.maintenance());
}

#[tokio::test]
async fn an_unpinned_image_or_a_failed_pull_changes_nothing() {
    let cases = [
        (
            Outcome::Exit(
                3,
                "the image of backup (`example/backup`) is not pinned by digest\n",
            ),
            Reason::ComposeChanged,
            "is not pinned by digest",
        ),
        (
            Outcome::Exit(1, "pull access denied for example/mailer\n"),
            Reason::PullFailed,
            "`docker compose pull` failed: pull access denied",
        ),
    ];
    for (i, (outcome, reason, says)) in cases.into_iter().enumerate() {
        let mut daemon = Daemon::install();
        daemon.runners.insert("pull", outcome);
        let world = changing(&format!("apply-pull-{i}"), daemon, FROM_MIGRATIONS).await;
        let job = update(&world, TO).await;
        assert_eq!(job.state, JobState::Failed, "{job:?}");
        assert_eq!(job.reason, Some(reason));
        assert!(job.detail.as_deref().unwrap().contains(says), "{job:?}");
        assert_eq!(world.compose(), compose_text(FROM));
        assert_eq!(world.ran(), ["pull"]);
        assert_eq!(world.running("kaeso-gateway-1").image, "sha256:old-gateway");
    }
}

// A new gateway that refuses its settings at startup can't be rolled back once a migrating
// release has started it (above), so the release's runner refuses them before the switch.
#[tokio::test]
async fn a_gateway_setting_the_new_release_refuses_keeps_the_running_release() {
    use kaeso_update::settings::{KPMR_INTERVAL, SMTP_USER, refused};
    let found = refused(|s| match s {
        s if s == KPMR_INTERVAL => Some("1m".into()),
        s if s == SMTP_USER => Some("kaeso".into()),
        _ => None,
    });
    let logs = format!(
        "{}\nThe new gateway would stop at startup with these settings, so the update stops before it switches\n",
        found.join("\n")
    );
    let mut daemon = Daemon::install();
    daemon
        .runners
        .insert("pull", Outcome::Exit(3, Box::leak(logs.into_boxed_str())));
    let world = changing("apply-refused-settings", daemon, "20261101000000_next").await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::Failed, "{job:?}");
    assert_eq!(job.reason, Some(Reason::ComposeChanged));
    assert_eq!(job.step, Step::Downloading);
    let detail = job.detail.unwrap();
    for refusal in &found {
        assert!(detail.contains(refusal.as_str()), "{detail}");
    }
    assert_eq!(
        world.compose(),
        compose_text(FROM),
        "compose.yaml is put back"
    );
    assert_eq!(world.ran(), ["pull"], "nothing is stopped or started");
    assert!(stops(&world).is_empty(), "no container was stopped");
    assert_eq!(world.running("kaeso-gateway-1").image, "sha256:old-gateway");
    assert_eq!(world.running("kaeso-console-1").image, "sha256:old-console");
    assert!(
        !world.maintenance(),
        "Caddy never said Kaeso is being updated"
    );
}

#[tokio::test]
async fn a_compose_file_of_its_own_is_never_replaced_by_a_release_that_changes_it() {
    let world = changing("apply-own", Daemon::install(), FROM_MIGRATIONS).await;
    let mut local = compose_text(FROM);
    local.extend_from_slice(b"  extra:\n    image: example\n");
    std::fs::write(world.dir.join("compose.yaml"), &local).unwrap();
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::Failed);
    assert_eq!(job.reason, Some(Reason::ComposeChanged));
    assert!(job.detail.unwrap().contains("compose.override.yaml"));
    assert_eq!(world.compose(), local);
    assert!(world.ran().is_empty());
    assert!(world.calls("POST images/create").is_empty());
}

#[tokio::test]
async fn a_release_that_changes_compose_yaml_needs_the_install_folder() {
    let world = changing("apply-folder", Daemon::install(), FROM_MIGRATIONS).await;
    world
        .daemon
        .lock()
        .unwrap()
        .containers
        .iter_mut()
        .find(|c| c.name == "kaeso-updater-1")
        .unwrap()
        .mounts = serde_json::json!([{ "Source": "/opt/kaeso/compose.yaml", "Destination": "/kaeso/compose.yaml" }]);
    let job = update(&world, TO).await;
    assert_eq!(job.reason, Some(Reason::InstallUnknown), "{job:?}");
    assert!(job.detail.unwrap().contains("/opt/kaeso/compose.yaml"));

    let dir = fresh("apply-no-folder");
    let mut settings = settings(&dir);
    settings.install_dir = None;
    let world = World::configured(
        dir,
        Daemon::install(),
        changing_releases(FROM_MIGRATIONS),
        Verifier::default(),
        settings,
    )
    .await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::Failed);
    assert_eq!(job.reason, Some(Reason::InstallUnknown));
    assert!(job.detail.unwrap().contains("KAESO_DIR is not set"));
    assert!(world.ran().is_empty());
    assert_eq!(world.compose(), compose_text(FROM));
}

#[tokio::test]
async fn an_image_only_update_replaces_the_updater_once_its_end_is_saved() {
    let world = World::new("replace", Daemon::install(), Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
    world.replaced().await;
    assert_eq!(world.ran(), ["replace"]);
    let saw = world.daemon.lock().unwrap().replace_saw.clone().unwrap();
    assert_eq!(job_of(&saw)["state"], "succeeded");
    let created = world.daemon.lock().unwrap().created.clone();
    let replace = created.last().unwrap();
    assert_eq!(
        replace["Cmd"],
        serde_json::json!(["compose", "replace", "1"])
    );
}

#[tokio::test]
async fn an_update_that_fails_never_replaces_the_updater() {
    let mut daemon = Daemon::install();
    daemon
        .new_health
        .insert("gateway".into(), Health::Unhealthy);
    let world = World::new("no-replace", daemon, Verifier::default()).await;
    let job = update(&world, TO).await;
    assert_eq!(job.state, JobState::RolledBack, "{job:?}");
    assert!(world.ran().is_empty());
}

fn applying(dir: &Path, step: Step, phase: Applying, migrates: bool) {
    let state = StateFile::new(dir.join("state"));
    state.keep_compose(&compose_text(FROM)).unwrap();
    state.keep_next(&changed_compose(TO)).unwrap();
    let mut saved = interrupted(step, Vec::new());
    saved.images = release_images();
    saved.applying = Some(phase);
    saved.migrates = migrates;
    state.save(&saved).unwrap();
}

async fn recovered(dir: PathBuf, daemon: Daemon) -> (World, Job) {
    let world = World::with(dir, daemon, Releases::default(), Verifier::default()).await;
    world.engine.recover().await;
    let job = world.engine.last().unwrap();
    (world, job)
}

#[tokio::test]
async fn an_apply_interrupted_before_anything_stopped_puts_compose_yaml_back() {
    let dir = fresh("apply-written");
    std::fs::write(dir.join("compose.yaml"), changed_compose(TO)).unwrap();
    applying(&dir, Step::Downloading, Applying::Written, false);
    let (world, job) = recovered(dir, Daemon::install()).await;
    assert_eq!(job.state, JobState::Failed, "{job:?}");
    assert_eq!(job.reason, Some(Reason::Interrupted));
    assert_eq!(world.compose(), compose_text(FROM));
    assert!(world.ran().is_empty());
}

#[tokio::test]
async fn an_apply_interrupted_while_stopping_or_rolling_back_rolls_back() {
    for phase in [Applying::Stopping, Applying::RollingBack] {
        let dir = fresh(&format!("apply-{phase:?}"));
        std::fs::write(dir.join("compose.yaml"), changed_compose(TO)).unwrap();
        applying(&dir, Step::Switching, phase, false);
        let (world, job) = recovered(dir, Daemon::install()).await;
        assert_eq!(job.state, JobState::RolledBack, "{phase:?}: {job:?}");
        assert_eq!(world.compose(), compose_text(FROM));
        assert_eq!(world.ran(), ["stop", "up"]);
        assert_eq!(world.running("kaeso-gateway-1").image, "sha256:old-gateway");
    }
}

#[tokio::test]
async fn an_apply_whose_runner_finished_during_the_restart_is_finished() {
    let dir = fresh("apply-came-up");
    std::fs::write(dir.join("compose.yaml"), changed_compose(TO)).unwrap();
    applying(&dir, Step::Migrating, Applying::Starting, true);
    let mut daemon = Daemon::install();
    daemon.containers.push(runner(JOB, "up", Some(0)));
    let (world, job) = recovered(dir, daemon).await;
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
    assert_eq!(world.compose(), changed_compose(TO));
    assert_eq!(world.ran(), ["replace"]);
    let left = world.daemon.lock().unwrap().runners();
    assert_eq!(left.len(), 1, "only the replacing runner is left");
    assert_eq!(left[0].task(), Some("replace"));
}

#[tokio::test]
async fn an_apply_interrupted_after_the_new_gateway_started_goes_forward() {
    let dir = fresh("apply-forward");
    std::fs::write(dir.join("compose.yaml"), changed_compose(TO)).unwrap();
    applying(&dir, Step::Migrating, Applying::Starting, true);
    let mut daemon = Daemon::install();
    daemon.add_pulled_image(Service::Gateway);
    daemon.containers.push(runner(JOB, "up", Some(1)));
    let gateway = daemon
        .containers
        .iter_mut()
        .find(|c| c.name == "kaeso-gateway-1")
        .unwrap();
    gateway.image = "sha256:new-gateway".into();
    let (world, job) = recovered(dir, daemon).await;
    assert_eq!(job.state, JobState::Succeeded, "{job:?}");
    assert_eq!(world.ran(), ["up", "replace"]);
    assert_eq!(world.running("kaeso-gateway-1").image, "sha256:new-gateway");
}

#[tokio::test]
async fn an_apply_interrupted_before_the_new_gateway_started_rolls_back() {
    let dir = fresh("apply-back");
    std::fs::write(dir.join("compose.yaml"), changed_compose(TO)).unwrap();
    applying(&dir, Step::Migrating, Applying::Starting, true);
    let mut daemon = Daemon::install();
    daemon.add_pulled_image(Service::Gateway);
    let (world, job) = recovered(dir, daemon).await;
    assert_eq!(job.state, JobState::RolledBack, "{job:?}");
    assert_eq!(job.reason, Some(Reason::Interrupted));
    assert_eq!(world.ran(), ["stop", "up"]);
    assert_eq!(world.compose(), compose_text(FROM));
}

#[tokio::test]
async fn leftover_runners_are_removed_at_start_once_they_end() {
    let mut daemon = Daemon::install();
    daemon.containers.push(runner("upd_older", "up", Some(1)));
    daemon.containers.push(runner(JOB, "replace", Some(0)));
    let dir = fresh("leftovers");
    let world = World::with(dir, daemon, Releases::default(), Verifier::default()).await;
    world.engine.recover().await;
    assert!(world.daemon.lock().unwrap().runners().is_empty());
    assert_eq!(world.calls("DELETE containers/runner").len(), 2);
    assert_eq!(world.engine.last(), None);
}

#[tokio::test]
async fn a_leftover_runner_that_keeps_running_is_removed_after_the_compose_timeout() {
    let mut daemon = Daemon::install();
    daemon.containers.push(runner(JOB, "replace", None));
    let dir = fresh("leftover-running");
    let world = World::with(dir, daemon, Releases::default(), Verifier::default()).await;
    world.engine.recover().await;
    assert!(world.daemon.lock().unwrap().runners().is_empty());
}
