---
title: Performance
description: See how much time, CPU and memory Kaeso adds next to LiteLLM, Bifrost and Portkey on BerriAI's benchmark.
order: 17
---

Kaeso 0.10.5 ran on [ai-gateway-bench](https://github.com/BerriAI/ai-gateway-bench), the benchmark from BerriAI, the company behind LiteLLM. LiteLLM, Bifrost and Portkey ran beside it on the same machine, and so did Kaeso 0.10.4, 0.10.3 and 0.8.0. Use the numbers to size a server and to compare Kaeso with the gateway you run now. [kaeso.app/benchmarks](https://kaeso.app/benchmarks) draws them as charts and keeps every run, each with its scripts and raw results.

Every number is the median of three rounds. The benchmark's mock provider stands in for the model provider, so the numbers show the gateway's own cost, not a model's.

## Capacity

These numbers come from 64 clients against a mock that answers at once, with each gateway on the same two dedicated cores. The same driver reached about 24,600 requests a second straight to the mock, so each gateway ran at its own limit:

| Gateway | Requests/s | Latency p50 / p99 | CPU per request | Peak memory |
| --- | --- | --- | --- | --- |
| Kaeso 0.10.5 | 5,506 | 11.4 / 18.2 ms | 361 µs | 122 + 562 MB |
| Kaeso 0.10.5, request logs on | 4,550 | 13.6 / 24.1 ms | 434 µs | 274 + 1,394 MB |
| LiteLLM Rust, main at `caf565a` | 700 | 89.9 / 158.3 ms | 2,843 µs | 128 MB |
| Bifrost 2.9.2 | 2,223 | 25.4 / 62.3 ms | 895 µs | 435 MB |
| Portkey 1.15.2 | 681 | 89.4 / 140.5 ms | 1,674 µs | 299 MB |
| LiteLLM Python 1.114.2 | 52 | 1,345.6 / 1,735.6 ms | 19,437 µs | 952 MB |

CPU per request is the gateway's own. Kaeso's memory is the gateway's plus its databases': PostgreSQL and Valkey, and ClickHouse when request logs are on. The other gateways ran without a database. Peak memory is the highest of the three rounds. [kaeso.app/benchmarks](https://kaeso.app/benchmarks) shows each round's range.

## Added latency

Added latency is a request's time through the gateway minus the same request's time straight to the mock. The mock answers in about 22 ms, as a fast provider would. Each cell is p50 / p99:

| Gateway | 1 client | 4 clients | 16 clients |
| --- | --- | --- | --- |
| Kaeso 0.10.5 | +0.61 / +1.34 ms | +0.52 / +1.20 ms | +0.53 / +1.44 ms |
| Kaeso 0.10.5, request logs on | +0.68 / +1.74 ms | +0.53 / +1.46 ms | +0.59 / +2.25 ms |
| LiteLLM Rust, main at `caf565a` | +2.13 / +2.78 ms | +4.12 / +7.89 ms | +6.3 / +16.6 ms |
| Bifrost 2.9.2 | +1.04 / +1.42 ms | +0.90 / +2.34 ms | +0.71 / +3.79 ms |
| Portkey 1.15.2 | +1.85 / +5.15 ms | +1.32 / +8.06 ms | +4.2 / +25.5 ms |
| LiteLLM Python 1.114.2 | +19.3 / +23.8 ms | +53.0 / +64.6 ms | +280 / +324 ms |

There is no row for 64 clients. At that load the mock and the drivers share two cores and top out near 2,900 requests a second. Subtracting the direct run would then understate every gateway's time; the capacity table measures that load instead.

## Streams and agent sessions

The streaming run sends 200 streamed requests at 16 clients. The session runs replay a recorded Claude Code session and a recorded Codex session, 30 turns each. A session's added time is its whole time through the gateway minus straight to the mock:

| Gateway | Added time to first token | Chunk gap p99 | Claude Code session | Codex session |
| --- | --- | --- | --- | --- |
| Kaeso 0.10.5 | +1.05 ms | 8.3 ms | +48.8 ms | +58.5 ms |
| Kaeso 0.10.5, request logs on | +1.46 ms | 8.8 ms | +53.1 ms | +61.3 ms |
| LiteLLM Rust, main at `caf565a` | +1.65 ms | 39.9 ms | +93.0 ms | +110.5 ms |
| Bifrost 2.9.2 | +1.88 ms | 8.5 ms | +141.8 ms | +115.6 ms |
| Portkey 1.15.2 | +27.73 ms | 9.7 ms | +110.6 ms | +114.6 ms |
| LiteLLM Python 1.114.2 | +358.82 ms | 61.0 ms | +668.8 ms | +648.0 ms |

Straight to the mock, the chunk gap is 8.1 ms at p99. Every streamed session gave valid tool calls through every gateway.

## Where other gateways are ahead

- **Memory:** LiteLLM Rust stayed under 130 MB over the whole benchmark and needs no database. Bifrost reached 435 MB and Portkey 299 MB, also without one. Kaeso reached 155 MB without request logs and 274 MB with them. Its PostgreSQL and Valkey took another 562 MB at full load.
- **Request logs:** with every request logged to ClickHouse, Kaeso served 17% fewer requests a second, and its databases took 1,394 MB. Kaeso then needs more memory than any other gateway here.
- **One request at a time:** with one client, Bifrost added less at p99 than Kaeso with request logs on, 1.42 against 1.74 ms.

## 0.10.5 beside 0.10.4, 0.10.3 and 0.8.0 on one machine

Kaeso 0.8.0, 0.10.3, 0.10.4 and 0.10.5 each ran as a gateway of its own in this run, in the same shuffled rounds as the other gateways. So the versions compare number for number, without the machine or the hour in between. A step counts only where two versions' rounds don't overlap:

| Version | Requests/s | Request logs on | Added p50, 1 / 4 / 16 clients | Added p99, 16 clients | CPU per request | Peak memory |
| --- | --- | --- | --- | --- | --- | --- |
| Kaeso 0.10.5 | 5,506 | 4,550 | +0.61 / +0.52 / +0.53 ms | +1.44 ms | 361 µs | 122 + 562 MB |
| Kaeso 0.10.4 | 5,476 | 4,391 | +0.61 / +0.43 / +0.58 ms | +1.37 ms | 365 µs | 127 + 592 MB |
| Kaeso 0.10.3 | 5,420 | 4,591 | +0.61 / +0.46 / +0.63 ms | +1.44 ms | 367 µs | 148 + 616 MB |
| Kaeso 0.8.0 | 5,572 | 4,424 | +0.62 / +0.44 / +0.56 ms | +1.99 ms | 358 µs | 145 + 660 MB |

- **0.10.4 to 0.10.5:** with request logs on, 4% more requests a second, 4,550 against 4,391 at the median. 0.10.5's rounds overlap 0.10.3's and 0.8.0's.
- **0.10.3 to 0.10.4:** with request logs on, 4% fewer requests a second, 4,391 against 4,591 at the median. With request logs off, the added p50 at 16 clients was lower, +0.58 against +0.63 ms.
- **0.8.0 to 0.10.3:** with request logs on, 4% more requests a second, 4,591 against 4,424 at the median. With request logs off, the added p50 at 16 clients was higher, +0.63 against +0.56 ms.
- **Worse than 0.8.0 with request logs on:** at 16 clients, 0.10.5 added 0.59 ms at p50 and 2.25 ms at p99, against 0.43 and 1.59 ms. The gateway's own peak memory at full load was 273 against 220 MB at the median. None of these rounds overlap 0.8.0's. That peak was also above 0.10.3's 246 MB, beyond the rounds.
- **Everywhere else** in this table, each version's rounds overlap the next one's, requests a second without request logs included. So without request logs, the rounds show no change in requests a second between the four versions.

The rounds don't show a change's cause. The earlier runs are [0.10.4](https://kaeso.app/benchmarks/0.10.4), [0.10.3](https://kaeso.app/benchmarks/0.10.3), [0.10.2](https://kaeso.app/benchmarks/0.10.2), [0.8.0](https://kaeso.app/benchmarks/0.8.0), [0.7.9](https://kaeso.app/benchmarks/0.7.9), [0.7.5](https://kaeso.app/benchmarks/0.7.5), [0.7.4](https://kaeso.app/benchmarks/0.7.4), [0.7.3](https://kaeso.app/benchmarks/0.7.3), [0.7.2](https://kaeso.app/benchmarks/0.7.2) and [0.7.0](https://kaeso.app/benchmarks/0.7.0). They ran on other machines of the same type and stay published with their scripts and raw results. Kaeso's own benchmark measures every release against the one before; its reports are in [logicplanes/kaeso-benchmarks](https://github.com/logicplanes/kaeso-benchmarks).

## What each gateway did

Every gateway ran as its project ships it, against the mock in the Anthropic Messages format:

| Gateway | Checked on each request | Kept |
| --- | --- | --- |
| Kaeso 0.10.5 | A project's [API key](../console/api-keys.md) and the models the project allows | Usage in PostgreSQL; no request logs |
| Kaeso 0.10.5, request logs on | The same | Usage in PostgreSQL, and every request in ClickHouse |
| LiteLLM Rust, `main` at `caf565a`, unreleased | One master key from its config | Nothing; no database |
| LiteLLM Python 1.114.2 | One master key from its config | Nothing; no database |
| Bifrost 2.9.2 | No key | Nothing; its logging and stores off |
| Portkey 1.15.2 | No key | Nothing; its logging off |

## How it ran

- **Machine:** a DigitalOcean CPU-Optimized c-4 with 4 dedicated vCPUs (Intel Xeon Platinum 8168, 2.7 GHz), 8 GB of memory, Ubuntu 24.04 and Docker, in London, on 22 December 2026. Before the run, its scheduled jobs, package updates, snapd and the provider's agents were turned off, and so were transparent huge pages and swapping. Its Xeon is the 0.10.3 run's model, not the 0.10.4 run's (Platinum 8280), and older than the 0.8.0 run's (Platinum 8358). The same Kaeso 0.8.0 served 5,572 requests a second here against 7,037 in the 0.8.0 run, 21% fewer. The driver reached about 24,600 straight to the mock against about 28,000, and every gateway served fewer requests a second than in that run.
- **Cores:** each gateway ran in Docker on the host network, pinned to two cores. The mock, the load drivers and Kaeso's databases ran on the other two.
- **Benchmark:** `BerriAI/ai-gateway-bench` at `44365ca`, with its mock provider and drivers unchanged: `load-probe` for requests, `run_http_bench.py` for streams and `session_runner.py` for sessions.
- **Mock provider:** its first token after 20 ms, then 40 tokens 5 ms apart. In the capacity run, it answers at once.
- **Load:** 1, 4, 16 and 64 clients sending 1,000, 2,000, 4,000 and 16,000 requests a round.
- **Rounds:** three, with the gateways in a new random order each round. Each gateway was measured right after a direct run of the same shape.
- **CPU and memory:** every process of the gateway's container, read four times a second, and the same for its databases.

The images ran by these digests:

```text
ghcr.io/logicplanes/kaeso-gateway:0.10.5@sha256:e6675a2bf4be4a590524be3c9efdaa4b19ec06ac0122dfe023c30e06fed8d3c6
ghcr.io/logicplanes/kaeso-gateway:0.10.4@sha256:f64b005259ea96044871339cf51fb6153acc83d0cf332490cac361e76539b017
ghcr.io/logicplanes/kaeso-gateway:0.10.3@sha256:9b2d7a43c0ec89f8ee2c7861669be4f17a41527f617e89e836dabf5082f1c83c
ghcr.io/logicplanes/kaeso-gateway:0.8.0@sha256:978b1dd6444585c09cee954cf700dd596bc0d11bf60a1d2a3407b993b5046709
ghcr.io/berriai/litellm:v1.114.2@sha256:bbd6a42197374609fba9da8ca2e4a48d96cae2c60662d94ecd4627fe3481bec3
maximhq/bifrost:v2.9.2@sha256:1d0a243bf1d1c3e52c4673e0b8a0fca937774c3172e46023d1b5865cde76352e
portkeyai/gateway:1.15.2@sha256:97f094d9c8a764cbfaa2a7138c0017b247ca923bb06db1b4c13b7f8a33b5200d
```

LiteLLM Rust has no released image yet. It was built from `BerriAI/litellm` at `caf565a`, the newest commit of `main` when the run was pinned, with `rust:1.98.0`. It served 700 requests a second here. In the 0.10.4 run, `c88f817` served 1,061 on another processor. In the 0.10.3 run, `a4a4cc5` served 695 on this processor model.

> [!IMPORTANT]
> Kaeso's author ran this benchmark on one machine. BerriAI calls its own published results single-host and vendor-run, and the same holds here. Run it yourself before you rely on it.

## Run it yourself

Use a fresh Ubuntu 24.04 machine with four cores, as root. The setup installs Docker, builds the benchmark and LiteLLM Rust at the same commits, and pulls every image by its digest:

```bash
curl -fsSLO https://kaeso.app/benchmarks/runs/0.10.5/harness.tar.gz
tar -xzf harness.tar.gz
bash kaeso-gateway-bench/setup.sh
cd /root
ai-gateway-bench/.venv/bin/python run.py
ai-gateway-bench/.venv/bin/python run_capacity.py
```

Three rounds of every gateway take about two hours, and the capacity run another 20 minutes. The results land in `/root/out` and `/root/cap`. Each Kaeso version is a gateway of its own, `kaeso-0.10.5` and `kaeso-logs-0.10.5` and so on; name gateways after `run.py` to run only those. Absolute numbers change from machine to machine, so compare gateways measured in the same run.

## Next steps

- [Requirements](requirements.md): Size the server for the traffic you expect.
- [Several gateways](scaling.md): Run more gateways when one isn't enough.
- [Gateway benchmark](../development/benchmark.md): Measure Kaeso alone with streams, disconnects and slow apps.
