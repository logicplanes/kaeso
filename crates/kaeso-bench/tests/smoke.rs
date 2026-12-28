#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::process::Command;

use serde_json::Value;

#[test]
fn every_scenario_runs_at_small_sizes_without_leaks_or_unbounded_memory() {
    let out = std::env::temp_dir().join(format!("kaeso-bench-smoke-{}", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_kaeso-bench"))
        .args(["--smoke", "--out"])
        .arg(&out)
        .status()
        .expect("the benchmark runs");
    let report: Value =
        serde_json::from_slice(&std::fs::read(out.join("report.json")).expect("a JSON report"))
            .unwrap();
    let table = std::fs::read_to_string(out.join("report.md")).unwrap();
    let log = std::fs::read_to_string(out.join("gateway.log")).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&out);

    let checks = report["results"]["checks"].as_array().unwrap();
    let failed: Vec<&Value> = checks.iter().filter(|c| c["passed"] != true).collect();
    let warnings: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("\"level\":\"WARN\"") || l.contains("\"level\":\"ERROR\""))
        .collect();
    assert!(
        failed.is_empty(),
        "{failed:#?}\nthe gateway's warnings and errors:\n{}",
        warnings.join("\n")
    );
    assert!(status.success());
    for scenario in [
        "baseline",
        "streams-20",
        "cancellation",
        "slow-clients",
        "mixed",
        "portal",
        "agent",
        "masking",
    ] {
        assert!(
            checks.iter().any(|c| c["scenario"] == scenario),
            "{scenario} ran no check"
        );
    }
    for name in [
        "no upstream stream was left open",
        "every new stream beside them completed",
        "every disconnect reached the mock provider",
        "memory stayed bounded",
        "Kaeso logged every stalled stream as client_stalled",
    ] {
        assert!(
            checks.iter().any(|c| c["name"] == name),
            "nothing checked that {name}"
        );
    }
    let results = &report["results"];
    let streams = &results["streams"][0];
    assert!(streams["gateway_cpu_us_per_stream"].as_f64().unwrap() > 0.0);
    assert_eq!(
        streams["machine_busy"]
            .as_f64()
            .is_some_and(|busy| busy > 0.0 && busy <= 1.0),
        cfg!(target_os = "linux"),
        "only Linux tells how busy the machine is: {streams}"
    );
    assert_eq!(results["cancellation"]["upstream_left_open"], 0);
    assert_eq!(
        results["cancellation"]["reached_the_mock"],
        results["cancellation"]["cancelled"]
    );
    assert_eq!(
        results["slow_clients"]["counted_as_client_stalled"],
        results["slow_clients"]["stalled"]
    );

    assert_eq!(report["kaeso"]["version"], env!("CARGO_PKG_VERSION"));
    for field in ["cpu", "cores", "memory_bytes"] {
        assert!(!report["machine"][field].is_null(), "{field}");
    }
    assert_eq!(report["parameters"]["smoke"], true);
    assert!(table.contains("| Machine |"), "{table}");
    assert!(table.contains("### Slow clients"), "{table}");
    assert!(table.contains("### MCP portal: warm tool calls"), "{table}");
    assert!(results["portal"]["overhead_ms"]["count"].as_u64().unwrap() > 0);
    assert!(table.contains("### Agent session"), "{table}");
    assert!(
        table.contains("### Built-in rules: every detector masking"),
        "{table}"
    );
    assert!(
        checks
            .iter()
            .filter(|c| c["scenario"] == "masking")
            .all(|c| !c["name"].as_str().unwrap_or_default().contains("second")),
        "the masking checks are about what was found, never speed"
    );
    let agent = &results["agent"];
    assert!(agent["request_bytes"].as_u64().unwrap() > 45_000);
    for (sent, requests) in [("back_to_back", 20), ("paced", 10), ("after_a_pause", 2)] {
        assert_eq!(agent[sent]["overhead_ms"]["count"], requests, "{sent}");
        assert_eq!(agent[sent]["failed"], 0, "{sent}");
    }
}
