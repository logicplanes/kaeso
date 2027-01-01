---
title: 性能
description: 了解在 BerriAI 的基准测试中，Kaeso 与 LiteLLM、Agentgateway、GoModel、Bifrost 和 Portkey 相比增加了多少时间、CPU 和内存。
order: 17
---

Kaeso 0.12.7 在 [ai-gateway-bench](https://github.com/BerriAI/ai-gateway-bench) 上运行，这是 LiteLLM 背后的公司 BerriAI 发布的基准测试。LiteLLM、Agentgateway、GoModel、Bifrost 和 Portkey 在同一台机器上一同运行，Kaeso 0.12.2、0.10.5 和 0.8.0 也是如此。满载时，Agentgateway 领先：每秒 8,841 个请求，Kaeso 为 8,407 个。Agentgateway 和 GoModel 的首个 token 也更早到达，占用的内存更少。

您可以用这些数字来规划服务器，并将 Kaeso 与您现在运行的网关进行比较。[kaeso.app/benchmarks](https://kaeso.app/zh-CN/benchmarks) 以图表展示这些数字，并保留每一次测试及其脚本和原始结果。

除 Kaeso 各版本的 20 轮测试外，每个数字都是三轮的中位数。基准测试的模拟服务商代替了模型服务商，因此这些数字反映的是网关本身的开销，而不是模型的开销。

## 容量

这些数字来自 64 个客户端对一个立即应答的模拟服务商发起请求，每个网关都运行在相同的两个专用核心上。同一驱动程序直连模拟服务商约可达每秒 24,800 个请求，因此每个网关都运行在它自身的极限：

| 网关 | 每秒请求数 | 延迟 p50 / p99 | 每个请求的 CPU | 内存峰值 |
| --- | --- | --- | --- | --- |
| Kaeso 0.12.7 | 8,407 | 7.4 / 11.9 ms | 236 µs | 134 + 263 MB |
| Kaeso 0.12.7，开启请求日志 | 6,646 | 9.3 / 16.8 ms | 294 µs | 263 + 1,240 MB |
| Agentgateway 1.9.0 | 8,841 | 7.2 / 10.4 ms | 225 µs | 59 MB |
| GoModel 0.2.16 | 4,672 | 12.9 / 33.3 ms | 409 µs | 62 MB |
| Bifrost 2.10.0 | 2,308 | 24.5 / 59.1 ms | 863 µs | 628 MB |
| LiteLLM Rust 1.116.0 | 675 | 93.5 / 165.3 ms | 2,946 µs | 129 MB |
| Portkey 1.15.2 | 665 | 93.2 / 145.4 ms | 1,714 µs | 290 MB |
| LiteLLM Python 1.116.0 | 86 | 764.1 / 955.1 ms | 23,296 µs | 2,985 MB |

每个请求的 CPU 只计网关本身。Kaeso 的内存是网关加上其数据库的内存：PostgreSQL 和 Valkey，开启请求日志时还包括 ClickHouse。其他网关运行时没有数据库。内存峰值取三轮中的最高值。[kaeso.app/benchmarks](https://kaeso.app/zh-CN/benchmarks) 展示每一轮的范围。

## 附加延迟

附加延迟是请求经过网关的时间减去同一请求直连模拟服务商的时间。模拟服务商约 22 ms 应答，与快速的服务商相当。每个单元格为 p50 / p99：

| 网关 | 1 个客户端 | 4 个客户端 | 16 个客户端 |
| --- | --- | --- | --- |
| Kaeso 0.12.7 | +0.58 / +1.05 ms | +0.50 / +1.67 ms | +0.50 / +1.71 ms |
| Kaeso 0.12.7，开启请求日志 | +0.52 / +2.28 ms | +0.48 / +1.47 ms | +0.52 / +1.67 ms |
| Agentgateway 1.9.0 | +0.50 / +0.59 ms | +0.45 / +0.90 ms | +0.38 / +0.75 ms |
| GoModel 0.2.16 | +0.65 / +1.51 ms | +0.37 / +1.84 ms | +0.23 / +2.55 ms |
| Bifrost 2.10.0 | +1.18 / +1.58 ms | +0.96 / +2.44 ms | +0.67 / +3.34 ms |
| LiteLLM Rust 1.116.0 | +2.40 / +3.04 ms | +4.08 / +8.17 ms | +6.8 / +17.6 ms |
| Portkey 1.15.2 | +2.15 / +5.42 ms | +1.30 / +7.79 ms | +4.4 / +23.2 ms |
| LiteLLM Python 1.116.0 | +21.6 / +25.1 ms | +26.3 / +54.6 ms | +164 / +219 ms |

没有 64 个客户端的数据。在这一负载下，模拟服务商和驱动程序共用两个核心，上限约为每秒 2,900 个请求。此时减去直连运行会低估每个网关的耗时；这一负载改由容量表衡量。

## 流式输出与智能体会话

流式测试在 16 个客户端下发送 200 个流式请求。会话测试回放一个录制的 Claude Code 会话和一个录制的 Codex 会话，各 30 轮。会话的附加时间是经过网关的总时长减去直连的总时长：

| 网关 | 首个 Token 的附加时间 | 分块间隔 p99 | Claude Code 会话 | Codex 会话 |
| --- | --- | --- | --- | --- |
| Kaeso 0.12.7 | +1.07 ms | 8.5 ms | +41.9 ms | +31.3 ms |
| Kaeso 0.12.7，开启请求日志 | +0.99 ms | 8.6 ms | +43.4 ms | +61.6 ms |
| Agentgateway 1.9.0 | +0.45 ms | 8.4 ms | +31.2 ms | +29.5 ms |
| GoModel 0.2.16 | +0.51 ms | 8.2 ms | +70.3 ms | +67.0 ms |
| Bifrost 2.10.0 | +2.05 ms | 8.5 ms | +149.5 ms | +99.0 ms |
| LiteLLM Rust 1.116.0 | +2.15 ms | 39.9 ms | +101.8 ms | +106.4 ms |
| Portkey 1.15.2 | +27.72 ms | 8.9 ms | +101.4 ms | +128.4 ms |
| LiteLLM Python 1.116.0 | +78.40 ms | 39.2 ms | +707.5 ms | +721.5 ms |

直连模拟服务商时，分块间隔的 p99 为 7.7 至 8.3 ms。每个流式会话经过每个网关都给出了有效的工具调用。

## 其他网关领先之处

以下仅列出每一轮都优于 Kaeso（关闭请求日志）的指标：

- **满载时的请求数：** Agentgateway 每秒处理 8,841 个，Kaeso 8,407 个。
- **满载时的延迟：** Agentgateway 的中位数为 7.2 ms，p99 为 10.4 ms；Kaeso 为 7.4 ms 和 11.9 ms。
- **满载时的 CPU：** Agentgateway 每个请求使用 225 µs，Kaeso 使用 236 µs。
- **首个 token：** Agentgateway 增加 0.45 ms，GoModel 增加 0.51 ms，Kaeso 增加 1.07 ms。
- **逐个请求：** Agentgateway 的中位数增加 0.50 ms，p99 增加 0.59 ms；Kaeso 为 0.58 ms 和 1.05 ms。
- **同时 16 个请求：** GoModel 的中位数增加 0.23 ms，Kaeso 增加 0.50 ms。
- **整个测试期间的内存：** Agentgateway 最高 59 MB，GoModel 63 MB，LiteLLM Rust 129 MB，Portkey 291 MB，都不需要数据库。Kaeso 最高 150 MB，其 PostgreSQL 和 Valkey 另占 263 MB。

此外，Agentgateway 在 4 个和 16 个客户端时以及两种智能体会话中增加的时间也更少，GoModel 则是在 4 个客户端时的中位数。这些轮次的范围与 Kaeso 重叠。

将每个请求记录到 ClickHouse 时，Kaeso 每秒处理的请求比不记录时少 21%，其数据库占用 1,240 MB。对每个请求，Kaeso 都会检查密钥以及适用于它的[每一项限额和预算](../concepts/limits.md)。

## 0.12.2 对比 0.10.7 和 0.8.0

Kaeso 0.12.2、0.10.7 和 0.8.0 的已发布镜像在 20 轮配对测试中相互比较，所用机器与本页其余部分不同。在每秒请求数、CPU 和附加时间上，0.12.2 与 0.10.7 相比没有显示出差异。开启请求日志时，其内存峰值低 24%。以下是与 0.10.7 对比的平均值，每个差异附 99% 区间：

| 关闭请求日志 | 0.10.7 | 0.12.2 | 差异 |
| --- | --- | --- | --- |
| 满载时每秒请求数 | 7,203 | 7,323 | +1.7%（−7.8 至 +11.2），包含零 |
| 满载时每个请求的 CPU | 279 µs | 274 µs | −1.9%（−11.1 至 +7.3），包含零 |
| 满载时内存峰值 | 129 MB | 133 MB | +3.8%（−11.7 至 +19.2），包含零 |
| 附加延迟 p50，1 个客户端 | 1.02 ms | 1.03 ms | +0.01 ms（−0.06 至 +0.09），包含零 |
| 附加延迟 p99，16 个客户端 | 1.59 ms | 1.57 ms | −0.02 ms（−0.22 至 +0.18），包含零 |

| 开启请求日志 | 0.10.7 | 0.12.2 | 差异 |
| --- | --- | --- | --- |
| 满载时每秒请求数 | 6,044 | 5,900 | −2.4%（−9.9 至 +5.1），包含零 |
| 满载时每个请求的 CPU | 331 µs | 339 µs | +2.4%（−5.2 至 +10.0），包含零 |
| 满载时内存峰值 | 285 MB | 217 MB | −23.7%（−34.7 至 −12.8） |
| 附加延迟 p50，1 个客户端 | 1.00 ms | 0.95 ms | −0.05 ms（−0.11 至 +0.02），包含零 |
| 附加延迟 p99，16 个客户端 | 1.83 ms | 1.87 ms | +0.04 ms（−0.18 至 +0.26），包含零 |

- **对比 0.8.0：** 关闭请求日志时，0.12.2 每秒处理的请求多 68%（+57.5 至 +78.6%），每个请求的 CPU 少 40%。开启时多 51%（+42.9 至 +60.0%）。这一提升来自 0.10.7，它的镜像首次使用录制的性能剖析数据构建。
- **负载的余量：** 测试前设定了三项限制，全部达标。负载的任何部分都没有用到其 CPU 的一半以上，直连运行处理的请求数平均至少是网关的 3.3 倍。负载只用一半 CPU 时，关闭请求日志的每秒请求数变化 4.0%，开启时变化 −4.2%，限制为 5%。
- **机器：** 一台 DigitalOcean Basic Droplet，配备 Premium AMD CPU，8 个共享 vCPU 和 16 GB 内存，位于纽约，2026 年 12 月 30 日。网关使用其中两个 vCPU。

请不要将这些数字与本页的其他数字比较：机器不同，负载使用其中六个 CPU，而不是两个。[kaeso.app/benchmarks/0.12.2-paired](https://kaeso.app/zh-CN/benchmarks/0.12.2-paired) 提供每一项比较、原始结果和脚本。

### 与其他网关一同测试的各版本

在网关对比测试中，Kaeso 0.12.2、0.10.5 和 0.8.0 各自作为独立网关，与其他网关在相同的随机顺序轮次中运行。下表为三轮的中位数，内存为最高的一轮：

| 版本 | 每秒请求数 | 开启请求日志 | 附加延迟 p50，1 / 4 / 16 个客户端 | 附加延迟 p99，16 个客户端 | 每个请求的 CPU | 内存峰值 |
| --- | --- | --- | --- | --- | --- | --- |
| Kaeso 0.12.7 | 8,407 | 6,646 | +0.58 / +0.50 / +0.50 ms | +1.71 ms | 236 µs | 134 + 263 MB |
| Kaeso 0.12.2 | 8,034 | 6,595 | +0.57 / +0.55 / +0.49 ms | +0.91 ms | 246 µs | 152 + 322 MB |
| Kaeso 0.10.5 | 5,528 | 4,437 | +0.81 / +0.64 / +0.51 ms | +1.89 ms | 361 µs | 187 + 580 MB |
| Kaeso 0.8.0 | 5,411 | 4,514 | +0.80 / +0.64 / +0.54 ms | +1.32 ms | 368 µs | 140 + 614 MB |

在此表的每一项数值上，0.12.7 与 0.12.2 的各轮范围都重叠，因此本次测试在这些项目上没有显示出两者的差异。满载时的延迟中位数在 0.12.7 的每一轮都略低：7.4 ms，而 0.12.2 为 7.7 ms。这样少的轮次足以判定网关之间的大差距，但不足以判定版本之间的细小变化。20 轮配对测试更适合做这件事。

### 更早的测试

- **与其他网关一同测试：** [0.12.2](https://kaeso.app/zh-CN/benchmarks/0.12.2)、[0.10.5](https://kaeso.app/zh-CN/benchmarks/0.10.5)、[0.10.4](https://kaeso.app/zh-CN/benchmarks/0.10.4)、[0.10.3](https://kaeso.app/zh-CN/benchmarks/0.10.3)、[0.10.2](https://kaeso.app/zh-CN/benchmarks/0.10.2)、[0.8.0](https://kaeso.app/zh-CN/benchmarks/0.8.0)、[0.7.9](https://kaeso.app/zh-CN/benchmarks/0.7.9)、[0.7.5](https://kaeso.app/zh-CN/benchmarks/0.7.5)、[0.7.4](https://kaeso.app/zh-CN/benchmarks/0.7.4)、[0.7.3](https://kaeso.app/zh-CN/benchmarks/0.7.3)、[0.7.2](https://kaeso.app/zh-CN/benchmarks/0.7.2) 和 [0.7.0](https://kaeso.app/zh-CN/benchmarks/0.7.0)。它们运行在其他同型号机器上。
- **Kaeso 各版本的 20 轮配对测试：** [0.11.1](https://kaeso.app/zh-CN/benchmarks/0.11.1) 和 [0.10.7](https://kaeso.app/zh-CN/benchmarks/0.10.7)。
- **每个版本对比前一个版本：** [kaeso.app/benchmarks/releases](https://kaeso.app/zh-CN/benchmarks/releases)，由 Kaeso 自己的基准测试测得，报告位于 [logicplanes/kaeso-benchmarks](https://github.com/logicplanes/kaeso-benchmarks)。

所有测试连同脚本和原始结果仍然公开。

## 每个网关做了什么

本次测试包含基准测试自身列表中的每个网关，以及在那里被提议加入且配置可以运行的网关：Agentgateway 和 GoModel。所有网关都以 Anthropic Messages 格式应答，对接同一个模拟服务商：

| 网关 | 设置 | 每个请求检查的内容 | 保存的内容 |
| --- | --- | --- | --- |
| Kaeso 0.12.7 | 默认设置 | 项目的 [API 密钥](../console/api-keys.md)，以及项目允许的模型 | 用量存入 PostgreSQL；无请求日志 |
| Kaeso 0.12.7，开启请求日志 | 默认设置 | 同上 | 用量存入 PostgreSQL，每个请求存入 ClickHouse |
| LiteLLM Rust 1.116.0 | LiteLLM 发布镜像中的 Rust 网关，按 BerriAI 在此基准测试中的方式启动 | 配置中的一个主密钥 | 不保存；无数据库 |
| Agentgateway 1.9.0 | 其维护者向基准测试提议的配置，并设置 `RUST_LOG=warn` | 不检查密钥 | 不保存；不为每个请求写日志行 |
| GoModel 0.2.16 | BerriAI 为基准测试提议的设置 | 不检查密钥 | 不保存；日志与用量均关闭 |
| Bifrost 2.10.0 | `GOGC=200` 和 `GOMEMLIMIT=7200MiB`，即其 Docker 指南为生产环境给出的设置 | 不检查密钥 | 不保存；日志与存储均关闭 |
| Portkey 1.15.2 | 默认设置 | 不检查密钥 | 不保存；日志关闭 |
| LiteLLM Python 1.116.0 | 两个工作进程，即 LiteLLM 指南为单台机器给出的设置 | 配置中的一个主密钥 | 不保存；无数据库 |

- **LiteLLM Python 使用两个工作进程：** 每个核心一个。0.10.5 及更早的测试只有一个。
- **沿用 0.12.2 测试的设置：** 在那次测试之前，Bifrost 和 Agentgateway 各用两种设置测量，并采用较快的一种。本次测试直接沿用，没有重新测量。另一种的数字见[那次测试](https://kaeso.app/zh-CN/benchmarks/0.12.2)的原始结果。

## 测试方法

- **机器：** 一台 DigitalOcean CPU-Optimized c-4，4 个专用 vCPU（Intel Xeon Platinum 8168，2.7 GHz），8 GB 内存，Ubuntu 24.04 和 Docker，位于伦敦，2027 年 1 月 1 日。测试前关闭了其计划任务、软件包更新、snapd 和服务商的代理程序，也关闭了透明大页和交换。
- **核心：** 每个网关运行在 Docker 中，使用主机网络，固定在两个核心上。模拟服务商、负载驱动程序和 Kaeso 的数据库运行在另外两个核心上。
- **基准测试：**`BerriAI/ai-gateway-bench`，提交 `44365ca`，模拟服务商与驱动程序均未改动：`load-probe` 用于请求，`run_http_bench.py` 用于流式输出，`session_runner.py` 用于会话。
- **模拟服务商：** 20 ms 后发出首个 token，随后以 5 ms 的间隔发出 40 个 token。容量测试中立即应答。
- **负载：** 1、4、16 和 64 个客户端，每轮分别发送 1,000、2,000、4,000 和 16,000 个请求。
- **轮次：** 三轮。如果某个网关的每秒请求数波动超过十分之一，则按计划跑五轮；实际最大波动为 7.6%。每轮的网关顺序都重新随机。每个网关都在一次形态相同的直连运行之后立即测量。
- **CPU 与内存：** 网关容器中的每个进程，每秒读取四次；其数据库同样读取。

各镜像按以下摘要运行：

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

LiteLLM Rust 包含在 LiteLLM 的发布镜像中，因此无需从源代码构建。0.10.5 及更早的测试使用从 `main` 分支构建的版本。

> [!IMPORTANT]
> 这次基准测试由 Kaeso 的作者在一台机器上完成。BerriAI 称其自己公布的结果为单机且由厂商测试，这里同样如此。在依赖这些结果之前，请自行复测。

## 自己运行

使用一台全新的、可以随时丢弃的四核 Ubuntu 24.04 机器，并以 root 身份运行。安装脚本会安装 Docker，按相同提交构建基准测试，并按摘要拉取每个镜像：

```bash
curl -fsSLO https://kaeso.app/benchmarks/runs/0.12.7/harness.tar.gz
tar -xzf harness.tar.gz
bash kaeso-gateway-bench/setup.sh
bash kaeso-gateway-bench/measure.sh
```

全程约需 2.2 小时，表格和原始结果保存在 `/root/download` 中。每个 Kaeso 版本都是一个独立网关，即 `kaeso-0.12.7`、`kaeso-logs-0.12.7` 等；在 `run.py` 后写上网关名称即可只测试这些网关。绝对数值因机器而异，请比较同一次运行中测得的网关。

## 下一步

- [系统要求](requirements.md)：按预期流量规划服务器。
- [多个网关](scaling.md)：一个网关不够时运行更多网关。
- [网关基准测试](../development/benchmark.md)：单独测量 Kaeso 在流式回复、断开连接和慢速应用下的表现。
