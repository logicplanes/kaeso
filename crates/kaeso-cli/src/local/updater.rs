use std::time::Duration;

use kaeso_update::protocol::{RECORD_DIR, RECORD_FILE, RUNNER_LABEL};
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::commands::Ctx;
use crate::error::{Failure, Outcome};
use crate::i18n::tr;
use crate::stop::{Listening, Step, stopped};

use super::docker;
use super::install::Install;
use super::manage::{self, Service};

pub(super) const UPDATER: &str = "updater";
// What the updater needs to reach Docker. It starts last, once Kaeso itself is up.
const ITS_OWN: [&str; 4] = [UPDATER, "updater-init", "docker-proxy", "docker-filter"];
const POLL: Duration = Duration::from_secs(2);
// The gateway gives an update up after an hour without a word from the updater.
const LOST_AFTER: Duration = Duration::from_secs(3600);
// Longer than the ten minutes the updater gives a gateway, so an update it picked up again
// after a restart of the machine ends by itself.
const AT_LEAST: Duration = Duration::from_secs(900);
// Ctrl+C reaches Docker Compose too, which then ends by itself.
const GRACE: Duration = Duration::from_secs(5);

// Only what an updater that finds an update of its own unfinished would act on, and the flag
// that has Caddy answer that Kaeso is being updated.
const SET_ASIDE: &str =
    r#"grep -q '"state": *"running"' /state/job.json && rm -f /state/job.json /maintenance/active"#;

