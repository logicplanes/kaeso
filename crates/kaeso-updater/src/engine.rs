use std::collections::BTreeSet;
use std::convert::Infallible;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use kaeso_update::Version;
use kaeso_update::manifest::{self, Image, Manifest, Service};
use kaeso_update::policy;
use kaeso_update::protocol::{self, Job, JobState, Reason, Status, Step};
use kaeso_update::signature;
use serde_json::Value;
use sha2::{Digest, Sha256};
use time::OffsetDateTime;

use crate::clone;
use crate::compose::{self, ComposeFile};
use crate::compose_cli;
use crate::docker::{Docker, Listed, PROJECT_LABEL};
use crate::files::{Applying, MaintenanceFlag, Phase, Saved, StateFile, Switched};
use crate::runner::{self, Place, Task};
use crate::source::{Source, SourceError};
use crate::verify::{Subject, Verify, VerifyError, hex};

const ORDER: [Service; 2] = [Service::Console, Service::Gateway];
const PULLED: [Service; 3] = [Service::Gateway, Service::Console, Service::Updater];
const PREVIOUS_SUFFIX: &str = "-previous";
const STEADY_POLLS: u32 = 3;
const MAINTENANCE_TRIES: u32 = 10;
const CLEANUP_TRIES: u32 = 3;
const REMOVED_TRIES: u32 = 3;
const AWAY_POLLS: u32 = 2;
const REMOVED: &str = "was removed by another command, such as `docker compose up -d`";
const DETAIL_LINES: usize = 4;
const KILLED: i64 = 137;
const NEVER_STARTED: &str = "0001-01-01";
// Tells a gateway that another one serves in its place (`kaeso_server::serve::run_until`).
const HAND_OVER: &str = "SIGUSR1";

#[derive(Clone, Debug)]
pub struct Settings {
    pub compose: ComposeFile,
    pub maintenance: MaintenanceFlag,
    pub state: StateFile,
    pub hostname: String,
    pub install_dir: Option<String>,
    pub poll: Duration,
    pub gateway_timeout: Duration,
    pub console_timeout: Duration,
    pub rollback_timeout: Duration,
    pub docker_wait: Duration,
    pub compose_timeout: Duration,
    pub stop_seconds: u32,
    // How long after a container's stop timeout another command may still take it away.
    pub settle: Duration,
    pub release_keys: Vec<kaeso_crypto::signature::PublicKey>,
}

#[derive(Debug)]
struct Failure {
    reason: Reason,
    detail: String,
    // Another command took the new container away.
    removed: bool,
    // What it needed couldn't be downloaded, so nothing is known about it.
    unanswered: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    Runs,
    // It ended by itself, as it does when somebody stops it.
    Stopped,
    // It didn't end within its stop timeout.
    Killed,
    // Another command made it and hasn't started it yet.
    Waits,
    // It runs the release from before the update.
    Earlier,
    Gone,
}

fn fail(reason: Reason, detail: impl std::fmt::Display) -> Failure {
    Failure {
        reason,
        detail: detail.to_string(),
        removed: false,
        unanswered: false,
    }
}

fn unanswered(reason: Reason, detail: impl std::fmt::Display) -> Failure {
    Failure {
        unanswered: true,
        ..fail(reason, detail)
    }
}

fn not_fetched(e: SourceError) -> Failure {
    match e {
        SourceError::Status(_, 404) => fail(Reason::ManifestUnavailable, e),
        _ => unanswered(Reason::ManifestUnavailable, e),
    }
}

fn removed(service: Service) -> Failure {
    Failure {
        removed: true,
        ..fail(
            Reason::Unhealthy,
            format!("the new {} {REMOVED}", service.as_str()),
        )
    }
}

#[derive(Clone)]
struct Target {
    service: Service,
    image: Image,
    id: String,
    name: String,
    container: Value,
    old_image: Value,
    new_image: Value,
}

enum Change {
    Images,
    Apply(Box<Manifest>),
}

struct Prepared {
    from: Version,
    project: String,
    manifest: Manifest,
    pulled: Vec<(Image, Value)>,
    place: Option<Place>,
    beside: bool,
}

#[derive(Debug)]
struct Settled {
    job: String,
    task: String,
    code: Option<i64>,
}

// The release the gateway runs.
fn running(targets: &[Target]) -> Result<Version, Failure> {
    targets
        .iter()
        .find(|t| t.service == Service::Gateway)
        .and_then(|t| clone::version_of(&t.old_image))
        .and_then(|v| Version::parse(v).ok())
        .ok_or_else(|| {
            fail(
                Reason::ServicesNotFound,
                "the running gateway's image names no version",
            )
        })
}

fn docker_error(e: crate::docker::DockerError) -> Failure {
    fail(Reason::DockerUnavailable, e)
}

#[derive(Debug, thiserror::Error)]
pub enum BeginError {
    #[error("an update is already running")]
    Busy,
    #[error("the updater cannot save the update's state: {0}")]
    State(std::io::Error),
}

pub struct Engine {
    settings: Settings,
    docker: Docker,
    source: Source,
    verify: Arc<dyn Verify>,
    current: Mutex<Option<Saved>>,
    leaving: AtomicBool,
}

impl Engine {
    pub fn new(
        settings: Settings,
        docker: Docker,
        source: Source,
        verify: Arc<dyn Verify>,
    ) -> Arc<Engine> {
        let saved = settings.state.load();
        Arc::new(Engine {
            settings,
            docker,
            source,
            verify,
            current: Mutex::new(saved),
            leaving: AtomicBool::new(false),
        })
    }

    // Somebody stops the updater, and most likely the whole install with it.
    pub fn leave(&self) {
        self.leaving.store(true, Ordering::Relaxed);
    }

