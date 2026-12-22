use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;

use clap::Args;
use serde::Serialize;

use crate::harness::Program;
use crate::machine::{self, ThreadTimes};
use crate::stats::{difference, percentile};
use crate::workload::{self, Kind, Load, Setup, Workload};
use crate::{Result, fail, record, say};

const SETUPS: [(&str, Setup); 3] = [
    (
        "logs off",
        Setup {
            request_logs: false,
            tls: false,
        },
    ),
    (
        "logs on",
        Setup {
            request_logs: true,
            tls: false,
        },
    ),
    (
        "logs on, TLS",
        Setup {
            request_logs: true,
            tls: true,
        },
    ),
];
const FULL: usize = 64;
const PACED: usize = 16;
const FULL_CPU: &str = "CPU a request, 64 clients (µs)";
const ONE_KIND: &str = "CPU, ";
const FEWEST_ROUNDS_TO_JUDGE: u64 = 5;
// Student's t for a two-sided 99% interval with 1, 2, … degrees of freedom.
const T_99: [f64; 30] = [
    63.657, 9.925, 5.841, 4.604, 4.032, 3.707, 3.499, 3.355, 3.250, 3.169, 3.106, 3.055, 3.012,
    2.977, 2.947, 2.921, 2.898, 2.878, 2.861, 2.845, 2.831, 2.819, 2.807, 2.797, 2.787, 2.779,
    2.771, 2.763, 2.756, 2.750,
];

#[derive(Args, Debug)]
pub(crate) struct Options {
    #[arg(long, help = "The gateway's binary to compare against")]
    baseline: PathBuf,
    #[arg(long, help = "The gateway's binary to judge")]
    candidate: PathBuf,
    #[arg(long, help = "Where to write compare.md, compare.json and the logs")]
    out: PathBuf,
    #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u64).range(2..=100))]
    rounds: u64,
    #[arg(
        long,
        default_value_t = 10_000,
        help = "Requests at full load; the pass at 16 clients sends half, each kind a tenth"
    )]
    requests: usize,
    #[arg(long, help = "CPUs the gateway runs on, as `taskset -c` takes them")]
    gateway_cpus: Option<String>,
    #[arg(
        long,
        help = "Fail unless the candidate takes less CPU at full load in every setup, and when a kind of request takes more in all of them; needs 5 rounds"
    )]
    expect_faster: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
enum Unit {
    Share,
    Milliseconds,
}

type Measured = BTreeMap<(Unit, String), f64>;

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Row {
    setup: &'static str,
    metric: String,
    unit: Unit,
    baseline: f64,
    candidate: f64,
    difference: f64,
    low: f64,
    high: f64,
    rounds: usize,
}

pub(crate) async fn run(options: Options) -> Result<bool> {
    let builds = [
        record::binary(&options.baseline)?,
        record::binary(&options.candidate)?,
    ];
    if options.expect_faster && options.rounds < FEWEST_ROUNDS_TO_JUDGE {
        return Err(fail("--expect-faster needs at least 5 rounds"));
    }
    std::fs::create_dir_all(&options.out)?;
    let mut rounds: Vec<BTreeMap<(usize, usize), Measured>> = Vec::new();
    for round in 0..options.rounds {
        let mut order: Vec<(usize, usize)> = (0..SETUPS.len())
            .flat_map(|setup| [(setup, 0), (setup, 1)])
            .collect();
        shuffle(&mut order, &mut Random::new(round + 1));
        let mut measured = BTreeMap::new();
        for (setup, build) in order {
            let (name, how) = SETUPS.get(setup).copied().ok_or("no such setup")?;
            let path = builds.get(build).cloned().ok_or("no such build")?;
            let program = Program::Binary {
                path,
                cpus: options.gateway_cpus.clone(),
            };
            let out = options
                .out
                .join(format!("round-{}/{setup}-{build}", round + 1));
            let mut workload = Workload::start(program, how, &out).await?;
            let result = measure(&mut workload, how, options.requests).await;
            let stopped = workload.stop().await;
            measured.insert((setup, build), result?);
            stopped?;
            say(&format!(
                "round {}, {name}, {}",
                round + 1,
                if build == 0 { "baseline" } else { "candidate" }
            ));
        }
        rounds.push(measured);
    }
    let rows = rows(&rounds);
    let table = table(&rows, &machine::machine());
    std::fs::write(options.out.join("compare.md"), &table)?;
    std::fs::write(
        options.out.join("compare.json"),
        serde_json::to_string_pretty(&rows)?,
    )?;
    say(&format!("\n{table}"));
    let problems = if options.expect_faster {
        problems(&rows)
    } else {
        Vec::new()
    };
    for problem in &problems {
        say(problem);
    }
    Ok(problems.is_empty())
}

