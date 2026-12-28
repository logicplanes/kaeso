use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use serde::Serialize;

use crate::{Result, fail};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Machine {
    pub(crate) cpu: String,
    pub(crate) cores: usize,
    pub(crate) memory_bytes: Option<u64>,
    pub(crate) os: String,
    pub(crate) arch: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Build {
    pub(crate) version: String,
    pub(crate) commit: String,
    pub(crate) profile: String,
}

pub(crate) fn machine() -> Machine {
    Machine {
        cpu: cpu().unwrap_or_else(|| "unknown".to_owned()),
        cores: std::thread::available_parallelism().map_or(0, usize::from),
        memory_bytes: memory(),
        os: os(),
        arch: std::env::consts::ARCH.to_owned(),
    }
}

pub(crate) fn build() -> Build {
    Build {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        commit: commit().unwrap_or_else(|| "unknown".to_owned()),
        profile: if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
        .to_owned(),
    }
}

// The version a built gateway names itself, so a report can't claim another.
pub(crate) fn built(gateway: &Path, commit: String, profile: String) -> Result<Build> {
    let out = Command::new(gateway).arg("--version").output()?;
    let said = String::from_utf8_lossy(&out.stdout);
    let version = said
        .split_whitespace()
        .last()
        .filter(|_| out.status.success())
        .map(str::to_owned)
        .ok_or_else(|| {
            fail(&format!(
                "{} names no version: {}",
                gateway.display(),
                String::from_utf8_lossy(&out.stderr).trim()
            ))
        })?;
    Ok(Build {
        version,
        commit,
        profile,
    })
}

fn output(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        .filter(|s| !s.is_empty())
}

fn cpu() -> Option<String> {
    if cfg!(target_os = "macos") {
        return output("sysctl", &["-n", "machdep.cpu.brand_string"]);
    }
    let info = std::fs::read_to_string("/proc/cpuinfo").ok()?;
    info.lines()
        .find_map(|l| l.strip_prefix("model name"))
        .and_then(|l| l.split_once(':'))
        .map(|(_, name)| name.trim().to_owned())
}

fn memory() -> Option<u64> {
    if cfg!(target_os = "macos") {
        return output("sysctl", &["-n", "hw.memsize"])?.parse().ok();
    }
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    let kib: u64 = info
        .lines()
        .find_map(|l| l.strip_prefix("MemTotal:"))?
        .trim()
        .trim_end_matches("kB")
        .trim()
        .parse()
        .ok()?;
    Some(kib * 1024)
}

fn os() -> String {
    let version = if cfg!(target_os = "macos") {
        output("sw_vers", &["-productVersion"])
    } else {
        output("uname", &["-r"])
    };
    match version {
        Some(v) => format!("{} {v}", std::env::consts::OS),
        None => std::env::consts::OS.to_owned(),
    }
}

fn commit() -> Option<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .to_string_lossy()
        .into_owned();
    let hash = output("git", &["-C", &dir, "rev-parse", "--short=12", "HEAD"])?;
    let changed = output(
        "git",
        &["-C", &dir, "status", "--porcelain", "--untracked-files=no"],
    )
    .is_some();
    Some(if changed {
        format!("{hash} with local changes")
    } else {
        hash
    })
}

pub(crate) fn rss_bytes(pid: u32) -> Option<u64> {
    if cfg!(target_os = "linux") {
        return proc_status_bytes(pid, "VmRSS:");
    }
    let kib: u64 = output("ps", &["-o", "rss=", "-p", &pid.to_string()])?
        .parse()
        .ok()?;
    Some(kib * 1024)
}

// The clock ticks of all processors since the machine started.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ticks {
    all: u64,
    idle: u64,
}

impl Ticks {
    pub(crate) fn now() -> Option<Ticks> {
        proc_stat_ticks(&std::fs::read_to_string("/proc/stat").ok()?)
    }

    pub(crate) fn busy_share_since(self, before: Ticks) -> Option<f64> {
        let all = self.all.checked_sub(before.all).filter(|t| *t > 0)?;
        let idle = self.idle.saturating_sub(before.idle).min(all);
        Some(1.0 - idle as f64 / all as f64)
    }
}

// The CPU time, user and system, the process has used so far, all its threads included.
pub(crate) fn cpu_seconds(pid: u32) -> Option<f64> {
    if let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        return proc_stat_seconds(&stat);
    }
    ps_time_seconds(&output("ps", &["-o", "time=", "-p", &pid.to_string()])?)
}

// Finer than the clock ticks above. By thread: one that ends takes its time out of a sum.
#[derive(Clone, Debug, Default)]
pub(crate) struct ThreadTimes(BTreeMap<String, u64>);

impl ThreadTimes {
    pub(crate) fn of(pid: u32) -> Result<ThreadTimes> {
        let mut times = BTreeMap::new();
        for task in std::fs::read_dir(format!("/proc/{pid}/task"))? {
            let task = task?;
            let Ok(text) = std::fs::read_to_string(task.path().join("schedstat")) else {
                continue;
            };
            if let Some(Ok(nanoseconds)) = text.split_whitespace().next().map(str::parse) {
                times.insert(task.file_name().to_string_lossy().into_owned(), nanoseconds);
            }
        }
        if times.values().all(|t| *t == 0) {
            return Err(fail("this system doesn't tell the CPU time of threads"));
        }
        Ok(ThreadTimes(times))
    }