    fn snapshot(&self) -> Option<Saved> {
        self.current
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn update(&self, f: impl FnOnce(&mut Saved)) {
        if let Err(e) = self.record(f) {
            tracing::warn!(detail = %e.detail, "cannot save the update's state");
        }
    }

    fn record(&self, f: impl FnOnce(&mut Saved)) -> Result<(), Failure> {
        let mut guard = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(saved) = guard.as_mut() else {
            return Ok(());
        };
        f(saved);
        self.settings.state.save(saved).map_err(|e| {
            fail(
                Reason::StateUnwritable,
                format!("cannot save the update's progress: {e}"),
            )
        })
    }

    pub fn last(&self) -> Option<Job> {
        self.snapshot().map(|s| s.job)
    }

    pub fn job(&self, id: &str) -> Option<Job> {
        self.last().filter(|j| j.id == id)
    }

    pub async fn status(&self) -> Status {
        Status {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            protocol: protocol::VERSION,
            docker: self.docker.version().await.is_ok(),
            job: self.last(),
        }
    }

    pub fn begin(self: &Arc<Self>, id: String, to: Version) -> Result<Job, BeginError> {
        let job = {
            let mut guard = self.current.lock().unwrap_or_else(PoisonError::into_inner);
            if guard
                .as_ref()
                .is_some_and(|s| s.job.state == JobState::Running)
            {
                return Err(BeginError::Busy);
            }
            let saved = Saved::new(Job {
                id,
                from: String::new(),
                to: to.to_string(),
                state: JobState::Running,
                step: Step::Verifying,
                reason: None,
                rate_limited: false,
                detail: None,
                started_at: OffsetDateTime::now_utc(),
                finished_at: None,
            });
            self.settings
                .state
                .save(&saved)
                .map_err(BeginError::State)?;
            let job = saved.job.clone();
            *guard = Some(saved);
            job
        };
        let engine = Arc::clone(self);
        tokio::spawn(async move { engine.run(to).await });
        Ok(job)
    }

    fn step(&self, step: Step) {
        tracing::info!(step = step.as_str(), "update step");
        self.update(|s| s.job.step = step);
        if self.kaeso_is_away(step)
            && let Err(e) = self.settings.maintenance.set(step)
        {
            tracing::warn!(error = %e, "cannot write the maintenance flag");
        }
    }

    fn kaeso_is_away(&self, step: Step) -> bool {
        matches!(step, Step::Switching | Step::Migrating | Step::Online)
            && !self.snapshot().is_some_and(|s| s.beside)
    }

    async fn clear_maintenance(&self) -> Result<(), std::io::Error> {
        let mut tries = 0;
        loop {
            match self.settings.maintenance.clear() {
                Ok(()) => return Ok(()),
                Err(e) if tries >= MAINTENANCE_TRIES => return Err(e),
                Err(e) => {
                    tracing::warn!(error = %e, "cannot remove the maintenance flag yet");
                    tries += 1;
                    tokio::time::sleep(self.settings.poll).await;
                }
            }
        }
    }

    async fn end(&self, state: JobState, failure: Option<Failure>) {
        let (state, failure) = match self.clear_maintenance().await {
            Ok(()) => (state, failure),
            Err(e) => {
                let left = format!(
                    "the maintenance flag could not be removed ({e}), so Caddy still answers that Kaeso is being updated; delete `active` from the kaeso_maintenance volume"
                );
                let failure = match failure {
                    Some(f) => Failure {
                        detail: format!("{}; {left}", f.detail),
                        ..f
                    },
                    None => fail(Reason::StateUnwritable, left),
                };
                (JobState::NeedsAttention, Some(failure))
            }
        };
        self.update(|s| {
            s.job.state = state;
            s.job.finished_at = Some(OffsetDateTime::now_utc());
            if let Some(f) = &failure {
                s.job.ended_for(f.reason);
                s.job.detail = Some(f.detail.clone());
            }
        });
        match failure {
            Some(f) => {
                tracing::warn!(state = state.as_str(), reason = f.reason.as_str(), detail = %f.detail, "update ended")
            }
            None => tracing::info!(state = state.as_str(), "update ended"),
        }
    }

    async fn run(self: Arc<Self>, to: Version) {
        let prepared = match self.prepare(&to).await {
            Ok(p) => p,
            Err(f) => return self.end(JobState::Failed, Some(f)).await,
        };
        if let Some(place) = &prepared.place {
            return self.apply(place, &prepared.from, &to).await;
        }
        if let Err(f) = self.record(|s| s.beside = prepared.beside) {
            return self.end(JobState::Failed, Some(f)).await;
        }
        if !prepared.beside
            && let Err(e) = self.settings.maintenance.set(Step::Switching)
        {
            let f = fail(
                Reason::StateUnwritable,
                format!(
                    "cannot write the maintenance flag, so Caddy would keep sending requests to the containers being replaced: {e}"
                ),
            );
            return self.end(JobState::Failed, Some(f)).await;
        }
        self.step(Step::Switching);
        // Unless the gateways can run side by side, every one of them stops before any new one
        // starts, so no old gateway runs against a database the new one is migrating.
        let mut targets = Vec::new();
        for service in ORDER {
            let group = match self.current(&prepared, service).await {
                Ok(group) => group,
                Err(f) => return self.roll_back(f).await,
            };
            let runs_on = prepared.beside && service == Service::Gateway;
            for target in &group {
                if let Err(f) = self.retire(target, runs_on).await {
                    return self.roll_back(f).await;
                }
            }
            if service == Service::Gateway {
                self.step(Step::Migrating);
            }
            for target in &group {
                match self.bring_up(target, group.len() > 1).await {
                    Err(f) if !f.removed => return self.roll_back(f).await,
                    _ => {}
                }
            }
            targets.extend(group);
        }
        if let Err(f) = self.put_back(&targets).await {
            return self.roll_back(f).await;
        }
        self.step(Step::Online);
        self.finish(&prepared.from, &to, false, &targets).await;
    }

    // The service's containers as they are right before they are switched: `docker compose up -d`
    // recreates them after a change in .env, also while the images are downloaded.
    async fn current(&self, prepared: &Prepared, service: Service) -> Result<Vec<Target>, Failure> {
        let mut targets = self
            .targets(&prepared.project, service, &prepared.manifest)
            .await?;
        for t in &mut targets {
            let runs = clone::version_of(&t.old_image).unwrap_or("no version");
            if runs != prepared.from.to_string() {
                return Err(fail(
                    Reason::ServicesNotFound,
                    format!(
                        "the {} runs {runs} by now, not {}",
                        service.as_str(),
                        prepared.from
                    ),
                ));
            }
            if let Some((_, local)) = prepared.pulled.iter().find(|(image, _)| *image == t.image) {
                t.new_image = local.clone();
            }
        }
        Ok(targets)
    }

    async fn is_gone(&self, id: &str) -> bool {
        self.docker.inspect(id).await.is_err_and(|e| e.is_missing())
    }

    // Stops every container of the switched services but the new ones. `docker compose up -d` by
    // hand starts the previous ones again or makes others from the compose.yaml it read.
    async fn stop_others(&self) {
        let Some(saved) = self.snapshot() else {
            return;
        };
        let Some(project) = saved.project else {
            return;
        };
        let services: BTreeSet<&str> = saved.switched.iter().map(|w| w.service.as_str()).collect();
        for service in services {
            let listed = match self.docker.containers(&project, service).await {
                Ok(listed) => listed,
                Err(e) => {
                    tracing::debug!(error = %e, "cannot look for containers beside the new ones");
                    continue;
                }
            };
            for c in listed {
                let new = |w: &&Switched| w.new_id.as_ref() == Some(&c.id);
                let serves_on = |w: &&Switched| {
                    saved.beside && w.service == Service::Gateway && w.old_id == c.id
                };
                if saved.switched.iter().any(|w| new(&w) || serves_on(&w)) {
                    continue;
                }
                let runs = self.docker.inspect(&c.id).await.is_ok_and(|doc| {
                    doc.pointer("/State/Running").and_then(Value::as_bool) == Some(true)
                });
                if runs {
                    tracing::warn!(container = %c.name, "another command started this container during the update; it is stopped");
                    let seconds = saved
                        .switched
                        .iter()
                        .find(|w| w.old_id == c.id)
                        .and_then(|w| w.stop_seconds)
                        .unwrap_or(self.settings.stop_seconds);
                    if let Err(e) = self.docker.stop(&c.id, seconds).await {
                        tracing::warn!(error = %e, "cannot stop a container beside the new ones");
                    }
                }
            }
        }
    }

    async fn keep_others_stopped(&self) -> Infallible {
        loop {
            tokio::time::sleep(self.settings.poll).await;
            self.stop_others().await;
        }
    }

    // Waits for a new container that nothing of an earlier release runs beside.
    async fn healthy_alone(&self, service: Service, id: &str) -> Result<(), String> {
        let (timeout, patient) = match service {
            Service::Gateway => (self.settings.gateway_timeout, true),
            _ => (self.settings.console_timeout, false),
        };
        tokio::select! {
            ended = self.healthy(id, timeout, patient, 0) => ended,
            never = self.keep_others_stopped() => match never {},
        }
    }

    async fn bring_up(&self, t: &Target, several: bool) -> Result<(), Failure> {
        self.stop_others().await;
        let new_id = self.launch(t).await?;
        self.healthy_alone(t.service, &new_id).await.map_err(|why| {
            if why == REMOVED {
                return removed(t.service);
            }
            let which = if several {
                format!(" ({})", t.name)
            } else {
                String::new()
            };
            let service = t.service.as_str();
            fail(Reason::Unhealthy, format!("the new {service} {why}{which}"))
        })
    }

    // `docker compose up -d` by hand reads the compose.yaml from before the update. Of a service's
    // two containers it keeps the previous one, which fits that file, and removes the new one.
    // Going on would then remove the last container of the service.
    async fn put_back(&self, known: &[Target]) -> Result<(), Failure> {
        let mut last = None;
        for _ in 0..=REMOVED_TRIES {
            let Some(saved) = self.snapshot() else {
                return Ok(());
            };
            let mut gone = Vec::new();
            for w in &saved.switched {
                if let Some(id) = &w.new_id
                    && self.is_gone(id).await
                {
                    gone.push(w);
                }
            }
            let Some(first) = gone.first() else {
                return Ok(());
            };
            if last.is_none() {
                self.stop_others().await;
            }
            let mut targets = Vec::new();
            for w in &gone {
                tracing::warn!(container = %w.name, "the new container {REMOVED}; it is put back");
                targets.push(match known.iter().find(|t| t.name == w.name) {
                    Some(t) => t.clone(),
                    None if self.is_gone(&w.old_id).await => return self.mend(&saved).await,
                    None => self.target_from_switched(w, &saved.images).await?,
                });
                if let Some(project) = &saved.project {
                    self.remove_strays(project, w)
                        .await
                        .map_err(|why| fail(Reason::DockerUnavailable, why))?;
                }
            }
            last = Some(first.service);
            for t in &targets {
                match self.bring_up(t, targets.len() > 1).await {
                    Err(f) if !f.removed => return Err(f),
                    _ => {}
                }
            }
        }
        Err(last.map_or_else(|| fail(Reason::Unhealthy, REMOVED), removed))
    }

    // The updater was replaced since the switch, so nothing is left to copy the settings from.
    async fn mend(&self, saved: &Saved) -> Result<(), Failure> {
        let missing = |what: &str| fail(Reason::ServicesNotFound, what);
        let project = saved.project.as_deref();
        let project = project.ok_or_else(|| missing("the update names no project"))?;
        let image = |service: Service| saved.images.iter().find(|i| i.name == service.image());
        let updater = image(Service::Updater)
            .ok_or_else(|| missing("the update names no updater image"))?
            .reference();
        let named = self.compose_names(&saved.job.to);
        if !named.map_err(|e| fail(Reason::ComposeUnwritable, e))? {
            return Err(fail(
                Reason::ComposeChanged,
                format!(
                    "the new containers are gone, and compose.yaml doesn't name {}",
                    saved.job.to
                ),
            ));
        }
        let place = self.place(project, updater).await?;
        let limit = self.settings.gateway_timeout + self.settings.compose_timeout;
        self.compose_run(&place, Task::Mend(self.settings.gateway_timeout), limit)
            .await?;
        self.adopt(saved).await;
        Ok(())
    }

    async fn held(&self, id: &str, from: &str) -> Result<Held, crate::docker::DockerError> {
        let c = match self.docker.inspect(id).await {
            Ok(c) => c,
            Err(e) if e.is_missing() => return Ok(Held::Gone),
            Err(e) => return Err(e),
        };
        let state = |key: &str| c.pointer(&format!("/State/{key}"));
        let runs = state("Running").and_then(Value::as_bool) == Some(true);
        let started = state("StartedAt").and_then(Value::as_str);
        if !runs && started.is_some_and(|t| t.starts_with(NEVER_STARTED)) {
            return Ok(Held::Waits);
        }
        let image = match c.get("Image").and_then(Value::as_str) {
            Some(image) => self.docker.image(image).await?,
            None => None,
        };
        if image.as_ref().and_then(clone::version_of) == Some(from) {
            return Ok(Held::Earlier);
        }
        let code = state("ExitCode").and_then(Value::as_i64);
        Ok(match (runs, code) {
            (true, _) => Held::Runs,
            (false, Some(KILLED)) => Held::Killed,
            (false, _) => Held::Stopped,
        })
    }

    // Takes over the containers another command, or Compose for the updater, made of the new
    // release in place of the ones the update made.
    async fn adopt(&self, saved: &Saved) {
        let Some(project) = &saved.project else {
            return;
        };
        for w in &saved.switched {
            if let Some(id) = &w.new_id
                && !self.is_gone(id).await
            {
                continue;
            }
            let service = w.service.as_str();
            let listed = self.docker.containers(project, service).await;
            let same = listed
                .unwrap_or_default()
                .into_iter()
                .find(|c| c.name == w.name);
            if let Some(c) = same
                && matches!(
                    self.held(&c.id, &saved.job.from).await,
                    Ok(Held::Runs | Held::Stopped | Held::Killed)
                )
                && let Err(f) = self.set_phase(&w.name, Phase::Started, Some(c.id))
            {
                tracing::warn!(detail = %f.detail, "cannot save the update's state");
            }
        }
    }

    // Whether a service has gone without anybody's decision. Whoever scales a service down leaves
    // one that runs, one that somebody stops ends by itself, and one that waits to be started
    // belongs to a command that is still at work.
    async fn away(&self, saved: &Saved) -> Result<bool, crate::docker::DockerError> {
        let Some(project) = &saved.project else {
            return Ok(false);
        };
        let mut away = false;
        for service in ORDER {
            if !saved.switched.iter().any(|w| w.service == service) {
                continue;
            }
            let mut lost = true;
            for c in self.docker.containers(project, service.as_str()).await? {
                match self.held(&c.id, &saved.job.from).await? {
                    Held::Waits => return Ok(false),
                    Held::Runs | Held::Stopped => lost = false,
                    Held::Killed | Held::Earlier | Held::Gone => {}
                }
            }
            away |= lost;
        }
        Ok(away)
    }

    fn compose_names(&self, version: &str) -> Result<bool, crate::compose::ComposeError> {
        let named = format!("{}:{version}@", Service::Gateway.image());
        let compose = self.settings.compose.read()?;
        Ok(String::from_utf8_lossy(&compose).contains(&named))
    }

    // `docker compose up -d` from before the update's end may still be stopping a new container
    // and removes it then: a gateway finishes its requests first, and one of an earlier release
    // that migrates doesn't heed the signal, so Docker kills it only after its stop timeout.
    async fn look_after(&self, known: &[Target]) {
        let Some(ended) = self.snapshot().filter(|s| !s.switched.is_empty()) else {
            return;
        };
        let Some(at) = ended.job.finished_at else {
            return;
        };
        let stop = |w: &Switched| w.stop_seconds.unwrap_or(self.settings.stop_seconds);
        let stops = ended.switched.iter().map(stop).max().unwrap_or(0);
        let until = at + self.settings.settle + Duration::from_secs(stops.into());
        let mut seen = 0;
        while OffsetDateTime::now_utc() < until {
            tokio::time::sleep(self.settings.poll).await;
            let done = |s: &Saved| s.job.id == ended.job.id && s.job.state == JobState::Succeeded;
            let Some(saved) = self.snapshot().filter(done) else {
                return;
            };
            match self.away(&saved).await {
                Ok(true) => seen += 1,
                Ok(false) => seen = 0,
                Err(e) => tracing::debug!(error = %e, "cannot look for the new containers"),
            }
            if seen < AWAY_POLLS {
                continue;
            }
            seen = 0;
            // Somebody stops Kaeso, or has put another release's compose.yaml there.
            let theirs = || {
                self.leaving.load(Ordering::Relaxed)
                    || !self.compose_names(&saved.job.to).unwrap_or(false)
            };
            if theirs() {
                return;
            }
            // The runner that replaces the updater goes first: it may end this one.
            self.settle_runners().await;
            if !self.away(&saved).await.unwrap_or(false) {
                continue;
            }
            if theirs() || !self.reopen(&ended.job.id) {
                return;
            }
            tracing::warn!(
                "another command took a new container away after the update; it is put back"
            );
            self.step(Step::Online);
            if let Err(f) = self.start_again(known, &[Held::Killed]).await {
                return self.leave_to_a_person(f).await;
            }
            self.end(JobState::Succeeded, None).await;
        }
    }

    // The update counts as running again, so that none begins in between and `kaeso up` and the
    // installer wait.
    fn reopen(&self, id: &str) -> bool {
        let mut open = false;
        let saved = self.record(|s| {
            if s.job.id == id && s.job.state == JobState::Succeeded {
                s.job.state = JobState::Running;
                s.job.finished_at = None;
                open = true;
            }
        });
        if let Err(f) = saved {
            tracing::warn!(detail = %f.detail, "cannot save the update's state");
        }
        open
    }

    async fn start_again(&self, known: &[Target], ended: &[Held]) -> Result<(), Failure> {
        if let Some(saved) = self.snapshot() {
            self.adopt(&saved).await;
        }
        let saved = self.snapshot();
        for w in saved.iter().flat_map(|s| &s.switched) {
            let Some(id) = &w.new_id else {
                continue;
            };
            let from = saved.as_ref().map(|s| s.job.from.as_str());
            let held = self.held(id, from.unwrap_or_default()).await;
            if !held.is_ok_and(|h| ended.contains(&h)) {
                continue;
            }
            match self.docker.start(id).await {
                Err(e) if e.is_missing() => continue,
                started => started.map_err(docker_error)?,
            }
            let healthy = self.healthy_alone(w.service, id).await;
            healthy
                .or_else(|why| if why == REMOVED { Ok(()) } else { Err(why) })
                .map_err(|why| {
                    let service = w.service.as_str();
                    fail(Reason::Unhealthy, format!("the new {service} {why}"))
                })?;
        }
        self.put_back(known).await
    }

    fn write_compose(
        &self,
        from: &Version,
        to: &Version,
        images: &[Image],
        recovering: bool,
    ) -> Option<Failure> {
        let by_hand = format!("download the compose.yaml of {to} over the install's by hand");
        let lost = || {
            Some(fail(
                Reason::ComposeUnwritable,
                format!("{to} runs, but the updater lost its copy of compose.yaml; {by_hand}"),
            ))
        };
        let Some(kept) = self.settings.state.kept_compose() else {
            return lost();
        };
        let applied = self.snapshot().is_some_and(|s| s.applying.is_some());
        let prepared = if applied {
            match self.settings.state.next_compose() {
                Some(next) => next,
                None => return lost(),
            }
        } else {
            compose::retag(&kept, from, to, images)
        };
        let now = match self.settings.compose.read() {
            Ok(now) => now,
            Err(e) => {
                return Some(fail(
                    Reason::ComposeUnwritable,
                    format!("{to} runs, but {e}; {by_hand}"),
                ));
            }
        };
        if now == prepared {
            return None;
        }
        let torn =
            recovering && (now.is_empty() || prepared.starts_with(&now) || kept.starts_with(&now));
        if (applied || compose::retag(&now, from, to, images) != prepared) && !torn {
            return Some(fail(
                Reason::ComposeChanged,
                format!("{to} runs, but compose.yaml changed during the update; {by_hand}"),
            ));
        }
        self.settings.compose.write(&prepared).err().map(|e| {
            fail(
                Reason::ComposeUnwritable,
                format!("{to} runs, but {e}; {by_hand}"),
            )
        })
    }

    async fn finish(&self, from: &Version, to: &Version, recovering: bool, known: &[Target]) {
        let saved = self.snapshot();
        let images = saved.as_ref().map(|s| s.images.clone()).unwrap_or_default();
        let warning = self.write_compose(from, to, &images, recovering);
        for image in &images {
            if let Err(e) = self
                .docker
                .tag(&image.reference(), &image.name, &to.to_string())
                .await
            {
                tracing::warn!(error = %e, image = %image.reference(), "cannot tag the new image");
            }
        }
        // Compose may have been stopping a new one while it still counted as there, or have
        // stopped it and been cut short.
        let ended = [Held::Stopped, Held::Killed];
        let beside = saved.as_ref().is_some_and(|s| s.beside);
        let old: Vec<Switched> = saved.map(|s| s.switched).unwrap_or_default();
        if beside {
            if let Err(f) = self.start_again(known, &ended).await {
                return self.leave_to_a_person(f).await;
            }
            let gateways = old.iter().filter(|w| w.service == Service::Gateway);
            let handing_over = futures::future::join_all(gateways.map(|w| self.hand_over(w)));
            tokio::select! {
                _ = handing_over => {}
                never = self.keep_new_ones(known) => match never {},
            }
        }
        let mut left = Vec::new();
        for w in &old {
            if let Err(e) = self.remove_previous(&w.old_id).await {
                tracing::warn!(error = %e, "cannot remove a previous container");
                left.push(format!("{}{PREVIOUS_SUFFIX}", w.name));
            }
        }
        if beside && left.is_empty() {
            self.update(|s| s.beside = false);
        }
        if let Err(f) = self.start_again(known, &ended).await {
            return self.leave_to_a_person(f).await;
        }
        if left.is_empty() {
            self.end(JobState::Succeeded, warning).await;
            self.replace_rest().await;
            return self.look_after(known).await;
        }
        let names = left.join(" ");
        let cleanup = format!(
            "{to} runs, but {names} could not be removed, and no update starts while it is there; remove it with `docker rm {names}`"
        );
        let detail = match warning {
            Some(w) => format!("{}; {cleanup}", w.detail),
            None => cleanup,
        };
        self.end(
            JobState::NeedsAttention,
            Some(fail(Reason::DockerUnavailable, detail)),
        )
        .await;
    }

    // The new gateways serve, so the previous one only finishes what it has begun.
    async fn hand_over(&self, w: &Switched) {
        let usual = w.stop_seconds.unwrap_or(self.settings.stop_seconds);
        let known = match self.docker.inspect(&w.old_id).await {
            Ok(c) => clone::hands_over(&c),
            Err(e) if e.is_missing() => return,
            Err(e) => {
                tracing::warn!(error = %e, container = %w.name, "cannot look at the previous gateway; it gets the usual time to stop");
                None
            }
        };
        let (signal, seconds) = match known {
            Some(more) => (Some(HAND_OVER), usual.saturating_add(more)),
            None => (None, usual),
        };
        let until = tokio::time::Instant::now() + Duration::from_secs(seconds.into());
        let mut warned = false;
        loop {
            // The call waits as long as the gateway takes. Something in between may give up on it,
            // or it never reached Docker, so it is made again: one more signal changes nothing.
            let left = until.saturating_duration_since(tokio::time::Instant::now());
            let left = u32::try_from(left.as_millis().div_ceil(1_000)).unwrap_or(seconds);
            let Err(e) = self.docker.stop_with(signal, &w.old_id, left).await else {
                return;
            };
            if !std::mem::replace(&mut warned, true) {
                tracing::warn!(error = %e, container = %w.name, "cannot wait for the previous gateway in one call; asking again until it has ended");
            }
            if left == 0 || !self.runs(&w.old_id).await {
                return;
            }
            tokio::time::sleep(self.settings.poll).await;
        }
    }

    // Puts a new container back that another command takes away while a previous gateway still
    // finishes its requests, which may take minutes.
    async fn keep_new_ones(&self, known: &[Target]) -> Infallible {
        let mut seen = 0;
        loop {
            tokio::time::sleep(self.settings.poll).await;
            let Some(saved) = self.snapshot() else {
                continue;
            };
            seen = match self.away(&saved).await {
                Ok(true) => seen + 1,
                _ => 0,
            };
            // Somebody stops Kaeso, or has put another release's compose.yaml there.
            if seen < AWAY_POLLS
                || self.leaving.load(Ordering::Relaxed)
                || !self.compose_names(&saved.job.to).unwrap_or(false)
            {
                continue;
            }
            seen = 0;
            tracing::warn!("another command took a new container away; it is put back");
            if let Err(f) = self.start_again(known, &[Held::Killed]).await {
                tracing::warn!(detail = %f.detail, "cannot put a new container back yet");
            }
        }
    }

    // Also `true` when Docker doesn't say.
    async fn runs(&self, id: &str) -> bool {
        match self.docker.inspect(id).await {
            Ok(c) => c.pointer("/State/Running").and_then(Value::as_bool) == Some(true),
            Err(e) => !e.is_missing(),
        }
    }

    async fn leave_to_a_person(&self, failure: Failure) {
        let detail = format!(
            "{}; run the installer again, or `kaeso up`, which start what is missing",
            failure.detail
        );
        self.end(JobState::NeedsAttention, Some(fail(failure.reason, detail)))
            .await;
    }

    async fn remove_previous(&self, id: &str) -> Result<(), crate::docker::DockerError> {
        let mut tries = 0;
        loop {
            match self.docker.remove(id).await {
                Ok(()) => return Ok(()),
                Err(e) if tries >= CLEANUP_TRIES => return Err(e),
                Err(_) => {
                    tries += 1;
                    tokio::time::sleep(self.settings.poll).await;
                }
            }
        }
    }

    async fn verified(&self, name: &str, content: &[u8], commit: &str) -> Result<(), Failure> {
        self.verify
            .verify(Subject {
                name,
                content,
                commit,
            })
            .await
            .map_err(|e| match e {
                VerifyError::Limited(_) => unanswered(Reason::RateLimited, e),
                VerifyError::Fetch(..) => unanswered(Reason::ManifestUnavailable, e),
                _ => fail(Reason::Unverified, e),
            })
    }

    // The release's own Ed25519 and ML-DSA-87 signatures, checked besides GitHub's attestation,
    // whose certificates are classical; required only once this build trusts release keys.
    async fn signed(&self, version: &Version, manifest: &[u8]) -> Result<(), Failure> {
        let keys = &self.settings.release_keys;
        if keys.is_empty() {
            return Ok(());
        }
        let signature = match self
            .source
            .asset(version, signature::ASSET, signature::MAX_BYTES)
            .await
        {
            Ok(bytes) => Some(bytes),
            Err(SourceError::Status(_, 404)) => None,
            Err(e) => return Err(not_fetched(e)),
        };
        signature::verify(manifest, signature.as_deref(), keys)
            .map(|_| ())
            .map_err(|e| fail(Reason::Unverified, format!("release.json is refused: {e}")))
    }

    async fn release(&self, version: &Version) -> Result<(Vec<u8>, Manifest), Failure> {
        let bytes = self
            .source
            .asset(version, manifest::ASSET, manifest::MAX_BYTES)
            .await
            .map_err(not_fetched)?;
        let manifest =
            Manifest::parse(&bytes, version).map_err(|e| fail(Reason::ManifestInvalid, e))?;
        self.signed(version, &bytes).await?;
        self.verified(manifest::ASSET, &bytes, &manifest.commit)
            .await?;
        Ok((bytes, manifest))
    }

    async fn prepare(&self, to: &Version) -> Result<Prepared, Failure> {
        let (_, manifest) = self.release(to).await?;
        if manifest.updater_protocol > protocol::VERSION {
            return Err(fail(
                Reason::UpdaterOutdated,
                format!(
                    "the release needs updater protocol {}",
                    manifest.updater_protocol
                ),
            ));
        }
        let project = self.project().await?;
        self.update(|s| s.project = Some(project.clone()));
        let from = running(&self.all_targets(&project, &manifest).await?)?;
        self.update(|s| s.job.from = from.to_string());
        if *to <= from {
            return Err(fail(Reason::NotNewer, format!("{from} runs already")));
        }
        if policy::is_major(&from, to) {
            return Err(fail(Reason::Major, format!("{to} is a new major version")));
        }
        if manifest.asks_for_steps_after(&from) {
            return Err(fail(
                Reason::ManualSteps,
                format!(
                    "a release from {from} to {to} asks for steps by hand ({})",
                    manifest
                        .manual_since
                        .as_deref()
                        .unwrap_or(&manifest.version)
                ),
            ));
        }
        let change = self.compose_change(&manifest, &from, to).await?;
        let place = match &change {
            Change::Images => None,
            Change::Apply(_) => Some(
                self.place(&project, manifest.image(Service::Updater).reference())
                    .await?,
            ),
        };
        let images: Vec<Image> = PULLED.iter().map(|s| manifest.image(*s).clone()).collect();
        for image in &images {
            let index = self.source.index(image).await.map_err(|e| {
                let reason = match e {
                    SourceError::Mismatch(_) => Reason::Unverified,
                    _ => Reason::PullFailed,
                };
                fail(reason, e)
            })?;
            self.verified(&image.name, &index, &manifest.commit).await?;
        }
        self.update(|s| s.images = images.clone());
        self.step(Step::Downloading);
        let mut pulled: Vec<(Image, Value)> = Vec::new();
        for image in &images {
            self.docker
                .pull(image)
                .await
                .map_err(|e| fail(Reason::PullFailed, e))?;
            let local = self
                .docker
                .image(&image.reference())
                .await
                .map_err(|e| fail(Reason::DockerUnavailable, e))?
                .ok_or_else(|| {
                    fail(
                        Reason::PullFailed,
                        format!("{} is not in Docker after the pull", image.reference()),
                    )
                })?;
            let says = clone::version_of(&local).unwrap_or("no version");
            if says != to.to_string() {
                return Err(fail(
                    Reason::Unverified,
                    format!("{} says it is {says}, not {to}", image.reference()),
                ));
            }
            pulled.push((image.clone(), local));
        }
        let running = match change {
            Change::Apply(running) => Some(running),
            Change::Images => None,
        };
        let migrates = self.migrates(&from, &manifest, running.as_deref()).await;
        self.update(|s| s.migrates = migrates);
        // Compose, which applies a changed compose.yaml, stops what it replaces first.
        let beside = place.is_none()
            && (!migrates || manifest.runs_beside(&from))
            && self
                .targets(&project, Service::Gateway, &manifest)
                .await?
                .iter()
                .all(|t| clone::can_run_twice(&t.container));
        Ok(Prepared {
            from,
            project,
            manifest,
            pulled,
            place,
            beside,
        })
    }

    async fn migrates(&self, from: &Version, to: &Manifest, known: Option<&Manifest>) -> bool {
        if let Some(running) = known {
            return running.migrations != to.migrations;
        }
        match self.release(from).await {
            Ok((_, running)) => running.migrations != to.migrations,
            Err(f) => {
                tracing::info!(detail = %f.detail, "the running release's migrations are unknown; the update counts as migrating the database");
                true
            }
        }
    }

    async fn project(&self) -> Result<String, Failure> {
        let me = self
            .docker
            .inspect(&self.settings.hostname)
            .await
            .map_err(|e| fail(Reason::DockerUnavailable, e))?;
        me.pointer(&format!("/Config/Labels/{PROJECT_LABEL}"))
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| {
                fail(
                    Reason::ServicesNotFound,
                    "the updater does not run in a Compose project",
                )
            })
    }

