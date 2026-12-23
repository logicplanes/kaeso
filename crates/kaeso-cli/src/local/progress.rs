use std::cell::RefCell;
use std::collections::BTreeSet;
use std::convert::Infallible;
use std::time::{Duration, Instant};

use crate::i18n::tr;
use crate::output::Out;

use super::install::Install;
use super::manage::{self, Service};

const POLL: Duration = Duration::from_secs(1);
// Shorter waits need no words, nor a time.
const WORTH_A_TIME: Duration = Duration::from_secs(10);
const AGAIN: Duration = Duration::from_secs(60);
const DATABASES: [&str; 3] = ["postgres", "valkey", "clickhouse"];

// What the gateway does to the database before it answers, as far as the releases tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Database {
    Kept,
    SetUp,
    Updated,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum For {
    Images,
    Databases(Vec<String>),
    Gateway,
    Restarting(String),
    Others(Vec<String>),
    Answer,
}

// The first service that isn't up yet, in the order Compose starts them.
fn next(services: &[Service], pulling: bool) -> Option<For> {
    if pulling {
        return Some(For::Images);
    }
    let waiting: Vec<&Service> = services
        .iter()
        .filter(|s| !s.is_up() && s.stands_in_for().is_none())
        .collect();
    if let Some(service) = waiting.iter().find(|s| s.state == "restarting") {
        return Some(For::Restarting(service.name.clone()));
    }
    let names = |of: &dyn Fn(&str) -> bool| -> Vec<String> {
        let mut names: Vec<String> = waiting
            .iter()
            .filter(|s| of(&s.name))
            .map(|s| s.name.clone())
            .collect();
        names.dedup();
        names
    };
    let databases = names(&|name| DATABASES.contains(&name));
    if !databases.is_empty() {
        return Some(For::Databases(databases));
    }
    if waiting.iter().any(|s| s.name == manage::GATEWAY) {
        return Some(For::Gateway);
    }
    let others = names(&|_| true);
    (!others.is_empty()).then_some(For::Others(others))
}

pub(super) fn duration(lasted: Duration) -> String {
    let seconds = lasted.as_secs();
    let minutes = seconds / 60;
    if minutes == 0 {
        tr!("{seconds} s", "{seconds} s", "{seconds} 秒")
    } else {
        tr!("{minutes} min", "{minutes} min", "{minutes} 分钟")
    }
}

struct Told {
    waits: For,
    at: Instant,
}

// Says what a start waits for, each time that changes and once a minute.
pub(super) struct Progress<'a> {
    out: &'a Out,
    install: String,
    database: Database,
    begun: Instant,
    told: RefCell<Option<Told>>,
    pulling: RefCell<BTreeSet<String>>,
}

