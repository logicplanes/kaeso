---
title: 性能
description: 了解在 BerriAI 的基准测试中，Kaeso 与 LiteLLM、Bifrost 和 Portkey 相比增加了多少时间、CPU 和内存。
order: 17
---

Kaeso 0.10.4 在 [ai-gateway-bench](https://github.com/BerriAI/ai-gateway-bench) 上运行，这是 LiteLLM 背后的公司 BerriAI 发布的基准测试。LiteLLM、Bifrost 和 Portkey 在同一台机器上一同运行，Kaeso 0.10.3 和 0.8.0 也是如此。您可以用这些数字来规划服务器，并将 Kaeso 与您现在运行的网关进行比较。[kaeso.app/benchmarks](https://kaeso.app/zh-CN/benchmarks) 以图表展示这些数字，并保留每一次测试及其脚本和原始结果。

每个数字都是三轮的中位数。基准测试的模拟服务商代替了模型服务商，因此这些数字反映的是网关本身的开销，而不是模型的开销。

## 容量

这些数字来自 64 个客户端对一个立即应答的模拟服务商发起请求，每个网关都运行在相同的两个专用核心上。同一驱动程序直连模拟服务商约可达每秒 26,900 个请求，因此每个网关都运行在它自身的极限：

| 网关 | 每秒请求数 | 延迟 p50 / p99 | 每个请求的 CPU | 内存峰值 |
| --- | --- | --- | --- | --- |
| Kaeso 0.10.4 | 5,660 | 11.1 / 17.8 ms | 351 µs | 153 + 603 MB |
| Kaeso 0.10.4，开启请求日志 | 4,684 | 13.3 / 24.1 ms | 424 µs | 267 + 1,566 MB |
| LiteLLM Rust，`main` 分支 `c88f817` | 1,061 | 59.7 / 101.0 ms | 1,873 µs | 127 MB |
| Bifrost 2.9.2 | 2,512 | 22.2 / 57.1 ms | 793 µs | 450 MB |
| Portkey 1.15.2 | 705 | 88.3 / 129.2 ms | 1,608 µs | 300 MB |
| LiteLLM Python 1.114.2 | 53 | 1,335.2 / 1,769.0 ms | 19,073 µs | 950 MB |

每个请求的 CPU 只计网关本身。Kaeso 的内存是网关加上其数据库的内存：PostgreSQL 和 Valkey，开启请求日志时还包括 ClickHouse。其他网关运行时没有数据库。内存峰值取三轮中的最高值。[kaeso.app/benchmarks](https://kaeso.app/zh-CN/benchmarks) 展示每一轮的范围。

## 附加延迟

附加延迟是请求经过网关的时间减去同一请求直连模拟服务商的时间。模拟服务商约 22 ms 应答，与快速的服务商相当。每个单元格为 p50 / p99：

| 网关 | 1 个客户端 | 4 个客户端 | 16 个客户端 |
| --- | --- | --- | --- |
| Kaeso 0.10.4 | +0.85 / +1.18 ms | +0.60 / +1.25 ms | +0.57 / +1.37 ms |
| Kaeso 0.10.4，开启请求日志 | +0.83 / +1.93 ms | +0.65 / +2.04 ms | +0.67 / +2.02 ms |
| LiteLLM Rust，`main` 分支 `c88f817` | +2.09 / +2.44 ms | +3.36 / +6.14 ms | +2.97 / +8.38 ms |
| Bifrost 2.9.2 | +1.20 / +1.46 ms | +0.88 / +2.29 ms | +0.52 / +2.64 ms |
| Portkey 1.15.2 | +2.05 / +5.18 ms | +1.27 / +7.62 ms | +4.0 / +20.9 ms |
| LiteLLM Python 1.114.2 | +20.6 / +22.7 ms | +52.6 / +64.0 ms | +273 / +311 ms |

没有 64 个客户端的数据。在这一负载下，模拟服务商和驱动程序共用两个核心，上限约为每秒 2,900 个请求。此时减去直连运行会低估每个网关的耗时；这一负载改由容量表衡量。

## 流式输出与智能体会话

流式测试在 16 个客户端下发送 200 个流式请求。会话测试回放一个录制的 Claude Code 会话和一个录制的 Codex 会话，各 30 轮。会话的附加时间是经过网关的总时长减去直连的总时长：

| 网关 | 首个 Token 的附加时间 | 分块间隔 p99 | Claude Code 会话 | Codex 会话 |
| --- | --- | --- | --- | --- |
| Kaeso 0.10.4 | +1.02 ms | 7.9 ms | +46.3 ms | +53.6 ms |
| Kaeso 0.10.4，开启请求日志 | +1.24 ms | 8.4 ms | +52.4 ms | +64.1 ms |
| LiteLLM Rust，`main` 分支 `c88f817` | +1.68 ms | 40.2 ms | +90.1 ms | +95.7 ms |
| Bifrost 2.9.2 | +1.64 ms | 8.0 ms | +149.2 ms | +93.6 ms |
| Portkey 1.15.2 | +27.68 ms | 8.7 ms | +118.9 ms | +115.5 ms |
| LiteLLM Python 1.114.2 | +297.46 ms | 54.1 ms | +660.5 ms | +698.5 ms |

直连模拟服务商时，分块间隔的 p99 为 7.8 ms。每个流式会话经过每个网关都给出了有效的工具调用。

## 其他网关领先之处

- **内存：** LiteLLM Rust 在整个基准测试中从未超过 127 MB，且无需数据库。Kaeso 在整个基准测试中最高达到 156 MB，其 PostgreSQL 和 Valkey 另占 603 MB。
- **请求日志：** 将每个请求记录到 ClickHouse 时，Kaeso 每秒处理的请求少了 17%，其数据库占用 1,566 MB。

## 0.10.4、0.10.3 和 0.8.0，同一台机器

在本次测试中，Kaeso 0.8.0、0.10.3 和 0.10.4 各自作为独立网关，与其他网关在相同的随机顺序轮次中运行，因此各版本可以逐项对比，不受机器或时间先后的影响。只有两个版本的各轮结果互不重叠时，一步变化才算数：

| 版本 | 每秒请求数 | 开启请求日志 | 附加延迟 p50，1 / 4 / 16 个客户端 | 附加延迟 p99，16 个客户端 | 每个请求的 CPU | 内存峰值 |
| --- | --- | --- | --- | --- | --- | --- |
| Kaeso 0.10.4 | 5,660 | 4,684 | +0.85 / +0.60 / +0.57 ms | +1.37 ms | 351 µs | 153 + 603 MB |
| Kaeso 0.10.3 | 5,587 | 4,845 | +0.94 / +0.65 / +0.58 ms | +1.23 ms | 357 µs | 115 + 531 MB |
| Kaeso 0.8.0 | 5,387 | 4,740 | +0.78 / +0.59 / +0.57 ms | +1.31 ms | 371 µs | 140 + 599 MB |

- **0.10.3 到 0.10.4：** 开启请求日志时，每秒请求数少 3%，中位数 4,684 对 4,845；0.8.0 的各轮与两者都重叠。关闭请求日志时，0.10.4 满载时的内存峰值每一轮都更高：中位数 121 对 113 MB。其数据库的内存峰值也是如此，593 对 525 MB。0.10.4 这两项的各轮都与 0.8.0 重叠，0.10.3 在它自己的测试中达到过 164 MB 和 622 MB。
- **0.8.0 到 0.10.3：** 关闭请求日志时，0.10.3 的数据库内存峰值更低，中位数 525 对 559 MB。开启请求日志时，网关自身的内存峰值更高，中位数 274 对 229 MB。
- **这张表的其余各处**，各轮结果都有重叠，包括不开启请求日志时的每秒请求数。因此不开启请求日志时，各轮结果没有显示出 0.10.4 相对两者的每秒请求数变化。

各轮结果无法说明变化的原因。更早的 [0.10.3](https://kaeso.app/zh-CN/benchmarks/0.10.3)、[0.10.2](https://kaeso.app/zh-CN/benchmarks/0.10.2)、[0.8.0](https://kaeso.app/zh-CN/benchmarks/0.8.0)、[0.7.9](https://kaeso.app/zh-CN/benchmarks/0.7.9)、[0.7.5](https://kaeso.app/zh-CN/benchmarks/0.7.5)、[0.7.4](https://kaeso.app/zh-CN/benchmarks/0.7.4)、[0.7.3](https://kaeso.app/zh-CN/benchmarks/0.7.3)、[0.7.2](https://kaeso.app/zh-CN/benchmarks/0.7.2) 和 [0.7.0](https://kaeso.app/zh-CN/benchmarks/0.7.0) 测试运行在其他同型号机器上，连同脚本和原始结果仍然公开。Kaeso 自己的基准测试将每个版本与前一个版本对比，其报告位于 [logicplanes/kaeso-benchmarks](https://github.com/logicplanes/kaeso-benchmarks)。

## 每个网关做了什么

每个网关都按其项目的发布方式运行，对接使用 Anthropic Messages 格式的模拟服务商：

| 网关 | 每个请求检查的内容 | 保存的内容 |
| --- | --- | --- |
| Kaeso 0.10.4 | 项目的 [API 密钥](../console/api-keys.md)，以及项目允许的模型 | 用量存入 PostgreSQL；无请求日志 |
| Kaeso 0.10.4，开启请求日志 | 同上 | 用量存入 PostgreSQL，每个请求存入 ClickHouse |
| LiteLLM Rust，`main` 分支 `c88f817`，未发布 | 配置中的一个主密钥 | 不保存；无数据库 |
| LiteLLM Python 1.114.2 | 配置中的一个主密钥 | 不保存；无数据库 |
| Bifrost 2.9.2 | 不检查密钥 | 不保存；日志与存储均关闭 |
| Portkey 1.15.2 | 不检查密钥 | 不保存；日志关闭 |

## 测试方法

- **机器：** 一台 DigitalOcean CPU-Optimized c-4，4 个专用 vCPU（Intel Xeon Platinum 8280，2.7 GHz），8 GB 内存，Ubuntu 24.04 和 Docker，位于伦敦，2026 年 12 月 21 日。测试前关闭了其计划任务、软件包更新、snapd 和服务商的代理程序，也关闭了透明大页和交换。它的 Xeon 与 0.10.3 测试所用的（Platinum 8168）不同，也比 0.8.0 测试所用的（Platinum 8358）更旧。同样的 Kaeso 0.8.0 在这里每秒处理 5,387 个请求，在那里为 7,037 个，少了 23%。驱动程序直连模拟服务商时每秒约 26,900 个请求，那里约为 28,000 个；每个网关每秒处理的请求都少于那次测试。
- **核心：** 每个网关运行在 Docker 中，使用主机网络，固定在两个核心上。模拟服务商、负载驱动程序和 Kaeso 的数据库运行在另外两个核心上。
- **基准测试：**`BerriAI/ai-gateway-bench`，提交 `44365ca`，模拟服务商与驱动程序均未改动：`load-probe` 用于请求，`run_http_bench.py` 用于流式输出，`session_runner.py` 用于会话。
- **模拟服务商：** 20 ms 后发出首个 token，随后以 5 ms 的间隔发出 40 个 token。容量测试中立即应答。
- **负载：** 1、4、16 和 64 个客户端，每轮分别发送 1,000、2,000、4,000 和 16,000 个请求。
- **轮次：** 三轮，每轮网关顺序重新随机。每个网关都在一次形态相同的直连运行之后立即测量。
- **CPU 与内存：** 网关容器中的每个进程，每秒读取四次；其数据库同样读取。

各镜像按以下摘要运行：

```text
ghcr.io/logicplanes/kaeso-gateway:0.10.4@sha256:f64b005259ea96044871339cf51fb6153acc83d0cf332490cac361e76539b017
ghcr.io/logicplanes/kaeso-gateway:0.10.3@sha256:9b2d7a43c0ec89f8ee2c7861669be4f17a41527f617e89e836dabf5082f1c83c
ghcr.io/logicplanes/kaeso-gateway:0.8.0@sha256:978b1dd6444585c09cee954cf700dd596bc0d11bf60a1d2a3407b993b5046709
ghcr.io/berriai/litellm:v1.114.2@sha256:bbd6a42197374609fba9da8ca2e4a48d96cae2c60662d94ecd4627fe3481bec3
maximhq/bifrost:v2.9.2@sha256:1d0a243bf1d1c3e52c4673e0b8a0fca937774c3172e46023d1b5865cde76352e
portkeyai/gateway:1.15.2@sha256:97f094d9c8a764cbfaa2a7138c0017b247ca923bb06db1b4c13b7f8a33b5200d
```

LiteLLM Rust 尚无已发布的镜像。它由确定本次测试时 `BerriAI/litellm` 中 `main` 分支的最新提交 `c88f817` 使用 `rust:1.98.0` 构建。它在这里每秒处理 1,061 个请求，在 0.10.3 测试中为 695 个。在同一台机器上的一次附带测试中，0.10.3 测试所用的提交 `a4a4cc5` 每秒处理 1,026 个请求，而 `c88f817` 为 1,021 个；因此这一上升来自这台机器。该附带测试的结果在原始数据中。

> [!IMPORTANT]
> 这次基准测试由 Kaeso 的作者在一台机器上完成。BerriAI 称其自己公布的结果为单机且由厂商测试，这里同样如此。在依赖这些结果之前，请自行复测。

## 自己运行

使用一台全新的四核 Ubuntu 24.04 机器，并以 root 身份运行。安装脚本会安装 Docker，按相同提交构建基准测试和 LiteLLM Rust，并按摘要拉取每个镜像：

```bash
curl -fsSLO https://kaeso.app/benchmarks/runs/0.10.4/harness.tar.gz
tar -xzf harness.tar.gz
bash kaeso-gateway-bench/setup.sh
cd /root
ai-gateway-bench/.venv/bin/python run.py
ai-gateway-bench/.venv/bin/python run_capacity.py
```

所有网关跑完三轮约需一个半小时，容量测试另需 15 分钟。结果保存在 `/root/out` 和 `/root/cap` 中。每个 Kaeso 版本都是一个独立网关，即 `kaeso-0.10.4`、`kaeso-logs-0.10.4` 等；在 `run.py` 后写上网关名称即可只测试这些网关。绝对数值因机器而异，请比较同一次运行中测得的网关。

## 下一步

- [系统要求](requirements.md)：按预期流量规划服务器。
- [多个网关](scaling.md)：一个网关不够时运行更多网关。
- [网关基准测试](../development/benchmark.md)：单独测量 Kaeso 在流式回复、断开连接和慢速应用下的表现。