    async fn all_targets(
        &self,
        project: &str,
        manifest: &Manifest,
    ) -> Result<Vec<Target>, Failure> {
        let mut targets = Vec::new();
        for service in ORDER {
            targets.extend(self.targets(project, service, manifest).await?);
        }
        Ok(targets)
    }

    async fn targets(
        &self,
        project: &str,
        service: Service,
        manifest: &Manifest,
    ) -> Result<Vec<Target>, Failure> {
        let listed = self
            .docker
            .containers(project, service.as_str())
            .await
            .map_err(|e| fail(Reason::DockerUnavailable, e))?;
        let (left, mut current): (Vec<Listed>, Vec<Listed>) = listed
            .into_iter()
            .partition(|c| c.name.ends_with(PREVIOUS_SUFFIX));
        if let Some(stale) = left.first() {
            return Err(fail(
                Reason::ServicesNotFound,
                format!(
                    "{} is left from an earlier update; remove it with `docker rm {}` first",
                    stale.name, stale.name
                ),
            ));
        }
        if current.is_empty() {
            return Err(fail(
                Reason::ServicesNotFound,
                format!("{project} has no {} container", service.as_str()),
            ));
        }
        current.sort_by(|a, b| a.name.cmp(&b.name));
        let mut targets = Vec::with_capacity(current.len());
        for Listed { id, .. } in &current {
            targets.push(self.target_of(service, id, manifest).await?);
        }
        Ok(targets)
    }

