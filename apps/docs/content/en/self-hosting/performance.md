---
title: Performance
description: See how much time, CPU and memory Kaeso adds next to LiteLLM, Bifrost and Portkey on BerriAI's benchmark.
order: 16
---

Kaeso 0.7.5 ran on [ai-gateway-bench](https://github.com/BerriAI/ai-gateway-bench), the benchmark from BerriAI, the company behind LiteLLM. LiteLLM, Bifrost and Portkey ran beside it on the same machine, and so did every earlier 0.7 version of Kaeso. Use the numbers to size a server and to compare Kaeso with the gateway you run now. [kaeso.app/benchmarks](https://kaeso.app/benchmarks) draws them as charts and keeps every run, each with its scripts and raw results.

Every number is the median of three rounds. The benchmark's mock provider stands in for the model provider, so the numbers show the gateway's own cost, not a model's.

## Capacity

These numbers come from 64 clients against a mock that answers at once, with each gateway on the same two dedicated cores. The same driver reached about 24,700 requests a second straight to the mock, so each gateway ran at its own limit:

| Gateway | Requests/s | Latency p50 / p99 | CPU per request | Peak memory |
| --- | --- | --- | --- | --- |
| Kaeso 0.7.5 | 4,631 | 13.6 / 22.4 ms | 430 µs | 124 + 568 MB |
| Kaeso 0.7.5, request logs on | 3,866 | 16.2 / 29.1 ms | 514 µs | 192 + 1,535 MB |
| LiteLLM Rust, main at `3ce4332` | 689 | 91.3 / 164.5 ms | 2,885 µs | 118 MB |
| Bifrost 2.8.0 | 2,125 | 27.4 / 65.8 ms | 935 µs | 443 MB |
| Portkey 1.15.2 | 648 | 96.4 / 152.6 ms | 1,753 µs | 288 MB |
| LiteLLM Python 1.112.1 | 45 | 1,415.9 / 1,568.6 ms | 22,411 µs | 1,177 MB |

CPU per request is the gateway's own. Kaeso's memory is the gateway's plus its databases': PostgreSQL and Valkey, and ClickHouse when request logs are on. The other gateways ran without a database. [kaeso.app/benchmarks](https://kaeso.app/benchmarks) shows each round's range.

## Added latency

Added latency is a request's time through the gateway minus the same request's time straight to the mock. The mock answers in about 22 ms, as a fast provider would. Each cell is p50 / p99:

| Gateway | 1 client | 4 clients | 16 clients |
| --- | --- | --- | --- |
| Kaeso 0.7.5 | +0.81 / +2.15 ms | +0.64 / +1.40 ms | +0.53 / +1.64 ms |
| Kaeso 0.7.5, request logs on | +0.76 / +2.69 ms | +0.70 / +2.65 ms | +0.52 / +1.77 ms |
| LiteLLM Rust, main at `3ce4332` | +2.26 / +2.95 ms | +4.08 / +8.13 ms | +6.7 / +19.3 ms |
| Bifrost 2.8.0 | +1.12 / +1.77 ms | +0.88 / +2.35 ms | +0.70 / +3.57 ms |
| Portkey 1.15.2 | +2.22 / +5.62 ms | +1.32 / +8.86 ms | +4.7 / +29.1 ms |
| LiteLLM Python 1.112.1 | +23.1 / +28.5 ms | +70.2 / +91.7 ms | +314 / +355 ms |

There is no row for 64 clients. At that load the mock and the drivers share two cores and top out near 2,900 requests a second. Subtracting the direct run would then understate every gateway's time; the capacity table measures that load instead.

## Streams and agent sessions

The streaming run sends 200 streamed requests at 16 clients. The session runs replay a recorded Claude Code session and a recorded Codex session, 30 turns each. A session's added time is its whole time through the gateway minus straight to the mock:

| Gateway | Added time to first token | Chunk gap p99 | Claude Code session | Codex session |
| --- | --- | --- | --- | --- |
| Kaeso 0.7.5 | +1.10 ms | 8.2 ms | +55.2 ms | +51.5 ms |
| Kaeso 0.7.5, request logs on | +1.29 ms | 9.0 ms | +73.3 ms | +88.2 ms |
| LiteLLM Rust, main at `3ce4332` | +1.87 ms | 39.9 ms | +86.5 ms | +100.6 ms |
| Bifrost 2.8.0 | +2.65 ms | 8.7 ms | +163.4 ms | +103.2 ms |
| Portkey 1.15.2 | +27.79 ms | 9.4 ms | +115.4 ms | +122.2 ms |
| LiteLLM Python 1.112.1 | +516.24 ms | 62.2 ms | +729.6 ms | +755.0 ms |

Straight to the mock, the chunk gap is 8.0 ms at p99. In the earlier runs, Bifrost 2.6.0 sent an event before the provider answered, which the benchmark counted as the first token; with 2.8.0, its time to first token is comparable. Every streamed session gave valid tool calls through every gateway.

## Where other gateways are ahead

- **Memory:** LiteLLM Rust never went above 118 MB and needs no database. Kaeso reached 187 MB, and its PostgreSQL and Valkey took another 568 MB.
- **Request logs:** with every request logged to ClickHouse, Kaeso served 17% fewer requests a second, and its databases took 1,535 MB.

## Every 0.7 version on one machine

Kaeso 0.7.0, 0.7.1, 0.7.2, 0.7.3, 0.7.4 and 0.7.5 each ran as a gateway of its own in this run, in the same shuffled rounds as the other gateways, so the versions compare number for number, without the machine or the hour in between. A step counts only where two versions' rounds don't overlap, and a value measured once, such as CPU or peak memory, only where it moved by more than a tenth:

| Version | Requests/s | Request logs on | Added p50, 1 / 4 / 16 clients | Added p99, 16 clients | CPU per request | Peak memory |
| --- | --- | --- | --- | --- | --- | --- |
| Kaeso 0.7.5 | 4,631 | 3,866 | +0.81 / +0.64 / +0.53 ms | +1.64 ms | 430 µs | 124 + 568 MB |
| Kaeso 0.7.4 | 4,839 | 4,176 | +0.68 / +0.47 / +0.42 ms | +1.16 ms | 413 µs | 158 + 589 MB |
| Kaeso 0.7.3 | 5,471 | 4,511 | +0.72 / +0.47 / +0.49 ms | +1.26 ms | 364 µs | 99 + 560 MB |
| Kaeso 0.7.2 | 4,997 | 4,191 | +0.68 / +0.50 / +0.53 ms | +1.27 ms | 399 µs | 103 + 564 MB |
| Kaeso 0.7.1 | 4,895 | 4,100 | +0.77 / +0.57 / +0.51 ms | +1.26 ms | 408 µs | 110 + 584 MB |
| Kaeso 0.7.0 | 4,950 | 4,050 | +0.68 / +0.48 / +0.48 ms | +1.35 ms | 404 µs | 149 + 287 MB |

- **0.7.4 to 0.7.5:** 4% fewer requests a second, 7% fewer with request logs on, and a higher median at 1 and 4 clients (+0.81 against +0.68 ms and +0.64 against +0.47 ms); peak memory at full load fell from 158 to 124 MB. The cause is known in part: 0.7.5 brings back the wait 0.7.4 dropped ([#1521](https://github.com/logicplanes/kaeso/pull/1521)), but its ninth release candidate added work to every request's path: cost in replies, allowed networks, organization limits and guardrails on every endpoint. A second c-4 with a newer Xeon (Platinum 8358) measured 0.7.4, every 0.7.5 release candidate and 0.7.5 in three shuffled rounds: the candidate with [#1521](https://github.com/logicplanes/kaeso/pull/1521) served about a seventh more than 0.7.4, the ninth gave back about a fifth, and 0.7.5 still served 7% more than 0.7.4 there, with no higher median at one client. Turning cost in replies off didn't change 0.7.5's capacity beyond the rounds; which of the ninth candidate's other changes costs most isn't measured yet. Both checks are in the run's raw results.
- **0.7.3 to 0.7.4:** 12% fewer requests a second, 7% fewer with request logs on, 13% more CPU per request, and peak memory at full load up from 99 to 158 MB. The cause is known: 0.7.4 dropped a wait at the end of each reply that had kept CPU per request lower under load, and [#1521](https://github.com/logicplanes/kaeso/pull/1521) brought it back in 0.7.5.
- **0.7.2 to 0.7.3:** more requests a second, with and without request logs, and peak memory with request logs down from 191 to 171 MB.
- **0.7.1 to 0.7.2:** a shorter gap between chunks at p99 (8.3 against 8.6 ms), and peak memory with request logs down from 485 to 191 MB.
- **0.7.0 to 0.7.1:** the databases' peak memory doubled, from 287 to 584 MB, and stayed there in every later version. The 7% fewer requests a second the 0.7.4 run measured for this step didn't repeat on this machine.

The rounds don't show a change's cause; where it is known, its step says so. The earlier runs, [0.7.4](https://kaeso.app/benchmarks/0.7.4), [0.7.3](https://kaeso.app/benchmarks/0.7.3), [0.7.2](https://kaeso.app/benchmarks/0.7.2) and [0.7.0](https://kaeso.app/benchmarks/0.7.0), ran on other machines of the same type and stay published with their scripts and raw results.

## What each gateway did

Every gateway ran as its project ships it, against the mock in the Anthropic Messages format:

| Gateway | Checked on each request | Kept |
| --- | --- | --- |
| Kaeso 0.7.5 | A project's [API key](../console/api-keys.md) and the models the project allows | Usage in PostgreSQL; no request logs |
| Kaeso 0.7.5, request logs on | The same | Usage in PostgreSQL, and every request in ClickHouse |
| LiteLLM Rust, `main` at `3ce4332`, unreleased | One master key from its config | Nothing; no database |
| LiteLLM Python 1.112.1 | One master key from its config | Nothing; no database |
| Bifrost 2.8.0 | No key | Nothing; its logging and stores off |
| Portkey 1.15.2 | No key | Nothing; its logging off |

## How it ran

- **Machine:** a DigitalOcean CPU-Optimized c-4 with 4 dedicated vCPUs (Intel Xeon Platinum 8168, 2.7 GHz), 8 GB of memory, Ubuntu 24.04 and Docker, in Amsterdam, on 4 December 2026; c-4 was no longer offered in New York, where the earlier runs ran, that evening. Before the run, its scheduled jobs, package updates, snapd and the provider's agents were turned off, and so were transparent huge pages and swapping. The same driver reached about 24,700 requests a second straight to the mock there, where the machines of the 0.7.0 and 0.7.2 runs reached about 28,000, so every gateway's numbers are lower than in those runs.
- **Cores:** each gateway ran in Docker on the host network, pinned to two cores. The mock, the load drivers and Kaeso's databases ran on the other two.
- **Benchmark:** `BerriAI/ai-gateway-bench` at `44365ca`, with its mock provider and drivers unchanged: `load-probe` for requests, `run_http_bench.py` for streams and `session_runner.py` for sessions.
- **Mock provider:** its first token after 20 ms, then 40 tokens 5 ms apart. In the capacity run, it answers at once.
- **Load:** 1, 4, 16 and 64 clients sending 1,000, 2,000, 4,000 and 16,000 requests a round.
- **Rounds:** three, with the gateways in a new random order each round. Each gateway was measured right after a direct run of the same shape.
- **CPU and memory:** every process of the gateway's container, read four times a second, and the same for its databases.

The images ran by these digests:

```text
ghcr.io/logicplanes/kaeso-gateway:0.7.5@sha256:e20ac3cd48a72f6b127535690a7b2e397f69994ab7ef0166b5f2b29c766c5408
ghcr.io/logicplanes/kaeso-gateway:0.7.4@sha256:25fa94e10da01773b0823398ba72c2e1faec3521f73ea9725db877b615be83b3
ghcr.io/logicplanes/kaeso-gateway:0.7.3@sha256:e070906766362fc298babb51d2d0ee9a60deb07cbf30aac2e408f6d193f91553
ghcr.io/logicplanes/kaeso-gateway:0.7.2@sha256:7db4ee52773bc546746fb5e3d513457929d1782fdb89795f7b9c9f406a94ae79
ghcr.io/logicplanes/kaeso-gateway:0.7.1@sha256:42f7e818b43e9422a432747a9841df8952819de4c8e557f5dae8216f76409e7e
ghcr.io/logicplanes/kaeso-gateway:0.7.0@sha256:3d32fd7827417e49475b4ac9ad7d25f7daed28f02fa489ef4077ff501faaae1a
ghcr.io/berriai/litellm:v1.112.1@sha256:2a7674629d3fe9307c7906a2d72488de6a875e27228fbe0332756753ec4d24b2
maximhq/bifrost:v2.8.0@sha256:0aabbad1f76822d03071470fc1fdd05957392f5568080b74410f5a852123afc5
portkeyai/gateway:1.15.2@sha256:97f094d9c8a764cbfaa2a7138c0017b247ca923bb06db1b4c13b7f8a33b5200d
```

LiteLLM Rust has no released image yet. It was built from `BerriAI/litellm` at `3ce4332`, the newest commit of `main`, with `rust:1.98.0`. In a side check on the same machine, `d4e8f96`, the commit the earlier runs used, served about 2,100 requests a second to its 689, so most of its distance to Kaeso in this run comes from LiteLLM's own change; that check is in the raw results.

> [!IMPORTANT]
> Kaeso's author ran this benchmark on one machine. BerriAI calls its own published results single-host and vendor-run, and the same holds here. Run it yourself before you rely on it.

## Run it yourself

Use a fresh Ubuntu 24.04 machine with four cores, as root. The setup installs Docker, builds the benchmark and LiteLLM Rust at the same commits, and pulls every image by its digest:

```bash
curl -fsSLO https://kaeso.app/benchmarks/runs/0.7.5/harness.tar.gz
tar -xzf harness.tar.gz
bash kaeso-gateway-bench/setup.sh
cd /root
ai-gateway-bench/.venv/bin/python run.py
ai-gateway-bench/.venv/bin/python run_capacity.py
```

Three rounds of every gateway take about two hours and a quarter, and the capacity run another 25 minutes. The results land in `/root/out` and `/root/cap`. Each Kaeso version is a gateway of its own, `kaeso-0.7.5` and `kaeso-logs-0.7.5` and so on; name gateways after `run.py` to run only those. Absolute numbers change from machine to machine, so compare gateways measured in the same run.

## Next steps

- [Requirements](requirements.md): Size the server for the traffic you expect.
- [Several gateways](scaling.md): Run more gateways when one isn't enough.
- [Gateway benchmark](../development/benchmark.md): Measure Kaeso alone with streams, disconnects and slow apps.
