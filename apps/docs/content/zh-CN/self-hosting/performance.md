---
title: 性能
description: 了解在 BerriAI 的基准测试中，Kaeso 与 LiteLLM、Bifrost 和 Portkey 相比增加了多少时间、CPU 和内存。
order: 17
---

Kaeso 0.10.2 在 [ai-gateway-bench](https://github.com/BerriAI/ai-gateway-bench) 上运行，这是 LiteLLM 背后的公司 BerriAI 发布的基准测试。LiteLLM、Bifrost 和 Portkey 在同一台机器上一同运行，Kaeso 0.8.0、0.8.1、0.9.0、0.10.0 和 0.10.1 也是如此。您可以用这些数字来规划服务器，并将 Kaeso 与您现在运行的网关进行比较。[kaeso.app/benchmarks](https://kaeso.app/zh-CN/benchmarks) 以图表展示这些数字，并保留每一次测试及其脚本和原始结果。

每个数字都是三轮的中位数。基准测试的模拟服务商代替了模型服务商，因此这些数字反映的是网关本身的开销，而不是模型的开销。

## 容量

这些数字来自 64 个客户端对一个立即应答的模拟服务商发起请求，每个网关都运行在相同的两个专用核心上。同一驱动程序直连模拟服务商约可达每秒 24,100 个请求，因此每个网关都运行在它自身的极限：

| 网关 | 每秒请求数 | 延迟 p50 / p99 | 每个请求的 CPU | 内存峰值 |
| --- | --- | --- | --- | --- |
| Kaeso 0.10.2 | 5,069 | 12.4 / 19.8 ms | 393 µs | 118 + 577 MB |
| Kaeso 0.10.2，开启请求日志 | 4,148 | 15.0 / 28.0 ms | 475 µs | 239 + 1,513 MB |
| LiteLLM Rust，`main` 分支 `f1b9727` | 698 | 90.4 / 160.8 ms | 2,851 µs | 122 MB |
| Bifrost 2.9.1 | 2,098 | 28.0 / 66.6 ms | 948 µs | 444 MB |
| Portkey 1.15.2 | 643 | 96.4 / 151.7 ms | 1,758 µs | 302 MB |
| LiteLLM Python 1.114.0 | 42 | 1,708.3 / 2,140.6 ms | 24,033 µs | 947 MB |

每个请求的 CPU 只计网关本身。Kaeso 的内存是网关加上其数据库的内存：PostgreSQL 和 Valkey，开启请求日志时还包括 ClickHouse。其他网关运行时没有数据库。[kaeso.app/benchmarks](https://kaeso.app/benchmarks) 展示每一轮的范围。

## 附加延迟

附加延迟是请求经过网关的时间减去同一请求直连模拟服务商的时间。模拟服务商约 22 ms 应答，与快速的服务商相当。每个单元格为 p50 / p99：

| 网关 | 1 个客户端 | 4 个客户端 | 16 个客户端 |
| --- | --- | --- | --- |
| Kaeso 0.10.2 | +0.89 / +1.49 ms | +0.89 / +1.69 ms | +0.68 / +1.37 ms |
| Kaeso 0.10.2，开启请求日志 | +0.91 / +2.63 ms | +0.64 / +2.65 ms | +0.54 / +2.02 ms |
| LiteLLM Rust，`main` 分支 `f1b9727` | +2.50 / +3.37 ms | +4.58 / +8.58 ms | +6.3 / +17.9 ms |
| Bifrost 2.9.1 | +1.37 / +1.67 ms | +1.46 / +3.10 ms | +0.85 / +4.63 ms |
| Portkey 1.15.2 | +2.46 / +5.48 ms | +1.64 / +9.57 ms | +5.1 / +25.3 ms |
| LiteLLM Python 1.114.0 | +23.4 / +29.2 ms | +71.0 / +90.2 ms | +349 / +435 ms |

没有 64 个客户端的数据。在这一负载下，模拟服务商和驱动程序共用两个核心，上限约为每秒 2,900 个请求。此时减去直连运行会低估每个网关的耗时；这一负载改由容量表衡量。

## 流式输出与智能体会话

流式测试在 16 个客户端下发送 200 个流式请求。会话测试回放一个录制的 Claude Code 会话和一个录制的 Codex 会话，各 30 轮。会话的附加时间是经过网关的总时长减去直连的总时长：

| 网关 | 首个 Token 的附加时间 | 分块间隔 p99 | Claude Code 会话 | Codex 会话 |
| --- | --- | --- | --- | --- |
| Kaeso 0.10.2 | +1.14 ms | 8.4 ms | +53.5 ms | +50.8 ms |
| Kaeso 0.10.2，开启请求日志 | +1.33 ms | 9.0 ms | +62.7 ms | +62.6 ms |
| LiteLLM Rust，`main` 分支 `f1b9727` | +2.33 ms | 39.8 ms | +112.7 ms | +105.6 ms |
| Bifrost 2.9.1 | +2.00 ms | 8.6 ms | +160.2 ms | +115.5 ms |
| Portkey 1.15.2 | +28.14 ms | 9.3 ms | +130.4 ms | +141.0 ms |
| LiteLLM Python 1.114.0 | +412.67 ms | 67.8 ms | +742.3 ms | +719.1 ms |

直连模拟服务商时，分块间隔的 p99 为 8.1 ms。每个流式会话经过每个网关都给出了有效的工具调用。

## 其他网关领先之处

- **内存：** LiteLLM Rust 从未超过 122 MB，且无需数据库。Kaeso 最高达到 144 MB，其 PostgreSQL 和 Valkey 另占 577 MB。
- **请求日志：** 将每个请求记录到 ClickHouse 时，Kaeso 每秒处理的请求少了 18%，其数据库占用 1,513 MB。

## 0.8.0 以来的所有版本，同一台机器

在本次测试中，Kaeso 0.8.0、0.8.1、0.9.0、0.10.0、0.10.1 和 0.10.2 各自作为独立网关，与其他网关在相同的随机顺序轮次中运行，因此各版本可以逐项对比，不受机器或时间先后的影响。只有两个版本的各轮结果互不重叠时，一步变化才算数：

| 版本 | 每秒请求数 | 开启请求日志 | 附加延迟 p50，1 / 4 / 16 个客户端 | 附加延迟 p99，16 个客户端 | 每个请求的 CPU | 内存峰值 |
| --- | --- | --- | --- | --- | --- | --- |
| Kaeso 0.10.2 | 5,069 | 4,148 | +0.89 / +0.89 / +0.68 ms | +1.37 ms | 393 µs | 118 + 577 MB |
| Kaeso 0.10.1 | 5,189 | 4,180 | +0.89 / +0.94 / +0.51 ms | +1.42 ms | 384 µs | 116 + 573 MB |
| Kaeso 0.10.0 | 5,115 | 4,171 | +0.92 / +0.82 / +0.67 ms | +1.71 ms | 389 µs | 126 + 584 MB |
| Kaeso 0.9.0 | 5,069 | 4,057 | +0.96 / +0.87 / +0.72 ms | +2.11 ms | 391 µs | 151 + 588 MB |
| Kaeso 0.8.1 | 5,201 | 4,133 | +0.95 / +0.88 / +0.72 ms | +1.85 ms | 383 µs | 120 + 555 MB |
| Kaeso 0.8.0 | 5,215 | 4,186 | +0.91 / +0.87 / +0.79 ms | +1.54 ms | 383 µs | 125 + 545 MB |

- **0.10.0 到 0.10.1：** 1 个客户端时的中位数更低，+0.89 对 +0.92 ms。
- **其他每一步：** 每对版本的各轮结果在每一列都有重叠，包括开启和不开启请求日志时的容量，因此本次测试显示从 0.8.0 到 0.10.2 没有其他变化。

各轮结果无法说明变化的原因。更早的 [0.8.0](https://kaeso.app/zh-CN/benchmarks/0.8.0)、[0.7.9](https://kaeso.app/zh-CN/benchmarks/0.7.9)、[0.7.5](https://kaeso.app/zh-CN/benchmarks/0.7.5)、[0.7.4](https://kaeso.app/zh-CN/benchmarks/0.7.4)、[0.7.3](https://kaeso.app/zh-CN/benchmarks/0.7.3)、[0.7.2](https://kaeso.app/zh-CN/benchmarks/0.7.2) 和 [0.7.0](https://kaeso.app/zh-CN/benchmarks/0.7.0) 测试运行在其他同型号机器上，连同脚本和原始结果仍然公开。Kaeso 自己的基准测试将每个版本与前一个版本对比，其报告位于 [logicplanes/kaeso-benchmarks](https://github.com/logicplanes/kaeso-benchmarks)。

## 每个网关做了什么

每个网关都按其项目的发布方式运行，对接使用 Anthropic Messages 格式的模拟服务商：

| 网关 | 每个请求检查的内容 | 保存的内容 |
| --- | --- | --- |
| Kaeso 0.10.2 | 项目的 [API 密钥](../console/api-keys.md)，以及项目允许的模型 | 用量存入 PostgreSQL；无请求日志 |
| Kaeso 0.10.2，开启请求日志 | 同上 | 用量存入 PostgreSQL，每个请求存入 ClickHouse |
| LiteLLM Rust，`main` 分支 `f1b9727`，未发布 | 配置中的一个主密钥 | 不保存；无数据库 |
| LiteLLM Python 1.114.0 | 配置中的一个主密钥 | 不保存；无数据库 |
| Bifrost 2.9.1 | 不检查密钥 | 不保存；日志与存储均关闭 |
| Portkey 1.15.2 | 不检查密钥 | 不保存；日志关闭 |

## 测试方法

- **机器：** 一台 DigitalOcean CPU-Optimized c-4，4 个专用 vCPU（Intel Xeon Platinum 8168，2.7 GHz），8 GB 内存，Ubuntu 24.04 和 Docker，位于伦敦，2026 年 12 月 17 日。测试前关闭了其计划任务、软件包更新、snapd 和服务商的代理程序，也关闭了透明大页和交换。它的 Xeon 比 0.8.0 测试所用的（Platinum 8358）更旧：同样的 Kaeso 0.8.0 在这里每秒处理 5,215 个请求，在那里为 7,037 个，少了约四分之一；驱动程序直连模拟服务商时每秒约 24,100 个请求，那里约为 28,000 个，因此每个网关的数字都低于那次测试。
- **核心：** 每个网关运行在 Docker 中，使用主机网络，固定在两个核心上。模拟服务商、负载驱动程序和 Kaeso 的数据库运行在另外两个核心上。
- **基准测试：**`BerriAI/ai-gateway-bench`，提交 `44365ca`，模拟服务商与驱动程序均未改动：`load-probe` 用于请求，`run_http_bench.py` 用于流式输出，`session_runner.py` 用于会话。
- **模拟服务商：** 20 ms 后发出首个 token，随后以 5 ms 的间隔发出 40 个 token。容量测试中立即应答。
- **负载：** 1、4、16 和 64 个客户端，每轮分别发送 1,000、2,000、4,000 和 16,000 个请求。
- **轮次：** 三轮，每轮网关顺序重新随机。每个网关都在一次形态相同的直连运行之后立即测量。
- **CPU 与内存：** 网关容器中的每个进程，每秒读取四次；其数据库同样读取。

各镜像按以下摘要运行：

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

LiteLLM Rust 尚无已发布的镜像。它由确定本次测试时 `BerriAI/litellm` 中 `main` 分支的最新提交 `f1b9727` 使用 `rust:1.98.0` 构建。它在这里每秒处理 698 个请求，在 0.8.0 测试中为 1,264 个。在同一台机器上的一次附带测试中，0.8.0 测试所用的提交 `197ede8` 每秒处理 705 个请求，而 `f1b9727` 为 681 个；因此这一下降几乎全部来自这台机器。该附带测试的结果在原始数据中。

> [!IMPORTANT]
> 这次基准测试由 Kaeso 的作者在一台机器上完成。BerriAI 称其自己公布的结果为单机且由厂商测试，这里同样如此。在依赖这些结果之前，请自行复测。

## 自己运行

使用一台全新的四核 Ubuntu 24.04 机器，并以 root 身份运行。安装脚本会安装 Docker，按相同提交构建基准测试和 LiteLLM Rust，并按摘要拉取每个镜像：

```bash
curl -fsSLO https://kaeso.app/benchmarks/runs/0.10.2/harness.tar.gz
tar -xzf harness.tar.gz
bash kaeso-gateway-bench/setup.sh
cd /root
ai-gateway-bench/.venv/bin/python run.py
ai-gateway-bench/.venv/bin/python run_capacity.py
```

所有网关跑完三轮约需两小时十五分钟，容量测试另需 25 分钟。结果保存在 `/root/out` 和 `/root/cap` 中。每个 Kaeso 版本都是一个独立网关，即 `kaeso-0.10.2`、`kaeso-logs-0.10.2` 等；在 `run.py` 后写上网关名称即可只测试这些网关。绝对数值因机器而异，请比较同一次运行中测得的网关。

## 下一步

- [系统要求](requirements.md)：按预期流量规划服务器。
- [多个网关](scaling.md)：一个网关不够时运行更多网关。
- [网关基准测试](../development/benchmark.md)：单独测量 Kaeso 在流式回复、断开连接和慢速应用下的表现。