    async fn target_of(
        &self,
        service: Service,
        id: &str,
        manifest: &Manifest,
    ) -> Result<Target, Failure> {
        let container = self
            .docker
            .inspect(id)
            .await
            .map_err(|e| fail(Reason::DockerUnavailable, e))?;
        if container.pointer("/State/Running").and_then(Value::as_bool) != Some(true) {
            return Err(fail(
                Reason::ServicesNotFound,
                format!("the {} is not running", service.as_str()),
            ));
        }
        let image_id = container
            .get("Image")
            .and_then(Value::as_str)
            .ok_or_else(|| fail(Reason::ServicesNotFound, "a container names no image"))?;
        let old_image = self
            .docker
            .image(image_id)
            .await
            .map_err(|e| fail(Reason::DockerUnavailable, e))?
            .ok_or_else(|| fail(Reason::ServicesNotFound, "the running image is missing"))?;
        let name = clone::name(&container).map_err(|e| fail(Reason::ServicesNotFound, e))?;
        Ok(Target {
            service,
            image: manifest.image(service).clone(),
            id: id.to_owned(),
            name,
            container,
            old_image,
            new_image: Value::Null,
        })
    }

    async fn compose_change(
        &self,
        manifest: &Manifest,
        from: &Version,
        to: &Version,
    ) -> Result<Change, Failure> {
        let asset = self
            .source
            .asset(to, manifest::COMPOSE_ASSET, compose::MAX_BYTES)
            .await
            .map_err(|e| fail(Reason::ManifestUnavailable, e))?;
        if hex(&Sha256::digest(&asset)) != manifest.compose.sha256 {
            return Err(fail(
                Reason::ManifestInvalid,
                "compose.yaml of the release does not match the manifest",
            ));
        }
        let local = self
            .settings
            .compose
            .read()
            .map_err(|e| fail(Reason::ComposeUnwritable, e))?;
        let images: Vec<Image> = PULLED.iter().map(|s| manifest.image(*s).clone()).collect();
        let change = if compose::retag(&local, from, to, &images) == asset {
            Change::Images
        } else {
            let running = self.published(&local, from).await?;
            self.settings.state.keep_next(&asset).map_err(|e| {
                fail(
                    Reason::StateUnwritable,
                    format!("cannot keep the new compose.yaml: {e}"),
                )
            })?;
            Change::Apply(Box::new(running))
        };
        self.settings
            .compose
            .writable()
            .map_err(|e| fail(Reason::ComposeUnwritable, e))?;
        self.settings.state.keep_compose(&local).map_err(|e| {
            fail(
                Reason::StateUnwritable,
                format!("cannot keep a copy of compose.yaml: {e}"),
            )
        })?;
        Ok(change)
    }

