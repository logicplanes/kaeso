---
title: 网关基准测试
description: 测量 Kaeso 在流式回复、断开连接和慢速应用下增加的时间和内存，并读懂每个数字的含义。
order: 5
---

基准测试让完整的网关运行在真实客户端和模拟服务商之间，因此每个数字只反映 Kaeso 自身。先启动[开发栈](stack.md)，然后以完整规模运行所有场景：

```bash
cargo run --release -p kaeso-bench
```

它会打印一张表格，并写出 `target/bench/report.md`、`target/bench/report.json` 以及网关日志 `target/bench/gateway.log`。

## 工作原理

基准测试在开发栈上创建全新的数据库，启动 `kaeso-testkit` 中的模拟服务商，并在独立进程中启动网关。客户端和模拟服务商共用基准测试的进程。每个请求在网关两侧都经过真实的套接字：

```mermaid
flowchart TD
  accTitle: 基准测试的进程
  accDescr: 客户端通过 TCP 向网关发送请求；网关在独立进程中运行，使用开发数据库，并通过 TCP 调用模拟服务商。客户端和模拟服务商运行在基准测试的进程中。
  clients[客户端]:::outside -- TCP --> gateway[网关进程<br>kaeso-bench gateway]:::accent
  gateway -- TCP --> mock[模拟服务商]:::outside
  gateway --> data[(PostgreSQL<br>ClickHouse<br>Valkey)]
```

- **网关**的运行方式与 `kaeso-instance serve` 相同，使用同样的路由、连接处理、限额、请求日志和指标。每个场景开始前它都会换成一个全新的进程，并用 50 个请求和 8 个流预热。
- **请求路径**是大多数应用走的那条：客户端以 OpenAI Chat Completions 格式为 `gpt-6-luna` 调用 `POST /v1/chat/completions`。Kaeso 把每个请求转换为 OpenAI Responses 格式发给模拟服务商，再把每个回复转换回来。
- **模拟服务商**立即写出回复的第一个数据块，之后按固定间隔写出其余数据块，默认间隔为 100 ms。每个数据块含四个 token，即每个流每秒 40 个 token。
- **客户端**为每个流打开一个连接，同时最多打开 100 个。它们以重置方式关闭连接，这样运行数千个流也不会耗尽本地端口。

## 运行

以下选项用于选择场景及其规模；不指定时，运行所有场景并使用默认值：

| 选项 | 默认值 | 设置 |
| --- | --- | --- |
| `--scenarios` | 全部 | 要运行的场景，以逗号分隔：`baseline`、`streams`、`cancellation`、`slow-clients`、`mixed`、`portal`、`agent`、`masking` |
| `--baseline-requests`、`--baseline-concurrency` | 20,000、64 | 基线中的非流式请求数，以及承载它们的连接数 |
| `--streams` | 100、1,000、2,500、5,000 | 并发流的数量，每个数量运行一次 |
| `--gap-ms`、`--chunks` | 100、100 | 模拟服务商两个数据块之间的间隔，以及每个流的数据块数 |
| `--cancel-streams`、`--cancel-share` | 1,000、0.3 | 取消场景中的流数，以及其中断开连接的比例 |
| `--slow-streams`、`--slow-share` | 1,000、0.1 | 慢速客户端场景中的流数，以及其中慢速读取的比例 |
| `--slow-read-every-ms` | 从不 | 慢速客户端在第一个数据块之后多久读取一次 |
| `--idle-timeout-ms` | 5,000 | 网关的 `KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT` |
| `--mixed-streams` | 1,000 | 混合场景中的流数 |
| `--opening` | 100 | 客户端同时打开的流数 |
| `--agent-requests`、`--agent-paced-requests`、`--agent-every-ms` | 300、300、250 | 智能体场景中连续发送和按节奏发送的流数，以及相邻两个按节奏发送的流之间的毫秒数 |
| `--agent-paused-requests`、`--agent-pause-ms` | 15、31,000 | 智能体场景中各在一次停顿之后发送的流数，以及该停顿的毫秒数 |
| `--gateway` | 内置的网关 | 改为测量一个已构建的 `kaeso-instance`；`--gateway-commit` 和 `--gateway-profile` 在报告中说明它由什么构建 |
| `--smoke` | 关闭 | 使用 CI 运行时的小规模 |
| `--out` | `target/bench` | 报告和日志的输出位置 |