async fn measure(workload: &mut Workload, setup: Setup, requests: usize) -> Result<Measured> {
    let (addr, pid) = (workload.gateway.addr, workload.gateway.pid);
    let first = workload.kinds.first().cloned().ok_or("no kind")?;
    let mut measured = Measured::new();
    let mut note = |unit, name: String, value: Option<f64>| {
        if let Some(value) = value {
            measured.insert((unit, name), value);
        }
    };
    answered(
        &first,
        workload::send(addr, &first, PACED, requests / 5).await,
    )?;

    let before = ThreadTimes::of(pid)?;
    let full = answered(&first, workload::send(addr, &first, FULL, requests).await)?;
    let used = ThreadTimes::of(pid)?.microseconds_since(&before);
    note(
        Unit::Share,
        "requests a second, 64 clients".into(),
        Some(requests as f64 / full.seconds),
    );
    note(Unit::Share, FULL_CPU.into(), Some(used / requests as f64));

    let through = latencies(answered(
        &first,
        workload::send(addr, &first, PACED, requests / 2).await,
    )?);
    if !setup.tls {
        let direct = latencies(answered(
            &first,
            workload::send(workload.provider_addr, &first.direct(), PACED, requests / 2).await,
        )?);
        for (name, p) in [("p50", 50.0), ("p99", 99.0)] {
            note(
                Unit::Milliseconds,
                format!("added at {name}, 16 clients (ms)"),
                difference(percentile(&through, p), percentile(&direct, p)),
            );
        }
    }
    for kind in &workload.kinds {
        let count = kind.count(requests / 10);
        let before = ThreadTimes::of(pid)?;
        answered(kind, workload::send(addr, kind, PACED, count).await)?;
        let used = ThreadTimes::of(pid)?.microseconds_since(&before);
        note(
            Unit::Share,
            format!(
                "{}{} (µs)",
                if kind.recorded {
                    "CPU, "
                } else {
                    "CPU, never recorded: "
                },
                kind.name
            ),
            Some(used / count as f64),
        );
    }
    note(
        Unit::Share,
        "peak memory (MB)".into(),
        machine::peak_rss_bytes(pid).map(|b| b as f64 / 1_000_000.0),
    );
    workload.check_request_logs().await?;
    Ok(measured)
}

fn answered(kind: &Kind, load: Load) -> Result<Load> {
    match load.failures.first_key_value() {
        Some((why, n)) => Err(fail(&format!("{}: {n} × {why}", kind.name))),
        None => Ok(load),
    }
}

fn latencies(load: Load) -> Vec<f64> {
    let mut sorted = load.latency_ms;
    sorted.sort_by(f64::total_cmp);
    sorted
}