    // A release that changes compose.yaml replaces the whole file, so the install's must be the
    // running release's own, as its signed manifest names it, or an edit would be lost.
    async fn published(&self, local: &[u8], from: &Version) -> Result<Manifest, Failure> {
        let own = "compose.yaml differs from the running release's; move your own changes to compose.override.yaml";
        let (_, running) = self.release(from).await.map_err(|f| {
            if f.unanswered {
                return f;
            }
            fail(
                Reason::ComposeChanged,
                format!(
                    "the release changes compose.yaml, and the running release's can't be checked ({}); update with the installer",
                    f.detail
                ),
            )
        })?;
        let theirs = self
            .source
            .asset(from, manifest::COMPOSE_ASSET, compose::MAX_BYTES)
            .await
            .map_err(|e| fail(Reason::ManifestUnavailable, e))?;
        if hex(&Sha256::digest(&theirs)) != running.compose.sha256 {
            return Err(fail(
                Reason::ManifestInvalid,
                "compose.yaml of the running release does not match its manifest",
            ));
        }
        let pinned: Vec<Image> = PULLED.iter().map(|s| running.image(*s).clone()).collect();
        if local == theirs.as_slice() || compose::retag(local, from, from, &pinned) == theirs {
            Ok(running)
        } else {
            Err(fail(Reason::ComposeChanged, own))
        }
    }

    fn set_phase(&self, name: &str, phase: Phase, new_id: Option<String>) -> Result<(), Failure> {
        self.record(|s| {
            if let Some(w) = s.switched.iter_mut().find(|w| w.name == name) {
                w.phase = phase;
                if new_id.is_some() {
                    w.new_id = new_id;
                }
            }
        })
    }

    fn spec_of(&self, t: &Target) -> Result<Value, Failure> {
        let mut spec = clone::spec(
            &t.container,
            &t.old_image,
            &t.new_image,
            &t.image.reference(),
        )
        .map_err(|e| fail(Reason::ServicesNotFound, e))?;
        if t.service == Service::Gateway {
            clone::start_period(&mut spec, self.settings.gateway_timeout);
        }
        crate::guard::container(&t.name, &spec, &t.container).map_err(|why| {
            fail(
                Reason::DockerUnavailable,
                crate::docker::DockerError::Forbidden {
                    what: format!("create {}", t.name),
                    why,
                },
            )
        })?;
        Ok(spec)
    }

    // Stops the running container and frees its name; the service is away from here on. A gateway
    // that `runs_on` keeps serving under its other name.
    async fn retire(&self, t: &Target, runs_on: bool) -> Result<(), Failure> {
        let docker = |e: crate::docker::DockerError| fail(Reason::DockerUnavailable, e);
        self.spec_of(t)?;
        let stop_seconds = clone::stop_timeout(&t.container);
        self.record(|s| {
            s.switched.push(Switched {
                service: t.service,
                name: t.name.clone(),
                old_id: t.id.clone(),
                new_id: None,
                phase: Phase::Stopping,
                stop_seconds,
            })
        })?;
        if !runs_on {
            self.docker
                .stop(&t.id, stop_seconds.unwrap_or(self.settings.stop_seconds))
                .await
                .map_err(docker)?;
        }
        self.docker
            .rename(&t.id, &format!("{}{PREVIOUS_SUFFIX}", t.name))
            .await
            .map_err(docker)?;
        self.set_phase(&t.name, Phase::Creating, None)
    }

    async fn launch(&self, t: &Target) -> Result<String, Failure> {
        let docker = |e: crate::docker::DockerError| fail(Reason::DockerUnavailable, e);
        let spec = self.spec_of(t)?;
        let new_id = self
            .docker
            .create(&t.name, &spec, &t.container)
            .await
            .map_err(docker)?;
        // One that ran before may have migrated the database, whatever becomes of this one.
        let ran = self.snapshot().is_some_and(|s| {
            let before = s.switched.iter().find(|w| w.name == t.name);
            before.is_some_and(|w| w.phase == Phase::Started)
        });
        let phase = if ran { Phase::Started } else { Phase::Created };
        self.set_phase(&t.name, phase, Some(new_id.clone()))?;
        self.docker.start(&new_id).await.map_err(|e| {
            if e.is_missing() {
                removed(t.service)
            } else {
                docker(e)
            }
        })?;
        self.set_phase(&t.name, Phase::Started, None)?;
        Ok(new_id)
    }

    async fn healthy(
        &self,
        id: &str,
        timeout: Duration,
        patient: bool,
        restarted_before: u64,
    ) -> Result<(), String> {
        let deadline = tokio::time::Instant::now() + timeout;
        tokio::time::timeout_at(deadline, self.poll_health(id, patient, restarted_before))
            .await
            .unwrap_or_else(|_| {
                Err(format!(
                    "was not healthy within {} seconds",
                    timeout.as_secs()
                ))
            })
    }