例如，测量 2,000 个流、每 10 ms 一个数据块：

```bash
cargo run --release -p kaeso-bench -- \
  --scenarios streams --streams 2000 --gap-ms 10
```

每个流在客户端占用一个套接字，在网关占用两个，在模拟服务商占用一个。运行 5,000 个流之前，先提高打开文件数的上限：

```bash
ulimit -n 65536
```

要测量已经构建好的网关（例如某个版本镜像中的程序），而不是基准测试内置的网关，请用 `--gateway` 指定它。此时 `--no-default-features` 会去掉内置的网关，使构建时间大大缩短：

```bash
cargo run --release -p kaeso-bench --no-default-features -- \
  --gateway ./kaeso-instance
```

## 场景

每个场景都从一个全新的网关开始：

- **基线。** 客户端以网关能应答的最快速度发送非流式请求，随后将相同的请求直接发送给模拟服务商。
- **并发流。** 客户端按每个数量打开流，读取每个数据块后关闭。从所有流都已打开起，到第一个流结束为止，旁边每 20 ms 打开一个单独的短流。同样的流也会在没有 Kaeso 的情况下直接对模拟服务商运行一次。
- **取消。** 一部分流在流的五分之一到五分之四之间的某处断开连接。它们在模拟服务商处的流永远不会自行结束，因此每次断开连接都有一个服务商请求需要关闭。其余的流读到结束。
- **慢速客户端。** 一部分客户端以很小的接收缓冲区读取第一个数据块后就停止读取，而模拟服务商每毫秒写出一个 4 KiB 的文本增量，永不结束。它们使用第二个不记录内容的项目，因此网关的内存反映的是它为这些客户端缓冲的数据，而不是它为日志保留的回复。其余客户端正常读取。
- **混合。** 流、断开连接和慢速客户端同时进行，旁边还有以网关能应答的最快速度发送的非流式请求。
- **MCP 门户。** 50 次预热调用之后，客户端在 10 秒内通过 8 个连接（`--smoke` 时为 1 秒、2 个连接），经由项目的 [MCP 门户](../concepts/mcp-portal.md)调用模拟 MCP 服务器的一个只读工具。它报告每秒调用数、Kaeso 的耗时、MCP 服务器的耗时以及网关每次调用的 CPU。
- **智能体会话。** 一个客户端在同一个连接上逐个发送编程智能体一次会话中的流。每个请求约 50 KB，采用 Anthropic Messages 格式：一段系统提示词、24 个带模式的工具定义，以及由工具调用及其结果组成的对话。请求的是一个别名，其路由只有一步，即模拟服务商的 OpenAI Responses 模型，所在项目记录内容。这些流先连续发送，然后每 250 ms 发送一个，持续时间超过 Kaeso 重新加载项目设置前的 30 秒，最后每个流都在一次更长的停顿之后发送。最后连续发送 Codex 会话中靠后的一轮：约 3 MB，采用 OpenAI Responses 格式，包含指令、24 个工具，以及 600 轮推理、函数调用及其输出，发往模拟服务商的 Anthropic Messages 模型。
- **内置规则。** [内置规则](../console/guardrails.md#内置规则)将每个检测器设为遮盖，遮盖约 16 MiB（`--smoke` 时为 1 MiB）类似智能体的文本中的值，每行都含有一个电子邮件地址、一个电话号码、一个密钥和一个 IP 地址。同一个请求分别通过启用规则的项目和没有规则的项目各发送三次。两者中 Kaeso 自身用时的中位数之差就是规则所需的时间，以时间和每秒 MiB 数报告。每个值都必须以占位符的形式到达模拟服务商。

## 读懂数字

每个时间都以一次运行中所有请求或数据块的百分位数给出：

| 数字 | 含义 |
| --- | --- |
| Requests/s | 网关每秒应答的非流式请求数，包含模拟服务商的时间 |
| Overhead | Kaeso 调用服务商之前自身花费的时间，取自 [`server-timing` 响应头](../api/replies.md#响应头)中的 `kaeso` 项。从请求到达 Kaeso 的处理程序时开始计时，不含客户端发送请求体的时间 |
| Added latency | 客户端经由 Kaeso 完成非流式请求时间的某个百分位数，减去以同样多的连接直接向模拟服务商发送相同请求时的同一百分位数。这是经由 Kaeso 调用服务商所增加的时间，包含多出的一段连接 |
| Latency | 客户端完成一个非流式请求的时间 |
| Gateway CPU per request | 网关进程在基准测试期间使用的 CPU 时间（用户态与内核态），除以其请求数，包含其后台工作。这是每个请求在运行 Kaeso 的机器上的开销，不含客户端和模拟服务商 |
| Added time to first byte | 客户端收到第一个数据块的时间，减去服务商作出应答的时间，即 `server-timing` 中的 `upstream` 项。其中包含开销、Kaeso 处理第一个数据块的工作以及多出的一段连接。**All open** 针对在其他流全部打开期间单独打开的流：即网关服务这么多流时，一个新流要等多久。**Opening** 针对这些流本身，它们同时打开：此时机器短暂满载，它们主要在互相等待，并等待客户端和模拟服务商，因此这个数值在各次运行之间相差很大 |
| Machine busy, all open | 从所有流都已打开起，到第一个流结束为止，机器的 CPU 时间中非空闲部分所占的比例，包含客户端、模拟服务商和数据库。接近 100 % 时，工作需要等待处理器，Added time to first byte 显示的就是等待的时长。只有 Linux 提供这个数值 |
| Gateway CPU per stream | 以某个流数量运行期间网关进程使用的 CPU 时间，除以这些流的数量。旁边单独打开的新流也计算在内，因此流较少时数值更高 |
| Added chunk gap | 经过 Kaeso 时客户端两次读取之间间隔的某个百分位数，减去仅有模拟服务商时的同一百分位数。数值在零附近表示 Kaeso 没有在数据块之间增加延迟 |
| Gateway memory | 从操作系统读取的网关进程常驻内存：预热之后、峰值时，以及打开流最多时 |
| Per open stream | 打开流最多时的内存减去预热之后的内存，再除以当时打开的流数 |
| Disconnect to upstream closed | 从客户端重置连接，到模拟服务商看到其流关闭的时间 |
| Ended after the last read | 从慢速客户端最后一次读取，到模拟服务商看到其流关闭的时间。它等于空闲超时，加上模拟服务商填满套接字和 Kaeso 队列所需的片刻 |
| Logged as client_stalled | 停滞的流，由 `kaeso_stream_failures_total{kind="client_stalled"}` 计数 |
| Growth per stream | 峰值内存减去预热之后的内存，再除以该场景的流数 |
| Left open | 场景结束后模拟服务商仍然打开的流 |

智能体会话分别报告三种发送方式的开销，靠后的一轮单独成表。这一轮的开销主要是解码 Responses 请求并将其转换为 Anthropic Messages，因此它显示了数兆字节的请求体的成本。连续发送时，请求需要的一切都在内存中，因此这个数字就是处理请求本身的工作：检查、解码和转换 50 KB。按节奏发送时，部分请求会遇到正在重新加载的条目。停顿之后，所有条目都已超过 30 秒；由于会话在过去一小时内用过它们，Kaeso 已在后台重新加载每个条目，因此这一行反映的是智能体停顿之后第一个请求的开销。停顿达到一天时，或在使用许多项目的安装上停顿超过一小时时（该场景不会等待这么久），条目已经过期，第一个请求要等待 PostgreSQL 和 Valkey。模拟服务商的密钥是 API 密钥：该场景不涵盖需要登录并续期令牌的服务商账户。

如果网关保留停滞应用未读取的所有内容，它会在空闲超时之前随模拟服务商的数据块不断增长。这会表现为每个流的增长远高于没有慢速客户端时每个打开流的内存。

报告还会写明 Kaeso 的版本、提交和构建方式，机器的 CPU、核心数和内存，以及每个参数。请比较同一台机器上用发布构建跑出的结果：客户端和模拟服务商与网关在同一台机器上争用 CPU。

## 检查

只要有一项检查失败，这次运行就失败，命令以错误退出。这些检查只关乎正确性，从不涉及时间：

- 每个请求和每个流都已完成，包括单独打开的新流；断开连接或停止读取的除外。
- 每次断开连接都以流关闭的形式到达模拟服务商。
- 每个停滞的流都已结束，Kaeso 把每一个都记录为 `client_stalled`。
- 在部分客户端停止读取期间，网关内存每个流的增长少于 1 MiB。
- 任何场景结束后，模拟服务商都没有仍然打开的流。
- 每次经由 MCP 门户的工具调用都到达了 MCP 服务器。
- 内置规则找到了放入其文本中的每个值。

`cargo coverage-gateway` 会以 `--smoke` 运行基准测试（`crates/kaeso-bench/tests/smoke.rs`），因此网关的每次变更都会让 CI 以小规模运行每个场景。

## 比较两个构建

`compare` 将两个已构建的网关相互比较，例如一个包含某项改动，一个不包含。它在全新的数据库上逐轮以打乱的顺序运行两者，分别在请求日志关闭、开启，以及通过 TLS 连接服务商的情况下测量：

```bash
cargo run --release -p kaeso-bench --no-default-features -- compare \
  --baseline ./before/kaeso-instance --candidate ./after/kaeso-instance \
  --rounds 10 --out target/compare
```

输出文件夹中的 `compare.md` 和 `compare.json` 针对每种设置列出：64 个客户端时的每秒请求数和每个请求的 CPU 时间、16 个客户端时 Kaeso 在中位数和第 99 百分位增加的时间、每种请求的 CPU 时间，以及内存峰值。每项差异都是各轮的平均值，并附 99% 区间；区间包含零时，不算差异。`--gateway-cpus 0,1` 让网关使用自己的 CPU；`--expect-faster` 要求候选构建在每种设置下、64 个客户端时每个请求的 CPU 时间都更少，并且没有任何一种请求在三种设置下都更多，否则失败。每晚的 **Gateway trial** 就用这种方式比较使用[录制的性能配置文件](releasing.md#网关的性能配置文件)构建的网关。

## 版本基准测试

稳定版本可以与它之前的稳定版本进行基准测试对比，由维护者决定测量哪些版本。测试运行在一台为本次运行创建、结束后销毁的 DigitalOcean Droplet 上。结果位于 [kaeso-benchmarks](https://github.com/logicplanes/kaeso-benchmarks) 仓库：每个测量过的版本的 `X.Y.Z/benchmark.json` 和 `X.Y.Z/benchmark.md`，以及其 README 中列出这些版本的表格。

```mermaid
sequenceDiagram
  accTitle: 版本基准测试
  accDescr: 维护者通过 DigitalOcean API 创建一台 Droplet，通过 SSH 在上面运行基准测试，取回结果，销毁 Droplet，并把结果提交到 kaeso-benchmarks 仓库。
  participant maintainer as 维护者
  participant api as DigitalOcean API
  participant droplet as Droplet
  participant results as kaeso-benchmarks
  maintainer->>api: 用本次运行的公钥创建 Droplet
  maintainer->>droplet: SSH：克隆版本的标签，运行 scripts/benchmark/run.sh
  droplet-->>maintainer: benchmark.json 和 benchmark.md
  maintainer->>api: 销毁 Droplet 并确认它已不存在
  maintainer->>results: 提交结果和索引
```

### 各部分在哪里运行

- **运行**由维护者的一台服务器驱动，而不是 GitHub Actions，因此 Release 运行从不需要等待它，任何工作流也接触不到 DigitalOcean 令牌。每次运行都有自己的 SSH 密钥对和主机密钥；主机密钥是固定的，并且只有这台服务器的地址可以通过 SSH 访问 Droplet。
- **Droplet** 是运行 Ubuntu 24.04（`ubuntu-24-04-x64`）的 `c-4`，有 4 个专用 CPU 和 8 GB 内存，每个版本都相同；`benchmark.json` 记录了它所在的区域。它不持有任何机密。它克隆新版本的标签并运行 `scripts/benchmark/run.sh`，后者轮流测量两个版本，各三次：A B B A A B，这样不会总是同一个版本先运行。每次运行都使用开发栈上全新的数据库。
- **测量对象**是人们实际安装的网关：每个版本已发布的 `kaeso-gateway` 镜像，按机器的架构选取，并以其 `release.json` 中列出的摘要为准。程序从镜像中取出，在容器中与客户端和模拟服务商一起运行。
- **两个版本由同一个 `kaeso-bench` 驱动**，它从新版本的标签构建，因此两个版本使用的客户端和模拟服务商完全相同。
- **清理**：无论运行以何种方式结束，Droplet 都会在结束时被销毁，并确认它已不存在。运行结束后仍然存在的 Droplet 会在 12 小时后自行关机。

### 自己运行

`scripts/benchmark/run.sh` 可在任何 Ubuntu 24.04 机器上运行同样的基准测试，不需要 GitHub 令牌。在全新机器上以 root 运行时，它会先安装所需的软件：

```bash
sudo scripts/benchmark/run.sh --version 1.4.0 --baseline 1.3.2 --out /var/tmp/bench-out
```

它把 `benchmark.json`、`benchmark.md`、计划、机器信息以及每次运行的报告写入输出目录。在第一轮之前，它会以小规模试运行每个版本；如果某个版本无法测量或未通过某项检查，就输出其日志的末尾并停止。0.7.0 及以后的版本可以测量；更早的版本缺少基准测试要设置的内置规则。如果任一版本没有计入的运行，它会以错误退出。省略 `--baseline` 则与前一个版本对比。`--smoke` 用 CI 使用的规模在几分钟内检查这套工具；`--rounds` 设置每个版本的运行次数，默认为 3。

### 读懂报告

报告的表格为每个场景给出每个版本三次运行的中位数、括号中的最低值和最高值，以及变化。变化同时满足以下三个条件时就是回退：

- 差了 10 % 以上。
- 新版本的每次运行都比前一个版本的每次运行差。
- 两个中位数之间的差距大于任一版本自身各次运行之间的差距。

报告会列出每项回退。

**机器满载时不判定首字节。** 所有流都打开期间，如果机器在两个版本下都至少有 95 % 的时间处于忙碌状态，Added time to first byte 显示的就是工作等待处理器的时长，同一版本的各次运行之间最多相差三倍。此时该行在判定的位置写着 **machine full, not judged**。两个数值和变化仍然保留，**Machine busy, all open** 显示负载。如果只有一个版本占满机器，仍会对它作出判定；如果某个版本需要更多 CPU 时间，则会体现在 **Gateway CPU per stream** 中，这个数值在满载的机器上也保持稳定。

绝对数字取决于 Droplet 落在哪台宿主机上。请在同一份报告内对比两个版本：它们在同一台机器上、同一个小时内轮流运行。报告列出 CPU 型号、内核、Docker 版本、Droplet 的规格、区域和镜像，以及两个提交。

**从 0.10.7 起，报告测量的是已发布的镜像。** 更早的报告测量的是从各标签构建并内置在 `kaeso-bench` 中的网关，其编译器设置与镜像不同，并且扫描内置规则的文本时不经过网关。请在同一份报告内比较两个版本，不要把从较早报告到较晚报告的差异当作 Kaeso 的变化。报告列出两个镜像以及 `kaeso-bench` 的提交。

**0.11.8 之后的报告在所有流都打开时测量新流。** 在 0.11.8 及之前，**Added time to first byte** 是所有流同时打开时这些流自身的用时。同一版本的各次运行之间，它相差约四分之一，而且回退不必大于这样的差距。请不要把旧数字与 **Added time to first byte p50, all open** 比较。

**0.12.0 之后的报告只在机器有余量时判定首字节。** 0.12.0 的报告把 5,000 个流时的首字节列为回退，而在一台两个版本都会占满的机器上又运行 22 轮之后，这一结论没有得到证实。此后还会以 2,500 个流运行，此时机器有余量；报告也会显示机器的忙碌程度，以及每个流所用的 CPU 时间。两个版本都占满机器时，首字节仍会列出，但不作判定。更早的报告保持原样。

如果一次运行的网关给出的版本与其发布版本不符，这次运行不计入。未通过某项检查的运行保留其数字，报告在 **Runs with problems** 下列出该检查。

## 下一步

- [测试](testing.md)：运行变更必须通过的每一项检查。
- [性能](../self-hosting/performance.md)：在 BerriAI 的基准测试中比较 Kaeso 与 LiteLLM、Bifrost 和 Portkey。
- [健康状态和指标](../self-hosting/monitoring.md)：在运行中的实例上观察 Kaeso 的开销。
- [请求流程](../concepts/request-flow.md#失败的流)：了解 Kaeso 如何结束失败或停滞的流。
