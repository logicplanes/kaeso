---
title: Performance
description: See how much time, CPU and memory Kaeso adds next to LiteLLM, Agentgateway, GoModel, Bifrost and Portkey on BerriAI's benchmark.
order: 17
---

Kaeso 0.12.7 ran on [ai-gateway-bench](https://github.com/BerriAI/ai-gateway-bench), the benchmark from BerriAI, the company behind LiteLLM. LiteLLM, Agentgateway, GoModel, Bifrost and Portkey ran beside it on the same machine, and so did Kaeso 0.12.2, 0.10.5 and 0.8.0. At full load, Agentgateway is ahead: 8,841 requests a second to Kaeso's 8,407. Agentgateway and GoModel also deliver the first token sooner and need less memory.

Use the numbers to size a server and to compare Kaeso with the gateway you run now. [kaeso.app/benchmarks](https://kaeso.app/benchmarks) draws them as charts and keeps every run, each with its scripts and raw results.

Every number is the median of three rounds, except in the 20-round test of Kaeso's versions. The benchmark's mock provider stands in for the model provider, so the numbers show the gateway's own cost, not a model's.

## Capacity

These numbers come from 64 clients against a mock that answers at once, with each gateway on the same two dedicated cores. The same driver reached about 24,800 requests a second straight to the mock, so each gateway ran at its own limit:

| Gateway | Requests/s | Latency p50 / p99 | CPU per request | Peak memory |
| --- | --- | --- | --- | --- |
| Kaeso 0.12.7 | 8,407 | 7.4 / 11.9 ms | 236 µs | 134 + 263 MB |
| Kaeso 0.12.7, request logs on | 6,646 | 9.3 / 16.8 ms | 294 µs | 263 + 1,240 MB |
| Agentgateway 1.9.0 | 8,841 | 7.2 / 10.4 ms | 225 µs | 59 MB |
| GoModel 0.2.16 | 4,672 | 12.9 / 33.3 ms | 409 µs | 62 MB |
| Bifrost 2.10.0 | 2,308 | 24.5 / 59.1 ms | 863 µs | 628 MB |
| LiteLLM Rust 1.116.0 | 675 | 93.5 / 165.3 ms | 2,946 µs | 129 MB |
| Portkey 1.15.2 | 665 | 93.2 / 145.4 ms | 1,714 µs | 290 MB |
| LiteLLM Python 1.116.0 | 86 | 764.1 / 955.1 ms | 23,296 µs | 2,985 MB |

CPU per request is the gateway's own. Kaeso's memory is the gateway's plus its databases': PostgreSQL and Valkey, and ClickHouse when request logs are on. The other gateways ran without a database. Peak memory is the highest of the three rounds. [kaeso.app/benchmarks](https://kaeso.app/benchmarks) shows each round's range.

## Added latency

Added latency is a request's time through the gateway minus the same request's time straight to the mock. The mock answers in about 22 ms, as a fast provider would. Each cell is p50 / p99:

| Gateway | 1 client | 4 clients | 16 clients |
| --- | --- | --- | --- |
| Kaeso 0.12.7 | +0.58 / +1.05 ms | +0.50 / +1.67 ms | +0.50 / +1.71 ms |
| Kaeso 0.12.7, request logs on | +0.52 / +2.28 ms | +0.48 / +1.47 ms | +0.52 / +1.67 ms |
| Agentgateway 1.9.0 | +0.50 / +0.59 ms | +0.45 / +0.90 ms | +0.38 / +0.75 ms |
| GoModel 0.2.16 | +0.65 / +1.51 ms | +0.37 / +1.84 ms | +0.23 / +2.55 ms |
| Bifrost 2.10.0 | +1.18 / +1.58 ms | +0.96 / +2.44 ms | +0.67 / +3.34 ms |
| LiteLLM Rust 1.116.0 | +2.40 / +3.04 ms | +4.08 / +8.17 ms | +6.8 / +17.6 ms |
| Portkey 1.15.2 | +2.15 / +5.42 ms | +1.30 / +7.79 ms | +4.4 / +23.2 ms |
| LiteLLM Python 1.116.0 | +21.6 / +25.1 ms | +26.3 / +54.6 ms | +164 / +219 ms |

There is no row for 64 clients. At that load the mock and the drivers share two cores and top out near 2,900 requests a second. Subtracting the direct run would then understate every gateway's time; the capacity table measures that load instead.

## Streams and agent sessions

The streaming run sends 200 streamed requests at 16 clients. The session runs replay a recorded Claude Code session and a recorded Codex session, 30 turns each. A session's added time is its whole time through the gateway minus straight to the mock:

| Gateway | Added time to first token | Chunk gap p99 | Claude Code session | Codex session |
| --- | --- | --- | --- | --- |
| Kaeso 0.12.7 | +1.07 ms | 8.5 ms | +41.9 ms | +31.3 ms |
| Kaeso 0.12.7, request logs on | +0.99 ms | 8.6 ms | +43.4 ms | +61.6 ms |
| Agentgateway 1.9.0 | +0.45 ms | 8.4 ms | +31.2 ms | +29.5 ms |
| GoModel 0.2.16 | +0.51 ms | 8.2 ms | +70.3 ms | +67.0 ms |
| Bifrost 2.10.0 | +2.05 ms | 8.5 ms | +149.5 ms | +99.0 ms |
| LiteLLM Rust 1.116.0 | +2.15 ms | 39.9 ms | +101.8 ms | +106.4 ms |
| Portkey 1.15.2 | +27.72 ms | 8.9 ms | +101.4 ms | +128.4 ms |
| LiteLLM Python 1.116.0 | +78.40 ms | 39.2 ms | +707.5 ms | +721.5 ms |

Straight to the mock, the chunk gap is 7.7 to 8.3 ms at p99. Every streamed session gave valid tool calls through every gateway.

## Where other gateways are ahead

Listed is what came out better than Kaeso with request logs off in every round:

- **Requests at full load:** Agentgateway served 8,841 a second, Kaeso 8,407.
- **Latency at full load:** Agentgateway took 7.2 ms at the median and 10.4 ms at p99, Kaeso 7.4 and 11.9 ms.
- **CPU at full load:** Agentgateway used 225 µs for each request, Kaeso 236 µs.
- **First token:** Agentgateway added 0.45 ms and GoModel 0.51 ms, Kaeso 1.07 ms.
- **One request at a time:** Agentgateway added 0.50 ms at the median and 0.59 ms at p99, Kaeso 0.58 and 1.05 ms.
- **16 requests at a time:** GoModel added 0.23 ms at the median, Kaeso 0.50 ms.
- **Memory over the whole benchmark:** Agentgateway reached 59 MB, GoModel 63 MB, LiteLLM Rust 129 MB and Portkey 291 MB, all without a database. Kaeso reached 150 MB, and its PostgreSQL and Valkey took another 263 MB.

Agentgateway also added less with 4 and 16 clients and in both agent sessions, and GoModel at the median with 4 clients. Those rounds overlap with Kaeso's.

With every request logged to ClickHouse, Kaeso served 21% fewer requests a second than without, and its databases took 1,240 MB. On each request, Kaeso checks the key and [every limit and budget](../concepts/limits.md) that applies to it.

## 0.12.2 against 0.10.7 and 0.8.0

The published images of Kaeso 0.12.2, 0.10.7 and 0.8.0 ran against each other over 20 paired rounds, on another machine than the rest of this page. 0.12.2 shows no difference from 0.10.7 in requests a second, CPU or added time. With request logs on, its peak memory is 24% lower. These are the means against 0.10.7, and each difference has its 99% interval:

| Request logs off | 0.10.7 | 0.12.2 | Difference |
| --- | --- | --- | --- |
| Requests/s at full load | 7,203 | 7,323 | +1.7% (−7.8 to +11.2), includes zero |
| CPU per request at full load | 279 µs | 274 µs | −1.9% (−11.1 to +7.3), includes zero |
| Peak memory at full load | 129 MB | 133 MB | +3.8% (−11.7 to +19.2), includes zero |
| Added p50, 1 client | 1.02 ms | 1.03 ms | +0.01 ms (−0.06 to +0.09), includes zero |
| Added p99, 16 clients | 1.59 ms | 1.57 ms | −0.02 ms (−0.22 to +0.18), includes zero |

| Request logs on | 0.10.7 | 0.12.2 | Difference |
| --- | --- | --- | --- |
| Requests/s at full load | 6,044 | 5,900 | −2.4% (−9.9 to +5.1), includes zero |
| CPU per request at full load | 331 µs | 339 µs | +2.4% (−5.2 to +10.0), includes zero |
| Peak memory at full load | 285 MB | 217 MB | −23.7% (−34.7 to −12.8) |
| Added p50, 1 client | 1.00 ms | 0.95 ms | −0.05 ms (−0.11 to +0.02), includes zero |
| Added p99, 16 clients | 1.83 ms | 1.87 ms | +0.04 ms (−0.18 to +0.26), includes zero |

- **Against 0.8.0:** with request logs off, 0.12.2 serves 68% more requests a second (+57.5 to +78.6%) and needs 40% less CPU per request. With them on, it serves 51% more (+42.9 to +60.0%). The gain came with 0.10.7, whose images were the first built with a recorded profile.
- **Room for the load:** three limits were set before the run, and all were met. No part of the load used more than half of its CPUs, and the direct runs answered at least 3.3 times as many requests as the gateway on average. With half of the load's CPUs, requests a second changed by 4.0% without request logs and by −4.2% with them. The limit was 5%.
- **Machine:** a DigitalOcean Basic droplet with Premium AMD CPUs, 8 shared vCPUs and 16 GB of memory, in New York on 30 December 2026. The gateway had two of the vCPUs.

Don't compare these numbers with the others on this page: the machine is another one, and the load had six of its CPUs instead of two. [kaeso.app/benchmarks/0.12.2-paired](https://kaeso.app/benchmarks/0.12.2-paired) has every comparison, the raw results and the scripts.

### The versions beside the other gateways

Kaeso 0.12.2, 0.10.5 and 0.8.0 each ran as a gateway of its own in the comparison, in the same shuffled rounds as the other gateways. The table shows the medians of three rounds, and for memory the highest round:

| Version | Requests/s | Request logs on | Added p50, 1 / 4 / 16 clients | Added p99, 16 clients | CPU per request | Peak memory |
| --- | --- | --- | --- | --- | --- | --- |
| Kaeso 0.12.7 | 8,407 | 6,646 | +0.58 / +0.50 / +0.50 ms | +1.71 ms | 236 µs | 134 + 263 MB |
| Kaeso 0.12.2 | 8,034 | 6,595 | +0.57 / +0.55 / +0.49 ms | +0.91 ms | 246 µs | 152 + 322 MB |
| Kaeso 0.10.5 | 5,528 | 4,437 | +0.81 / +0.64 / +0.51 ms | +1.89 ms | 361 µs | 187 + 580 MB |
| Kaeso 0.8.0 | 5,411 | 4,514 | +0.80 / +0.64 / +0.54 ms | +1.32 ms | 368 µs | 140 + 614 MB |

In every value of this table, the rounds of 0.12.7 and 0.12.2 overlap, so this run shows no difference between them there. The median latency at full load was a little lower in every round of 0.12.7: 7.4 against 7.7 ms. So few rounds settle the large gaps between gateways, but not small steps between versions. The 20 paired rounds do that better.

### Earlier runs

- **Beside other gateways:** [0.12.2](https://kaeso.app/benchmarks/0.12.2), [0.10.5](https://kaeso.app/benchmarks/0.10.5), [0.10.4](https://kaeso.app/benchmarks/0.10.4), [0.10.3](https://kaeso.app/benchmarks/0.10.3), [0.10.2](https://kaeso.app/benchmarks/0.10.2), [0.8.0](https://kaeso.app/benchmarks/0.8.0), [0.7.9](https://kaeso.app/benchmarks/0.7.9), [0.7.5](https://kaeso.app/benchmarks/0.7.5), [0.7.4](https://kaeso.app/benchmarks/0.7.4), [0.7.3](https://kaeso.app/benchmarks/0.7.3), [0.7.2](https://kaeso.app/benchmarks/0.7.2) and [0.7.0](https://kaeso.app/benchmarks/0.7.0). They ran on other machines of the same type.
- **Kaeso's versions over 20 paired rounds:** [0.11.1](https://kaeso.app/benchmarks/0.11.1) and [0.10.7](https://kaeso.app/benchmarks/0.10.7).
- **Every release against the one before:** [kaeso.app/benchmarks/releases](https://kaeso.app/benchmarks/releases), measured by Kaeso's own benchmark, with its reports in [logicplanes/kaeso-benchmarks](https://github.com/logicplanes/kaeso-benchmarks).

All of them stay published with their scripts and raw results.

## What each gateway did

The run has every gateway on the benchmark's own list, and those proposed there with a configuration that runs: Agentgateway and GoModel. All answered in the Anthropic Messages format, against the same mock:

| Gateway | Settings | Checked on each request | Kept |
| --- | --- | --- | --- |
| Kaeso 0.12.7 | Its defaults | A project's [API key](../console/api-keys.md) and the models the project allows | Usage in PostgreSQL; no request logs |
| Kaeso 0.12.7, request logs on | Its defaults | The same | Usage in PostgreSQL, and every request in ClickHouse |
| LiteLLM Rust 1.116.0 | The Rust gateway in LiteLLM's release image, as BerriAI starts it for this benchmark | One master key from its config | Nothing; no database |
| Agentgateway 1.9.0 | The configuration its maintainer proposed to the benchmark, with `RUST_LOG=warn` | No key | Nothing; no line for each request |
| GoModel 0.2.16 | The settings BerriAI proposed for it to the benchmark | No key | Nothing; its logging and usage off |
| Bifrost 2.10.0 | `GOGC=200` and `GOMEMLIMIT=7200MiB`, as its Docker guide says for production | No key | Nothing; its logging and stores off |
| Portkey 1.15.2 | Its defaults | No key | Nothing; its logging off |
| LiteLLM Python 1.116.0 | Two workers, as LiteLLM's guide says for a single machine | One master key from its config | Nothing; no database |

- **Two workers for LiteLLM Python:** one for each core. The runs up to 0.10.5 gave it one.
- **The settings of the 0.12.2 run:** before that run, Bifrost and Agentgateway were measured with two settings each, and the faster one counted. This run kept them without measuring again. The other's figures are in [that run's](https://kaeso.app/benchmarks/0.12.2) raw results.

## How it ran

- **Machine:** a DigitalOcean CPU-Optimized c-4 with 4 dedicated vCPUs (Intel Xeon Platinum 8168, 2.7 GHz), 8 GB of memory, Ubuntu 24.04 and Docker, in London, on 1 January 2027. Before the run, its scheduled jobs, package updates, snapd and the provider's agents were turned off, and so were transparent huge pages and swapping.
- **Cores:** each gateway ran in Docker on the host network, pinned to two cores. The mock, the load drivers and Kaeso's databases ran on the other two.
- **Benchmark:** `BerriAI/ai-gateway-bench` at `44365ca`, with its mock provider and drivers unchanged: `load-probe` for requests, `run_http_bench.py` for streams and `session_runner.py` for sessions.
- **Mock provider:** its first token after 20 ms, then 40 tokens 5 ms apart. In the capacity run, it answers at once.
- **Load:** 1, 4, 16 and 64 clients sending 1,000, 2,000, 4,000 and 16,000 requests a round.
- **Rounds:** three. Five were planned for the case that a gateway's requests a second spread by more than a tenth; the widest spread was 7.6%. Each round took the gateways in a new random order. Each gateway was measured right after a direct run of the same shape.
- **CPU and memory:** every process of the gateway's container, read four times a second, and the same for its databases.

The images ran by these digests:

```text
ghcr.io/logicplanes/kaeso-gateway:0.12.7@sha256:ee630b59389b7bd38480e8a1eed5c9388001a86f9be6ee2aa3badaea329b2512
ghcr.io/logicplanes/kaeso-gateway:0.12.2@sha256:54504ec67259df725f51440547fa09bab63948c8249f9ba7171cffb46c78c20f
ghcr.io/logicplanes/kaeso-gateway:0.10.5@sha256:e6675a2bf4be4a590524be3c9efdaa4b19ec06ac0122dfe023c30e06fed8d3c6
ghcr.io/logicplanes/kaeso-gateway:0.8.0@sha256:978b1dd6444585c09cee954cf700dd596bc0d11bf60a1d2a3407b993b5046709
ghcr.io/berriai/litellm:v1.116.0@sha256:3da50b8ad7c69c7188b1da1bde3c42f0b60d87abdf4d931a374e916dfc041c31
maximhq/bifrost:v2.10.0@sha256:b10c0e416b5f893f12e9349bd6468cb9e98fd9c2ca24fdeaa1799c6c117b47fc
enterpilot/gomodel:0.2.16@sha256:d6c65aadf61ba2a9dda762d344d6e352341d7d98aa4f23ff497953247f1ad608
ghcr.io/agentgateway/agentgateway:v1.9.0@sha256:0901adf21d6f3826ecefb63724e1501704815eb7e60fd09e9382200624f10673
portkeyai/gateway:1.15.2@sha256:97f094d9c8a764cbfaa2a7138c0017b247ca923bb06db1b4c13b7f8a33b5200d
```

LiteLLM Rust comes in LiteLLM's release image, so nothing was built from source. The runs up to 0.10.5 had built it from `main`.

> [!IMPORTANT]
> Kaeso's author ran this benchmark on one machine. BerriAI calls its own published results single-host and vendor-run, and the same holds here. Run it yourself before you rely on it.

## Run it yourself

Use a fresh Ubuntu 24.04 machine with four cores that you can throw away, as root. The setup installs Docker, builds the benchmark at the same commit and pulls every image by its digest:

```bash
curl -fsSLO https://kaeso.app/benchmarks/runs/0.12.7/harness.tar.gz
tar -xzf harness.tar.gz
bash kaeso-gateway-bench/setup.sh
bash kaeso-gateway-bench/measure.sh
```

It takes about 2.2 hours and leaves its tables and raw results in `/root/download`. Each Kaeso version is a gateway of its own, `kaeso-0.12.7` and `kaeso-logs-0.12.7` and so on; name gateways after `run.py` to run only those. Absolute numbers change from machine to machine, so compare gateways measured in the same run.

## Next steps

- [Requirements](requirements.md): Size the server for the traffic you expect.
- [Several gateways](scaling.md): Run more gateways when one isn't enough.
- [Gateway benchmark](../development/benchmark.md): Measure Kaeso alone with streams, disconnects and slow apps.
