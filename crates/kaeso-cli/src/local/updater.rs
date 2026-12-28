use std::time::{Duration, Instant};

use kaeso_update::Version;
use kaeso_update::protocol::{RECORD_DIR, RECORD_FILE, RUNNER_LABEL};
use serde_json::{Value, json};

use crate::commands::Ctx;
use crate::error::{Failure, Outcome, Reason};
use crate::i18n::tr;
use crate::stop::{Listening, Step, stopped};

use super::docker;
use super::install::Install;
use super::manage::{self, Service};
use super::progress;

pub(super) const UPDATER: &str = "updater";
// What the updater needs to reach Docker. It starts last, once Kaeso itself is up.
const ITS_OWN: [&str; 4] = [UPDATER, "updater-init", "docker-proxy", "docker-filter"];
const POLL: Duration = Duration::from_secs(2);
// For one step. The updater's own limits end each one earlier: at most half an hour for a
// container left from before a restart, and 40 minutes to start the services.
const STEP_LIMIT: Duration = Duration::from_secs(90 * 60);
// It answers its health check through a whole update, so one that doesn't only keeps restarting.
const UNWELL_LIMIT: Duration = Duration::from_secs(120);
// Between creating the container that replaces the updater and starting it.
const CREATED_LIMIT: Duration = Duration::from_secs(30);
const REMOVALS: u8 = 3;
const TOLD_AGAIN: Duration = Duration::from_secs(60);
// Ctrl+C reaches Docker Compose too, which then ends by itself.
const GRACE: Duration = Duration::from_secs(5);

// Prints the record, then marks an update as failed that the updater would go on with at its next
// start. The mark says that its gateway may still have run. Until its new services start, a compose.yaml the update wrote goes back too, or the next start would
// install the release it names. No update runs here, so the flag that has Caddy answer that Kaeso
// is being updated goes in any case.
const SET_ASIDE: &str = r#"rm -f /maintenance/active
cd /state && cat job.json 2>/dev/null || exit 0
grep -q '"state": *"running"' job.json || exit 0
if grep -qE '"applying": *"(written|stopping)"' job.json; then cat compose.yaml.previous >/kaeso/compose.yaml || exit 1; fi
sed -e 's/"state": *"running"/"state": "failed"/' -e 's/"reason": *null/"reason": "interrupted"/' -e 's/"finished_at": *null/"set_aside": true, "finished_at": null/' job.json >set-aside.json && mv set-aside.json job.json"#;
const CLEAR_MARK: &str = r#"cd /state && sed 's/"set_aside": true, //' job.json >set-aside.json && mv set-aside.json job.json"#;
const FLAG: &str = "/maintenance/active";