pub(super) fn starts_last(service: &str) -> bool {
    ITS_OWN.contains(&service)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Job {
    id: String,
    to: String,
    state: String,
    step: String,
    started_at: Option<OffsetDateTime>,
}

impl Job {
    fn running(&self) -> bool {
        self.state == "running"
    }

    fn doing(&self) -> String {
        match self.step.as_str() {
            "verifying" => tr!("checking the release", "prüft das Release", "正在检查版本"),
            "downloading" => tr!(
                "downloading the images",
                "lädt die Images herunter",
                "正在下载镜像"
            ),
            "switching" => tr!(
                "switching to the new version",
                "stellt auf die neue Version um",
                "正在切换到新版本"
            ),
            "migrating" => tr!(
                "updating the database",
                "aktualisiert die Datenbank",
                "正在更新数据库"
            ),
            _ => tr!("finishing", "schließt ab", "正在收尾"),
        }
    }
}

// `docker cp … -` prints a tar archive with this one file: the first JSON object in it.
fn job_in(archive: &str) -> Option<Job> {
    let json = archive.get(archive.find('{')?..)?;
    let saved: Value = serde_json::Deserializer::from_str(json)
        .into_iter()
        .next()?
        .ok()?;
    let job = saved.get("job")?;
    let text = |key: &str| {
        job.get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    Some(Job {
        id: text("id"),
        to: text("to"),
        state: text("state"),
        step: text("step"),
        started_at: OffsetDateTime::parse(&text("started_at"), &Rfc3339).ok(),
    })
}

// The updater's own record, which is there whether or not the gateway, PostgreSQL or the
// updater itself runs. The outer `None` is a container that was replaced since it was listed.
async fn job_of(container: &str) -> Outcome<Option<Option<Job>>> {
    let record = format!("{container}:{RECORD_DIR}/{RECORD_FILE}");
    let ran = docker::run(None, ["cp", &record, "-"]).await?;
    if ran.ok() {
        return Ok(Some(job_in(&ran.out)));
    }
    let said = ran.err.to_lowercase();
    if said.contains("no such container") {
        return Ok(None);
    }
    if said.contains("could not find the file") || said.contains("no such file") {
        return Ok(Some(None));
    }
    Err(docker::with_what_docker_said(
        Failure::failed(tr!(
            "Docker couldn't say whether the updater is installing a release, so nothing was changed.",
            "Docker konnte nicht sagen, ob der Updater gerade ein Release installiert; daher wurde nichts geändert.",
            "Docker 无法确认更新器是否正在安装版本，因此未作任何更改。"
        )),
        &ran.err,
    ))
}

// The containers that run Docker Compose for the updater. The last one replaces the updater
// after the update has ended, so it outlives both.
async fn runners(job: &Job) -> Outcome<Vec<String>> {
    let filter = format!("label={RUNNER_LABEL}={}", job.id);
    let ran = docker::run(None, ["ps", "--filter", &filter, "--format", "{{.ID}}"]).await?;
    Ok(ran.out.split_whitespace().map(str::to_owned).collect())
}

fn can_act(service: &Service) -> bool {
    !matches!(service.state.as_str(), "exited" | "created" | "dead")
}

#[derive(Clone, Copy, Debug, Default)]
struct Seen {
    // Its record names an update that hasn't ended.
    working: bool,
    runner: bool,
    up: bool,
    // This command stopped it.
    stopped_here: bool,
    late: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Next {
    Free,
    Stop,
    Wait,
    Resume,
    SetAside,
}

fn next(seen: Seen) -> Next {
    let busy = seen.runner || (seen.working && (seen.up || seen.stopped_here));
    match seen {
        _ if busy && seen.late => Next::SetAside,
        Seen { runner: true, .. } => Next::Wait,
        Seen {
            working: true,
            up: true,
            ..
        } => Next::Wait,
        // An update began between the look and the stop. The updater ends it by itself.
        Seen {
            working: true,
            stopped_here: true,
            ..
        } => Next::Resume,
        Seen { working: true, .. } => Next::SetAside,
        Seen { up: true, .. } => Next::Stop,
        _ => Next::Free,
    }
}

fn patience(started_at: Option<OffsetDateTime>, now: OffsetDateTime) -> Duration {
    let age = started_at
        .and_then(|at| Duration::try_from(now - at).ok())
        .unwrap_or_default();
    LOST_AFTER.saturating_sub(age).max(AT_LEAST)
}

// What the last look showed, so a line is printed only when something changed.
#[derive(Default)]
struct Watch {
    told: Option<(String, String)>,
    waited_for: Option<Job>,
    until: Option<(String, tokio::time::Instant)>,
}

impl Watch {
    fn late(&mut self, job: &Job) -> bool {
        let now = tokio::time::Instant::now();
        match &self.until {
            Some((id, until)) if *id == job.id => now >= *until,
            _ => {
                let left = patience(job.started_at, OffsetDateTime::now_utc());
                self.until = Some((job.id.clone(), now + left));
                false
            }
        }
    }

    fn tell(&mut self, ctx: &Ctx, job: &Job) {
        let step = if job.running() {
            &job.step
        } else {
            "replacing"
        };
        let now = (job.id.clone(), step.to_owned());
        if self.told.as_ref() == Some(&now) {
            return;
        }
        let to = &job.to;
        if self.told.as_ref().is_none_or(|(id, _)| *id != job.id) {
            ctx.out.progress(&tr!(
                "The updater is installing Kaeso {to} right now, which takes a minute or two; waiting until it is done…",
                "Der Updater installiert gerade Kaeso {to}, was ein bis zwei Minuten dauert; es wird gewartet, bis er fertig ist …",
                "更新器正在安装 Kaeso {to}，需要一两分钟；正在等待其完成…"
            ));
        }
        let doing = if job.running() {
            job.doing()
        } else {
            tr!("replacing itself", "ersetzt sich selbst", "正在替换自身")
        };
        ctx.out.progress(&tr!(
            "Updater: {doing}…",
            "Updater: {doing} …",
            "更新器：{doing}…"
        ));
        ctx.out
            .event(&json!({ "event": "waiting_for_updater", "version": job.to, "step": step }));
        self.told = Some(now);
        self.waited_for = Some(job.clone());
    }

    // The release the updater installed while this command waited for it.
    fn installed(&mut self, ctx: &Ctx, job: Option<&Job>) -> Option<String> {
        let waited_for = self.waited_for.take()?;
        let to = waited_for.to;
        if job.is_some_and(|job| job.id == waited_for.id && job.state == "succeeded") {
            return Some(to);
        }
        ctx.out.progress(&tr!(
            "The updater didn't install Kaeso {to}; Instance › Updates in the console says why. Going on…",
            "Der Updater hat Kaeso {to} nicht installiert; Instanz › Updates in der Konsole nennt den Grund. Es geht weiter …",
            "更新器未能安装 Kaeso {to}；控制台的“实例 › 更新”中说明了原因。继续执行…"
        ));
        None
    }
}

async fn stop_container(id: &str) -> Outcome<()> {
    let ran = docker::run(None, ["stop", id]).await?;
    if ran.ok() || ran.err.to_lowercase().contains("no such container") {
        return Ok(());
    }
    Err(docker::with_what_docker_said(
        Failure::failed(tr!(
            "The updater couldn't be stopped, so nothing was changed.",
            "Der Updater ließ sich nicht anhalten; daher wurde nichts geändert.",
            "无法停止更新器，因此未作任何更改。"
        )),
        &ran.err,
    ))
}

async fn started(id: &str) -> bool {
    docker::run(None, ["start", id])
        .await
        .is_ok_and(|ran| ran.ok())
}

// Runs where the updater's files are, as the user who owns them. Its own container has no shell.
async fn forget(install: &Install) -> Outcome<docker::Ran> {
    docker::run(
        Some(&install.dir),
        [
            "compose",
            "run",
            "--rm",
            "--no-deps",
            "-T",
            "--user",
            "65532:65532",
            "updater-init",
            "sh",
            "-c",
            SET_ASIDE,
        ],
    )
    .await
}

// An updater that starts and finds an update unfinished finishes it or goes back to the release
// before. After its containers were removed halfway, that would undo what this start brings up.
pub(super) async fn forget_unfinished(install: &Install) -> Outcome<()> {
    let volume = format!("{}_updater", install.project());
    let listed = docker::run(
        None,
        ["volume", "ls", "-q", "--filter", &format!("name={volume}")],
    )
    .await?;
    if listed.out.lines().any(|line| line.trim() == volume) {
        forget(install).await?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
struct Ended {
    terminated: Option<tokio::signal::unix::Signal>,
    hung_up: Option<tokio::signal::unix::Signal>,
}

// `nohup` has SIGHUP ignored, and listening for it would end that.
#[cfg(target_os = "linux")]
fn hang_ups_are_ignored(status: &str) -> bool {
    status
        .lines()
        .find_map(|line| line.strip_prefix("SigIgn:"))
        .and_then(|mask| u64::from_str_radix(mask.trim(), 16).ok())
        .is_some_and(|mask| mask & 1 == 1)
}

#[cfg(target_os = "linux")]
impl Ended {
    fn listen() -> Ended {
        use tokio::signal::unix::{SignalKind, signal};
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        Ended {
            terminated: signal(SignalKind::terminate()).ok(),
            hung_up: (!hang_ups_are_ignored(&status))
                .then(|| signal(SignalKind::hangup()).ok())
                .flatten(),
        }
    }

    async fn wait(&mut self) {
        async fn one(signal: &mut Option<tokio::signal::unix::Signal>) {
            match signal {
                Some(signal) => {
                    signal.recv().await;
                }
                None => std::future::pending().await,
            }
        }
        tokio::select! {
            () = one(&mut self.terminated) => {}
            () = one(&mut self.hung_up) => {}
        }
    }
}

// The updater runs only on Linux.
#[cfg(not(target_os = "linux"))]
struct Ended;

#[cfg(not(target_os = "linux"))]
impl Ended {
    fn listen() -> Ended {
        Ended
    }

    async fn wait(&mut self) {
        std::future::pending().await
    }
}

struct Found {
    id: String,
    up: bool,
    job: Option<Job>,
    runners: Vec<String>,
}

async fn look(install: &Install) -> Outcome<Option<Found>> {
    loop {
        let services = manage::services(install).await?;
        let updaters = services.iter().filter(|s| s.name == UPDATER);
        let Some(updater) = updaters.max_by_key(|s| can_act(s)) else {
            return Ok(None);
        };
        let Some(job) = job_of(&updater.id).await? else {
            tokio::time::sleep(POLL).await;
            continue;
        };
        let runners = match &job {
            Some(job) => runners(job).await?,
            None => Vec::new(),
        };
        return Ok(Some(Found {
            id: updater.id.clone(),
            up: can_act(updater),
            job,
            runners,
        }));
    }
}

// The updater stands still from here until `during` ends.
pub(super) struct Held<'a> {
    ctx: &'a Ctx,
    install: &'a Install,
    // The container this command stopped.
    stopped: Option<String>,
    guard: Option<(Listening<'a>, Ended)>,
}

// Waits until the updater installs nothing any more.
pub(super) async fn settled(ctx: &Ctx, install: &Install) -> Outcome<Option<String>> {
    let mut held = Held::new(ctx, install);
    let installed = held.quiet(false).await;
    held.put_back().await;
    installed
}

// Waits until the updater installs nothing, then keeps it from starting anything.
pub(super) async fn hold<'a>(ctx: &'a Ctx, install: &'a Install) -> Outcome<Held<'a>> {
    let mut held = Held::new(ctx, install);
    match held.quiet(true).await {
        Ok(_) => Ok(held),
        Err(failure) => {
            held.put_back().await;
            Err(failure)
        }
    }
}

impl<'a> Held<'a> {
    fn new(ctx: &'a Ctx, install: &'a Install) -> Held<'a> {
        Held {
            ctx,
            install,
            stopped: None,
            guard: None,
        }
    }

    async fn quiet(&mut self, hold: bool) -> Outcome<Option<String>> {
        let mut watch = Watch::default();
        loop {
            if self.ctx.stop.is_asked() {
                return Err(stopped());
            }
            let Some(found) = look(self.install).await? else {
                return Ok(watch.installed(self.ctx, None));
            };
            let job = found.job.as_ref();
            let seen = Seen {
                working: job.is_some_and(Job::running),
                runner: !found.runners.is_empty(),
                up: found.up,
                stopped_here: self.stopped.is_some(),
                late: job.is_some_and(|job| watch.late(job)),
            };
            match (next(seen), job) {
                (Next::Wait, Some(job)) => {
                    watch.tell(self.ctx, job);
                    tokio::time::sleep(POLL).await;
                }
                (Next::Resume, _) => self.put_back().await,
                (Next::SetAside, Some(job)) => self.set_aside(&found, job).await?,
                (Next::Stop, _) if hold => self.stop(&found.id).await?,
                _ => return Ok(watch.installed(self.ctx, job)),
            }
        }
    }

    async fn stop(&mut self, id: &str) -> Outcome<()> {
        self.ctx
            .stop
            .enter(Step::Updater(self.install.name.clone()));
        self.guard
            .get_or_insert_with(|| (self.ctx.stop.listen(), Ended::listen()));
        self.stopped = Some(id.to_owned());
        stop_container(id).await
    }

    async fn set_aside(&mut self, found: &Found, job: &Job) -> Outcome<()> {
        let to = &job.to;
        self.ctx.out.progress(&tr!(
            "The updater never finished installing Kaeso {to}, so its update is set aside.",
            "Der Updater hat die Installation von Kaeso {to} nie abgeschlossen; sein Update wird daher verworfen.",
            "更新器未能完成 Kaeso {to} 的安装，因此放弃该次更新。"
        ));
        self.ctx
            .out
            .event(&json!({ "event": "update_set_aside", "version": to }));
        if found.up {
            self.stop(&found.id).await?;
        }
        for runner in &found.runners {
            stop_container(runner).await?;
        }
        let ran = forget(self.install).await?;
        if !ran.ok()
            && let Some(Some(left)) = job_of(&found.id).await?
            && left.running()
        {
            return Err(docker::with_what_docker_said(
                Failure::failed(tr!(
                    "The updater's unfinished update couldn't be set aside, so nothing was changed.",
                    "Das unfertige Update des Updaters ließ sich nicht verwerfen; daher wurde nichts geändert.",
                    "无法放弃更新器未完成的更新，因此未作任何更改。"
                )),
                &ran.err,
            ));
        }
        Ok(())
    }

    async fn put_back(&mut self) {
        if let Some(id) = self.stopped.take()
            && !started(&id).await
        {
            // Compose may have replaced it since.
            let now = manage::services(self.install).await.unwrap_or_default();
            let updaters = now.iter().filter(|s| s.name == UPDATER);
            if let Some(updater) = updaters.max_by_key(|s| can_act(s))
                && !can_act(updater)
                && !started(&updater.id).await
            {
                let name = &self.install.name;
                self.ctx.out.progress(&tr!(
                    "The updater couldn't be started again; `kaeso up {name}` starts it.",
                    "Der Updater ließ sich nicht wieder starten; `kaeso up {name}` startet ihn.",
                    "无法重新启动更新器；可用 `kaeso up {name}` 启动。"
                ));
            }
        }
        self.guard = None;
        self.ctx.stop.enter(Step::Free);
    }

    pub(super) async fn release(mut self) {
        self.put_back().await;
    }

    // Runs the command's own work. What starts the services starts the updater again, too;
    // whenever it didn't get that far, the updater is put back here.
    pub(super) async fn during<T>(mut self, work: impl Future<Output = Outcome<T>>) -> Outcome<T> {
        let ctx = self.ctx;
        let mut work = Box::pin(work);
        let ended = tokio::select! {
            outcome = &mut work => Some(outcome),
            () = ctx.stop.asked() => None,
            () = wait(&mut self.guard) => None,
        };
        let outcome = match ended {
            Some(outcome) => outcome,
            None => {
                ctx.stop.ask();
                tokio::time::timeout(GRACE, &mut work)
                    .await
                    .unwrap_or_else(|_| Err(stopped()))
            }
        };
        // Ends a Docker command that still runs, before the updater comes back.
        drop(work);
        let name = &self.install.name;
        let outcome = outcome.map_err(|failure| {
            if ctx.stop.is_asked() {
                stopped().hint(tr!(
                    "Kaeso \"{name}\" may be only partly up; `kaeso up {name}` starts what is missing.",
                    "Kaeso „{name}“ läuft möglicherweise nur teilweise; `kaeso up {name}` startet, was fehlt.",
                    "Kaeso“{name}”可能只有部分服务在运行；可用 `kaeso up {name}` 启动其余服务。"
                ))
            } else {
                failure
            }
        });
        if outcome.is_err() || (self.stopped.is_some() && !enabled(self.install).await) {
            self.put_back().await;
        }
        outcome
    }
}

async fn enabled(install: &Install) -> bool {
    manage::known_services(install)
        .await
        .is_ok_and(|names| names.iter().any(|name| name == UPDATER))
}

async fn wait(guard: &mut Option<(Listening<'_>, Ended)>) {
    match guard {
        Some((_, ended)) => ended.wait().await,
        None => std::future::pending().await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECORD: &str = r#"{
  "job": {
    "id": "upd_01k7a3f8m2xq4v9c5r6t8w0yz1",
    "from": "1.3.0",
    "to": "1.4.0",
    "state": "running",
    "step": "migrating",
    "reason": null,
    "detail": "a \"state\": \"succeeded\" in a text",
    "started_at": "2026-10-16T23:33:36Z",
    "finished_at": null
  },
  "switched": []
}"#;

    #[test]
    fn the_updater_s_record_is_read_out_of_docker_s_archive() {
        let archive = format!("job.json\0\0\0000100644\0ustar\0{RECORD}\0\0\0");
        let job = job_in(&archive).unwrap_or_default();
        assert_eq!((job.to.as_str(), job.step.as_str()), ("1.4.0", "migrating"));
        assert!(job.running());
        assert_eq!(
            job.started_at.map(OffsetDateTime::unix_timestamp),
            Some(1_792_193_616)
        );
        assert_eq!(job_in("job.json\0"), None);
        assert_eq!(job_in("job.json\0{\"job\": {\"id\": \"upd"), None);
    }

    #[test]
    fn an_update_is_waited_for_only_while_something_works_on_it() {
        let seen = Seen::default();
        assert_eq!(next(seen), Next::Free);
        let idle = Seen { up: true, ..seen };
        assert_eq!(next(idle), Next::Stop);
        let working = Seen {
            working: true,
            ..idle
        };
        assert_eq!(next(working), Next::Wait);
        let ended = Seen {
            runner: true,
            ..idle
        };
        assert_eq!(next(ended), Next::Wait, "it still replaces the updater");
        let died = Seen {
            up: false,
            ..working
        };
        assert_eq!(next(died), Next::SetAside);
        let in_between = Seen {
            stopped_here: true,
            ..died
        };
        assert_eq!(next(in_between), Next::Resume);
        for busy in [working, ended, in_between] {
            assert_eq!(next(Seen { late: true, ..busy }), Next::SetAside);
        }
        assert_eq!(next(Seen { late: true, ..idle }), Next::Stop);
    }

    #[test]
    fn an_update_gets_an_hour_and_one_that_was_picked_up_again_a_quarter_of_one() {
        let now = OffsetDateTime::from_unix_timestamp(1_792_193_616)
            .unwrap_or(OffsetDateTime::UNIX_EPOCH);
        let after = |minutes: i64| patience(Some(now - time::Duration::minutes(minutes)), now);
        assert_eq!(after(0), LOST_AFTER);
        assert_eq!(after(20), Duration::from_secs(2400));
        assert_eq!(after(600), AT_LEAST);
        assert_eq!(after(-5), LOST_AFTER, "a clock that was set back");
        assert_eq!(patience(None, now), LOST_AFTER);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_command_under_nohup_goes_on_when_the_terminal_closes() {
        assert!(hang_ups_are_ignored(
            "SigBlk:\t0000000000000000\nSigIgn:\t0000000000001001\n"
        ));
        assert!(!hang_ups_are_ignored("SigIgn:\t0000000000001000\n"));
        assert!(!hang_ups_are_ignored(""));
    }
}
