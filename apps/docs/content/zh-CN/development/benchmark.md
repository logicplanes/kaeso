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
- **请求路径**是大多数应用走的那条：客户端以 OpenAI Chat Completions 格式为 `gpt-4o` 调用 `POST /v1/chat/completions`。Kaeso 把每个请求转换为 OpenAI Responses 格式发给模拟服务商，再把每个回复转换回来。
- **模拟服务商**立即写出回复的第一个数据块，之后按固定间隔写出其余数据块，默认间隔为 100 ms。每个数据块含四个 token，即每个流每秒 40 个 token。
- **客户端**为每个流打开一个连接，同时最多打开 100 个。它们以重置方式关闭连接，这样运行数千个流也不会耗尽本地端口。

## 运行

以下选项用于选择场景及其规模；不指定时，运行所有场景并使用默认值：

| 选项 | 默认值 | 设置 |
| --- | --- | --- |
| `--scenarios` | 全部 | 要运行的场景，以逗号分隔：`baseline`、`streams`、`cancellation`、`slow-clients`、`mixed`、`portal`、`agent`、`masking` |
| `--baseline-requests`、`--baseline-concurrency` | 20,000、64 | 基线中的非流式请求数，以及承载它们的连接数 |
| `--streams` | 100、1,000、5,000 | 并发流的数量，每个数量运行一次 |
| `--gap-ms`、`--chunks` | 100、100 | 模拟服务商两个数据块之间的间隔，以及每个流的数据块数 |
| `--cancel-streams`、`--cancel-share` | 1,000、0.3 | 取消场景中的流数，以及其中断开连接的比例 |
| `--slow-streams`、`--slow-share` | 1,000、0.1 | 慢速客户端场景中的流数，以及其中慢速读取的比例 |
| `--slow-read-every-ms` | 从不 | 慢速客户端在第一个数据块之后多久读取一次 |
| `--idle-timeout-ms` | 5,000 | 网关的 `KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT` |
| `--mixed-streams` | 1,000 | 混合场景中的流数 |
| `--opening` | 100 | 客户端同时打开的流数 |
| `--agent-requests`、`--agent-paced-requests`、`--agent-every-ms` | 300、300、250 | 智能体场景中连续发送和按节奏发送的流数，以及相邻两个按节奏发送的流之间的毫秒数 |
| `--agent-paused-requests`、`--agent-pause-ms` | 5、31,000 | 智能体场景中各在一次停顿之后发送的流数，以及该停顿的毫秒数 |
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

## 场景

每个场景都从一个全新的网关开始：