pub(super) fn starts_last(service: &str) -> bool {
    ITS_OWN.contains(&service)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Job {
    id: String,
    pub(super) to: String,
    state: String,
    step: String,
    keeps_data: bool,
    // It succeeded and wrote compose.yaml, too, so a person put an older one back since.
    whole: bool,
    set_aside: bool,
    applied_file: bool,
    // Its detail says that compose.yaml couldn't be written.
    file_failed: bool,
}

impl Job {
    fn running(&self) -> bool {
        self.state == "running"
    }

    // By this command, which read it as running, or by an earlier one.
    pub(super) fn is_set_aside(&self) -> bool {
        self.set_aside || self.running()
    }

    // Its new gateway may have run: that is the step it starts in. One the updater rolled back
    // never did.
    pub(super) fn may_have_migrated(&self) -> bool {
        matches!(self.step.as_str(), "migrating" | "online")
            && (self.set_aside || !matches!(self.state.as_str(), "failed" | "rolled_back"))
            && !self.keeps_data
            && !self.whole
    }

    // Its containers were being switched by then, so a gateway of its release may have run here.
    pub(super) fn got_to_switch(&self) -> bool {
        matches!(self.step.as_str(), "switching" | "migrating" | "online")
    }

    // It installed that release and didn't get to write compose.yaml, which it does last. One
    // that applied a new file wrote it first, so a person put the older one back since.
    pub(super) fn never_wrote(&self, release: &Version) -> bool {
        let ended_before = match self.state.as_str() {
            "failed" => self.set_aside,
            "rolled_back" => false,
            "succeeded" => !self.whole,
            "needs_attention" => self.step != "online" || self.file_failed,
            _ => true,
        };
        self.to == release.to_string() && !self.applied_file && ended_before
    }

    // Once the record says that the update has ended, only the updater itself is left.
    fn step(&self) -> &str {
        if self.running() {
            &self.step
        } else {
            "replacing"
        }
    }

    fn doing(&self) -> String {
        match self.step() {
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
            "replacing" => tr!("replacing itself", "ersetzt sich selbst", "正在替换自身"),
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
        whole: text("state") == "succeeded" && job.get("reason").is_none_or(Value::is_null),
        set_aside: job.get("set_aside").and_then(Value::as_bool) == Some(true),
        applied_file: saved.get("applying").is_some_and(Value::is_string),
        file_failed: text("detail").contains("compose.yaml"),
        keeps_data: saved.get("migrates").and_then(Value::as_bool) == Some(false),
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
    Err(unanswered(&ran.err))
}

fn unanswered(said: &str) -> Failure {
    docker::with_what_docker_said(
        Failure::failed(tr!(
            "Docker couldn't say whether the updater is installing a release, so nothing was changed.",
            "Docker konnte nicht sagen, ob der Updater gerade ein Release installiert; daher wurde nichts geändert.",
            "Docker 无法确认更新器是否正在安装版本，因此未作任何更改。"
        )),
        said,
    )
}

#[derive(Clone, Debug)]
struct Runner {
    id: String,
    created: bool,
}

// The containers that run Docker Compose for the updater. The last one replaces the updater
// after the update has ended, so it outlives both.
async fn runners(job: &Job) -> Outcome<Vec<Runner>> {
    let filter = format!("label={RUNNER_LABEL}={}", job.id);
    let args = [
        "ps",
        "--all",
        "--filter",
        &filter,
        "--format",
        "{{.ID}} {{.State}}",
    ];
    let ran = docker::run(None, args).await?;
    if !ran.ok() {
        return Err(unanswered(&ran.err));
    }
    Ok(ran
        .out
        .lines()
        .filter_map(|line| line.trim().split_once(' '))
        .filter(|(_, state)| matches!(*state, "created" | "running" | "restarting" | "paused"))
        .map(|(id, state)| Runner {
            id: id.to_owned(),
            created: state == "created",
        })
        .collect())
}

fn can_act(service: &Service) -> bool {
    !matches!(service.state.as_str(), "exited" | "created" | "dead")
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Runs {
    #[default]
    Nothing,
    Created,
    Running,
}

#[derive(Clone, Copy, Debug, Default)]
struct Seen {
    // Its record names an update that hasn't ended.
    working: bool,
    runner: Runs,
    up: bool,
    // This command started it for this update already.
    started: bool,
    late: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Next {
    Free,
    Stop,
    Wait,
    Start,
    // Nothing starts a container the updater created any more once the updater is gone.
    Remove,
    SetAside,
}

fn next(seen: Seen) -> Next {
    match seen {
        Seen {
            runner: Runs::Running,
            late,
            ..
        }
        | Seen {
            working: true,
            up: true,
            late,
            ..
        } => {
            if late {
                Next::SetAside
            } else {
                Next::Wait
            }
        }
        // It died, or this command stopped it right after an update began. It ends that update
        // by itself.
        Seen {
            working: true,
            started: false,
            ..
        } => Next::Start,
        Seen { working: true, .. } => Next::SetAside,
        Seen {
            runner: Runs::Created,
            up: false,
            ..
        } => Next::Remove,
        Seen {
            runner: Runs::Created,
            late: false,
            ..
        } => Next::Wait,
        Seen { up: true, .. } => Next::Stop,
        _ => Next::Free,
    }
}

struct Watch {
    // What the updater did at the last look, and since when.
    doing: Option<(String, String)>,
    since: Instant,
    well: Instant,
    waited_for: Option<Job>,
    told: Instant,
    started: Option<String>,
    set_aside: Option<String>,
    removals: u8,
}

impl Watch {
    fn new() -> Watch {
        let now = Instant::now();
        Watch {
            doing: None,
            since: now,
            well: now,
            waited_for: None,
            told: now,
            started: None,
            set_aside: None,
            removals: 0,
        }
    }

    fn seen(&mut self, found: &Found, now: Instant) -> Seen {
        let Some(job) = &found.job else {
            return Seen {
                up: found.up,
                ..Seen::default()
            };
        };
        let working = job.running() && self.set_aside.as_ref() != Some(&job.id);
        let runner = match found.runners.iter().map(|r| r.created).min() {
            Some(false) => Runs::Running,
            // Nothing starts it any more, so one that can't be removed is only in the way.
            Some(true) if self.removals < REMOVALS => Runs::Created,
            _ => Runs::Nothing,
        };
        let doing = Some((job.id.clone(), job.step().to_owned()));
        if self.doing != doing {
            self.doing = doing;
            self.since = now;
        }
        if found.well || !working {
            self.well = now;
        }
        let limit = if working || runner == Runs::Running {
            STEP_LIMIT
        } else {
            CREATED_LIMIT
        };
        Seen {
            working,
            runner,
            up: found.up,
            started: self.started.as_ref() == Some(&job.id),
            late: now - self.since >= limit || now - self.well >= UNWELL_LIMIT,
        }
    }

    // How long the updater has been at the same step, once a minute.
    fn lasted(&mut self, now: Instant) -> Option<String> {
        if now - self.told < TOLD_AGAIN {
            return None;
        }
        self.told = now;
        Some(progress::duration(now - self.since))
    }

    fn tell(&mut self, ctx: &Ctx, job: &Job) {
        let doing = job.doing();
        let told = self.waited_for.as_ref();
        if told.is_some_and(|told| told.id == job.id && told.step() == job.step()) {
            if let Some(lasted) = self.lasted(Instant::now()) {
                ctx.out.progress(&tr!(
                    "Updater: {doing}… (waiting for {lasted} now)",
                    "Updater: {doing} … (wartet seit {lasted})",
                    "更新器：{doing}…（已等待 {lasted}）"
                ));
            }
            return;
        }
        self.told = Instant::now();
        let to = &job.to;
        if told.is_none_or(|told| told.id != job.id) {
            ctx.out.progress(&tr!(
                "The updater is installing Kaeso {to} right now; waiting until it is done…",
                "Der Updater installiert gerade Kaeso {to}; es wird gewartet, bis er fertig ist …",
                "更新器正在安装 Kaeso {to}；正在等待其完成…"
            ));
        }
        ctx.out.progress(&tr!(
            "Updater: {doing}…",
            "Updater: {doing} …",
            "更新器：{doing}…"
        ));
        ctx.out.tell_note(
            Some(Reason::UpdateRunning),
            &tr!(
                "The updater is installing Kaeso {to} right now; waiting until it is done…",
                "Der Updater installiert gerade Kaeso {to}; es wird gewartet, bis er fertig ist …",
                "更新器正在安装 Kaeso {to}；正在等待其完成…"
            ),
            Some(&tr!(
                "Updater: {doing}…",
                "Updater: {doing} …",
                "更新器：{doing}…"
            )),
            &json!({ "version": to, "step": job.step() }),
        );
        ctx.out.event(
            &json!({ "event": "waiting_for_updater", "version": job.to, "step": job.step() }),
        );
        self.waited_for = Some(job.clone());
    }

    // The release the updater installed while this command waited for it.
    fn installed(&mut self, ctx: &Ctx, job: Option<&Job>) -> Option<String> {
        let waited_for = self.waited_for.take()?;
        let to = waited_for.to;
        if self.set_aside.as_ref() == Some(&waited_for.id) {
            return None;
        }
        if job.is_some_and(|job| job.id == waited_for.id && job.state == "succeeded") {
            return Some(to);
        }
        ctx.out.note(None, &tr!(
            "The updater's update to Kaeso {to} didn't end well; Settings › Instance › Updates in the console says why. Going on…",
            "Das Update des Updaters auf Kaeso {to} ist nicht gut ausgegangen; Einstellungen › Instanz › Updates in der Konsole nennt den Grund. Es geht weiter …",
            "更新器更新到 Kaeso {to} 时未能顺利完成；控制台的“设置 › 实例 › 更新”中说明了原因。继续执行…"
        ), None, &Value::Null);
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
    docker::run_apart(["start", id])
        .await
        .is_ok_and(|ran| ran.ok())
}

// The databases said that the update changed nothing, so the next start needn't ask them again.
pub(super) async fn clear_mark(install: &Install) -> Outcome<()> {
    in_its_files(install, CLEAR_MARK).await.map(drop)
}

async fn forget(install: &Install) -> Outcome<docker::Ran> {
    in_its_files(install, SET_ASIDE).await
}

// Runs where the updater's files are, as the user who owns them. Its own container has no shell.
async fn in_its_files(install: &Install, script: &str) -> Outcome<docker::Ran> {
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
            script,
        ],
    )
    .await
}

// An updater that starts and finds an update unfinished finishes it or goes back to the release
// before. After its containers were removed halfway, that would undo what the command brings up.
async fn forget_unfinished(install: &Install) -> Outcome<Option<Job>> {
    let volume = format!("{}_updater", install.project());
    let listed = docker::run(
        None,
        ["volume", "ls", "-q", "--filter", &format!("name={volume}")],
    )
    .await?;
    if !listed.out.lines().any(|line| line.trim() == volume) {
        return Ok(None);
    }
    Ok(job_in(&forget(install).await?.out))
}

struct Found {
    id: String,
    up: bool,
    well: bool,
    job: Option<Job>,
    runners: Vec<Runner>,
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
            // Without a health check, that it runs has to do.
            well: updater.state == "running" && updater.health.is_none_or(|h| h == "healthy"),
            job,
            runners,
        }));
    }
}

