use std::time::Duration;

use serde_json::{Value, json};

use crate::commands::Ctx;
use crate::error::{Failure, Outcome, Reason};
use crate::i18n::tr;
use crate::output::Reply;

use super::docker::{self, Concern, Info, Unasked};
use super::engine::{self, Kind};
use super::pull::megabytes;
use super::{computer, install, root};

// The whole answer has to come within two seconds, also from a Docker that hangs.
const WITHIN: Duration = Duration::from_millis(1500);

struct Problem {
    reason: Option<Reason>,
    message: String,
    hint: Option<String>,
    refuses: bool,
}

impl From<Failure> for Problem {
    fn from(failure: Failure) -> Problem {
        Problem {
            reason: failure.reason,
            message: failure.message,
            hint: failure.hint,
            refuses: true,
        }
    }
}

impl From<Concern> for Problem {
    fn from(concern: Concern) -> Problem {
        Problem {
            reason: Some(concern.reason),
            message: concern.message,
            hint: Some(concern.hint),
            refuses: false,
        }
    }
}

struct Checked {
    state: &'static str,
    kind: Option<Kind>,
    info: Option<Info>,
    compose: Option<String>,
    free: Option<u64>,
    problems: Vec<Problem>,
}

// The tests give a slow machine more.
fn within() -> Duration {
    let given = std::env::var("KAESO_DOCKER_CHECK_MS").ok();
    let given = given.and_then(|ms| ms.parse().ok());
    given.map_or(WITHIN, Duration::from_millis)
}

fn state(info: &Result<Info, Unasked>) -> &'static str {
    match info {
        Ok(_) => "running",
        Err(Unasked::Fails(failure)) => match failure.reason {
            Some(Reason::DockerMissing) => "missing",
            Some(Reason::DockerNotAllowed) => "not_allowed",
            _ => "stopped",
        },
        Err(_) => "stopped",
    }
}

async fn free(info: Option<&Info>) -> Option<u64> {
    let free = docker::free_bytes(&info?.engine);
    tokio::time::timeout(Duration::from_millis(300), free)
        .await
        .ok()?
}

async fn checked() -> Checked {
    let within = within();
    let (whole, short, compose, context) = tokio::join!(
        docker::asked(within),
        docker::asked_quickly(within),
        docker::run_within(within, ["compose", "version", "--short"]),
        engine::context(within),
    );
    let info = whole.or_else(|unasked| short.map_err(|_| unasked));
    let state = state(&info);
    let mut problems = Vec::new();
    let info = match info {
        Ok(info) => Some(info),
        Err(unasked) => {
            let starts =
                engine::can_start(&context).filter(|_| matches!(unasked, Unasked::Stopped));
            let failure = unasked.failure();
            problems.push(Problem::from(match starts.map(Kind::title) {
                Some(title) => failure.hint(tr!(
                    "`kaeso up` starts {title} by itself.",
                    "`kaeso up` startet {title} von selbst.",
                    "`kaeso up` 会自动启动 {title}。"
                )),
                None => failure,
            }));
            None
        }
    };
    // Then nothing else about this Docker matters, and Compose may not even be there.
    let linux = info
        .as_ref()
        .map_or(Ok(()), |info| docker::linux_checked(&info.engine));
    if let Err(failure) = linux {
        problems.push(failure.into());
    }
    let compose = match compose {
        Ok(Some(ran)) if state != "missing" => {
            if let Err(failure) = docker::compose_checked(&ran) {
                problems.push(failure.into());
            }
            let version = ran.out.trim().trim_start_matches('v').to_owned();
            Some(version).filter(|version| ran.ok() && !version.is_empty())
        }
        _ => None,
    };
    let free = free(info.as_ref()).await;
    if let Some(info) = &info {
        if let Err(failure) = docker::architecture_checked(&info.engine.architecture) {
            problems.push(failure.into());
        }
        if free.is_some_and(|free| free < docker::NEEDED) {
            problems.push(docker::disk_full(free).into());
        }
        problems.extend(docker::low_memory(info).map(Problem::from));
        problems.extend(docker::opens_local_ports(&info.engine).map(Problem::from));
    }
    Checked {
        state,
        kind: (state != "missing")
            .then(|| engine::kind(&context, info.as_ref().map(|info| &info.engine))),
        info,
        compose,
        free,
        problems,
    }
}

impl Checked {
    fn json(&self) -> Value {
        let info = self.info.as_ref();
        json!({
            "state": self.state,
            "engine": self.kind.map(Kind::name),
            "version": info.map(|info| &info.engine.version),
            "compose": self.compose,
            "memory": info.map(|info| info.memory).filter(|memory| *memory > 0),
            "free": self.free,
        })
    }

    fn headline(&self) -> String {
        if self.problems.iter().any(|problem| problem.refuses) {
            return tr!(
                "Kaeso can't run on this machine yet.",
                "Kaeso kann auf diesem Rechner noch nicht laufen.",
                "Kaeso 目前还无法在本机运行。"
            );
        }
        let title = self.kind.map_or("Docker", Kind::title);
        let version = self
            .info
            .as_ref()
            .map_or("", |info| info.engine.version.as_str());
        tr!(
            "Kaeso can run on this machine: {title} {version} is running.",
            "Kaeso kann auf diesem Rechner laufen: {title} {version} läuft.",
            "Kaeso 可以在本机运行：{title} {version} 正在运行。"
        )
    }
}

pub(super) async fn check(ctx: &Ctx) -> Outcome<Reply> {
    let installs = install::all(&root(ctx))?;
    let (checked, found) = tokio::join!(checked(), engine::all());
    let port = install::first_free_port(&install::reserved(&installs));
    let refuses = checked.problems.iter().any(|problem| problem.refuses);
    let headline = checked.headline();
    let mut text = if refuses {
        ctx.out.bold(&headline)
    } else {
        ctx.out.done(&headline)
    };
    let facts = [
        checked
            .compose
            .clone()
            .map(|version| ("Compose".to_owned(), version)),
        checked
            .info
            .as_ref()
            .filter(|info| info.memory > 0)
            .map(|info| {
                (
                    tr!("Memory", "Arbeitsspeicher", "内存"),
                    megabytes(info.memory),
                )
            }),
        checked.free.map(|free| {
            (
                tr!("Free disk", "Freier Speicherplatz", "可用磁盘"),
                megabytes(free),
            )
        }),
        port.map(|port| {
            (
                tr!("Free port", "Freier Port", "空闲端口"),
                port.to_string(),
            )
        }),
    ];
    let rows: Vec<Vec<String>> = facts
        .into_iter()
        .flatten()
        .map(|(label, fact)| vec![label, fact])
        .collect();
    if !rows.is_empty() {
        text.push_str("\n\n");
        text.push_str(&super::manage::plain_table(&ctx.out, &rows));
    }
    for problem in &checked.problems {
        text.push_str(&format!("\n\n{}", problem.message));
        if let Some(hint) = &problem.hint {
            text.push_str(&format!("\n{hint}"));
        }
    }
    let problems: Vec<Value> = checked
        .problems
        .iter()
        .map(|problem| {
            json!({
                "reason": problem.reason.map(Reason::name),
                "message": problem.message,
                "hint": problem.hint,
            })
        })
        .collect();
    let found: Vec<Value> = found
        .into_iter()
        .map(|(kind, running)| json!({ "engine": kind.name(), "running": running }))
        .collect();
    Ok(Reply {
        data: json!({
            "docker": checked.json(),
            "found": found,
            "problems": problems,
            "port": port,
            "local_servers": computer::offered(checked.info.as_ref().map(|info| &info.engine)),
        }),
        text,
    })
}