    async fn poll_health(
        &self,
        id: &str,
        patient: bool,
        restarted_before: u64,
    ) -> Result<(), String> {
        let mut steady = 0;
        let mut again = false;
        loop {
            match self.docker.inspect(id).await {
                Ok(c) => {
                    let state = c.get("State").cloned().unwrap_or(Value::Null);
                    let restarts = c.get("RestartCount").and_then(Value::as_u64).unwrap_or(0);
                    let health = state.pointer("/Health/Status").and_then(Value::as_str);
                    let running = state.get("Running").and_then(Value::as_bool) == Some(true);
                    if restarts > restarted_before
                        || state.get("Restarting").and_then(Value::as_bool) == Some(true)
                    {
                        return Err("restarted after a crash".into());
                    }
                    if !running {
                        // Another command that stops a container removes it right after.
                        tokio::time::sleep(self.settings.poll).await;
                        if self.is_gone(id).await {
                            return Err(REMOVED.into());
                        }
                        let code = state.get("ExitCode").and_then(Value::as_i64).unwrap_or(-1);
                        // It never ends without an error unless it is told to stop.
                        if code == 0 && !again {
                            again = true;
                            self.docker.start(id).await.map_err(|e| e.to_string())?;
                            continue;
                        }
                        return Err(format!("stopped with exit code {code}"));
                    }
                    match health {
                        Some("healthy") => return Ok(()),
                        Some("unhealthy") if !patient => {
                            return Err("reported itself unhealthy".into());
                        }
                        Some(_) => {}
                        None => {
                            steady += 1;
                            if steady >= STEADY_POLLS {
                                return Ok(());
                            }
                        }
                    }
                }
                Err(e) if e.is_missing() => return Err(REMOVED.into()),
                Err(e) => tracing::debug!(error = %e, "cannot inspect the new container yet"),
            }
            tokio::time::sleep(self.settings.poll).await;
        }
    }