- **基线。** 客户端以网关能应答的最快速度发送非流式请求，随后将相同的请求直接发送给模拟服务商。
- **并发流。** 客户端按每个数量打开流，读取每个数据块后关闭。同样的流也会在没有 Kaeso 的情况下直接对模拟服务商运行一次。
- **取消。** 一部分流在流的五分之一到五分之四之间的某处断开连接。它们在模拟服务商处的流永远不会自行结束，因此每次断开连接都有一个服务商请求需要关闭。其余的流读到结束。
- **慢速客户端。** 一部分客户端以很小的接收缓冲区读取第一个数据块后就停止读取，而模拟服务商每毫秒写出一个 4 KiB 的文本增量，永不结束。它们使用第二个不记录内容的项目，因此网关的内存反映的是它为这些客户端缓冲的数据，而不是它为日志保留的回复。其余客户端正常读取。
- **混合。** 流、断开连接和慢速客户端同时进行，旁边还有以网关能应答的最快速度发送的非流式请求。
- **MCP 门户。** 50 次预热调用之后，客户端在 10 秒内通过 8 个连接（`--smoke` 时为 1 秒、2 个连接），经由项目的 [MCP 门户](../concepts/mcp-portal.md)调用模拟 MCP 服务器的一个只读工具。它报告每秒调用数、Kaeso 的耗时、MCP 服务器的耗时以及网关每次调用的 CPU。
- **智能体会话。** 一个客户端在同一个连接上逐个发送编程智能体一次会话中的流。每个请求约 50 KB，采用 Anthropic Messages 格式：一段系统提示词、24 个带模式的工具定义，以及由工具调用及其结果组成的对话。请求的是一个别名，其路由只有一步，即模拟服务商的 OpenAI Responses 模型，所在项目记录内容。这些流先连续发送，然后每 250 ms 发送一个，持续时间超过 Kaeso 重新加载项目设置前的 30 秒，最后每个流都在一次更长的停顿之后发送。最后连续发送 Codex 会话中靠后的一轮：约 3 MB，采用 OpenAI Responses 格式，包含指令、24 个工具，以及 600 轮推理、函数调用及其输出，发往模拟服务商的 Anthropic Messages 模型。
- **内置规则。** [内置规则](../console/guardrails.md#内置规则)将每个检测器设为遮盖，扫描约 16 MiB（`--smoke` 时为 1 MiB）类似智能体的文本，每行都含有一个电子邮件地址、一个电话号码、一个密钥和一个 IP 地址。它在基准测试的进程中运行，不经过网关，并报告扫描用时以及每秒扫描多少 MiB。

## 读懂数字

每个时间都以一次运行中所有请求或数据块的百分位数给出：

| 数字 | 含义 |
| --- | --- |
| Requests/s | 网关每秒应答的非流式请求数，包含模拟服务商的时间 |
| Overhead | Kaeso 调用服务商之前自身花费的时间，取自 [`server-timing` 响应头](../api/replies.md#响应头)中的 `kaeso` 项。从请求到达 Kaeso 的处理程序时开始计时，不含客户端发送请求体的时间 |
| Added latency | 客户端经由 Kaeso 完成非流式请求时间的某个百分位数，减去以同样多的连接直接向模拟服务商发送相同请求时的同一百分位数。这是经由 Kaeso 调用服务商所增加的时间，包含多出的一段连接 |
| Latency | 客户端完成一个非流式请求的时间 |
| Gateway CPU per request | 网关进程在基准测试期间使用的 CPU 时间（用户态与内核态），除以其请求数，包含其后台工作。这是每个请求在运行 Kaeso 的机器上的开销，不含客户端和模拟服务商 |
| Added time to first byte | 客户端收到第一个数据块的时间，减去服务商作出应答的时间，即 `server-timing` 中的 `upstream` 项。其中包含开销、Kaeso 处理第一个数据块的工作以及多出的一段连接 |
| Added chunk gap | 经过 Kaeso 时客户端两次读取之间间隔的某个百分位数，减去仅有模拟服务商时的同一百分位数。数值在零附近表示 Kaeso 没有在数据块之间增加延迟 |
| Gateway memory | 用 `ps` 读取的网关进程常驻内存：预热之后、峰值时，以及打开流最多时 |
| Per open stream | 打开流最多时的内存减去预热之后的内存，再除以当时打开的流数 |
| Disconnect to upstream closed | 从客户端重置连接，到模拟服务商看到其流关闭的时间 |
| Ended after the last read | 从慢速客户端最后一次读取，到模拟服务商看到其流关闭的时间。它等于空闲超时，加上模拟服务商填满套接字和 Kaeso 队列所需的片刻 |
| Logged as client_stalled | 停滞的流，由 `kaeso_stream_failures_total{kind="client_stalled"}` 计数 |
| Growth per stream | 峰值内存减去预热之后的内存，再除以该场景的流数 |
| Left open | 场景结束后模拟服务商仍然打开的流 |

智能体会话分别报告三种发送方式的开销，靠后的一轮单独成表。这一轮的开销主要是解码 Responses 请求并将其转换为 Anthropic Messages，因此它显示了数兆字节的请求体的成本。连续发送时，请求需要的一切都在内存中，因此这个数字就是处理请求本身的工作：检查、解码和转换 50 KB。按节奏发送时，部分请求会遇到正在重新加载的条目。停顿之后，所有条目都已超过 30 秒；由于会话在过去 15 分钟内用过它们，Kaeso 已在后台重新加载每个条目，因此这一行反映的是智能体停顿之后第一个请求的开销。停顿超过 15 分钟时（该场景不会等待这么久），条目已经过期，第一个请求要等待 PostgreSQL 和 Valkey。模拟服务商的密钥是 API 密钥：该场景不涵盖需要登录并续期令牌的服务商账户。

如果网关保留停滞应用未读取的所有内容，它会在空闲超时之前随模拟服务商的数据块不断增长。这会表现为每个流的增长远高于没有慢速客户端时每个打开流的内存。

报告还会写明 Kaeso 的版本、提交和构建方式，机器的 CPU、核心数和内存，以及每个参数。请比较同一台机器上用发布构建跑出的结果：客户端和模拟服务商与网关在同一台机器上争用 CPU。

## 检查

只要有一项检查失败，这次运行就失败，命令以错误退出。这些检查只关乎正确性，从不涉及时间：

- 每个请求和每个流都已完成，断开连接或停止读取的除外。
- 每次断开连接都以流关闭的形式到达模拟服务商。
- 每个停滞的流都已结束，Kaeso 把每一个都记录为 `client_stalled`。
- 在部分客户端停止读取期间，网关内存每个流的增长少于 1 MiB。
- 任何场景结束后，模拟服务商都没有仍然打开的流。
- 每次经由 MCP 门户的工具调用都到达了 MCP 服务器。
- 内置规则找到了放入其文本中的每个值。

`cargo coverage-gateway` 会以 `--smoke` 运行基准测试（`crates/kaeso-bench/tests/smoke.rs`），因此网关的每次变更都会让 CI 以小规模运行每个场景。

## 版本基准测试

每个版本都会在一台 DigitalOcean Droplet 上，对比前一个版本运行完整的基准测试；这台 Droplet 为本次运行而创建，运行结束后即被删除。GitHub 发布页发布后，[Release 工作流](releasing.md#制作一个版本)会调用 **Benchmark** 工作流（`.github/workflows/benchmark.yml`）。基准测试失败会显示在那次运行中，但绝不会让版本失败。Release 运行会一直保持开启，直到基准测试结束，约 2 到 3 小时；如需在此之前启动另一次 Release，请取消之前的运行：它的版本已经发布，取消时它的 Droplet 也会被删除。

```mermaid
sequenceDiagram
  accTitle: 版本基准测试
  accDescr: 运行器为本次运行生成密钥，并通过 DigitalOcean API 创建一台 Droplet。它通过 SSH 操控这台 Droplet，取回报告，删除 Droplet，并把对比结果保存到 benchmarks 分支。
  participant runner as 运行器
  participant api as DigitalOcean API
  participant droplet as Droplet
  participant branch as benchmarks 分支
  runner->>api: 用本次运行的公钥创建 Droplet
  runner->>droplet: SSH：构建两个标签，轮流运行
  droplet-->>runner: 每次运行的 report.json
  runner->>api: 删除 Droplet 并确认它已不存在
  runner->>branch: benchmark.json 和 benchmark.md
```

### 各部分在哪里运行

- **运行器**检查每个版本的标签正是其 `release.json` 所写的提交，为 Droplet 生成一对 SSH 密钥和一个主机密钥，创建 Droplet，通过 SSH 操控它并对比报告。作业结束时，无论以何种方式结束，它都会删除 Droplet。
- **Droplet** 是 `lon1` 中运行 Ubuntu 24.04（`ubuntu-24-04-x64`）的 `c-4`，有 4 个专用 CPU 和 8 GB 内存，每个版本都相同。它用 release 配置从两个标签构建 `kaeso-bench`，然后轮流运行新版本和前一个版本，各三次：A B A B A B。每次运行都使用开发栈上全新的数据库。
- **结果**写入作业摘要、本次运行的 `benchmark` 工件（含每次运行的报告和日志，保留 90 天），以及 `benchmarks` 分支中的 `X.Y.Z/benchmark.json` 和 `X.Y.Z/benchmark.md`。

### 读懂报告

报告的表格为每个场景给出每个版本三次运行的中位数和变化。当变化差了 10 % 以上，并且新版本的每次运行都比前一个版本的每次运行差时，这一变化就是回退。摘要会列出每项回退；任何回退都不会让版本失败。

绝对数字取决于 Droplet 落在哪台宿主机上。请在同一份报告内对比两个版本：它们在同一台机器上、同一个小时内轮流运行。报告列出 CPU 型号、内核、Docker 版本、Droplet 的规格、区域和镜像，以及两个提交。

如果一次运行的报告写的版本或提交与其标签不符，这次运行不计入。未通过某项检查的运行保留其数字，报告在 **Runs with problems** 下列出该检查。

### 再次运行

在 `prod` 上运行 **Benchmark**，可以重复某个版本的基准测试，或测量更早的版本。带 Droplet 的运行要花钱，所以只有仓库管理员可以手动启动或重新运行；由 Release 工作流启动的那次运行不需要更多权限。`baseline` 留空则与前一个版本对比：

```bash
gh workflow run benchmark.yml --ref prod -f version=1.4.0 -f baseline=1.3.2
```

试运行会做除调用 DigitalOcean 以外的一切，可在任何分支上进行。运行器通过 SSH 代替 Droplet，使用调试构建和 `--smoke` 的规模，并且不会向分支保存任何内容：

```bash
gh workflow run benchmark.yml --ref prod -f version=1.4.0 -f dry_run=true
```

没有令牌时，版本的基准测试会在摘要中写下“No DigitalOcean token is set up yet, so this release has no benchmark.”，然后结束。

### 令牌与安全

DigitalOcean 令牌是 `benchmark` 环境的机密 `DIGITALOCEAN_BENCH_TOKEN`。该环境只允许从 `prod` 部署，并且不要求审阅者，因为审阅会拖住版本的运行。Release 按名称传递这个机密，这是 GitHub 对被调用工作流的要求；它只在基准测试作业中有值，这是该环境中唯一的作业。拉取请求、fork 或其他分支都读不到它。请只给令牌以下自定义范围：

| 范围 | 用途 |
| --- | --- |
| `droplet:create`、`tag:create` | 创建 Droplet 及其标签 |
| `droplet:read`、`tag:read`、`sizes:read` | 等待它就绪，找出旧的 Droplet，确认规格可用 |
| `droplet:delete` | 删除它 |
| `regions:read`、`image:read`、`snapshot:read`、`vpc:read`、`actions:read` | DigitalOcean 要求与 Droplet 范围一并授予 |

- **Droplet 上没有任何机密**：没有 DigitalOcean 令牌，没有 GitHub 令牌，也没有来自 DigitalOcean 账户的 SSH 密钥。它的用户数据只携带本次运行的公钥、为本次运行生成的主机密钥，以及只放行来自运行器地址的 SSH 的防火墙。SSH 只接受这把密钥，只对一个用户开放，不允许密码，也不允许转发。由于 Droplet 没有从账户获得密钥，DigitalOcean 会为每台 Droplet 通过电子邮件发送一次性 root 密码；网络上没有任何服务接受密码，Droplet 完成设置后也会锁定该密码。
- **运行器固定 Droplet 的主机密钥**，因此不会与其他机器通信。令牌只通过标准输入交给 `curl`，从不出现在命令行、日志或文件中。
- **作业会删除它的 Droplet**并确认它已不存在。每台 Droplet 都带有 `kaeso-bench` 标签和一个含运行 ID 的标签。如果运行器在删除之前丢失，Droplet 会在 3 小时后自行关机，这会停止它的工作，但不会停止计费；下一次运行会删除任何超过 3 小时的 `kaeso-bench` Droplet。同一时间只运行一个基准测试，较新的运行会取代仍在等待的运行。
- **Droplet 返回的任何内容都不会作为代码运行。** 运行器把它的报告当作 JSON 读取，只保留其文本中的普通字符，它的日志行也无法触发工作流命令。唯一可以写入的作业不持有 DigitalOcean 令牌，从不接触 Droplet，并且只根据检查过的报告写出 `X.Y.Z/benchmark.json` 和 `X.Y.Z/benchmark.md`。
- **工作流**默认不授予任何权限，每个作业只获得所需的权限，每个 Action 都固定到其提交，并且不会被拉取请求触发。CI 中由 `actionlint` 和 `zizmor` 检查它。

## 下一步

- [测试](testing.md)：运行变更必须通过的每一项检查。
- [性能](../self-hosting/performance.md)：在 BerriAI 的基准测试中比较 Kaeso 与 LiteLLM、Bifrost 和 Portkey。
- [健康状态和指标](../self-hosting/monitoring.md)：在运行中的实例上观察 Kaeso 的开销。
- [请求流程](../concepts/request-flow.md#失败的流)：了解 Kaeso 如何结束失败或停滞的流。