fn rows(rounds: &[BTreeMap<(usize, usize), Measured>]) -> Vec<Row> {
    let mut rows = Vec::new();
    for (setup, (name, _)) in SETUPS.iter().enumerate() {
        let Some(first) = rounds.first().and_then(|r| r.get(&(setup, 0))) else {
            continue;
        };
        let mut metrics: Vec<&(Unit, String)> = first.keys().collect();
        metrics.sort_by_key(|(_, metric)| metric.starts_with(ONE_KIND));
        for (unit, metric) in metrics {
            let key = (*unit, metric.clone());
            let pairs: Vec<(f64, f64)> = rounds
                .iter()
                .filter_map(|r| {
                    let of = |build| r.get(&(setup, build)).and_then(|m| m.get(&key)).copied();
                    Some((of(0)?, of(1)?))
                })
                .collect();
            let differences: Vec<f64> = pairs
                .iter()
                .map(|(a, b)| match unit {
                    Unit::Share => b / a - 1.0,
                    Unit::Milliseconds => b - a,
                })
                .collect();
            let (low, high) = interval(&differences);
            rows.push(Row {
                setup: name,
                metric: metric.clone(),
                unit: *unit,
                baseline: mean(pairs.iter().map(|(a, _)| *a)),
                candidate: mean(pairs.iter().map(|(_, b)| *b)),
                difference: mean(differences.iter().copied()),
                low,
                high,
                rounds: pairs.len(),
            });
        }
    }
    rows
}

fn problems(rows: &[Row]) -> Vec<String> {
    let mut problems = Vec::new();
    for (setup, _) in SETUPS {
        let faster = rows
            .iter()
            .any(|r| r.setup == setup && r.metric == FULL_CPU && r.high < 0.0);
        if !faster {
            problems.push(format!("{setup}: {FULL_CPU} is not lower"));
        }
    }
    // In every setup at once: of a hundred comparisons at 99%, one is off by chance.
    let mut higher: BTreeMap<&str, usize> = BTreeMap::new();
    for r in rows {
        if r.metric.starts_with(ONE_KIND) && r.low > 0.0 {
            *higher.entry(&r.metric).or_default() += 1;
        }
    }
    problems.extend(
        higher
            .into_iter()
            .filter(|(_, setups)| *setups == SETUPS.len())
            .map(|(metric, _)| format!("{metric} is higher in every setup")),
    );
    problems
}

fn table(rows: &[Row], machine: &machine::Machine) -> String {
    let mut out = format!(
        "{} cores, {}, {}\n\n",
        machine.cores, machine.cpu, machine.arch
    );
    out.push_str(
        "| | | Baseline | Candidate | Difference (99%) |\n| --- | --- | ---: | ---: | ---: |\n",
    );
    for r in rows {
        let shown = match r.unit {
            Unit::Share => format!(
                "{:+.1}% ({:+.1} to {:+.1})",
                r.difference * 100.0,
                r.low * 100.0,
                r.high * 100.0
            ),
            Unit::Milliseconds => {
                format!("{:+.3} ({:+.3} to {:+.3})", r.difference, r.low, r.high)
            }
        };
        let digits = match r.unit {
            Unit::Share => 0,
            Unit::Milliseconds => 3,
        };
        let _ = writeln!(
            out,
            "| {} | {} | {:.digits$} | {:.digits$} | {shown} |",
            r.setup, r.metric, r.baseline, r.candidate,
        );
    }
    out
}

fn mean(values: impl Iterator<Item = f64>) -> f64 {
    let (sum, n) = values.fold((0.0, 0_usize), |(sum, n), v| (sum + v, n + 1));
    sum / n.max(1) as f64
}

fn interval(values: &[f64]) -> (f64, f64) {
    let mean = mean(values.iter().copied());
    let Some(t) = T_99
        .get(values.len().saturating_sub(2))
        .or(T_99.last())
        .filter(|_| values.len() > 1)
    else {
        return (f64::NAN, f64::NAN);
    };
    let squares: f64 = values.iter().map(|v| (v - mean).powi(2)).sum();
    let n = values.len() as f64;
    let half = t * (squares / (n - 1.0) / n).sqrt();
    (mean - half, mean + half)
}

