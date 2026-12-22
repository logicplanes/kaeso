use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use clap::Args;
use serde::Serialize;

use crate::harness::Program;
use crate::workload::{self, Setup, Workload};
use crate::{Result, fail, say};

const CONCURRENCY: usize = 16;

#[derive(Args, Debug)]
pub(crate) struct Options {
    #[arg(
        long,
        help = "The gateway's binary, such as an instrumented kaeso-instance"
    )]
    gateway: PathBuf,
    #[arg(long, help = "Where to write requests.json and the gateway's logs")]
    out: PathBuf,
    #[arg(
        long,
        default_value_t = 1500,
        help = "Requests of each kind, with request logs on and again with them off"
    )]
    requests: usize,
}

#[derive(Debug, Serialize)]
struct Recorded {
    request_logs: bool,
    tls: bool,
    requests: BTreeMap<&'static str, usize>,
}

pub(crate) async fn run(options: Options) -> Result<()> {
    let mut all = Vec::new();
    for setup in [
        Setup {
            request_logs: true,
            tls: true,
        },
        Setup {
            request_logs: false,
            tls: false,
        },
    ] {
        all.push(one(&options, setup).await?);
    }
    std::fs::write(
        options.out.join("requests.json"),
        serde_json::to_string_pretty(&all)?,
    )?;
    Ok(())
}

async fn one(options: &Options, setup: Setup) -> Result<Recorded> {
    let logs = if setup.request_logs {
        "logs"
    } else {
        "no-logs"
    };
    let program = Program::Binary {
        path: options.gateway.clone(),
        cpus: None,
    };
    let out = options.out.join(logs);
    let mut workload = Workload::start(program, setup, &out).await?;
    let sent = send_all(&mut workload, options.requests).await;
    // The gateway writes its profile as it exits: without a clean stop there is none.
    let stopped = workload.stop().await;
    let requests = sent?;
    stopped?;
    say(&format!(
        "{logs}: {} requests of {} kinds answered",
        requests.values().sum::<usize>(),
        requests.len()
    ));
    Ok(Recorded {
        request_logs: setup.request_logs,
        tls: setup.tls,
        requests,
    })
}

async fn send_all(
    workload: &mut Workload,
    requests: usize,
) -> Result<BTreeMap<&'static str, usize>> {
    let addr = workload.gateway.addr;
    let mut answered = BTreeMap::new();
    for kind in workload.kinds.iter().filter(|k| k.recorded) {
        let count = kind.count(requests);
        let load = workload::send(addr, kind, CONCURRENCY, count).await;
        if let Some((why, n)) = load.failures.first_key_value() {
            return Err(fail(&format!("{}: {n} × {why}", kind.name)));
        }
        if load.latency_ms.len() != count {
            return Err(fail(&format!(
                "{}: {} of {count} requests were answered",
                kind.name,
                load.latency_ms.len()
            )));
        }
        workload.check_feature(kind, count)?;
        answered.insert(kind.name, count);
    }
    workload.check_request_logs().await?;
    Ok(answered)
}

pub(crate) fn binary(path: &Path) -> Result<PathBuf> {
    let path = std::path::absolute(path)?;
    if !path.is_file() {
        return Err(fail(&format!("{} is not a file", path.display())));
    }
    Ok(path)
}