    async fn remove_strays(&self, project: &str, w: &Switched) -> Result<(), String> {
        let listed = self
            .docker
            .containers(project, w.service.as_str())
            .await
            .map_err(|e| e.to_string())?;
        for stray in listed
            .iter()
            .filter(|c| c.name == w.name && c.id != w.old_id)
        {
            self.docker
                .remove(&stray.id)
                .await
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    async fn restore(&self, w: &Switched, project: Option<&str>) -> Result<(), String> {
        let before = match self.docker.inspect(&w.old_id).await {
            Ok(before) => Some(before),
            Err(e) if e.is_missing() => None,
            Err(e) => return Err(e.to_string()),
        };
        let Some(before) = before else {
            return self.keep_what_is_there(w, project).await;
        };
        if let Some(new_id) = &w.new_id {
            let seconds = w.stop_seconds.unwrap_or(self.settings.stop_seconds);
            if let Err(e) = self.docker.stop(new_id, seconds).await {
                tracing::warn!(error = %e, "cannot stop the new container");
            }
            self.docker
                .remove(new_id)
                .await
                .map_err(|e| e.to_string())?;
        }
        if let Some(project) = project {
            self.remove_strays(project, w).await?;
        }
        if clone::name(&before).ok().as_deref() != Some(w.name.as_str()) {
            self.docker.rename(&w.old_id, &w.name).await.map_err(|e| {
                format!(
                    "the previous {} keeps its name {}{PREVIOUS_SUFFIX}: {e}",
                    w.service.as_str(),
                    w.name
                )
            })?;
        }
        let restarted_before = before
            .get("RestartCount")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        self.docker
            .start(&w.old_id)
            .await
            .map_err(|e| e.to_string())?;
        self.healthy(
            &w.old_id,
            self.settings.rollback_timeout,
            false,
            restarted_before,
        )
        .await
        .map_err(|why| format!("the previous {} {why}", w.service.as_str()))
    }

    // The previous container is gone. `docker compose up -d` may have made another one of its
    // release in its place; otherwise the new one is the last of its service and stays.
    async fn keep_what_is_there(&self, w: &Switched, project: Option<&str>) -> Result<(), String> {
        let service = w.service.as_str();
        let listed = match project {
            Some(project) => self.docker.containers(project, service).await,
            None => Ok(Vec::new()),
        };
        let there = listed
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|c| c.name == w.name);
        let Some(c) = there else {
            return Err(format!("the previous {service} is gone"));
        };
        self.docker.start(&c.id).await.map_err(|e| e.to_string())?;
        self.healthy(&c.id, self.settings.rollback_timeout, false, u64::MAX)
            .await
            .map_err(|why| format!("the previous {service} is gone, and its successor {why}"))?;
        if w.new_id.as_ref() == Some(&c.id) {
            return Err(format!(
                "the previous {service} is gone, so the new one stays"
            ));
        }
        Ok(())
    }

    async fn started_gateway(&self, saved: &Saved) -> Option<Switched> {
        for w in &saved.switched {
            if w.service == Service::Gateway && self.has_started(w).await {
                return Some(w.clone());
            }
        }
        None
    }

    async fn has_started(&self, w: &Switched) -> bool {
        match (w.phase, w.new_id.as_deref()) {
            (Phase::Started, _) => true,
            (Phase::Created, Some(id)) => {
                let started_at = match self.docker.inspect(id).await {
                    Ok(c) => c
                        .pointer("/State/StartedAt")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    Err(e) => {
                        tracing::warn!(error = %e, "cannot tell whether the new gateway started; it counts as started");
                        return true;
                    }
                };
                started_at.is_some_and(|t| !t.starts_with(NEVER_STARTED))
            }
            _ => false,
        }
    }

    // Replicas the restart caught between stopping and starting: rebuilt from their previous
    // container, since the new gateway already runs and may have migrated the database.
    async fn relaunch_rest(&self, saved: &Saved, healthy_id: &str) -> Result<(), Failure> {
        let left: Vec<Switched> = saved
            .switched
            .iter()
            .filter(|w| w.phase != Phase::Started && w.new_id.as_deref() != Some(healthy_id))
            .cloned()
            .collect();
        for w in left {
            let new_id = match w.new_id.as_deref() {
                Some(id) if w.phase == Phase::Created => {
                    self.docker
                        .start(id)
                        .await
                        .map_err(|e| fail(Reason::DockerUnavailable, e))?;
                    self.set_phase(&w.name, Phase::Started, None)?;
                    id.to_owned()
                }
                _ => {
                    let target = self.target_from_switched(&w, &saved.images).await?;
                    self.launch(&target).await?
                }
            };
            self.healthy_alone(w.service, &new_id)
                .await
                .map_err(|why| {
                    fail(
                        Reason::Unhealthy,
                        format!("the new {} {why} ({})", w.service.as_str(), w.name),
                    )
                })?;
        }
        Ok(())
    }

    async fn target_from_switched(
        &self,
        w: &Switched,
        images: &[Image],
    ) -> Result<Target, Failure> {
        let docker = |e: crate::docker::DockerError| fail(Reason::DockerUnavailable, e);
        let missing = |what: String| fail(Reason::ServicesNotFound, what);
        let image = images
            .iter()
            .find(|i| i.name == w.service.image())
            .cloned()
            .ok_or_else(|| missing(format!("the update names no {} image", w.service.as_str())))?;
        let mut container = self.docker.inspect(&w.old_id).await.map_err(docker)?;
        // The previous container was renamed when it stopped; the new one takes the name back.
        if let Some(fields) = container.as_object_mut() {
            fields.insert("Name".into(), Value::String(format!("/{}", w.name)));
        }
        let image_id = container
            .get("Image")
            .and_then(Value::as_str)
            .ok_or_else(|| missing("a container names no image".into()))?;
        let old_image = self
            .docker
            .image(image_id)
            .await
            .map_err(docker)?
            .ok_or_else(|| missing("the previous image is missing".into()))?;
        let new_image = self
            .docker
            .image(&image.reference())
            .await
            .map_err(docker)?
            .ok_or_else(|| missing(format!("{} is not in Docker", image.reference())))?;
        Ok(Target {
            service: w.service,
            image,
            id: w.old_id.clone(),
            name: w.name.clone(),
            container,
            old_image,
            new_image,
        })
    }

    async fn roll_back(&self, failure: Failure) {
        let Some(saved) = self.snapshot() else {
            return self.end(JobState::Failed, Some(failure)).await;
        };
        if saved.switched.is_empty() {
            return self.end(JobState::Failed, Some(failure)).await;
        }
        let gateway = if saved.migrates {
            self.started_gateway(&saved).await
        } else {
            None
        };
        if failure.removed && gateway.is_some() {
            let detail = format!(
                "{}, {REMOVED_TRIES} times; the new gateway may have migrated the database, so the previous release wasn't put back",
                failure.detail
            );
            return self.leave_to_a_person(fail(Reason::Migrated, detail)).await;
        }
        if let Some(w) = gateway {
            let kept: Vec<String> = saved
                .switched
                .iter()
                .map(|s| format!("{}{PREVIOUS_SUFFIX}", s.name))
                .collect();
            let done = if saved.beside {
                // Beside the previous one it would get a part of the requests.
                for new in saved.switched.iter().filter(|s| s.service == w.service) {
                    let Some(id) = &new.new_id else { continue };
                    let seconds = new.stop_seconds.unwrap_or(self.settings.stop_seconds);
                    if let Err(e) = self.docker.stop(id, seconds).await {
                        tracing::warn!(error = %e, container = %new.name, "cannot stop the new gateway");
                    }
                }
                "it was stopped and the previous gateway serves on, but can't start again; the previous ones are"
            } else if saved.switched.len() > 1 {
                "the new console and gateway were left in place and the previous ones stay stopped as"
            } else {
                "the new gateway was left in place and the previous ones stay stopped as"
            };
            let detail = format!(
                "{}; the new gateway may have migrated the database, so {done} {}",
                failure.detail,
                kept.join(" and ")
            );
            tracing::warn!(gateway = %w.name, "the update needs a person");
            return self
                .end(
                    JobState::NeedsAttention,
                    Some(fail(Reason::Migrated, detail)),
                )
                .await;
        }
        let mut problems = Vec::new();
        for w in saved.switched.iter().rev() {
            if let Err(e) = self.restore(w, saved.project.as_deref()).await {
                problems.push(e);
            }
        }
        let problems = if problems.is_empty() {
            String::new()
        } else {
            format!("; rolling back failed: {}", problems.join("; "))
        };
        if problems.is_empty() {
            self.end(JobState::RolledBack, Some(failure)).await;
        } else {
            self.end(
                JobState::RollbackFailed,
                Some(fail(
                    failure.reason,
                    format!("{}{problems}", failure.detail),
                )),
            )
            .await;
        }
    }

    async fn place(&self, project: &str, image: String) -> Result<Place, Failure> {
        let unknown = |why: String| fail(Reason::InstallUnknown, why);
        let dir = self.settings.install_dir.clone().ok_or_else(|| {
            unknown(
                "KAESO_DIR is not set for the updater; set it in .env to the install's folder and run `docker compose up -d --wait`".into(),
            )
        })?;
        let me = self
            .docker
            .inspect(&self.settings.hostname)
            .await
            .map_err(docker_error)?;
        let source = me
            .get("Mounts")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find(|m| {
                m.get("Destination").and_then(Value::as_str) == Some(crate::config::COMPOSE_FILE)
            })
            .and_then(|m| m.get("Source").and_then(Value::as_str))
            .map(str::to_owned)
            .ok_or_else(|| unknown("the updater's container doesn't mount compose.yaml".into()))?;
        if source != format!("{dir}/compose.yaml") {
            return Err(unknown(format!(
                "KAESO_DIR is {dir}, but the install's compose.yaml is {source}; set KAESO_DIR to its folder"
            )));
        }
        let network = self.proxy_network(project, &me).await?;
        Ok(Place {
            image,
            dir,
            project: project.to_owned(),
            network,
        })
    }

    async fn proxy_network(&self, project: &str, me: &Value) -> Result<String, Failure> {
        let networks = |c: &Value| -> Vec<String> {
            c.pointer("/NetworkSettings/Networks")
                .and_then(Value::as_object)
                .map(|n| n.keys().cloned().collect())
                .unwrap_or_default()
        };
        let mine = networks(me);
        let proxies = self
            .docker
            .containers(project, "docker-proxy")
            .await
            .map_err(docker_error)?;
        for proxy in proxies {
            let shared = networks(&self.docker.inspect(&proxy.id).await.map_err(docker_error)?)
                .into_iter()
                .find(|n| mine.contains(n));
            if let Some(network) = shared {
                return Ok(network);
            }
        }
        Err(fail(
            Reason::ServicesNotFound,
            format!("{project} has no docker-proxy on a network the updater shares"),
        ))
    }

    async fn compose_run(&self, place: &Place, task: Task, limit: Duration) -> Result<(), Failure> {
        let job = self.snapshot().map(|s| s.job.id).unwrap_or_default();
        let id = self
            .docker
            .create_runner(&runner::spec(place, task, &job))
            .await
            .map_err(docker_error)?;
        let ended = match self.docker.start(&id).await {
            Ok(()) => self.runner_exit(&id, limit).await,
            Err(e) => Err(e.to_string()),
        };
        let logs = self
            .docker
            .logs(&id, runner::LOG_LINES)
            .await
            .unwrap_or_default();
        if let Err(e) = self.docker.remove(&id).await {
            tracing::warn!(error = %e, "cannot remove the compose runner");
        }
        let reason = |code: Option<i64>| match (task, code) {
            (Task::Pull, Some(c)) if c == i64::from(compose_cli::REFUSED) => Reason::ComposeChanged,
            (Task::Pull, _) => Reason::PullFailed,
            (Task::Up(_) | Task::Mend(_), _) => Reason::Unhealthy,
            _ => Reason::DockerUnavailable,
        };
        let said = runner::last_lines(&logs, DETAIL_LINES);
        let command = match task {
            Task::Mend(_) => "up",
            _ => task.name(),
        };
        match ended {
            Ok(0) => Ok(()),
            Ok(code) => Err(fail(
                reason(Some(code)),
                format!("`docker compose {command}` failed: {said}"),
            )),
            Err(why) => Err(fail(
                reason(None),
                format!("`docker compose {command}` {why}"),
            )),
        }
    }

    async fn runner_exit(&self, id: &str, limit: Duration) -> Result<i64, String> {
        let deadline = tokio::time::Instant::now() + limit;
        let polled = tokio::time::timeout_at(deadline, async {
            loop {
                match self.docker.inspect(id).await {
                    Ok(c)
                        if c.pointer("/State/Running").and_then(Value::as_bool) == Some(false) =>
                    {
                        return c
                            .pointer("/State/ExitCode")
                            .and_then(Value::as_i64)
                            .unwrap_or(-1);
                    }
                    Ok(_) => {}
                    Err(e) => tracing::debug!(error = %e, "cannot inspect the compose runner yet"),
                }
                tokio::time::sleep(self.settings.poll).await;
            }
        })
        .await;
        polled.map_err(|_| format!("did not finish within {} seconds", limit.as_secs()))
    }

    // A runner outlives the updater that started it: the one that replaces the updater always
    // does, and an update's goes on through a restart, so its result decides the recovery.
    async fn settle_runners(&self) -> Vec<Settled> {
        let listed = match self.docker.labeled(runner::JOB_LABEL).await {
            Ok(l) => l,
            Err(e) => {
                tracing::warn!(error = %e, "cannot look for compose runners");
                return Vec::new();
            }
        };
        let mut settled = Vec::new();
        for Listed { id, .. } in listed {
            let code = self
                .runner_exit(&id, self.settings.compose_timeout)
                .await
                .ok();
            let label = |c: &Value, key: &str| {
                c.pointer(&format!("/Config/Labels/{key}"))
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned()
            };
            let (job, task) = match self.docker.inspect(&id).await {
                Ok(c) => (label(&c, runner::JOB_LABEL), label(&c, runner::TASK_LABEL)),
                Err(_) => (String::new(), String::new()),
            };
            if code != Some(0) {
                let logs = self
                    .docker
                    .logs(&id, runner::LOG_LINES)
                    .await
                    .unwrap_or_default();
                tracing::warn!(%task, ?code, logs = %runner::last_lines(&logs, DETAIL_LINES), "a compose runner did not succeed");
            }
            if let Err(e) = self.docker.remove(&id).await {
                tracing::warn!(error = %e, "cannot remove a compose runner");
            }
            settled.push(Settled { job, task, code });
        }
        settled
    }

    async fn replace_rest(&self) {
        let Some(saved) = self.snapshot() else {
            return;
        };
        let image = saved
            .images
            .iter()
            .find(|i| i.name == Service::Updater.image())
            .map(Image::reference);
        let (Some(project), Some(image)) = (saved.project.as_deref(), image) else {
            return;
        };
        let place = match self.place(project, image).await {
            Ok(p) => p,
            Err(f) => {
                return tracing::warn!(detail = %f.detail, "the updater does not replace itself");
            }
        };
        let spec = runner::spec(
            &place,
            Task::Replace(self.settings.console_timeout),
            &saved.job.id,
        );
        let started = match self.docker.create_runner(&spec).await {
            Ok(id) => self.docker.start(&id).await,
            Err(e) => Err(e),
        };
        match started {
            Ok(()) => tracing::info!("the updater replaces itself and the rest of the release"),
            Err(e) => tracing::warn!(error = %e, "the updater does not replace itself"),
        }
    }

    async fn apply(&self, place: &Place, from: &Version, to: &Version) {
        let (Some(old), Some(new)) = (
            self.settings.state.kept_compose(),
            self.settings.state.next_compose(),
        ) else {
            let f = fail(
                Reason::StateUnwritable,
                "the updater lost its copies of compose.yaml",
            );
            return self.end(JobState::Failed, Some(f)).await;
        };
        if let Err(f) = self.record(|s| s.applying = Some(Applying::Written)) {
            return self.end(JobState::Failed, Some(f)).await;
        }
        if let Err(e) = self.settings.compose.write(&new) {
            return self.unwrite(&old, fail(Reason::ComposeUnwritable, e)).await;
        }
        if let Err(f) = self
            .compose_run(place, Task::Pull, self.settings.compose_timeout)
            .await
        {
            return self.unwrite(&old, f).await;
        }
        if let Err(e) = self.settings.maintenance.set(Step::Switching) {
            let f = fail(
                Reason::StateUnwritable,
                format!(
                    "cannot write the maintenance flag, so Caddy would keep sending requests to the containers being replaced: {e}"
                ),
            );
            return self.unwrite(&old, f).await;
        }
        self.step(Step::Switching);
        if let Err(f) = self.record(|s| s.applying = Some(Applying::Stopping)) {
            return self.apply_roll_back(place, f).await;
        }
        // Compose stops every gateway replica before it starts any new one, as the switch does.
        if let Err(f) = self
            .compose_run(place, Task::Stop, self.settings.compose_timeout)
            .await
        {
            return self.apply_roll_back(place, f).await;
        }
        self.step(Step::Migrating);
        if let Err(f) = self.record(|s| s.applying = Some(Applying::Starting)) {
            return self.apply_roll_back(place, f).await;
        }
        let up = Task::Up(self.settings.gateway_timeout);
        let limit = self.settings.gateway_timeout + self.settings.compose_timeout;
        if let Err(f) = self.compose_run(place, up, limit).await {
            return self.apply_failed(place, to, f).await;
        }
        self.step(Step::Online);
        self.finish(from, to, false, &[]).await;
    }

    async fn unwrite(&self, old: &[u8], failure: Failure) {
        match self.settings.compose.write(old) {
            Ok(()) => self.end(JobState::Failed, Some(failure)).await,
            Err(e) => {
                let detail = format!(
                    "{}; nothing was switched, but compose.yaml couldn't be put back ({e}): put compose.yaml.previous from the updater volume back before you run `docker compose up`",
                    failure.detail
                );
                self.end(
                    JobState::NeedsAttention,
                    Some(fail(Reason::ComposeUnwritable, detail)),
                )
                .await;
            }
        }
    }

    async fn new_gateway_started(&self, saved: &Saved) -> bool {
        let image = saved
            .images
            .iter()
            .find(|i| i.name == Service::Gateway.image());
        let (Some(project), Some(image)) = (saved.project.as_deref(), image) else {
            return true;
        };
        let id = match self.docker.image(&image.reference()).await {
            Ok(Some(doc)) => doc.get("Id").and_then(Value::as_str).map(str::to_owned),
            _ => return true,
        };
        let Ok(listed) = self
            .docker
            .containers(project, Service::Gateway.as_str())
            .await
        else {
            return true;
        };
        for c in listed {
            let Ok(doc) = self.docker.inspect(&c.id).await else {
                return true;
            };
            let started = doc
                .pointer("/State/StartedAt")
                .and_then(Value::as_str)
                .is_some_and(|t| !t.starts_with(NEVER_STARTED));
            if started && doc.get("Image").and_then(Value::as_str) == id.as_deref() {
                return true;
            }
        }
        false
    }

    async fn apply_failed(&self, place: &Place, to: &Version, failure: Failure) {
        let Some(saved) = self.snapshot() else {
            return self.end(JobState::Failed, Some(failure)).await;
        };
        if saved.migrates && self.new_gateway_started(&saved).await {
            let detail = format!(
                "{}; the new gateway may have migrated the database, so {to} stays in place: find out why with `docker compose logs gateway`, fix it and run `docker compose up -d --wait`, or restore the backup and go back to the previous release",
                failure.detail
            );
            tracing::warn!("the update needs a person");
            return self
                .end(
                    JobState::NeedsAttention,
                    Some(fail(Reason::Migrated, detail)),
                )
                .await;
        }
        self.apply_roll_back(place, failure).await;
    }

    async fn apply_roll_back(&self, place: &Place, failure: Failure) {
        self.update(|s| s.applying = Some(Applying::RollingBack));
        let mut problems = Vec::new();
        match self.settings.state.kept_compose() {
            None => {
                problems.push("the updater lost its copy of the previous compose.yaml".to_owned())
            }
            Some(old) => {
                if let Err(e) = self.settings.compose.write(&old) {
                    problems.push(e.to_string());
                }
            }
        }
        if problems.is_empty() {
            for task in [Task::Stop, Task::Up(self.settings.rollback_timeout)] {
                let limit = self.settings.rollback_timeout + self.settings.compose_timeout;
                if let Err(f) = self.compose_run(place, task, limit).await {
                    problems.push(f.detail);
                }
            }
        }
        if problems.is_empty() {
            return self.end(JobState::RolledBack, Some(failure)).await;
        }
        let detail = format!(
            "{}; rolling back failed: {}",
            failure.detail,
            problems.join("; ")
        );
        self.end(JobState::RollbackFailed, Some(fail(failure.reason, detail)))
            .await;
    }

    async fn recover_apply(
        &self,
        saved: &Saved,
        applying: Applying,
        versions: (&Version, &Version),
        settled: &[Settled],
    ) {
        let (from, to) = versions;
        let interrupted = fail(
            Reason::Interrupted,
            "the updater restarted while it applied the new compose.yaml",
        );
        let image = saved
            .images
            .iter()
            .find(|i| i.name == Service::Updater.image())
            .map(Image::reference);
        let place = match (saved.project.as_deref(), image) {
            (Some(project), Some(image)) => self.place(project, image).await,
            _ => Err(fail(
                Reason::ServicesNotFound,
                "the saved update names no project or updater image",
            )),
        };
        let place = match place {
            Ok(p) => p,
            Err(f) => {
                let detail = format!(
                    "{}; {}: check compose.yaml and the containers, then run `docker compose up -d --wait`",
                    interrupted.detail, f.detail
                );
                return self
                    .end(JobState::NeedsAttention, Some(fail(f.reason, detail)))
                    .await;
            }
        };
        match applying {
            Applying::Written => match self.settings.state.kept_compose() {
                Some(old) => self.unwrite(&old, interrupted).await,
                None => {
                    self.apply_roll_back(&place, interrupted).await;
                }
            },
            Applying::Stopping | Applying::RollingBack => {
                self.apply_roll_back(&place, interrupted).await;
            }
            Applying::Starting => {
                let came_up = settled
                    .iter()
                    .any(|r| r.job == saved.job.id && r.task == "up" && r.code == Some(0));
                if came_up {
                    self.step(Step::Online);
                    return self.finish(from, to, true, &[]).await;
                }
                if !(saved.migrates && self.new_gateway_started(saved).await) {
                    return self.apply_roll_back(&place, interrupted).await;
                }
                let up = Task::Up(self.settings.gateway_timeout);
                let limit = self.settings.gateway_timeout + self.settings.compose_timeout;
                match self.compose_run(&place, up, limit).await {
                    Ok(()) => {
                        self.step(Step::Online);
                        self.finish(from, to, true, &[]).await;
                    }
                    Err(f) => self.apply_failed(&place, to, f).await,
                }
            }
        }
    }

    async fn docker_answers(&self) -> bool {
        let deadline = tokio::time::Instant::now() + self.settings.docker_wait;
        let mut last = None;
        let answered = tokio::time::timeout_at(deadline, async {
            loop {
                match self.docker.version().await {
                    Ok(_) => return,
                    Err(e) => last = Some(e),
                }
                tokio::time::sleep(self.settings.poll).await;
            }
        })
        .await
        .is_ok();
        if !answered {
            let error = last.map_or_else(|| "timed out".to_owned(), |e| e.to_string());
            tracing::warn!(%error, "Docker does not answer");
        }
        answered
    }

    pub async fn recover(&self) {
        let Some(saved) = self.snapshot().filter(|s| s.job.state == JobState::Running) else {
            self.settle_runners().await;
            if self.last().is_some_and(|j| j.state == JobState::Succeeded) {
                self.look_after(&[]).await;
            }
            return;
        };
        tracing::warn!(
            step = saved.job.step.as_str(),
            "the updater restarted during an update"
        );
        if !self.docker_answers().await {
            let detail = format!(
                "the updater restarted during the update and Docker did not answer within {} seconds; check the gateway and console containers",
                self.settings.docker_wait.as_secs()
            );
            let state = if saved.switched.is_empty() {
                JobState::Failed
            } else {
                JobState::NeedsAttention
            };
            return self
                .end(state, Some(fail(Reason::DockerUnavailable, detail)))
                .await;
        }
        let settled = self.settle_runners().await;
        let interrupted = fail(
            Reason::Interrupted,
            "the updater restarted during the update",
        );
        let versions = (
            Version::parse(&saved.job.from),
            Version::parse(&saved.job.to),
        );
        if let (Ok(from), Ok(to)) = versions {
            if saved.job.step == Step::Online {
                if let Err(f) = self.put_back(&[]).await {
                    return self.leave_to_a_person(f).await;
                }
                return self.finish(&from, &to, true, &[]).await;
            }
            if let Some(applying) = saved.applying {
                return self
                    .recover_apply(&saved, applying, (&from, &to), &settled)
                    .await;
            }
            if self.started_gateway(&saved).await.is_some()
                && let Err(f) = self.put_back(&[]).await
            {
                return self.roll_back(f).await;
            }
            let saved = self.snapshot().unwrap_or_else(|| saved.clone());
            let started = self.started_gateway(&saved).await;
            if let Some(new_id) = started.as_ref().and_then(|w| w.new_id.as_deref())
                && self.healthy_alone(Service::Gateway, new_id).await.is_ok()
            {
                if let Err(f) = self.relaunch_rest(&saved, new_id).await {
                    return self.end(JobState::NeedsAttention, Some(f)).await;
                }
                if let Err(f) = self.put_back(&[]).await {
                    return self.roll_back(f).await;
                }
                self.step(Step::Online);
                return self.finish(&from, &to, true, &[]).await;
            }
        }
        if saved.switched.is_empty() {
            return self.end(JobState::Failed, Some(interrupted)).await;
        }
        self.roll_back(interrupted).await;
    }
}
