---
title: Performance
description: See how much time, CPU and memory Kaeso adds next to LiteLLM, Bifrost and Portkey on BerriAI's benchmark.
order: 17
---

Kaeso 0.10.2 ran on [ai-gateway-bench](https://github.com/BerriAI/ai-gateway-bench), the benchmark from BerriAI, the company behind LiteLLM. LiteLLM, Bifrost and Portkey ran beside it on the same machine, and so did Kaeso 0.8.0, 0.8.1, 0.9.0, 0.10.0 and 0.10.1. Use the numbers to size a server and to compare Kaeso with the gateway you run now. [kaeso.app/benchmarks](https://kaeso.app/benchmarks) draws them as charts and keeps every run, each with its scripts and raw results.

Every number is the median of three rounds. The benchmark's mock provider stands in for the model provider, so the numbers show the gateway's own cost, not a model's.

## Capacity

These numbers come from 64 clients against a mock that answers at once, with each gateway on the same two dedicated cores. The same driver reached about 24,100 requests a second straight to the mock, so each gateway ran at its own limit:

| Gateway | Requests/s | Latency p50 / p99 | CPU per request | Peak memory |
| --- | --- | --- | --- | --- |
| Kaeso 0.10.2 | 5,069 | 12.4 / 19.8 ms | 393 µs | 118 + 577 MB |
| Kaeso 0.10.2, request logs on | 4,148 | 15.0 / 28.0 ms | 475 µs | 239 + 1,513 MB |
| LiteLLM Rust, main at `f1b9727` | 698 | 90.4 / 160.8 ms | 2,851 µs | 122 MB |
| Bifrost 2.9.1 | 2,098 | 28.0 / 66.6 ms | 948 µs | 444 MB |
| Portkey 1.15.2 | 643 | 96.4 / 151.7 ms | 1,758 µs | 302 MB |
| LiteLLM Python 1.114.0 | 42 | 1,708.3 / 2,140.6 ms | 24,033 µs | 947 MB |

CPU per request is the gateway's own. Kaeso's memory is the gateway's plus its databases': PostgreSQL and Valkey, and ClickHouse when request logs are on. The other gateways ran without a database. Peak memory is the highest of the three rounds. [kaeso.app/benchmarks](https://kaeso.app/benchmarks) shows each round's range.

## Added latency

Added latency is a request's time through the gateway minus the same request's time straight to the mock. The mock answers in about 22 ms, as a fast provider would. Each cell is p50 / p99:

| Gateway | 1 client | 4 clients | 16 clients |
| --- | --- | --- | --- |
| Kaeso 0.10.2 | +0.89 / +1.49 ms | +0.89 / +1.69 ms | +0.68 / +1.37 ms |
| Kaeso 0.10.2, request logs on | +0.91 / +2.63 ms | +0.64 / +2.65 ms | +0.54 / +2.02 ms |
| LiteLLM Rust, main at `f1b9727` | +2.50 / +3.37 ms | +4.58 / +8.58 ms | +6.3 / +17.9 ms |
| Bifrost 2.9.1 | +1.37 / +1.67 ms | +1.46 / +3.10 ms | +0.85 / +4.63 ms |
| Portkey 1.15.2 | +2.46 / +5.48 ms | +1.64 / +9.57 ms | +5.1 / +25.3 ms |
| LiteLLM Python 1.114.0 | +23.4 / +29.2 ms | +71.0 / +90.2 ms | +349 / +435 ms |

There is no row for 64 clients. At that load the mock and the drivers share two cores and top out near 2,900 requests a second. Subtracting the direct run would then understate every gateway's time; the capacity table measures that load instead.

## Streams and agent sessions

The streaming run sends 200 streamed requests at 16 clients. The session runs replay a recorded Claude Code session and a recorded Codex session, 30 turns each. A session's added time is its whole time through the gateway minus straight to the mock:

| Gateway | Added time to first token | Chunk gap p99 | Claude Code session | Codex session |
| --- | --- | --- | --- | --- |
| Kaeso 0.10.2 | +1.14 ms | 8.4 ms | +53.5 ms | +50.8 ms |
| Kaeso 0.10.2, request logs on | +1.33 ms | 9.0 ms | +62.7 ms | +62.6 ms |
| LiteLLM Rust, main at `f1b9727` | +2.33 ms | 39.8 ms | +112.7 ms | +105.6 ms |
| Bifrost 2.9.1 | +2.00 ms | 8.6 ms | +160.2 ms | +115.5 ms |
| Portkey 1.15.2 | +28.14 ms | 9.3 ms | +130.4 ms | +141.0 ms |
| LiteLLM Python 1.114.0 | +412.67 ms | 67.8 ms | +742.3 ms | +719.1 ms |

Straight to the mock, the chunk gap is 8.1 ms at p99. Every streamed session gave valid tool calls through every gateway.

## Where other gateways are ahead

- **Memory:** LiteLLM Rust never went above 122 MB and needs no database. Kaeso reached 144 MB over the whole benchmark, and its PostgreSQL and Valkey took another 577 MB.
- **Request logs:** with every request logged to ClickHouse, Kaeso served 18% fewer requests a second, and its databases took 1,513 MB.

## Every release since 0.8.0 on one machine

Kaeso 0.8.0, 0.8.1, 0.9.0, 0.10.0, 0.10.1 and 0.10.2 each ran as a gateway of its own in this run, in the same shuffled rounds as the other gateways, so the versions compare number for number, without the machine or the hour in between. A step counts only where two versions' rounds don't overlap:

| Version | Requests/s | Request logs on | Added p50, 1 / 4 / 16 clients | Added p99, 16 clients | CPU per request | Peak memory |
| --- | --- | --- | --- | --- | --- | --- |
| Kaeso 0.10.2 | 5,069 | 4,148 | +0.89 / +0.89 / +0.68 ms | +1.37 ms | 393 µs | 118 + 577 MB |
| Kaeso 0.10.1 | 5,189 | 4,180 | +0.89 / +0.94 / +0.51 ms | +1.42 ms | 384 µs | 116 + 573 MB |
| Kaeso 0.10.0 | 5,115 | 4,171 | +0.92 / +0.82 / +0.67 ms | +1.71 ms | 389 µs | 126 + 584 MB |
| Kaeso 0.9.0 | 5,069 | 4,057 | +0.96 / +0.87 / +0.72 ms | +2.11 ms | 391 µs | 151 + 588 MB |
| Kaeso 0.8.1 | 5,201 | 4,133 | +0.95 / +0.88 / +0.72 ms | +1.85 ms | 383 µs | 120 + 555 MB |
| Kaeso 0.8.0 | 5,215 | 4,186 | +0.91 / +0.87 / +0.79 ms | +1.54 ms | 383 µs | 125 + 545 MB |

- **0.10.0 to 0.10.1:** a lower median at one client, +0.89 against +0.92 ms.
- **Every other step:** the rounds of each pair of versions overlap in every column of this table, capacity with and without request logs included.

The rounds don't show a change's cause. The earlier runs, [0.8.0](https://kaeso.app/benchmarks/0.8.0), [0.7.9](https://kaeso.app/benchmarks/0.7.9), [0.7.5](https://kaeso.app/benchmarks/0.7.5), [0.7.4](https://kaeso.app/benchmarks/0.7.4), [0.7.3](https://kaeso.app/benchmarks/0.7.3), [0.7.2](https://kaeso.app/benchmarks/0.7.2) and [0.7.0](https://kaeso.app/benchmarks/0.7.0), ran on other machines of the same type and stay published with their scripts and raw results. Kaeso's own benchmark measures every release against the one before; its reports are in [logicplanes/kaeso-benchmarks](https://github.com/logicplanes/kaeso-benchmarks).

## What each gateway did

Every gateway ran as its project ships it, against the mock in the Anthropic Messages format:

| Gateway | Checked on each request | Kept |
| --- | --- | --- |
| Kaeso 0.10.2 | A project's [API key](../console/api-keys.md) and the models the project allows | Usage in PostgreSQL; no request logs |
| Kaeso 0.10.2, request logs on | The same | Usage in PostgreSQL, and every request in ClickHouse |
| LiteLLM Rust, `main` at `f1b9727`, unreleased | One master key from its config | Nothing; no database |
| LiteLLM Python 1.114.0 | One master key from its config | Nothing; no database |
| Bifrost 2.9.1 | No key | Nothing; its logging and stores off |
| Portkey 1.15.2 | No key | Nothing; its logging off |

## How it ran

- **Machine:** a DigitalOcean CPU-Optimized c-4 with 4 dedicated vCPUs (Intel Xeon Platinum 8168, 2.7 GHz), 8 GB of memory, Ubuntu 24.04 and Docker, in London, on 17 December 2026. Before the run, its scheduled jobs, package updates, snapd and the provider's agents were turned off, and so were transparent huge pages and swapping. Its Xeon is older than the 0.8.0 run's (Platinum 8358): the same Kaeso 0.8.0 served 5,215 requests a second here against 7,037 there, about a quarter fewer. The driver reached about 24,100 straight to the mock against about 28,000, so every gateway's numbers are lower than in that run.
- **Cores:** each gateway ran in Docker on the host network, pinned to two cores. The mock, the load drivers and Kaeso's databases ran on the other two.
- **Benchmark:** `BerriAI/ai-gateway-bench` at `44365ca`, with its mock provider and drivers unchanged: `load-probe` for requests, `run_http_bench.py` for streams and `session_runner.py` for sessions.
- **Mock provider:** its first token after 20 ms, then 40 tokens 5 ms apart. In the capacity run, it answers at once.
- **Load:** 1, 4, 16 and 64 clients sending 1,000, 2,000, 4,000 and 16,000 requests a round.
- **Rounds:** three, with the gateways in a new random order each round. Each gateway was measured right after a direct run of the same shape.
- **CPU and memory:** every process of the gateway's container, read four times a second, and the same for its databases.

The images ran by these digests:

```text
ghcr.io/logicplanes/kaeso-gateway:0.10.2@sha256:accdc5f846221c19ba68ad192e2ed5d73f1d5560b432e861cab9bbddc1933624
ghcr.io/logicplanes/kaeso-gateway:0.10.1@sha256:050ce2fed8f998bb33da6c65417af70a8217f8d064ee4569c3db9ee63873af5b
ghcr.io/logicplanes/kaeso-gateway:0.10.0@sha256:ba1fbde483ba1c14cd98ceb225e3476fae2f42b3707e7eb64815544ede1f43b0
ghcr.io/logicplanes/kaeso-gateway:0.9.0@sha256:5598251721f22ace77fda51b15da87f47725a8e141abc9369772e5df9fa285d7
ghcr.io/logicplanes/kaeso-gateway:0.8.1@sha256:d7f4d17b8d84c73c1f899f8a9a42468f5cd633cc1c9108259a59eec7ea85584a
ghcr.io/logicplanes/kaeso-gateway:0.8.0@sha256:978b1dd6444585c09cee954cf700dd596bc0d11bf60a1d2a3407b993b5046709
ghcr.io/berriai/litellm:v1.114.0@sha256:083269b7619034e75be8fbbd04aa05abadcdd509cc48b786338bd81bf5754ab4
maximhq/bifrost:v2.9.1@sha256:f258ac001ad64e708be5b477f1648683cc1edc6dbe693aa48195a0526caa7fac
portkeyai/gateway:1.15.2@sha256:97f094d9c8a764cbfaa2a7138c0017b247ca923bb06db1b4c13b7f8a33b5200d
```

LiteLLM Rust has no released image yet. It was built from `BerriAI/litellm` at `f1b9727`, the newest commit of `main` when the run was pinned, with `rust:1.98.0`. It served 698 requests a second here against 1,264 in the 0.8.0 run. In a side check on the same machine, `197ede8`, the commit the 0.8.0 run used, served 705 to `f1b9727`'s 681, so almost all of that drop comes from this machine; that check is in the raw results.

> [!IMPORTANT]
> Kaeso's author ran this benchmark on one machine. BerriAI calls its own published results single-host and vendor-run, and the same holds here. Run it yourself before you rely on it.

## Run it yourself

Use a fresh Ubuntu 24.04 machine with four cores, as root. The setup installs Docker, builds the benchmark and LiteLLM Rust at the same commits, and pulls every image by its digest:

```bash
curl -fsSLO https://kaeso.app/benchmarks/runs/0.10.2/harness.tar.gz
tar -xzf harness.tar.gz
bash kaeso-gateway-bench/setup.sh
cd /root
ai-gateway-bench/.venv/bin/python run.py
ai-gateway-bench/.venv/bin/python run_capacity.py
```

Three rounds of every gateway take about two hours and a quarter, and the capacity run another 25 minutes. The results land in `/root/out` and `/root/cap`. Each Kaeso version is a gateway of its own, `kaeso-0.10.2` and `kaeso-logs-0.10.2` and so on; name gateways after `run.py` to run only those. Absolute numbers change from machine to machine, so compare gateways measured in the same run.

## Next steps

- [Requirements](requirements.md): Size the server for the traffic you expect.
- [Several gateways](scaling.md): Run more gateways when one isn't enough.
- [Gateway benchmark](../development/benchmark.md): Measure Kaeso alone with streams, disconnects and slow apps.