// The release the updater installs right now.
pub(super) async fn installing(install: &Install) -> Option<String> {
    let found = look(install).await.ok()??;
    let job = found.job.filter(Job::running)?;
    found.up.then_some(job.to)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Then {
    // The command starts the services, so an update left unfinished must not come back.
    Starts,
    // It only takes them down, which has to work on a broken install too.
    Ends,
}

// The updater stands still from here until `during` ends.
pub(super) struct Held<'a> {
    ctx: &'a Ctx,
    install: &'a Install,
    then: Then,
    // The container this command stopped.
    stopped: Option<String>,
    listening: Option<Listening<'a>>,
    // The updater's last update, whether or not it was set aside.
    job: Option<Job>,
}

// Waits until the updater installs nothing any more.
pub(super) async fn settled(ctx: &Ctx, install: &Install) -> Outcome<Option<String>> {
    let mut held = Held::new(ctx, install, Then::Starts);
    let installed = held.quiet(false).await;
    held.put_back().await;
    installed
}

// Waits until the updater installs nothing, then keeps it from starting anything.
pub(super) async fn hold<'a>(ctx: &'a Ctx, install: &'a Install, then: Then) -> Outcome<Held<'a>> {
    let mut held = Held::new(ctx, install, then);
    match held.quiet(true).await {
        Ok(_) => Ok(held),
        Err(failure) => {
            held.put_back().await;
            // Ctrl+C reached the Docker command, too.
            Err(if ctx.stop.is_asked() {
                stopped()
            } else {
                failure
            })
        }
    }
}

