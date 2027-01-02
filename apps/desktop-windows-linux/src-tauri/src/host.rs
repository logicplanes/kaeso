mod child;
mod environment;
mod event;
mod lines;
mod request;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tokio::io::AsyncReadExt;
use tokio::sync::Notify;
use tokio::time::Instant;
use uuid::Uuid;

use child::Child;
pub use environment::clean;
pub use event::{
    Access, Amount, Check, Details, DockerState, Done, Engine, Failure, Install, InstallState,
    LogLine, Reach, Reason, SetupLink, Step, Unit,
};
use event::{Event, check, installs, log_line, read};
use lines::Lines;
pub use request::{Name, Request};

// How often a set-up that waits for Docker looks whether it is there.
const LOOK_AGAIN: Duration = Duration::from_secs(3);
// The command promises an answer within two seconds, also while Docker hangs.
const TO_LOOK: Duration = Duration::from_secs(10);
// Stopping cleanly takes the command a few seconds. After its last line there is nothing left to wait for.
const TO_STOP: Duration = Duration::from_secs(15);
const TO_END: Duration = Duration::from_secs(5);
// Taking the services down and up again, or deleting an install, ends well within this.
const TO_FINISH: Duration = Duration::from_secs(60);
const MAX_ANSWER: u64 = 4 << 20;
const MAX_BATCH: usize = 500;
const MAX_BATCH_BYTES: usize = 1 << 20;
const BATCH: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    SetUp,
    Start,
    Stop,
    Restart,
    Update,
    LocalServers,
    Remove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum StepState {
    Ahead,
    Running,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Shown {
    pub step: Step,
    pub state: StepState,
    pub amount: Option<Amount>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    // Goes on by itself once Docker is installed, or runs.
    WaitsForDocker,
    WaitsForDockerToRun,
    Working,
    Stopping,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Work {
    pub action: Action,
    // The port somebody chose for a set-up, which the next try needs again: the command keeps one only once an install has it.
    pub port: Option<std::num::NonZeroU16>,
    // Whether somebody allowed it the servers on this computer, which the next try needs again too.
    pub local_servers: bool,
    pub phase: Phase,
    pub steps: Vec<Shown>,
    pub notes: Vec<Failure>,
    pub failure: Option<Failure>,
}

impl Work {
    const fn new(task: &Task) -> Self {
        Self {
            action: task.action(),
            port: match task {
                Task::SetUp { port, .. } => *port,
                _ => None,
            },
            local_servers: matches!(
                task,
                Task::SetUp {
                    local_servers: true,
                    ..
                } | Task::LocalServers { on: true, .. }
            ),
            phase: Phase::Working,
            steps: Vec::new(),
            notes: Vec::new(),
            failure: None,
        }
    }

    fn hear(&mut self, event: &Event) {
        match event {
            Event::Hello { steps } => {
                self.notes.clear();
                self.steps = steps
                    .iter()
                    .map(|step| Shown {
                        step: *step,
                        state: StepState::Ahead,
                        amount: None,
                    })
                    .collect();
            }
            Event::Step {
                step,
                finished,
                amount,
            } => {
                let state = if *finished {
                    StepState::Done
                } else {
                    StepState::Running
                };
                let heard = Shown {
                    step: *step,
                    state,
                    amount: *amount,
                };
                match self.steps.iter_mut().find(|shown| shown.step == *step) {
                    Some(shown) => {
                        let amount = heard.amount.or(shown.amount);
                        *shown = Shown { amount, ..heard };
                    }
                    None => self.steps.push(heard),
                }
            }
            Event::Note(note) => self.notes.push(note.clone()),
            Event::Done(_) | Event::Failed(_) => {}
        }
    }

    fn downloads(&self) -> bool {
        self.steps.iter().any(|shown| shown.step == Step::Images)
    }

    // Until here an update has only looked and downloaded, and the install runs as before.
    fn changed_nothing(&self) -> bool {
        self.steps
            .iter()
            .filter(|shown| shown.state != StepState::Ahead)
            .all(|shown| matches!(shown.step, Step::Docker | Step::Release | Step::Images))
    }

    // Only bytes say how far the work is; images differ too much in size, and the other steps have no measure.
    fn percent(&self) -> Option<u64> {
        let running = self
            .steps
            .iter()
            .find(|shown| shown.state == StepState::Running)?;
        let amount = running.amount.filter(|amount| amount.unit == Unit::Bytes)?;
        let total = amount.total.filter(|total| *total > 0)?;
        Some((amount.done.min(total).saturating_mul(100)) / total)
    }
}

// What a person asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Task {
    SetUp {
        name: Name,
        port: Option<std::num::NonZeroU16>,
        local_servers: bool,
    },
    Start {
        name: Name,
    },
    Stop {
        name: Name,
    },
    Restart {
        name: Name,
    },
    Update {
        name: Name,
        steps_read: bool,
        // Nobody asked for it, so nobody waits for it.
        by_itself: bool,
    },
    LocalServers {
        name: Name,
        on: bool,
    },
    Remove {
        name: Name,
    },
}

impl Task {
    pub const fn name(&self) -> &Name {
        match self {
            Self::SetUp { name, .. }
            | Self::Start { name, .. }
            | Self::Stop { name }
            | Self::Restart { name }
            | Self::Update { name, .. }
            | Self::LocalServers { name, .. }
            | Self::Remove { name } => name,
        }
    }

    pub const fn action(&self) -> Action {
        match self {
            Self::SetUp { .. } => Action::SetUp,
            Self::Start { .. } => Action::Start,
            Self::Stop { .. } => Action::Stop,
            Self::Restart { .. } => Action::Restart,
            Self::Update { .. } => Action::Update,
            Self::LocalServers { .. } => Action::LocalServers,
            Self::Remove { .. } => Action::Remove,
        }
    }

    fn request(&self) -> Request {
        match self.clone() {
            Self::SetUp {
                name,
                port,
                local_servers,
            } => Request::Up {
                name,
                port,
                local_servers,
            },
            Self::Start { name } => Request::Start { name },
            Self::Stop { name } => Request::Down { name },
            Self::Restart { name } => Request::Restart { name },
            Self::Update {
                name, steps_read, ..
            } => Request::Update { name, steps_read },
            Self::LocalServers { name, on } => Request::LocalServers { name, on },
            Self::Remove { name } => Request::Remove { name },
        }
    }

    const fn starts(&self) -> bool {
        matches!(self, Self::SetUp { .. } | Self::Start { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Done(Done),
    Failed(Failure),
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Refusal {
    // This copy of the app carries no kaeso command.
    Unavailable,
    // Something is already happening to this install.
    Busy,
    Unknown,
}

#[derive(Debug, Serialize)]
pub struct View {
    available: bool,
    check: Option<Check>,
    installs: Vec<Install>,
    work: BTreeMap<String, Work>,
}

#[derive(Debug)]
struct Entry {
    work: Work,
    // None once the work has ended and only its failure stays to be read.
    stop: Option<Arc<Notify>>,
    // Ends the wait for a Docker that didn't start, for a person who wants the next try now.
    again: Arc<Notify>,
    by_itself: bool,
}

impl Entry {
    const fn works(&self) -> bool {
        self.stop.is_some()
    }

    // Nothing runs, and nothing is halfway.
    const fn waits(&self) -> bool {
        matches!(
            self.work.phase,
            Phase::WaitsForDocker | Phase::WaitsForDockerToRun
        )
    }

    // Half of a stop, a restart, a deletion or the second part of an update leaves an install down or without its data, so
    // nothing ever cuts those off.
    fn may_stop(&self) -> bool {
        match self.work.action {
            Action::SetUp => true,
            Action::Start => self.waits() || self.work.downloads(),
            Action::Update => self.work.changed_nothing(),
            Action::Stop | Action::Restart | Action::LocalServers | Action::Remove => false,
        }
    }

    // A download is worth a question; a start that only waits for Docker isn't.
    fn asks(&self) -> bool {
        self.works()
            && !self.by_itself
            && self.may_stop()
            && (self.work.action != Action::Start || self.work.downloads())
    }
}

#[derive(Debug, Default)]
struct Inner {
    check: Option<Check>,
    installs: Vec<Install>,
    // How many looks have begun, and which of them was the last to end.
    looks: u64,
    looked: u64,
    entries: BTreeMap<Name, Entry>,
    logs: BTreeMap<Name, Arc<Notify>>,
}

#[derive(Debug)]
pub struct Host {
    program: Option<PathBuf>,
    environment: Vec<(OsString, OsString)>,
    look_again: Duration,
    to_stop: Duration,
    to_finish: Duration,
    inner: Mutex<Inner>,
    looking: tokio::sync::Mutex<()>,
    settled: Notify,
}

// Where the packages put the command (`scripts/desktop-command.mjs`): never on the PATH, so that the app and the kaeso-cli
// package install side by side. In an AppImage it can't lie beside the app's other files.
pub fn carried(resources: &Path, in_appimage: bool) -> Option<PathBuf> {
    let folder = if in_appimage {
        resources.join("../../share/Kaeso/command")
    } else {
        resources.join("command")
    };
    let program = folder.join(format!("kaeso{}", std::env::consts::EXE_SUFFIX));
    program.is_file().then_some(program)
}

// The command puts no secret into a message, but Docker's own words come along in its hints.
fn masked(text: &str, home: Option<&Path>) -> String {
    let text = match home.and_then(Path::to_str).filter(|home| home.len() > 1) {
        Some(home) => text.replace(home, "~"),
        None => text.to_owned(),
    };
    let mut masked = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(at) = rest.to_ascii_lowercase().find("token=") {
        let (before, from) = rest.split_at(at + "token=".len());
        masked.push_str(before);
        masked.push('…');
        let end = from
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '&' | ')'))
            .unwrap_or(from.len());
        rest = from.get(end..).unwrap_or_default();
    }
    masked + rest
}

async fn hand_on<Sent: Future<Output = ()>>(
    mut lines: Lines<tokio::process::ChildStdout>,
    send: impl Fn(Vec<LogLine>) -> Sent,
) {
    let mut batch: Vec<LogLine> = Vec::new();
    let mut size = 0;
    let mut due: Option<Instant> = None;
    loop {
        let late = async {
            match due {
                Some(due) => tokio::time::sleep_until(due).await,
                None => std::future::pending().await,
            }
        };
        let full = tokio::select! {
            line = lines.next() => {
                let Some(line) = line else { break };
                if let Some(line) = log_line(&line) {
                    size += line.line.len();
                    batch.push(line);
                    due.get_or_insert_with(|| Instant::now() + BATCH);
                }
                batch.len() >= MAX_BATCH || size >= MAX_BATCH_BYTES
            }
            () = late => true,
        };
        if full {
            (due, size) = (None, 0);
            send(std::mem::take(&mut batch)).await;
        }
    }
    if !batch.is_empty() {
        send(batch).await;
    }
}

type Changed<'a> = &'a (dyn Fn() + Send + Sync);

impl Host {
    pub fn new(program: Option<PathBuf>, environment: Vec<(OsString, OsString)>) -> Self {
        Self {
            program,
            environment,
            look_again: LOOK_AGAIN,
            to_stop: TO_STOP,
            to_finish: TO_FINISH,
            inner: Mutex::default(),
            looking: tokio::sync::Mutex::default(),
            settled: Notify::new(),
        }
    }

    #[must_use]
    pub const fn paced(
        mut self,
        look_again: Duration,
        to_stop: Duration,
        to_finish: Duration,
    ) -> Self {
        self.look_again = look_again;
        self.to_stop = to_stop;
        self.to_finish = to_finish;
        self
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub const fn available(&self) -> bool {
        self.program.is_some()
    }

    pub fn view(&self) -> View {
        let inner = self.lock();
        View {
            available: self.available(),
            check: inner.check.clone(),
            installs: inner.installs.clone(),
            work: inner
                .entries
                .iter()
                .map(|(name, entry)| (name.to_string(), entry.work.clone()))
                .collect(),
        }
    }

    pub fn installs(&self) -> Vec<Install> {
        self.lock().installs.clone()
    }

    pub fn install(&self, name: &Name) -> Option<Install> {
        self.installs()
            .into_iter()
            .find(|install| install.name == *name)
    }

    pub fn working(&self) -> Vec<Name> {
        self.lock()
            .entries
            .iter()
            .filter(|(_, entry)| entry.stop.is_some())
            .map(|(name, _)| name.clone())
            .collect()
    }

    // The work that quitting would stop and that a person waits for, so they are asked first.
    pub fn interruptible(&self) -> Vec<(Action, Name)> {
        self.lock()
            .entries
            .iter()
            .filter(|(_, entry)| entry.asks())
            .map(|(name, entry)| (entry.work.action, name.clone()))
            .collect()
    }

    // Whether the work under this name, or what failed under it, left the install as it was.
    pub fn changed_nothing(&self, name: &Name) -> bool {
        let inner = self.lock();
        let entry = inner.entries.get(name);
        entry.is_none_or(|entry| entry.work.changed_nothing())
    }

    // Some while anything works; the number only when one piece of work alone can say how far it is.
    pub fn progress(&self) -> Option<Option<u64>> {
        let inner = self.lock();
        let mut working = inner.entries.values().filter(|entry| entry.stop.is_some());
        let first = working.next()?;
        Some(if working.next().is_some() {
            None
        } else {
            first.work.percent()
        })
    }

    async fn start(&self, request: &Request) -> Option<(Child, tokio::process::ChildStdout)> {
        let program = self.program.as_deref()?;
        Child::start(program, request.arguments(), self.environment.clone())
            .await
            .ok()
    }

    async fn answer(&self, request: Request) -> Option<Vec<u8>> {
        let (child, output) = self.start(&request).await?;
        let mut answer = Vec::new();
        let mut output = output.take(MAX_ANSWER);
        let read = tokio::time::timeout(TO_LOOK, output.read_to_end(&mut answer)).await;
        child.end().await;
        matches!(read, Ok(Ok(_))).then_some(answer)
    }

    async fn check_docker(&self) -> Option<DockerState> {
        let found = check(&self.answer(Request::Check).await?)?;
        let docker = found.docker;
        self.lock().check = Some(found);
        Some(docker)
    }

    // Looks at Docker and the installs, and says whether anything is new. Whoever asks while a look is under way gets that
    // one's answer.
    pub async fn look(&self) -> bool {
        let before = self.lock().looked;
        self.look_after(before).await
    }

    // After something was done: a look that was already under way may have seen what was before.
    pub async fn look_anew(&self) -> bool {
        let begun = self.lock().looks;
        self.look_after(begun).await
    }

    async fn look_after(&self, known: u64) -> bool {
        if !self.available() {
            return false;
        }
        let _looking = self.looking.lock().await;
        let (own, before) = {
            let mut inner = self.lock();
            if inner.looked > known {
                return false;
            }
            inner.looks += 1;
            (inner.looks, (inner.check.clone(), inner.installs.clone()))
        };
        let (_, listed) = tokio::join!(self.check_docker(), self.answer(Request::List));
        let mut inner = self.lock();
        if let Some(found) = listed.as_deref().and_then(installs) {
            inner.installs = found;
        }
        inner.looked = own;
        before.0 != inner.check || before.1 != inner.installs
    }

    // Refuses or claims the install at once; the work itself is the job's.
    pub fn begin(self: &Arc<Self>, task: Task) -> Result<Job, Refusal> {
        if !self.available() {
            return Err(Refusal::Unavailable);
        }
        let name = task.name();
        let (stop, again) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
        let mut inner = self.lock();
        if inner
            .entries
            .get(name)
            .is_some_and(|entry| entry.stop.is_some())
        {
            return Err(Refusal::Busy);
        }
        if !matches!(task, Task::SetUp { .. })
            && !inner.installs.iter().any(|install| install.name == *name)
        {
            return Err(Refusal::Unknown);
        }
        inner.entries.insert(
            name.clone(),
            Entry {
                work: Work::new(&task),
                stop: Some(Arc::clone(&stop)),
                again: Arc::clone(&again),
                by_itself: matches!(
                    task,
                    Task::Update {
                        by_itself: true,
                        ..
                    }
                ),
            },
        );
        drop(inner);
        Ok(Job {
            host: Arc::clone(self),
            task,
            stop,
            again,
        })
    }

    async fn work(
        &self,
        task: &Task,
        stop: &Notify,
        again: &Notify,
        changed: Changed<'_>,
    ) -> Outcome {
        loop {
            let outcome = self.attempt(task, stop, changed).await;
            let waits = match &outcome {
                Outcome::Failed(failure) if task.starts() => match failure.reason {
                    Some(Reason::DockerMissing) => Phase::WaitsForDocker,
                    Some(Reason::DockerStopped) => Phase::WaitsForDockerToRun,
                    _ => return outcome,
                },
                _ => return outcome,
            };
            self.enter(task.name(), waits, changed);
            tokio::select! {
                () = self.docker_there(waits, changed) => {}
                () = again.notified() => {}
                () = stop.notified() => return Outcome::Cancelled,
            }
            self.enter(task.name(), Phase::Working, changed);
        }
    }

    fn enter(&self, name: &Name, phase: Phase, changed: Changed<'_>) {
        if let Some(entry) = self.lock().entries.get_mut(name) {
            entry.work.phase = phase;
        }
        changed();
    }

    // A Docker that was just installed is started by the command. One it couldn't start needs the person, so the command
    // tries again only once Docker runs, or they would be asked for their password over and over.
    async fn docker_there(&self, waits: Phase, changed: Changed<'_>) {
        let mut before = None;
        loop {
            tokio::time::sleep(self.look_again).await;
            let Some(docker) = self.check_docker().await else {
                continue;
            };
            if before.replace(docker) != Some(docker) {
                changed();
            }
            match (waits, docker) {
                (_, DockerState::Missing) => {}
                (Phase::WaitsForDocker, _) | (_, DockerState::Running) => return,
                _ => {}
            }
        }
    }

    // A set-up that goes on after its first start has the servers of this computer decided, and the command takes that
    // choice only before.
    async fn request(&self, task: &Task) -> Request {
        let mut request = task.request();
        if let Request::Up {
            name,
            local_servers: allowed @ true,
            ..
        } = &mut request
        {
            self.look().await;
            *allowed = !self
                .lock()
                .installs
                .iter()
                .any(|install| install.name == *name && install.local_servers.is_some());
        }
        request
    }

    async fn attempt(&self, task: &Task, stop: &Notify, changed: Changed<'_>) -> Outcome {
        let Some((mut child, output)) = self.start(&self.request(task).await).await else {
            return Outcome::Failed(Failure::default());
        };
        let mut lines = Lines::new(output);
        let mut ended = None;
        let mut stopping = false;
        let mut running = true;
        let mut until: Option<Instant> = None;
        let left = loop {
            let late = async {
                match until {
                    Some(until) => tokio::time::sleep_until(until).await,
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                line = lines.next() => {
                    let Some(line) = line else { break false };
                    match read(&line) {
                        Some(Event::Done(done)) => ended = Some(Outcome::Done(done)),
                        Some(Event::Failed(failure)) => ended = Some(Outcome::Failed(failure)),
                        Some(event) => {
                            if let Some(entry) = self.lock().entries.get_mut(task.name()) {
                                entry.work.hear(&event);
                            }
                            changed();
                        }
                        None => {}
                    }
                    if ended.is_some() {
                        until = Some(Instant::now() + TO_END);
                    }
                }
                () = stop.notified(), if !stopping => {
                    stopping = true;
                    until = Some(Instant::now() + self.to_stop);
                    child.ask_to_stop();
                    self.enter(task.name(), Phase::Stopping, changed);
                }
                // Its output can stay open after its end, held by a program it started.
                () = child.ended(), if running => {
                    running = false;
                    let end = Instant::now() + TO_END;
                    until = Some(until.map_or(end, |until| until.min(end)));
                }
                () = late => break true,
            }
        };
        if left {
            child.end().await;
        } else {
            child.finish().await;
        }
        match ended {
            Some(Outcome::Done(done)) => Outcome::Done(done),
            _ if stopping => Outcome::Cancelled,
            Some(Outcome::Failed(failure)) if failure.reason == Some(Reason::Cancelled) => {
                Outcome::Cancelled
            }
            Some(outcome) => outcome,
            None => Outcome::Failed(Failure::default()),
        }
    }

    // Where the steps by hand stand that the command stopped for.
    pub fn notes(&self, name: &Name) -> Option<String> {
        let inner = self.lock();
        let failure = inner.entries.get(name)?.work.failure.as_ref()?;
        failure.details.notes.clone()
    }

    pub fn cancel(&self, name: &Name) {
        if let Some(stop) = self
            .lock()
            .entries
            .get(name)
            // An update that is past its download would leave the install down.
            .filter(|entry| entry.work.action != Action::Update || entry.may_stop())
            .and_then(|entry| entry.stop.as_ref())
        {
            stop.notify_one();
        }
    }

    pub fn try_now(&self, name: &Name) {
        let again = self
            .lock()
            .entries
            .get(name)
            .filter(|entry| {
                matches!(
                    entry.work.phase,
                    Phase::WaitsForDocker | Phase::WaitsForDockerToRun
                )
            })
            .map(|entry| Arc::clone(&entry.again));
        if let Some(again) = again {
            again.notify_one();
        }
    }

    // What somebody who can help needs to know, without what is nobody's business.
    pub fn details(&self, name: &Name, home: Option<&Path>) -> Option<String> {
        let inner = self.lock();
        let work = &inner.entries.get(name)?.work;
        let failure = work.failure.as_ref()?;
        let step = work
            .steps
            .iter()
            .find(|shown| shown.state == StepState::Running)
            .map(|shown| shown.step);
        let of = |value: Option<serde_json::Value>| {
            value.and_then(|value| value.as_str().map(str::to_owned))
        };
        let lines = [
            ("Doing", of(serde_json::to_value(work.action).ok())),
            ("Step", of(serde_json::to_value(step).ok())),
            ("Reason", of(serde_json::to_value(failure.reason).ok())),
            ("Message", failure.message.clone()),
            ("Hint", failure.hint.clone()),
        ];
        let text: Vec<String> = lines
            .into_iter()
            .filter_map(|(name, value)| Some(format!("{name}: {}", value?)))
            .collect();
        Some(masked(&text.join("\n"), home))
    }

    // A failure a person has read goes away.
    pub fn dismiss(&self, name: &Name) {
        let mut inner = self.lock();
        if inner
            .entries
            .get(name)
            .is_some_and(|entry| entry.stop.is_none())
        {
            inner.entries.remove(name);
        }
    }

    // Stops what may stop, and gives the rest the time to end. False when something still works after that.
    pub async fn shut_down(&self) -> bool {
        for (_, stop) in std::mem::take(&mut self.lock().logs) {
            stop.notify_one();
        }
        let end = Instant::now() + self.to_finish;
        loop {
            let settled = self.settled.notified();
            tokio::pin!(settled);
            settled.as_mut().enable();
            {
                let inner = self.lock();
                let mut working = inner.entries.values().filter(|entry| entry.works());
                if working.clone().next().is_none() {
                    return true;
                }
                working
                    .by_ref()
                    .filter(|entry| entry.may_stop())
                    .filter_map(|entry| entry.stop.as_ref())
                    .for_each(|stop| stop.notify_one());
            }
            if tokio::time::timeout_at(end, settled).await.is_err() {
                return self.working().is_empty();
            }
        }
    }

    // Whether the install is the one a person was asked about, by its address and its entry in the list of instances: while
    // a question is open, it can go and another can take its name. None when nobody can say.
    pub async fn is_still(
        &self,
        name: &Name,
        address: &str,
        instance: Option<Uuid>,
    ) -> Option<bool> {
        let found = self
            .answer(Request::List)
            .await
            .as_deref()
            .and_then(installs)?;
        let same = found.iter().any(|install| {
            install.name == *name && install.address() == address && install.instance == instance
        });
        self.lock().installs = found;
        Some(same)
    }

    // Follows an install's log until another service's is asked for, the log is closed or the command ends. `send` takes as
    // long as its reader does: until then nothing more is read, and the command waits. `wanted` says whether anybody is
    // still there once the log can be stopped.
    pub async fn follow<Sent: Future<Output = ()> + Send>(
        &self,
        name: Name,
        service: Option<Name>,
        wanted: impl Fn() -> bool + Send,
        send: impl Fn(Vec<LogLine>) -> Sent + Send + Sync,
    ) -> Result<(), Refusal> {
        if self.install(&name).is_none() {
            return Err(Refusal::Unknown);
        }
        let stop = Arc::new(Notify::new());
        if let Some(before) = self.lock().logs.insert(name.clone(), Arc::clone(&stop)) {
            before.notify_one();
        }
        if wanted() {
            let request = Request::Logs {
                name: name.clone(),
                service,
            };
            let Some((child, output)) = self.start(&request).await else {
                return Err(Refusal::Unavailable);
            };
            tokio::select! {
                () = hand_on(Lines::new(output), send) => {}
                () = stop.notified() => {}
            }
            child.end().await;
        }
        let mut inner = self.lock();
        if inner
            .logs
            .get(&name)
            .is_some_and(|own| Arc::ptr_eq(own, &stop))
        {
            inner.logs.remove(&name);
        }
        Ok(())
    }

    pub fn stop_log(&self, name: &Name) {
        if let Some(stop) = self.lock().logs.remove(name) {
            stop.notify_one();
        }
    }
}

#[derive(Debug)]
pub struct Job {
    host: Arc<Host>,
    task: Task,
    stop: Arc<Notify>,
    again: Arc<Notify>,
}

impl Job {
    pub async fn run(self, changed: impl Fn() + Send + Sync) -> Outcome {
        changed();
        let outcome = self
            .host
            .work(&self.task, &self.stop, &self.again, &changed)
            .await;
        {
            let mut inner = self.host.lock();
            let entry = inner.entries.get_mut(self.task.name());
            if let (Outcome::Failed(failure), Some(entry)) = (&outcome, entry) {
                entry.stop = None;
                entry.work.phase = Phase::Failed;
                entry.work.failure = Some(failure.clone());
            } else {
                inner.entries.remove(self.task.name());
            }
        }
        self.host.settled.notify_waiters();
        changed();
        outcome
    }
}