    pub(crate) fn microseconds_since(&self, before: &ThreadTimes) -> f64 {
        let nanoseconds: u64 = self
            .0
            .iter()
            .map(|(id, t)| t.saturating_sub(before.0.get(id).copied().unwrap_or(0)))
            .sum();
        nanoseconds as f64 / 1000.0
    }
}

pub(crate) fn peak_rss_bytes(pid: u32) -> Option<u64> {
    proc_status_bytes(pid, "VmHWM:")
}

fn proc_status_bytes(pid: u32, field: &str) -> Option<u64> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let kib: u64 = status
        .lines()
        .find_map(|l| l.strip_prefix(field))?
        .trim()
        .trim_end_matches("kB")
        .trim()
        .parse()
        .ok()?;
    Some(kib * 1024)
}

// user, nice, system, idle, iowait, irq, softirq, steal. The guests' two fields after them are
// counted in user and nice already (proc_stat(5)).
fn proc_stat_ticks(stat: &str) -> Option<Ticks> {
    let fields: Vec<u64> = stat
        .lines()
        .next()?
        .strip_prefix("cpu ")?
        .split_whitespace()
        .take(8)
        .map(|field| field.parse().ok())
        .collect::<Option<_>>()?;
    let idle = fields.get(3)? + fields.get(4)?;
    Some(Ticks {
        all: fields.iter().sum(),
        idle,
    })
}

// Fields 14 and 15 of /proc/<pid>/stat count clock ticks, which Linux reports in USER_HZ, a
// fixed 100 per second on every architecture (proc(5)).
fn proc_stat_seconds(stat: &str) -> Option<f64> {
    let (_, after_name) = stat.rsplit_once(')')?;
    let mut fields = after_name.split_whitespace().skip(11);
    let user: u64 = fields.next()?.parse().ok()?;
    let system: u64 = fields.next()?.parse().ok()?;
    Some((user + system) as f64 / 100.0)
}

// `ps -o time=`: `[[dd-]hh:]mm:ss[.cc]`.
fn ps_time_seconds(time: &str) -> Option<f64> {
    let (days, clock) = match time.trim().split_once('-') {
        Some((d, rest)) => (d.parse::<f64>().ok()?, rest),
        None => (0.0, time.trim()),
    };
    let mut seconds = 0.0;
    for part in clock.split(':') {
        seconds = seconds * 60.0 + part.parse::<f64>().ok()?;
    }
    Some(days * 86_400.0 + seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_time_reads_in_both_formats_and_for_this_process() {
        assert_eq!(ps_time_seconds("0:01.25"), Some(1.25));
        assert_eq!(ps_time_seconds("01:02:03"), Some(3723.0));
        assert_eq!(ps_time_seconds("1-00:00:01"), Some(86_401.0));
        assert_eq!(ps_time_seconds("soon"), None);
        let stat = "42 (kaeso bench) S 1 42 42 0 -1 4194304 1 0 0 0 250 50 0 0 20 0 9 0 1 1 1";
        assert_eq!(proc_stat_seconds(stat), Some(3.0));
        assert!(cpu_seconds(std::process::id()).is_some());
    }

    #[test]
    fn the_machine_is_busy_with_all_that_is_not_idle() {
        let at = |line: &str| proc_stat_ticks(&format!("{line}\ncpu0 9 9 9 9 9 9 9 9 9 9\n"));
        let before = at("cpu  1000 10 500 8000 90 5 15 0 700 7");
        // 380 ticks later: 300 at work, 10 of them taken by the host, and 80 idle or waiting for a disk.
        let after = at("cpu  1200 10 580 8070 100 5 25 10 900 9");
        let busy = after.zip(before).and_then(|(a, b)| a.busy_share_since(b));
        assert!(
            busy.is_some_and(|b| (b - 300.0 / 380.0).abs() < 1e-9),
            "{busy:?}"
        );
        assert_eq!(
            before.zip(before).and_then(|(a, b)| a.busy_share_since(b)),
            None
        );
        assert!(at("cpu  1 2 3").is_none());
        assert!(at("intr 1 2 3 4 5 6 7 8").is_none());
        assert_eq!(Ticks::now().is_some(), cfg!(target_os = "linux"));
    }

    #[test]
    fn a_thread_that_ended_takes_nothing_from_the_others() {
        let at = |times: &[(&str, u64)]| {
            ThreadTimes(times.iter().map(|(id, t)| ((*id).to_owned(), *t)).collect())
        };
        let before = at(&[("1", 5_000), ("2", 90_000)]);
        let after = at(&[("1", 9_000), ("3", 2_000)]);
        assert!((after.microseconds_since(&before) - 6.0).abs() < 1e-9);
    }

    #[test]
    fn the_machine_and_this_process_are_described() {
        let m = machine();
        assert!(m.cores > 0);
        assert_ne!(m.cpu, "unknown");
        assert!(m.memory_bytes.is_some_and(|b| b > 0));
        assert!(rss_bytes(std::process::id()).is_some_and(|b| b > 0));
        assert_eq!(build().version, env!("CARGO_PKG_VERSION"));
    }
}