// SplitMix64, seeded by the round, so a comparison can be run again in the same order.
struct Random(u64);

impl Random {
    fn new(seed: u64) -> Random {
        Random(seed)
    }

    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n.max(1) as u64) as usize
    }
}

fn shuffle<T>(items: &mut [T], random: &mut Random) {
    for i in (1..items.len()).rev() {
        items.swap(i, random.below(i + 1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNSEEN: &str = "CPU, never recorded: rerank (µs)";

    // One round in which every setup measured the same.
    fn round(baseline: f64, candidate: f64, metric: &str) -> BTreeMap<(usize, usize), Measured> {
        let of = |v| Measured::from([((Unit::Share, metric.to_owned()), v)]);
        (0..SETUPS.len())
            .flat_map(|setup| [((setup, 0), of(baseline)), ((setup, 1), of(candidate))])
            .collect()
    }

    #[test]
    fn rounds_are_compared_in_pairs() {
        let all = rows(&[
            round(100.0, 70.0, FULL_CPU),
            round(200.0, 140.0, FULL_CPU),
            round(400.0, 280.0, FULL_CPU),
        ]);
        assert_eq!(all.len(), SETUPS.len());
        for row in &all {
            assert_eq!(row.rounds, 3);
            for v in [row.difference, row.low, row.high] {
                assert!((v + 0.3).abs() < 1e-9, "{v}");
            }
        }
        assert!(problems(&all).is_empty());
    }

    #[test]
    fn the_interval_is_students() {
        // Mean 3, standard deviation 1.5811, 4 degrees of freedom: 3 ± 4.604 × 0.7071.
        let (low, high) = interval(&[1.0, 2.0, 3.0, 4.0, 5.0]);
        assert!((low + 0.2555).abs() < 1e-3, "{low}");
        assert!((high - 6.2555).abs() < 1e-3, "{high}");
        assert!(interval(&[1.0]).0.is_nan());
    }

    #[test]
    fn a_candidate_that_is_no_faster_fails() {
        let not_lower = SETUPS.map(|(setup, _)| format!("{setup}: {FULL_CPU} is not lower"));
        let same = [round(100.0, 101.0, FULL_CPU), round(100.0, 99.0, FULL_CPU)];
        assert_eq!(problems(&rows(&same)), not_lower);
        assert_eq!(problems(&[]), not_lower, "nothing measured");
        let zero = [round(0.0, 0.0, FULL_CPU), round(0.0, 0.0, FULL_CPU)];
        assert_eq!(problems(&rows(&zero)), not_lower, "no number at all");
    }

    #[test]
    fn a_kind_of_request_that_got_slower_everywhere_fails() {
        let faster = rows(&[round(100.0, 70.0, FULL_CPU), round(100.0, 70.1, FULL_CPU)]);
        let with = |more: Vec<Row>| problems(&[faster.clone(), more].concat());
        let worse = rows(&[round(100.0, 110.0, UNSEEN), round(100.0, 110.1, UNSEEN)]);
        assert_eq!(
            with(worse.clone()),
            [format!("{UNSEEN} is higher in every setup")]
        );
        assert!(with(worse.into_iter().skip(1).collect()).is_empty());
        let mixed = rows(&[round(100.0, 110.0, UNSEEN), round(100.0, 90.0, UNSEEN)]);
        assert!(with(mixed).is_empty());
    }

    #[test]
    fn the_order_changes_from_round_to_round_and_repeats_from_run_to_run() {
        let order = |round| {
            let mut all: Vec<usize> = (0..6).collect();
            shuffle(&mut all, &mut Random::new(round));
            all
        };
        assert_eq!(order(1), order(1));
        assert!((2..10).any(|r| order(r) != order(1)));
        let mut sorted = order(3);
        sorted.sort_unstable();
        assert_eq!(sorted, [0, 1, 2, 3, 4, 5]);
    }
}