impl<'a> Progress<'a> {
    pub(super) fn new(out: &'a Out, install: &str, database: Database) -> Progress<'a> {
        Progress {
            out,
            install: install.to_owned(),
            database,
            begun: Instant::now(),
            told: RefCell::default(),
            pulling: RefCell::default(),
        }
    }

    // Compose names each image it pulls when it begins and when it is done.
    pub(super) fn heard(&self, line: &str) {
        let line = line.trim();
        if let Some(image) = line.strip_suffix(" Pulling") {
            self.pulling.borrow_mut().insert(image.to_owned());
        } else if let Some(image) = line.strip_suffix(" Pulled") {
            self.pulling.borrow_mut().remove(image);
        }
    }

    fn words(&self, waits: &For) -> String {
        match waits {
            For::Images => tr!(
                "the images this install is missing, which are being downloaded",
                "die fehlenden Images, die gerade heruntergeladen werden",
                "正在下载的缺失镜像"
            ),
            For::Databases(names) => {
                let names = names.join(&super::comma());
                tr!(
                    "the databases ({names})",
                    "die Datenbanken ({names})",
                    "数据库（{names}）"
                )
            }
            For::Gateway => match self.database {
                Database::Kept => tr!("the gateway", "das Gateway", "网关"),
                Database::SetUp => tr!(
                    "the gateway, which sets up the database first",
                    "das Gateway, das zuerst die Datenbank einrichtet",
                    "网关（它会先初始化数据库）"
                ),
                Database::Updated => tr!(
                    "the gateway, which first updates the database if the release changes it",
                    "das Gateway, das zuerst die Datenbank aktualisiert, falls das Release sie ändert",
                    "网关（如果该版本更改了数据库，它会先更新数据库）"
                ),
            },
            For::Restarting(name) => {
                let install = &self.install;
                tr!(
                    "{name}, which keeps restarting; `kaeso logs -i {install} {name}` shows why",
                    "{name}, das immer wieder neu startet; `kaeso logs -i {install} {name}` zeigt, warum",
                    " {name}，它在反复重启；可用 `kaeso logs -i {install} {name}` 查看原因"
                )
            }
            For::Others(names) => {
                let names = names.join(&super::comma());
                tr!("{names}", "{names}", " {names}")
            }
            For::Answer => tr!(
                "Kaeso to answer",
                "die erste Antwort von Kaeso",
                " Kaeso 响应"
            ),
        }
    }

    fn line(&self, waits: For, now: Instant) -> Option<String> {
        let mut told = self.told.borrow_mut();
        if told
            .as_ref()
            .is_some_and(|told| told.waits == waits && now - told.at < AGAIN)
        {
            return None;
        }
        let what = self.words(&waits);
        *told = Some(Told { waits, at: now });
        let lasted = now - self.begun;
        Some(if lasted < WORTH_A_TIME {
            tr!(
                "Waiting for {what}…",
                "Warte auf {what} …",
                "正在等待{what}…"
            )
        } else {
            let lasted = duration(lasted);
            tr!(
                "Waiting for {what}… ({lasted} so far)",
                "Warte auf {what} … (bisher {lasted})",
                "正在等待{what}…（已用 {lasted}）"
            )
        })
    }

    fn say(&self, waits: For) {
        if let Some(line) = self.line(waits, Instant::now()) {
            self.out.progress(&line);
        }
    }

    // Runs beside the work and ends with it.
    pub(super) async fn during<T>(&self, install: &Install, work: impl Future<Output = T>) -> T {
        if self.out.json {
            return work.await;
        }
        tokio::select! {
            done = work => done,
            never = self.watch(install) => match never {},
        }
    }

    async fn watch(&self, install: &Install) -> Infallible {
        loop {
            tokio::time::sleep(POLL).await;
            let services = manage::services(install).await.unwrap_or_default();
            let pulling = !self.pulling.borrow().is_empty();
            if let Some(waits) = next(&services, pulling) {
                self.say(waits);
            }
        }
    }

    pub(super) async fn until_it_answers<T>(&self, work: impl Future<Output = T>) -> T {
        let watch = async || -> Infallible {
            loop {
                tokio::time::sleep(3 * POLL).await;
                self.say(For::Answer);
            }
        };
        tokio::select! {
            done = work => done,
            never = watch() => match never {},
        }
    }

    // What it waited for last, and how long the start took until then.
    pub(super) fn gave_up_on(&self) -> Option<(String, String)> {
        let told = self.told.borrow();
        let what = self.words(&told.as_ref()?.waits);
        Some((what, duration(self.begun.elapsed())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service(name: &str, state: &str, health: Option<&'static str>) -> Service {
        Service {
            project: "kaeso-local".to_owned(),
            name: name.to_owned(),
            state: state.to_owned(),
            health,
            exit_code: (state == "exited").then_some(0),
            image: String::new(),
            id: String::new(),
            container: format!("kaeso-local-{name}-1"),
            version: String::new(),
            once: true,
            off: false,
        }
    }

    #[test]
    fn a_start_waits_for_the_first_service_that_is_not_up() {
        let all = |postgres, clickhouse, gateway: (&str, Option<&'static str>), caddy| {
            vec![
                service("caddy", caddy, None),
                service("caddy-init", "exited", None),
                service("clickhouse", "running", Some(clickhouse)),
                service("gateway", gateway.0, gateway.1),
                service("postgres", "running", Some(postgres)),
            ]
        };
        let created = ("created", None);
        let names = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
        let first = all("starting", "starting", created, "created");
        assert_eq!(
            next(&first, false),
            Some(For::Databases(names(&["clickhouse", "postgres"])))
        );
        assert_eq!(next(&first, true), Some(For::Images));
        let starting = all(
            "healthy",
            "healthy",
            ("running", Some("starting")),
            "created",
        );
        assert_eq!(next(&starting, false), Some(For::Gateway));
        let crashing = all("healthy", "healthy", ("restarting", None), "created");
        assert_eq!(
            next(&crashing, false),
            Some(For::Restarting("gateway".to_owned()))
        );
        let last = all(
            "healthy",
            "healthy",
            ("running", Some("healthy")),
            "created",
        );
        assert_eq!(next(&last, false), Some(For::Others(names(&["caddy"]))));
        let up = all(
            "healthy",
            "healthy",
            ("running", Some("healthy")),
            "running",
        );
        assert_eq!(next(&up, false), None);
        assert_eq!(next(&[], false), None, "Compose hasn't made any yet");
    }

    #[test]
    fn what_a_start_waits_for_is_said_when_it_changes_and_once_a_minute() {
        let out = Out::plain();
        let progress = Progress::new(&out, "work", Database::SetUp);
        let at = |seconds| progress.begun + Duration::from_secs(seconds);
        let postgres = || For::Databases(vec!["postgres".to_owned()]);
        let line = |waits, seconds| progress.line(waits, at(seconds));
        assert_eq!(
            line(postgres(), 2).as_deref(),
            Some("Waiting for the databases (postgres)…")
        );
        assert_eq!(line(postgres(), 40), None);
        let gateway = "Waiting for the gateway, which sets up the database first…";
        assert_eq!(
            line(For::Gateway, 41),
            Some(format!("{gateway} (41 s so far)"))
        );
        assert_eq!(line(For::Gateway, 100), None);
        assert_eq!(
            line(For::Gateway, 101),
            Some(format!("{gateway} (1 min so far)"))
        );
        assert_eq!(
            line(For::Restarting("gateway".to_owned()), 725).as_deref(),
            Some(
                "Waiting for gateway, which keeps restarting; `kaeso logs -i work gateway` shows why… (12 min so far)"
            )
        );
    }

    #[test]
    fn an_image_is_waited_for_from_its_pull_to_its_end() {
        let out = Out::plain();
        let progress = Progress::new(&out, "work", Database::Kept);
        for line in [
            " postgres Pulling ",
            " 4f4fb700ef54 Pulling fs layer ",
            " 4f4fb700ef54 Downloading [==>  ]  1.2MB/30MB",
            " Image ghcr.io/logicplanes/kaeso-gateway:1.4.0 Pulling ",
            " postgres Pulled ",
        ] {
            progress.heard(line);
        }
        assert_eq!(
            progress.pulling.borrow().iter().collect::<Vec<_>>(),
            ["Image ghcr.io/logicplanes/kaeso-gateway:1.4.0"]
        );
    }
}