impl<'a> Held<'a> {
    fn new(ctx: &'a Ctx, install: &'a Install, then: Then) -> Held<'a> {
        Held {
            ctx,
            install,
            then,
            stopped: None,
            listening: None,
            job: None,
        }
    }

    async fn quiet(&mut self, hold: bool) -> Outcome<Option<String>> {
        let mut watch = Watch::new();
        loop {
            if self.ctx.stop.is_asked() {
                return Err(stopped());
            }
            let Some(found) = look(self.install).await? else {
                if self.then == Then::Starts {
                    self.job = forget_unfinished(self.install).await?;
                }
                return Ok(watch.installed(self.ctx, None));
            };
            let job = found.job.as_ref();
            if job.is_some() {
                self.job = job.cloned();
            }
            match (next(watch.seen(&found, Instant::now())), job) {
                (Next::Wait, Some(job)) => {
                    watch.tell(self.ctx, job);
                    tokio::time::sleep(POLL).await;
                }
                (Next::Start, Some(job)) => {
                    watch.started = Some(job.id.clone());
                    self.start_again(&found, job).await?;
                    watch.well = Instant::now();
                    // It may have ended by now, and how it did is said either way.
                    watch.waited_for.get_or_insert_with(|| Job {
                        step: String::new(),
                        ..job.clone()
                    });
                }
                (Next::SetAside, Some(job)) => {
                    watch.set_aside = Some(job.id.clone());
                    self.set_aside(&found, job).await?;
                }
                (Next::Remove, _) => {
                    watch.removals += 1;
                    if watch.removals > 1 {
                        tokio::time::sleep(POLL).await;
                    }
                    for runner in &found.runners {
                        docker::run(None, ["rm", &runner.id]).await?;
                    }
                }
                (Next::Stop, _) if hold => self.stop(&found.id).await?,
                _ => {
                    if hold && self.then == Then::Starts {
                        self.lower_flag(&found.id).await?;
                    }
                    return Ok(watch.installed(self.ctx, job));
                }
            }
        }
    }

    // No update runs, so nothing else would ever take it down.
    async fn lower_flag(&self, id: &str) -> Outcome<()> {
        let flag = format!("{id}:{FLAG}");
        if docker::run(None, ["cp", &flag, "-"]).await?.ok() {
            forget(self.install).await?;
        }
        Ok(())
    }

    pub(super) fn job(&self) -> Option<Job> {
        self.job.clone()
    }

    async fn stop(&mut self, id: &str) -> Outcome<()> {
        let name = self.install.name.clone();
        self.ctx.stop.enter(Step::Updater(name));
        self.listening.get_or_insert_with(|| self.ctx.stop.listen());
        self.stopped = Some(id.to_owned());
        stop_container(id).await
    }

    async fn start_again(&mut self, found: &Found, job: &Job) -> Outcome<()> {
        if self.stopped.is_some() {
            self.put_back().await;
            return Ok(());
        }
        let to = &job.to;
        self.ctx.out.note(None, &tr!(
            "The updater stopped while it installed Kaeso {to}; starting it again, so it finishes or undoes that…",
            "Der Updater ist stehen geblieben, während er Kaeso {to} installierte; er wird wieder gestartet und schließt das ab oder macht es rückgängig …",
            "更新器在安装 Kaeso {to} 时停止；正在重新启动它，以完成或撤销该次更新…"
        ), None, &Value::Null);
        // With what it reaches Docker through, but nothing made anew from a compose.yaml the
        // update may have written.
        let args = ["compose", "up", "--detach", "--no-recreate", UPDATER];
        if !docker::run(Some(&self.install.dir), args).await?.ok() {
            started(&found.id).await;
        }
        Ok(())
    }

    async fn set_aside(&mut self, found: &Found, job: &Job) -> Outcome<()> {
        let to = &job.to;
        self.ctx.out.note(None, &tr!(
            "The updater never finished installing Kaeso {to}, so its update is set aside.",
            "Der Updater hat die Installation von Kaeso {to} nie abgeschlossen; sein Update wird daher verworfen.",
            "更新器未能完成 Kaeso {to} 的安装，因此放弃该次更新。"
        ), None, &Value::Null);
        self.ctx
            .out
            .event(&json!({ "event": "update_set_aside", "version": to }));
        if found.up {
            self.stop(&found.id).await?;
        }
        for runner in &found.runners {
            stop_container(&runner.id).await?;
        }
        let ran = forget(self.install).await?;
        if !ran.ok()
            && self.then == Then::Starts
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
        docker::go_on();
        if let Some(id) = self.stopped.take() {
            // Docker finishes a stop Ctrl+C cut short here, and a start before that does nothing.
            let _ = docker::run_apart(["stop", &id]).await;
            if !started(&id).await {
                self.start_the_new_one().await;
            }
        }
        self.listening = None;
        self.ctx.stop.enter(Step::Free);
    }

    // Compose may have replaced the container that was stopped.
    async fn start_the_new_one(&self) {
        let services = manage::services(self.install).await.unwrap_or_default();
        let updaters = services.iter().filter(|s| s.name == UPDATER);
        if let Some(updater) = updaters.max_by_key(|s| can_act(s))
            && !can_act(updater)
            && !started(&updater.id).await
        {
            let name = &self.install.name;
            self.ctx.out.note(
                None,
                &tr!(
                    "The updater couldn't be started again; `kaeso up {name}` starts it.",
                    "Der Updater ließ sich nicht wieder starten; `kaeso up {name}` startet ihn.",
                    "无法重新启动更新器；可用 `kaeso up {name}` 启动。"
                ),
                None,
                &Value::Null,
            );
        }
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
        };
        let outcome = match ended {
            Some(outcome) => outcome,
            None => tokio::time::timeout(GRACE, &mut work)
                .await
                .unwrap_or_else(|_| Err(stopped())),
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
        assert_eq!(job_in("job.json\0"), None);
        assert_eq!(job_in("job.json\0{\"job\": {\"id\": \"upd"), None);
    }

    #[test]
    fn an_update_that_never_wrote_compose_yaml_is_told_from_one_a_person_went_back_behind() {
        let release = Version::new(1, 4, 0);
        let job = |state: &str, step: &str, reason: Value, detail: &str, rest: Value| {
            let mut saved = json!({ "job": {
                "id": "upd_1", "to": "1.4.0", "state": state, "step": step, "reason": reason, "detail": detail,
            }});
            for (key, value) in rest.as_object().into_iter().flatten() {
                saved[key] = value.clone();
            }
            job_in(&saved.to_string()).unwrap_or_default()
        };
        let none = || json!({});
        let applied = || json!({ "applying": "starting" });
        let left = "kaeso-gateway-1-previous could not be removed";
        let unwritten = "1.4.0 runs, but compose.yaml changed during the update";
        for (state, step, reason, detail, rest, never) in [
            ("succeeded", "online", Value::Null, "", none(), false),
            (
                "succeeded",
                "online",
                json!("compose_unwritable"),
                unwritten,
                none(),
                true,
            ),
            (
                "needs_attention",
                "migrating",
                json!("migrated"),
                "",
                none(),
                true,
            ),
            (
                "needs_attention",
                "migrating",
                json!("migrated"),
                "",
                applied(),
                false,
            ),
            (
                "needs_attention",
                "online",
                json!("docker_unavailable"),
                left,
                none(),
                false,
            ),
            (
                "needs_attention",
                "online",
                json!("docker_unavailable"),
                unwritten,
                none(),
                true,
            ),
            ("running", "online", Value::Null, "", none(), true),
            (
                "rolled_back",
                "migrating",
                json!("unhealthy"),
                "",
                none(),
                false,
            ),
            (
                "failed",
                "downloading",
                json!("pull_failed"),
                "",
                none(),
                false,
            ),
        ] {
            let job = job(state, step, reason, detail, rest);
            assert_eq!(job.never_wrote(&release), never, "{job:?}");
            assert!(!job.never_wrote(&Version::new(1, 5, 0)));
        }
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
        let replacing = Seen {
            runner: Runs::Running,
            ..seen
        };
        assert_eq!(next(replacing), Next::Wait, "it still replaces the updater");
        for busy in [working, replacing] {
            assert_eq!(next(Seen { late: true, ..busy }), Next::SetAside);
        }
        let died = Seen {
            up: false,
            ..working
        };
        assert_eq!(next(died), Next::Start);
        let died_again = Seen {
            started: true,
            ..died
        };
        assert_eq!(next(died_again), Next::SetAside);
    }

    #[test]
    fn a_container_the_updater_is_about_to_start_is_waited_for_and_removed_without_it() {
        let created = Seen {
            runner: Runs::Created,
            up: true,
            ..Seen::default()
        };
        assert_eq!(next(created), Next::Wait);
        assert_eq!(
            next(Seen {
                late: true,
                ..created
            }),
            Next::Stop
        );
        assert_eq!(
            next(Seen {
                up: false,
                ..created
            }),
            Next::Remove
        );
    }

    #[test]
    fn a_step_that_takes_long_is_told_again_once_a_minute() {
        let mut watch = Watch::new();
        let begun = watch.since;
        let mut at = |seconds| watch.lasted(begun + Duration::from_secs(seconds));
        assert_eq!(at(59), None);
        assert_eq!(at(61).as_deref(), Some("1 min"));
        assert_eq!(at(100), None);
        assert_eq!(at(400).as_deref(), Some("6 min"));
    }

    #[test]
    fn every_step_gets_its_time_and_an_updater_that_only_restarts_does_not() {
        let mut watch = Watch::new();
        let begun = Instant::now();
        let mut late_at = |minute: u64, step: &str, well: bool| {
            let found = Found {
                id: "u".to_owned(),
                up: true,
                well,
                job: Some(Job {
                    id: "upd_1".to_owned(),
                    to: "1.4.0".to_owned(),
                    state: "running".to_owned(),
                    step: step.to_owned(),
                    ..Job::default()
                }),
                runners: Vec::new(),
            };
            watch
                .seen(&found, begun + Duration::from_secs(60 * minute))
                .late
        };
        assert!(!late_at(0, "downloading", true));
        assert!(!late_at(80, "downloading", true));
        assert!(!late_at(85, "migrating", true));
        assert!(!late_at(170, "migrating", true), "it got on in between");
        assert!(late_at(176, "migrating", true));
        assert!(!late_at(177, "online", true));
        assert!(!late_at(178, "online", false));
        assert!(late_at(179, "online", false));
    }
}
