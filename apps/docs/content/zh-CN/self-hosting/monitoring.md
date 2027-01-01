---
title: 健康状态和指标
description: 运行中实例的健康检查、Prometheus 指标和日志。
order: 14
---

网关通过两个端点报告健康状态，在单独的端口上提供 Prometheus 指标，并输出 JSON 日志。在控制台中，**设置** › **实例** › **系统**显示同样的健康状态，以及正在运行的版本、请求日志缓冲区和存储占用。

## 健康检查

| 端点 | 响应 |
| --- | --- |
| `GET /healthz` | 进程运行时返回 `{"status": "ok"}` |
| `GET /readyz` | `ready`、`degraded` 或 `not_ready`，并给出 `postgres`、`valkey` 和 `clickhouse` 的状态，每项为 `ok` 或 `down`；请求日志关闭时 `clickhouse` 为 `off` |

PostgreSQL 或 Valkey 无法访问时，`/readyz` 返回 503 和 `not_ready`。ClickHouse 停止、尚未迁移或拒绝了上一次请求日志写入时，返回 200 和 `degraded`，因为请求日志从不阻塞请求。迁移完成前，日志在内存中等待。如果代理或服务网格代替 ClickHouse 应答，`clickhouse_reason` 会给出该应答的状态码（[其他服务代替 ClickHouse 应答](troubleshooting.md#其他服务代替-clickhouse-应答)）。[关闭请求日志](installation.md#选择请求日志的保存方式)后，ClickHouse 为 `off`，实例为 `ready`。

两个端点都在网关的端口 8080 上。Caddy 只把 `/v1/`、`/v1beta/`、`/v2/`、`/platform/`、`/mcp`、`/mcp/`、`/oauth/`、`/ingest/` 和 `/.well-known/oauth-` 转发到这里，所以在您的域名上，这两个路径会到达控制台。网关容器的健康检查调用 `/healthz`，`docker compose ps` 会显示结果。在服务器上读取 `/readyz`：

```bash
docker compose exec gateway kaeso-instance healthcheck --ready
```

网关镜像中没有 shell，也没有 `curl`，因此通过在容器内运行命令来探测的平台使用 `kaeso-instance healthcheck`：

| 命令 | 请求 | 退出码为 0 的情况 | 适用于 |
| --- | --- | --- | --- |
| `kaeso-instance healthcheck` | `/healthz` | 进程有响应时 | 存活检查（会重启容器）：数据库故障不应导致所有网关重启 |
| `kaeso-instance healthcheck --ready` | `/readyz`，并打印其响应 | `ready` 和 `degraded` 时，`not_ready` 时不是 | 就绪检查：让流量避开无法连接 PostgreSQL 或 Valkey 的网关 |

### 数据存储不可用时

无论缺少哪个数据存储，网关都能启动、继续运行，并在其恢复后自行恢复，无需重启：

| 数据存储 | 不可用期间 | 恢复之后 |
| --- | --- | --- |
| PostgreSQL | 模型请求使用网关刚读取的密钥和限额，最多继续 30 秒。之后请求最多等待 PostgreSQL 10 秒，然后返回 503 和 `Retry-After: 5`，Anthropic 格式为 529。控制台和 Platform API 返回 503 | 等待中的请求继续执行。期间统计的用量会写入并计入相应的预算，每个请求只计一次 |
| Valkey | 受硬性预算约束的请求返回 503，Anthropic 格式为 529。其他请求照常通过，但不检查速率限制 | 预算计数器根据 PostgreSQL 重建，即使 Valkey 恢复时为空。速率窗口重新开始 |
| ClickHouse | 请求照常进行。控制台不显示请求日志 | 在内存中等待的日志行会写入，每个请求只写一次。超出 [`KAESO_LOGS_BUFFER_SIZE`](configuration.md#请求日志) 时，最旧的行会丢失 |

如果网关在 ClickHouse 不可用时停止，它会再尝试 10 秒，然后丢失所持有的日志行。用量则保存在[用量暂存区](configuration.md#用量暂存区)中，停止后不会丢失。

## 指标

网关在端口 9100 的 `/metrics` 上提供 Prometheus 指标（`KAESO_METRICS_LISTEN`）。切勿公开转发该端口。在 Kubernetes 上，[Helm chart](platforms/kubernetes.md#指标) 会为该端口提供单独的 Service，并可选创建 `ServiceMonitor`。

您自行运行的网关在未设置时监听 `127.0.0.1:9100`。网关镜像在其容器内监听 `0.0.0.0:9100`，而 Compose 不会在任何地方发布该端口。要从服务器上抓取，请在 `compose.override.yaml` 中把它发布到回环地址：

```yaml title="compose.override.yaml"
services:
  gateway:
    ports:
      - "127.0.0.1:9100:9100"
```

在[多个网关](scaling.md)的情况下，请改为发布一个端口范围，每个副本一个端口，并抓取每个端口：

```yaml title="compose.override.yaml"
services:
  gateway:
    ports:
      - "127.0.0.1:9100-9109:9100"
```

各项指标及需要留意的情况：

- `kaeso_requests_total{surface, route, status, provider, model}`：`surface="model_api"` 上 `status=~"5.."` 的增长。组织自己的服务商，`provider` 为 `custom`，下面的每项指标也是如此；KPMR 未收录的模型，`model` 为 `custom`。
- `kaeso_request_duration_seconds{surface, route}`、`kaeso_time_to_first_byte_seconds{provider}`：各路由和各服务商的 99 分位数变化。
- `kaeso_gateway_overhead_seconds{provider}`：Kaeso 调用服务商之前自身花费的时间，不含请求上传，也不含别名中失败步骤等待服务商的时间：校验密钥、转换格式和检查限额。分桶从 0.1 ms 开始。如果 `kaeso_time_to_first_byte_seconds` 没有同样上升，多出的耗时来自 Kaeso，而不是服务商。
- `kaeso_request_upload_seconds{provider}`：应用发送请求体所用的时间。它随提示词的大小和应用的网络连接增长；这里的上升来自应用或网络，而不是 Kaeso。
- `kaeso_upstream_errors_total{kind, provider}`：`overloaded`、`timeout` 或 `connect`：服务商故障。`authentication` 或 `billing`：某个服务商密钥需要处理。
- `kaeso_tls_key_exchanges_total{group, post_quantum}`：网关建立的 TLS 连接，按协商出的密钥交换分类。重要连接（如连接服务商）出现 `post_quantum="false"`：说明对方尚未提供 ML-KEM。`kaeso-instance tls check` 可以找出是哪个地址（[密钥交换](domains-and-tls.md#密钥交换)）。
- `kaeso_alias_fallbacks_total{provider, reason}`：[别名路由](../concepts/alias-routes.md)中失败并回退、或因刚刚失败而被跳过的步骤，按步骤的服务商统计。某个服务商的数值上升，说明您的路由正在兜住一次故障。
- `kaeso_route_classifications_total{outcome}`：别名路由的[分类步骤](../concepts/alias-routes.md#分类)给出的类别，按 `label`、`cached` 或请求走 `else` 的原因（例如 `timeout` 或 `failed`）区分。`timeout` 上升说明决策模型的应答慢于步骤的等待时间。
- `kaeso_route_classify_duration_seconds`：分类步骤等待决策模型给出类别的时长，不含沿用的类别。可与步骤的等待时间对比。
- `kaeso_upstream_retries_total{provider, outcome}`：步骤在连接中断、返回 5xx 或过载后重新发送给模型的请求（[别名路由](../concepts/alias-routes.md#回退)），按某次尝试得到应答（`answered`）或每次尝试都失败（`gave_up`）区分。`gave_up` 很多说明重试只是推迟了失败。
- `kaeso_retired_model_requests_total{outcome}`：指定了已过停用日期的模型的步骤（[模型生命周期](../concepts/model-lifecycle.md)），按被拒绝（`refused`）或由替代模型应答（`replaced`）区分。出现 `refused` 说明仍有应用或别名在使用已停用的模型。
- `kaeso_stream_failures_total{kind, provider}`：在响应头发出后失败的流。`kaeso_requests_total` 把它们计为 200，请求日志则计为失败。`client_stalled`：应用不再读取其流。
- `kaeso_usage_estimates_total{reason, provider}`：Kaeso 不得不估算的用量。`unreported`：服务商结束回复时没有报告用量。`cancelled` 和 `failed`：断开连接的应用和中途中断的流。
- `kaeso_limit_refusals_total{kind, level}`：预算即将用完。
- `kaeso_agent_rules_tripped_total{rule, action}`：触发[智能体防护](../console/agent-protection.md)规则的智能体会话，按规则和所执行的操作统计。某个项目的 `stop` 上升：有智能体陷入了循环。
- `kaeso_spikes_total{metric}`：已发出提醒的[用量激增](../console/agent-protection.md#用量激增)，按激增的指标统计。
- `kaeso_reasoning_continuity_total{outcome}`：`unavailable`：Valkey 出现问题。大量 `missing`：对话持续时间超过 `KAESO_CONTINUITY_REASONING_TTL`。
- `kaeso_response_cache_lookups_total{result}`, `kaeso_response_cache_writes_total{outcome}`：[响应缓存](../console/response-cache.md)的命中率，`hit` 对比 `miss`。`outcome="full"` 的写入：Valkey 超过了 `KAESO_RESPONSE_CACHE_MEMORY_SHARE`。`failed`：Valkey 出现问题。
- `kaeso_tokens_total{provider, kind}`、`kaeso_cost_microusd_total{provider}`：支出趋势。
- `kaeso_log_buffer_rows`、`kaeso_log_buffer_bytes`：缓冲区持续增长：ClickHouse 不接受写入。
- `kaeso_log_rows_dropped_total`、`kaeso_clickhouse_write_failures_total`：任何增长：日志行已丢失或面临丢失。
- `kaeso_otel_spans_total{outcome}`：发给[追踪 collector](#追踪) 的 span：`exported`，导出失败时为 `failed`，因缓冲区已满、collector 拒绝或关闭而丢失的为 `dropped`。`dropped` 增长时：检查 collector 和 `KAESO_OTEL_ENDPOINT`。
- `kaeso_usage_journal_sync_seconds`：从收到第一条新用量通知到日志成功同步的时间，包括收集数据和写入磁盘的时间，可能超过 50 毫秒的收集间隔。写入失败的次数单独统计。
- `kaeso_usage_journal_failures_total`：任何增长：网关无法把用量日志写入[用量暂存区](configuration.md#用量暂存区)，例如磁盘已满，日志行 `cannot write the usage journal` 会给出文件夹。用量仍会写入 PostgreSQL，但期间被终止的网关会丢失这些用量。
- `kaeso_usage_rows_dropped_total`：任何增长：PostgreSQL 永久拒绝了用量记录，日志行 `a usage row cannot be recorded` 会说明原因；或者网关在 PostgreSQL 无法连接时停止，且没有[用量暂存区](configuration.md#用量暂存区)可以保存这些用量。
- `kaeso_usage_rows_spooled_total`、`kaeso_usage_rows_replayed_total`：正在停止的网关因 PostgreSQL 未接收而保存到[用量暂存区](configuration.md#用量暂存区)的用量，以及正在启动的网关从暂存区写入的用量。停止过程很少持续到被抓取；它的日志行 `waits in the spool` 会给出行数。
- `kaeso_media_jobs_given_up_total{kind}`：任何增长：Kaeso 以失败结束了一个未计费的已启动视频（`video`）或图片生成（`image`），因为它启动一天后仍未结束，或其服务商已不再知道它。日志行 `ended as failed a day after it started` 或 `given up unbilled` 会指出是哪一个。
- `kaeso_valkey_failures_total{operation}`、`kaeso_limits_fail_open_total{reason}`：Valkey 出现问题。在此期间，硬性预算以 503 拒绝请求，其他限额则不经检查直接放行。
- `kaeso_job_runs_total{job, outcome}`：后台任务的 `outcome="failed"`；另一个网关正在执行该任务，或因时钟不准确而推迟时为 `"skipped"`。`job="kpmr_sync"` 是与 [KPMR](../kpmr/index.md) 的同步。
- `kaeso_kpmr_fetched_timestamp_seconds`：KPMR 发布当前所用模型数据的时间，或内置快照的生成时间，与**设置** › **实例** › **系统**中显示的相同。只有 KPMR 发布新数据时它才会变化，因此主要在关闭 `kpmr.sync` 时需要关注其时长。
- `kaeso_kpmr_last_attempt_timestamp_seconds`、`kaeso_kpmr_last_attempt_failed`：网关上次尝试获取 KPMR 数据的时间；该次尝试失败时为 1，成功后为 0。同步未到期的运行不算尝试。如需得知同步失败，可在 `kaeso_kpmr_last_attempt_failed == 1` 持续数小时时告警；有多个网关时请对它们取 `max()`。`kaeso-instance kpmr sync` 会立即重试，并打印失败原因。
- `kaeso_auth_failures_total{method, reason}`：登录或密钥失败突增。`reason="throttled"` 统计被 [API 密钥限流](configuration.md#api-密钥限流)拒绝的请求。
- `kaeso_key_failure_blocks_total`：任何增长：有地址在猜测 API 密钥。
- `kaeso_ip_allowlist_refusals_total{list}`：因位于 `org`、`project` 或 `key` 列表的[允许的网络](../console/api-keys.md#允许的网络)之外而被拒绝的请求。突然增长：密钥泄露，或 `KAESO_TRUSTED_PROXIES` 设置有误。
- `kaeso_emails_total{kind, outcome}`：`outcome="failed"` 或 `dropped`：检查[邮件](email.md)设置。
- `kaeso_webhook_deliveries_total{outcome}`：投递 [Webhook](../console/webhooks.md) 事件的尝试：`delivered`，失败后会重试的尝试为 `retried`，最后一次尝试失败为 `failed`，已关闭的 Webhook 的事件为 `dropped`。`failed` 增长时：检查接收方。
- `kaeso_build_info{version}`：正在运行的版本。
- `kaeso_connections_open`、`kaeso_connections_max`：网关当前服务的连接数，以及其同时服务的最大连接数（`server.max_connections`）；达到上限后，新连接需要等待。其中最多一半可能是代理或应用为下一个请求保留的空闲连接；网关连接增多时，它们最先被关闭。可对 `kaeso_connections_open / kaeso_connections_max` 设置告警，并在其达到 1 之前增加网关。
- `kaeso_model_requests_in_flight`：当前正在服务的模型请求数，包括流和实时会话，直到各自结束。
- `kaeso_tool_calls_total{source, status, error_type}`：通过 [MCP 门户](../api/mcp.md)（`source="portal"`）和 Playground 的工具调用，按 `status`（`ok`、`refused`、`error`）和 `error_type` 统计，调用成功时 `error_type` 为空。`upstream_auth`、`upstream_unreachable` 和 `timeout` 指向 MCP 服务器；`denied` 和 `limited` 指向调用方。
- `kaeso_tool_call_duration_seconds{source, status}`：工具调用的耗时。
- `kaeso_guardrail_runs_total{phase, action}`：[防护规则](../console/guardrails.md)的检查次数，按 `phase`（`request`、`reply`）和 `action`（`allow`、`block`、`replace`）区分。失败的防护规则计入其出错设置所选的操作。
- `kaeso_guardrail_duration_seconds{phase}`：防护规则回答所用的时间。
- `kaeso_masked_values_total{detector, action}`：[内置规则](../console/guardrails.md#内置规则)找到的值，按 `detector`（`secrets`、`email`、`phone`、`iban`、`card`、`ip` 或 `custom`）和 `action`（`mask`、`block`、`flag`）区分。
- `kaeso_update_available{version}`：实例渠道上提供的最新版本比正在运行的版本新时为 1，`version` 为该最新版本；否则为 0，`version` 为正在运行的版本；关闭更新检查时没有此指标（[新版本](upgrades.md#新版本)）。

## 追踪

设置 `KAESO_OTEL_ENDPOINT` 后，网关会通过 OTLP/HTTP 把每个模型请求和每次经由 [MCP 门户](../api/mcp.md) 的工具调用作为一条追踪发送到 OpenTelemetry collector（[配置](configuration.md#追踪)）。Tempo、Jaeger、Honeycomb、Datadog、Langfuse 和 Arize Phoenix 都能直接或通过 OpenTelemetry Collector 接收。

```mermaid
flowchart LR
  accTitle: 一个模型请求的 span
  accDescr: 由 traceparent 请求头指定的应用 span 是 Kaeso 服务端 span kaeso.request 的父级。其下每个调用了服务商的步骤都有一个客户端 span，按尝试顺序排列：这里先是一个模型过载的步骤，然后是用另一个模型作答的步骤，它携带 token 和内容。
  app[应用的 span<br>来自 traceparent]:::outside
  request[kaeso.request<br>服务端 span]:::accent
  failed[chat claude-haiku-4-5<br>客户端 span，过载]
  answered[chat gpt-4o<br>客户端 span，token]
  app --> request
  request --> failed
  request --> answered
```

- **Span。** 一个请求是一个服务端 span `kaeso.request`，从请求到达开始，到回复或流结束为止。其下每个调用了服务商的步骤都是一个客户端 span，名为 `{operation} {model}`，例如 `chat gpt-4o`：先是[别名路由](../concepts/alias-routes.md)中失败的步骤，按尝试顺序排列，然后是作答的步骤。请求日志记录的是失败步骤的耗时而不是开始时间，因此客户端 span 会紧接 Kaeso 自身的时间依次排列。来自[响应缓存](../console/response-cache.md)的回复没有客户端 span。工具调用是一个服务端 span `execute_tool {tool}`。
- **追踪上下文。** 带有 `traceparent` 请求头的请求会延续应用的追踪（W3C Trace Context），在 `_meta` 中带有 `traceparent` 的工具调用也是如此；`tracestate` 会一并保留。没有它时，请求会开始一条新追踪。Kaeso 从不把 `traceparent` 发送给服务商。
- **采样。** 带有 `traceparent` 的请求遵循应用的选择。其他请求按 `KAESO_OTEL_SAMPLE_RATIO` 的比例、依据追踪 ID 进行追踪。
- **约定。** 属性遵循 OpenTelemetry 的 GenAI 语义约定，该约定仍在开发中。Kaeso 遵循的是 `open-telemetry/semantic-conventions-genai` 在提交 `e6658f1`（2026 年 11 月 6 日）时的版本，基于核心约定 1.45.0。
- **发送。** span 在内存中等待，最多 `KAESO_OTEL_BUFFER_SIZE` 个，每隔 `KAESO_OTEL_FLUSH_INTERVAL` 以最多 512 个为一批发送，关闭时再发送一次。collector 无法连接或返回 429、502、503 或 504 时，会在下一个间隔重新发送；其他拒绝会丢弃它们。导出从不延迟请求，也不会导致请求失败。

| 属性 | span | 内容 |
| --- | --- | --- |
| `gen_ai.operation.name` | 所有 span | `chat`，Gemini API 为 `generate_content`，`embeddings`，或请求日志所记的端点，例如 `images/generations`；工具调用为 `execute_tool` |
| `gen_ai.request.model` | 请求、步骤 | 在请求上是应用指定的模型或别名；在步骤上是服务商的模型 |
| `gen_ai.provider.name` | 请求、步骤 | 服务商，有约定名称时使用约定名称，例如 `aws.bedrock`、`gcp.gemini` 或 `x_ai`，否则使用 Kaeso 的 ID |
| `gen_ai.response.model` | 请求、作答步骤 | 服务商所说的作答模型 |
| `gen_ai.usage.input_tokens`、`gen_ai.usage.output_tokens`、`gen_ai.usage.cache_read.input_tokens`、`gen_ai.usage.cache_write.input_tokens`、`gen_ai.usage.reasoning.output_tokens` | 作答步骤；缓存回复时为请求 | token。与约定一致，输入包含缓存读取和写入 |
| `gen_ai.system_instructions`、`gen_ai.input.messages`、`gen_ai.output.messages` | 作答步骤，需开启 `KAESO_OTEL_CONTENT` | 以约定格式的 JSON 表示的提示词和回复，不含媒体。超过 128 KiB 的会被省略，并由 `kaeso.content_omitted` 标明 |
| `gen_ai.request.stream`、`http.response.status_code`、`error.type` | 请求、步骤 | 回复是否为流式、状态码，失败时为 Kaeso 的错误类型，例如 `overloaded` |
| `gen_ai.tool.name`、`kaeso.mcp_server.id`、`kaeso.tool_call.status` | 工具调用 | 门户中的工具名称、其服务器，以及 `ok`、`refused` 或 `error` |
| `kaeso.request_id`、`kaeso.organization.id`、`kaeso.project.id`、`kaeso.key.id`、`kaeso.user.id`、`kaeso.service_account.id` | 请求 | 发送者，使用 Platform API 的 ID |
| `kaeso.alias`、`kaeso.route.path`、`kaeso.skipped`、`kaeso.retried` | 请求、步骤 | 别名、失败步骤在路由中的位置、因刚刚失败而被跳过的步骤，以及该步骤重试的尝试（[重试](../concepts/alias-routes.md#回退)） |
| `kaeso.route.labels`、`kaeso.routed_for` | 请求 | 路由的[分类步骤](../concepts/alias-routes.md#分类)依次给出的类别（包括 `else`）；在分类步骤发出的决策请求上，是它所归类的请求的 ID |
| `kaeso.cost_microusd`、`kaeso.ttfb_ms`、`kaeso.overhead_ms`、`kaeso.upstream_request_id`、`kaeso.response_cache`、`kaeso.cancelled`、`kaeso.usage_estimated`、`kaeso.tags`、`kaeso.endpoint`、`kaeso.source` | 请求 | 与[请求日志](../console/request-logs.md)中的含义相同；`kaeso.usage_estimated` 与 token 放在一起 |

与日志一样，追踪中从不包含 API 密钥的机密、服务商密钥或 authorization 请求头。

## 日志

网关向标准输出写入 JSON，每个事件一行：

```bash
docker compose logs -f gateway
```

请求产生的每一行日志都带有它的 `request_id`，回复也会在 `kaeso-request-id` 响应头中返回该 ID。机密、服务商密钥和 Authorization 请求头从不写入日志。`KAESO_LOG_LEVEL` 设置日志级别或过滤器，例如 `info,kaeso_server=debug`；`KAESO_LOG_FORMAT=text` 为开发输出纯文本行。

后台任务的某次运行若有改动，以 `info` 级别记录；运行失败以 `error` 级别记录。没有可做之事的运行以 `debug` 级别记录；设置 `info,kaeso_server::jobs=debug` 也会显示这些运行。

## 下一步

- [故障排除](troubleshooting.md)：为健康检查、指标或日志显示的问题找到解决方法。
- [配置](configuration.md)：更改指标地址、日志级别和其他所有设置。
- [备份和主密钥](backups.md)：在出问题之前备份数据库和主密钥。
