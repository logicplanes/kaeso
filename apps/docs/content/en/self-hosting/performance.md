---
title: Performance
description: See how much time, CPU and memory Kaeso adds next to LiteLLM, Bifrost and Portkey on BerriAI's benchmark.
order: 17
---

Kaeso 0.10.4 ran on [ai-gateway-bench](https://github.com/BerriAI/ai-gateway-bench), the benchmark from BerriAI, the company behind LiteLLM. LiteLLM, Bifrost and Portkey ran beside it on the same machine, and so did Kaeso 0.10.3 and 0.8.0. Use the numbers to size a server and to compare Kaeso with the gateway you run now. [kaeso.app/benchmarks](https://kaeso.app/benchmarks) draws them as charts and keeps every run, each with its scripts and raw results.

Every number is the median of three rounds. The benchmark's mock provider stands in for the model provider, so the numbers show the gateway's own cost, not a model's.

## Capacity

These numbers come from 64 clients against a mock that answers at once, with each gateway on the same two dedicated cores. The same driver reached about 26,900 requests a second straight to the mock, so each gateway ran at its own limit:

| Gateway | Requests/s | Latency p50 / p99 | CPU per request | Peak memory |
| --- | --- | --- | --- | --- |
| Kaeso 0.10.4 | 5,660 | 11.1 / 17.8 ms | 351 µs | 153 + 603 MB |
| Kaeso 0.10.4, request logs on | 4,684 | 13.3 / 24.1 ms | 424 µs | 267 + 1,566 MB |
| LiteLLM Rust, main at `c88f817` | 1,061 | 59.7 / 101.0 ms | 1,873 µs | 127 MB |
| Bifrost 2.9.2 | 2,512 | 22.2 / 57.1 ms | 793 µs | 450 MB |
| Portkey 1.15.2 | 705 | 88.3 / 129.2 ms | 1,608 µs | 300 MB |
| LiteLLM Python 1.114.2 | 53 | 1,335.2 / 1,769.0 ms | 19,073 µs | 950 MB |

CPU per request is the gateway's own. Kaeso's memory is the gateway's plus its databases': PostgreSQL and Valkey, and ClickHouse when request logs are on. The other gateways ran without a database. Peak memory is the highest of the three rounds. [kaeso.app/benchmarks](https://kaeso.app/benchmarks) shows each round's range.

## Added latency

Added latency is a request's time through the gateway minus the same request's time straight to the mock. The mock answers in about 22 ms, as a fast provider would. Each cell is p50 / p99:

| Gateway | 1 client | 4 clients | 16 clients |
| --- | --- | --- | --- |
| Kaeso 0.10.4 | +0.85 / +1.18 ms | +0.60 / +1.25 ms | +0.57 / +1.37 ms |
| Kaeso 0.10.4, request logs on | +0.83 / +1.93 ms | +0.65 / +2.04 ms | +0.67 / +2.02 ms |
| LiteLLM Rust, main at `c88f817` | +2.09 / +2.44 ms | +3.36 / +6.14 ms | +2.97 / +8.38 ms |
| Bifrost 2.9.2 | +1.20 / +1.46 ms | +0.88 / +2.29 ms | +0.52 / +2.64 ms |
| Portkey 1.15.2 | +2.05 / +5.18 ms | +1.27 / +7.62 ms | +4.0 / +20.9 ms |
| LiteLLM Python 1.114.2 | +20.6 / +22.7 ms | +52.6 / +64.0 ms | +273 / +311 ms |

There is no row for 64 clients. At that load the mock and the drivers share two cores and top out near 2,900 requests a second. Subtracting the direct run would then understate every gateway's time; the capacity table measures that load instead.

## Streams and agent sessions

The streaming run sends 200 streamed requests at 16 clients. The session runs replay a recorded Claude Code session and a recorded Codex session, 30 turns each. A session's added time is its whole time through the gateway minus straight to the mock:

| Gateway | Added time to first token | Chunk gap p99 | Claude Code session | Codex session |
| --- | --- | --- | --- | --- |
| Kaeso 0.10.4 | +1.02 ms | 7.9 ms | +46.3 ms | +53.6 ms |
| Kaeso 0.10.4, request logs on | +1.24 ms | 8.4 ms | +52.4 ms | +64.1 ms |
| LiteLLM Rust, main at `c88f817` | +1.68 ms | 40.2 ms | +90.1 ms | +95.7 ms |
| Bifrost 2.9.2 | +1.64 ms | 8.0 ms | +149.2 ms | +93.6 ms |
| Portkey 1.15.2 | +27.68 ms | 8.7 ms | +118.9 ms | +115.5 ms |
| LiteLLM Python 1.114.2 | +297.46 ms | 54.1 ms | +660.5 ms | +698.5 ms |

Straight to the mock, the chunk gap is 7.8 ms at p99. Every streamed session gave valid tool calls through every gateway.

## Where other gateways are ahead

- **Memory:** LiteLLM Rust never went above 127 MB over the whole benchmark and needs no database. Kaeso reached 156 MB over the whole benchmark, and its PostgreSQL and Valkey took another 603 MB.
- **Request logs:** with every request logged to ClickHouse, Kaeso served 17% fewer requests a second, and its databases took 1,566 MB.

## 0.10.4 beside 0.10.3 and 0.8.0 on one machine

Kaeso 0.8.0, 0.10.3 and 0.10.4 each ran as a gateway of its own in this run, in the same shuffled rounds as the other gateways, so the versions compare number for number, without the machine or the hour in between. A step counts only where two versions' rounds don't overlap:

| Version | Requests/s | Request logs on | Added p50, 1 / 4 / 16 clients | Added p99, 16 clients | CPU per request | Peak memory |
| --- | --- | --- | --- | --- | --- | --- |
| Kaeso 0.10.4 | 5,660 | 4,684 | +0.85 / +0.60 / +0.57 ms | +1.37 ms | 351 µs | 153 + 603 MB |
| Kaeso 0.10.3 | 5,587 | 4,845 | +0.94 / +0.65 / +0.58 ms | +1.23 ms | 357 µs | 115 + 531 MB |
| Kaeso 0.8.0 | 5,387 | 4,740 | +0.78 / +0.59 / +0.57 ms | +1.31 ms | 371 µs | 140 + 599 MB |

- **0.10.3 to 0.10.4:** with request logs on, 3% fewer requests a second, 4,684 against 4,845 at the median; 0.8.0's rounds overlap both. With request logs off, 0.10.4's peak memory at full load was higher in every round: 121 against 113 MB at the median. So was its databases' peak memory, 593 against 525 MB. 0.10.4's rounds of both overlap 0.8.0's, and 0.10.3 reached 164 and 622 MB in its own run.
- **0.8.0 to 0.10.3:** with request logs off, 0.10.3's databases' peak memory was lower, 525 against 559 MB at the median. With request logs on, the gateway's own was higher, 274 against 229 MB at the median.
- **Everywhere else** in this table the rounds overlap, requests a second without request logs included. So without request logs, the rounds show no change in requests a second for 0.10.4 against either.

The rounds don't show a change's cause. The earlier runs, [0.10.3](https://kaeso.app/benchmarks/0.10.3), [0.10.2](https://kaeso.app/benchmarks/0.10.2), [0.8.0](https://kaeso.app/benchmarks/0.8.0), [0.7.9](https://kaeso.app/benchmarks/0.7.9), [0.7.5](https://kaeso.app/benchmarks/0.7.5), [0.7.4](https://kaeso.app/benchmarks/0.7.4), [0.7.3](https://kaeso.app/benchmarks/0.7.3), [0.7.2](https://kaeso.app/benchmarks/0.7.2) and [0.7.0](https://kaeso.app/benchmarks/0.7.0), ran on other machines of the same type and stay published with their scripts and raw results. Kaeso's own benchmark measures every release against the one before; its reports are in [logicplanes/kaeso-benchmarks](https://github.com/logicplanes/kaeso-benchmarks).

## What each gateway did

Every gateway ran as its project ships it, against the mock in the Anthropic Messages format:

| Gateway | Checked on each request | Kept |
| --- | --- | --- |
| Kaeso 0.10.4 | A project's [API key](../console/api-keys.md) and the models the project allows | Usage in PostgreSQL; no request logs |
| Kaeso 0.10.4, request logs on | The same | Usage in PostgreSQL, and every request in ClickHouse |
| LiteLLM Rust, `main` at `c88f817`, unreleased | One master key from its config | Nothing; no database |
| LiteLLM Python 1.114.2 | One master key from its config | Nothing; no database |
| Bifrost 2.9.2 | No key | Nothing; its logging and stores off |
| Portkey 1.15.2 | No key | Nothing; its logging off |

## How it ran

- **Machine:** a DigitalOcean CPU-Optimized c-4 with 4 dedicated vCPUs (Intel Xeon Platinum 8280, 2.7 GHz), 8 GB of memory, Ubuntu 24.04 and Docker, in London, on 21 December 2026. Before the run, its scheduled jobs, package updates, snapd and the provider's agents were turned off, and so were transparent huge pages and swapping. Its Xeon differs from the 0.10.3 run's (Platinum 8168) and is older than the 0.8.0 run's (Platinum 8358). The same Kaeso 0.8.0 served 5,387 requests a second here against 7,037 there, 23% fewer. The driver reached about 26,900 straight to the mock against about 28,000, and every gateway served fewer requests a second than in that run.
- **Cores:** each gateway ran in Docker on the host network, pinned to two cores. The mock, the load drivers and Kaeso's databases ran on the other two.
- **Benchmark:** `BerriAI/ai-gateway-bench` at `44365ca`, with its mock provider and drivers unchanged: `load-probe` for requests, `run_http_bench.py` for streams and `session_runner.py` for sessions.
- **Mock provider:** its first token after 20 ms, then 40 tokens 5 ms apart. In the capacity run, it answers at once.
- **Load:** 1, 4, 16 and 64 clients sending 1,000, 2,000, 4,000 and 16,000 requests a round.
- **Rounds:** three, with the gateways in a new random order each round. Each gateway was measured right after a direct run of the same shape.
- **CPU and memory:** every process of the gateway's container, read four times a second, and the same for its databases.

The images ran by these digests:

```text
ghcr.io/logicplanes/kaeso-gateway:0.10.4@sha256:f64b005259ea96044871339cf51fb6153acc83d0cf332490cac361e76539b017
ghcr.io/logicplanes/kaeso-gateway:0.10.3@sha256:9b2d7a43c0ec89f8ee2c7861669be4f17a41527f617e89e836dabf5082f1c83c
ghcr.io/logicplanes/kaeso-gateway:0.8.0@sha256:978b1dd6444585c09cee954cf700dd596bc0d11bf60a1d2a3407b993b5046709
ghcr.io/berriai/litellm:v1.114.2@sha256:bbd6a42197374609fba9da8ca2e4a48d96cae2c60662d94ecd4627fe3481bec3
maximhq/bifrost:v2.9.2@sha256:1d0a243bf1d1c3e52c4673e0b8a0fca937774c3172e46023d1b5865cde76352e
portkeyai/gateway:1.15.2@sha256:97f094d9c8a764cbfaa2a7138c0017b247ca923bb06db1b4c13b7f8a33b5200d
```

LiteLLM Rust has no released image yet. It was built from `BerriAI/litellm` at `c88f817`, the newest commit of `main` when the run was pinned, with `rust:1.98.0`. It served 1,061 requests a second here against 695 in the 0.10.3 run. In a side check on the same machine, `a4a4cc5`, the 0.10.3 run's commit, served 1,026 to `c88f817`'s 1,021. So that rise comes from this machine; the check is in the raw results.

> [!IMPORTANT]
> Kaeso's author ran this benchmark on one machine. BerriAI calls its own published results single-host and vendor-run, and the same holds here. Run it yourself before you rely on it.

## Run it yourself

Use a fresh Ubuntu 24.04 machine with four cores, as root. The setup installs Docker, builds the benchmark and LiteLLM Rust at the same commits, and pulls every image by its digest:

```bash
curl -fsSLO https://kaeso.app/benchmarks/runs/0.10.4/harness.tar.gz
tar -xzf harness.tar.gz
bash kaeso-gateway-bench/setup.sh
cd /root
ai-gateway-bench/.venv/bin/python run.py
ai-gateway-bench/.venv/bin/python run_capacity.py
```

Three rounds of every gateway take about an hour and a half, and the capacity run another 15 minutes. The results land in `/root/out` and `/root/cap`. Each Kaeso version is a gateway of its own, `kaeso-0.10.4` and `kaeso-logs-0.10.4` and so on; name gateways after `run.py` to run only those. Absolute numbers change from machine to machine, so compare gateways measured in the same run.

## Next steps

- [Requirements](requirements.md): Size the server for the traffic you expect.
- [Several gateways](scaling.md): Run more gateways when one isn't enough.
- [Gateway benchmark](../development/benchmark.md): Measure Kaeso alone with streams, disconnects and slow apps.
