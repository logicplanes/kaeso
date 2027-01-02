---
title: 网关
description: 请求路径、各个 crate、配置，以及网关的 Rust 代码遵循的规则。
order: 1
---

网关是一个实例中唯一的服务器，由 `crates/` 中的 Rust 工作区构建成一个可执行文件 `kaeso-instance`。应用用 OpenAI 和 Anthropic 的官方 SDK 或 Google 的 Gen AI SDK 调用它，控制台和脚本则通过 Platform API 管理它。[请求流程](../../concepts/request-flow.md)从外部描述一个请求；本页描述内部。

## 请求路径

每个模型请求都按相同的顺序经过相同的步骤：

```mermaid
sequenceDiagram
  accTitle: 模型 API 的请求路径
  accDescr: 模型 API 检查密钥，用 KPP 解码请求，解析模型，检查限额，选择服务商密钥，用 KPP 编码请求并发送。它用 KPP 解码回复并为应用编码，作出回复，然后在 Valkey 和 PostgreSQL 中计入用量，并在 ClickHouse 中记录请求。
  participant App as 应用
  participant Gateway as model_api
  participant KPP
  participant Provider as 服务商
  participant Stores as 存储
  App->>Gateway: /v1 上的请求
  Note over Gateway: 检查密钥
  Gateway->>KPP: 解码
  Note over Gateway: 解析模型<br>检查限额<br>选择服务商密钥
  Gateway->>KPP: 编码
  Gateway->>Provider: 发送
  Provider-->>Gateway: 回复
  Gateway->>KPP: 解码、编码
  Gateway-->>App: 回复
  Gateway->>Stores: 计费、记录日志
```

请求需要的密钥、项目的目录、限额和日志设置以及服务商密钥都来自内存。每个条目从 PostgreSQL 加载，通过 Valkey 与其他实例共享（Valkey 也会通知它们条目何时变化），并至少每 30 秒重新加载一次。一秒之内再次被请求的条目无需完整查询缓存即可找到，缓存一旦丢弃它，那里也随即不再有它（`crates/kaeso-server/src/cache/kept.rs`）。过去一小时内被请求读取过的条目会在过期前于后台重新加载，过去一天内读取过的条目中，每种最近读取的 64 个也是如此，因此停顿之后的请求不必等待 PostgreSQL（`crates/kaeso-server/src/cache.rs`）；这些刷新同时使用两条 PostgreSQL 连接，仅在有大量条目到期时才使用更多；请求在其请求体到达期间并行查找其项目的各个条目。`account_renewal` 任务会在过去一周内用过的 ChatGPT 和 Grok 账户的访问令牌到期之前为其续期，因此请求不必等待服务商的登录服务（`crates/kaeso-server/src/services/credentials.rs`）。

在开启了[响应缓存](../../console/response-cache.md)的项目中，网关在发送编码后的请求之前，会先在 Valkey 中查找它。命中时，网关从其密封的条目中解码，再为应用编码，无需经过服务商（`crates/kaeso-server/src/services/response_cache.rs`）。

项目使用的防护规则会在请求发出之前检查请求，并在应用收到回复之前检查回复（`services/guardrails`，[防护规则](../../console/guardrails.md)）。拥有同一服务商多个密钥的项目会先按优先级、再按权重抽取密钥；被拒绝、余额用尽或触发速率限制的密钥会在一段时间内让位给下一个密钥（`services/key_pool.rs`）。开启追踪后，每个请求都会成为一条 OpenTelemetry 追踪，其中每个调用了服务商的步骤各有一个 span（`services/otel.rs`，[追踪](../../self-hosting/monitoring.md#追踪)）。

Platform API 请求通过会话 Cookie、具有平台访问权限的 API 密钥、平台密钥或智能体的访问令牌进行认证。随后每个端点恰好检查一项权限，由服务修改 PostgreSQL 并写入审计事件。

| 代码 | 位置 |
| --- | --- |
| 模型 API（`/v1`，`model_api/gemini.rs` 中 Gemini 格式的 `/v1beta`（它也回答 `/v1` 下 Gemini 的路径），以及 `model_api/elevenlabs.rs` 中 ElevenLabs 声音列表的 `/v2`） | `crates/kaeso-server/src/model_api` |
| Platform API（`/platform/v1`） | `crates/kaeso-server/src/platform` |
| MCP 服务器及其 OAuth 登录（`/mcp`、`/oauth`） | `crates/kaeso-server/src/mcp` |
| MCP 门户（`/mcp/{project}`） | `crates/kaeso-server/src/portal` |
| SCIM 2.0（`/platform/v1/orgs/{org}/scim/v2`） | `crates/kaeso-server/src/scim` |
| 来源上报的内容：客户端绕过网关发出的请求和工具调用（`/ingest`） | `crates/kaeso-server/src/ingest` |
| 两者共用的服务 | `crates/kaeso-server/src/services` |

## Crate

| Crate | 职责 |
| --- | --- |
| `kaeso-instance` | 可执行文件：命令行（`serve`、`migrate`、`master-key`、`setup-link`、`user`、`sso`、`config`、`mail`、`kpmr`、`tls`、`healthcheck`、`openapi`）、启动和关闭，以及其内存分配器 mimalloc。唯一允许使用 `anyhow` 的 crate |
| `kaeso-server` | `/v1`、`/v1beta`、`/v2`、`/platform/v1`、`/mcp`、健康检查和指标的路由，包括提取器、错误映射、OpenAPI 文档、CSRF 检查、请求 ID 和请求体大小限制。还包括两个 API 背后的服务、配置、后台任务和遥测 |
| `kaeso-core` | 不含 I/O 的领域规则：ID、权限和角色、密钥格式、模型解析、目录、能力、限额、费用和流式回复组装器。`data/` 保存每个版本附带的模型数据 |
| `kaeso-store` | 通过 sqlx 访问的 PostgreSQL、ClickHouse、Valkey 连接（一条用于限额检查和计数器，两条用于缓存条目和保留的推理内容）及缓存失效机制，以及两个数据库的迁移 |
| `kaeso-upstream` | 与服务商之间的传输：HTTP 客户端、认证请求头、基础 URL、超时、流式请求体和取消 |
| `kaeso-crypto` | 信封加密（AES-256-GCM）、主密钥环、密码、TOTP、自动脱敏的机密类型，Kaeso 所建每个连接的 TLS 设置（优先使用混合后量子密钥交换），以及对 KPMR 目录和版本的 Ed25519 与 ML-DSA-87 签名的验证 |
| `kaeso-mail` | SMTP 发送和每一封邮件，支持三种语言（[邮件](emails.md)） |
| `kaeso-update` | 不含 I/O 的更新逻辑：版本清单、更新策略、更新器协议，以及早期版本接受而新版本会拒绝的网关设置（[更新](updates.md)） |
| `kaeso-file` | 不含 I/O 的配置文件处理：`kaeso.toml` 包含网关提供的全部内容；该 crate 读取并检查它，指出每个错误所在的行和列，并将其转换为 `kaeso-core` 的类型。网关目前还不读取这种文件 |
| `kaeso-mcp` | 不含 I/O 的 MCP 消息处理：原样保留每个成员的 JSON-RPC 信封、协议版本、请求元数据、请求头检查、错误码，以及工具在 Kaeso 之外使用的名称 |
| `kaeso-updater` | 可选的更新器，Kaeso 中唯一与 Docker 通信的部分（[更新](updates.md)） |
| `kaeso-testkit` | 仅用于测试：开发和测试数据库、基于 KPP fixture 构建的模拟服务商，以及模拟身份提供商 |
| `kaeso-bench` | [网关基准测试](../benchmark.md)：在独立进程中运行完整网关，置于真实客户端和模拟服务商之间 |
| `kaeso-kpp`、`kaeso-codecs` | KPP 的类型和编解码器（[KPP 内部实现](../kpp/index.md)） |
| `kpp-conformance` | [SDK 一致性](../testing.md#sdk-一致性)套件背后的服务器 |
| `xtask` | `cargo xtask kpmr` 刷新模型数据，`cargo xtask record` [录制服务商的响应](../kpp/fixtures.md#录制真实响应) |

每个 crate 都从根目录的 `Cargo.toml` 继承版本、edition 和 lint。只有 `kaeso-kpp` 和 `kaeso-codecs` 发布到 crates.io。

## 规则

每次修改网关都要遵循这些规则，其中大多数由 lint 和测试强制执行。

1. **线路格式只存在于 KPP 中。** 网关从不手动解析或构建 OpenAI、Anthropic 或 Gemini 的 JSON，这些都由 `kaeso_codecs::dispatch` 完成。网关自己的 JSON 只有 Platform API 及其错误信封。
2. **不做透传。** 每个模型请求都会解码为 KPP 再重新编码，即使应用和服务商使用同一种格式。
3. **只在设置了重试和回退时才重试和回退。** 对服务商的调用失败就是失败，并以应用的格式返回，除非步骤或项目的重试设置在短暂故障后再次尝试，或别名的路由在这种失败时回退（[别名路由](../../concepts/alias-routes.md)）。
4. **绝不悄悄丢弃数据。** KPP 拒绝的内容（`Unsupported`）会在任何内容到达服务商之前，以应用自己的格式作为错误返回。`KppError` 从不被捕获后忽略。
5. **库 crate 中不出现 panic。** 除测试和可执行文件的启动阶段外，不使用 `unwrap`、`expect`、`panic!`、`todo!`、`unimplemented!`、可能 panic 的索引或 `unsafe`。工作区 lint 和 `#![forbid(unsafe_code)]` 强制执行这一点。
6. **机密信息绝不以未受保护的形式离开内存。** 服务商密钥、主密钥、API 密钥的机密部分、会话 ID、登录令牌、TOTP 密钥和密码都保存在自动脱敏的包装类型中。它们绝不会被写入日志或追踪、打印、存入 ClickHouse、由 API 返回或写进错误消息。
7. **金额绝不使用浮点数。** Rust 中用 `rust_decimal::Decimal`，PostgreSQL 中用 `NUMERIC`，ClickHouse 中用 `Decimal`。Valkey 中的实时支出计数器是向上取整的整数纳美元。
8. **每个端点一项权限，每次变更都有审计。** Platform API 的每个端点都恰好检查 `crates/kaeso-core/src/rights/catalogue.rs` 中的一项权限（[权限](../../concepts/rights.md)），`me/*` 和 `auth/*` 除外。`instance/*` 检查实例管理员标志。路由与其权限一起注册，因此缺少检查会导致测试失败。
9. **组织之间相互隔离。** 每个读取组织数据的查询，都按已认证上下文中的组织过滤，绝不只依据用户输入。
10. **迁移只向前推进。** 迁移在启动时于锁保护下运行，来自 `crates/kaeso-store/migrations/postgres` 和 `crates/kaeso-store/migrations/clickhouse`。已发布的文件绝不修改，所以修改 schema 就新增一个文件。需要手动步骤的迁移会使该版本成为主版本。
11. **OpenAPI 文档是生成的。** 操作的摘要和描述写在 `#[utoipa::path(summary = …, description = …)]` 中，类型描述写在 `#[schema(description = …)]` 中，字段、变体和查询参数的描述写在 `#[doc = "…"]` 中。用 `cargo run -q -p kaeso-instance -- openapi > openapi.json` 重新写出该文档。
12. **测试是确定性的。** 时钟和随机源通过注入提供，任何代码都不通过休眠来同步；测试按截止时间轮询。

## 配置

每项设置都是 `crates/kaeso-server/src/config/settings.rs` 中表格的一行：TOML 键、环境变量、类型、默认值、是否为机密，以及一句话说明。服务商设置是一个模式行 `providers.<id>.<field>`，表格会为 `crates/kaeso-core/src/provider.rs` 中的每个服务商和 `PROVIDER_FIELDS` 中的每个字段展开它。

`config/load.rs` 合并默认值、`KAESO_CONFIG` 指定的 TOML 文件和 `KAESO_*` 变量，包括用于机密的 `_FILE` 变量。它用 `toml` crate 读取文件，用 `config/duration.rs` 读取 `30s` 或 `1h 30m` 这样的时长，用 `config/size.rs` 读取大小，每个错误都会指明对应的设置。空的 `KAESO_CONFIG` 视为未设置。figment 之类的配置 crate 会成为键和默认值的第二个事实来源。

测试检查每个变量都与其键对应并能反向映射，且变量名不会冲突。它们还检查必填设置和机密没有默认值，以及 `deploy/kaeso.example.toml` 把除机密外的每项设置都设为默认值。测试还会把表格渲染成一个经过审阅的快照。修改设置会改变这个快照，并据此更新[配置](../../self-hosting/configuration.md)。

## 服务商 ID

服务商 ID 由小写字母和数字组成，中间用单个连字符分隔：`^[a-z0-9]+(-[a-z0-9]+)*$`。这条规则位于 `crates/kaeso-core/src/provider.rs` 的 `ProviderId` 和 `ID_PATTERN` 中，进入网关的每个 ID 都要经过它。这包括配置键和变量、Platform API 中的服务商密钥和目录模型、以及 KPMR 的导入。

编译期检查确保 `PROVIDERS` 中的每个 ID 都符合这条规则。PostgreSQL 中 `provider` 列的 CHECK 约束使用同一模式，由一个存储测试进行比对。另一个测试检查随附的 KPMR 快照中的每个服务商。

## 自定义服务商

组织自有的服务商存放在 `custom_providers` 表中，每个组织和 ID 一行。`crates/kaeso-core/src/providers.rs` 中的 `OrgProviders` 将 ID 解析为 `ProviderRef`：先找组织的自定义服务商，再找内置服务商，因此后续版本以已占用 ID 新增的内置服务商永远不会收到该组织的密钥。请求路径不会为此查询数据库：项目缓存的 `ProjectModels` 带有其组织的自定义服务商，对自定义服务商的每次修改都会清除该组织各项目的模型缓存。

自定义服务商使用原样的方言，Chat Completions 对应 `ChatProfile::OPENAI`，没有密钥被拒的消息，也没有账户登录。它的调用经过 `kaeso_upstream::guard`，即 OIDC 发现所用的同一地址检查。解析器在每次新建连接时检查名称解析到的每个地址，`check_literal` 在每次调用前检查 URL 中的 IP 地址，受保护的客户端不使用代理，并有自己的连接池。指标将每个自定义服务商标记为 `custom`；请求日志和用量保留其 ID。

## 模型数据

`crates/kaeso-core/data/kpmr.json` 是 [KPMR](../../kpmr/index.md) 目录（格式 1）的快照，包含 Kaeso 调用的服务商，使全新实例无需联网即可工作。其中的 `provider_ids` 列出 KPMR 知道的每个服务商，自定义服务商不能使用这些 ID。该目录的 `README.md` 记录快照的修订版本、KPMR 生成它的时间及其 SHA-256。

`kaeso_core::kpmr` 读取目录：检查格式，保留 Kaeso 调用的服务商，跳过无法解析或以其他单位计价的模型，并用受信任的密钥验证 Ed25519 签名。`Fields::from_kpmr` 把模型转换为目录字段。KPMR 把不知道的模态列表写成空列表，因此空的 `modalities.input` 或 `modalities.output` 视为未知，与缺失时相同，`decision` 类模型的输出除外；能力检查不会拒绝未知列表可能允许的输入或输出，由服务商答复。除名称、价格、限制和能力外，KPMR 还提供以下字段：

| 字段 | 来源 | 含义 |
| --- | --- | --- |
| `adaptive_thinking` | `reasoning.adaptive_thinking` | Anthropic 模型：是否接受 `thinking: {type: "adaptive"}`。为 `false` 时，KPP 会把其他格式的推理强度转换为思考预算 |
| `thinking_binding` | `reasoning.thinking_binding` | 对会把重放的思考块与产生它的对话进行核对的 Anthropic 模型（preserved thinking，例如 Claude Fable 5.1、Opus 5.5、Sonnet 5.5 和 Haiku 5.5）为 `true`。对这类模型，来自其他格式、重放 Claude 思考内容的请求，以及历史中调用了已不再声明的工具、或其思考因之前内容变化而被 Claude 拒绝的 Anthropic Messages 应用请求，会要求 Anthropic 丢弃对话已改变的思考块（[Anthropic Messages](../kpp/anthropic-messages.md)）。它只在自适应思考下生效，因为 `block_binding` 需要自适应思考。缺省表示不核对 |
| `forced_tool_choice` | `capabilities.forced_tool_choice` | 对拒绝强制工具选择（Anthropic 的 `tool_choice` `any` 或 `tool`）的模型为 `false`，网关会在调用服务商之前拒绝 `required`、`any` 或指定工具。缺省表示模型接受 |
| `efforts` | `reasoning.efforts` | 模型支持的推理强度级别；本版本不认识的级别会被略去 |
| `egress_dialect` | `gateway.egress_dialect` | Kaeso 发送的格式：服务商的某个方言，默认为其生成方言（OpenAI 为 `openai_responses`）。类型为 `embedding` 的模型，若其服务商支持 Embeddings 格式，则以 Embeddings 发送。未设置时，如果服务商在 `Provider::native` 中为该模型列出了应用的方言，生成请求或 Token 计数会以应用自己的方言发送（`pipeline::native_egress`） |
| `cache_write_1h_price` | `pricing.cache_write_1h` | 保留一小时的缓存写入价格；缺省时，或覆盖值设置了输入价格时，为输入价格的两倍 |
| `price_tiers` | `pricing.tiers` | 长提示词的价格：当请求的提示词（含缓存 Token）超过某一档的 `context_above` 个 Token 时，该请求的所有 Token（包括输出）均按该档价格计费。`kaeso_core::cost::prices_for_prompt` 选取提示词所超过的最高一档；该档未给出的价格沿用基础价格，其 1 小时缓存写入价格为该档输入价格的两倍，除非手动设置了该价格。覆盖值若设置了输入、输出、缓存读取或缓存写入价格而未设置档位，则会舍弃 KPMR 的档位；KPMR 中无法解析的某一档会被单独跳过 |
| `input_image_price`、`output_image_price`、`cache_read_image_price` | `pricing.input_image`、`pricing.output_image`、`pricing.cache_read_image` | 每百万图片 Token 的价格。图片 Token 是服务商报告为图片的那部分输入、输出或缓存读取（`Usage::input_image_tokens` 等字段）；它们按这些价格计费，没有这些价格时按输入、输出或缓存读取价格计费。设置了图片输出价格时，`output_price` 是文本输出的价格。只设置 Token 价格而未设置任何图片价格的覆盖会丢弃 KPMR 的图片价格 |
| `input_audio_price`、`output_audio_price`、`cache_read_audio_price` | `pricing.input_audio`、`pricing.output_audio`、`pricing.cache_read_audio` | 每百万音频 Token 的价格：服务商报告为音频的那部分输入、输出和缓存读取（`Usage::input_audio_tokens`、`output_audio_tokens`、`cache_read_audio_tokens`），例如转写模型的音频或 `gpt-4o-mini-tts` 的语音；没有这些价格时按输入、输出和缓存读取价格计费。只设置 Token 价格而未设置音频价格的覆盖会丢弃 KPMR 的音频价格 |
| `reasoning_price` | `pricing.reasoning` | 每百万推理 Token 的价格：服务商报告为推理的那部分输出（`Usage::reasoning_tokens`），在图像和音频输出之后计算；没有该价格时按输出价格计费。预算的最坏情况按两者中较贵的价格计算输出。只设置 Token 价格而未设置推理价格的覆盖会丢弃 KPMR 的推理价格 |
| `unit_prices` | `pricing.per_unit` 和 `pricing.per_unit_strict` | 每张图片、每百万像素、每秒、每分钟、每小时、每百万字符、每个视频或每百万视频 Token 的价格，计量输入（`input`）、输出（`output`）或实时会话（`session`），适用于 `size`、`quality`、`resolution`、`audio`（带声音的视频）、`duration`（视频的秒数）、`mode`、`style`、`voice_control`、`input_video`、`max_pixels`（不超过该像素数的图片）和 `duration_above`（长于该秒数的片段）都匹配的请求；`minimum_seconds` 是一个请求的最低计费量，例如 Groq 的 10 秒。语音按字符数计，转写稿按音频时长计，音效或音乐按其时长计，视频任务按服务商报告的视频 Token 计，实时会话按其时长计。`kaeso_core::cost::media_cost` 用请求的 `MediaUnits` 乘以这些价格并加到其 Token 费用上。在已知条件匹配的价格中，它取匹配最多的一个，再取范围最窄的；对于请求未指明的条件，取与其余条件匹配最多者中的最低价格。`mode`、`style`、音色和 Kling 的 `sound` 来自请求的附加字段（`kaeso_core::cost::video_settings`、`image_style`）。只设置自己的 Token 价格而未设置按单位价格时，会丢弃 KPMR 的按单位价格，每次搜索的价格除外。自己的每次搜索价格会保留 KPMR 的其他按单位价格，自己的其他按单位价格则会保留 KPMR 的每次搜索价格。`per_unit` 中无法解析的单个按单位价格会被单独跳过；`per_unit_strict` 中带有 Kaeso 不认识的字段或单位的条目会使整个列表被丢弃（[严格的按单位计价](../../kpmr/catalogue.md#严格的按单位计价)）。 `per = "search"` 的价格是服务商每次执行网页搜索的费用（`Usage::web_searches`），例如 Anthropic 和 OpenAI 的 0.01 美元；有搜索但没有该价格的回复，其费用记为部分未知。`per = "query"` 的价格只能用于 `input`，是重排序请求每次查询的价格（`MediaUnits::queries`）：取回复报告的搜索单位，否则取 `cost::rerank_queries`，在按此计费的服务商每 100 个文档算一次，其他服务商每个请求算一次。`input` 的百万像素取自请求所上传图片的文件头（`cost::input_pixels`）；链接的图片则使其未知，因此费用部分未知，预算的最坏情况没有上限。 |
| `decisions` | `kind`、`decisions` | 决策模型回答的内容：KPMR 类型 `decision` 对应 `only`，其后是 `question_types`、`max_questions`、`max_options`、`max_levels` 和 `max_images`。决策不遵循 `egress_dialect`：每个服务商的 `Provider.decisions` 表指明它接受决策的格式和配置，与媒体的 `images` 和 `videos` 相同，因此 `gpt-6-luna` 在同一个 ID 下既是聊天模型也是决策模型 |
| `lifecycle` | `lifecycle` | 服务商宣布、弃用和停用该模型的日期及其替代模型；`model_lifecycle` 任务和控制台中即将停用的模型会读取它（[模型生命周期](../../concepts/model-lifecycle.md#kpmr-发布的内容)） |

目录条目的值取自其覆盖值，否则取自 KPMR。除非 `KAESO_KPMR_SYNC` 为 `false`，`kpmr_sync` 任务每分钟检查一次网关是否该再次询问 KPMR，依据是 `KAESO_KPMR_INTERVAL` 或目录的 `refresh_seconds`。它发送保存的 ETag，把 `304` 视为未变更，拒绝没有受信任密钥签名的目录，并把结果连同 ETag 存入 PostgreSQL。带 `Retry-After` 的 `503` 或 `429` 会让任务循环在这段时间后再次运行它（`JobError::retry_in`），对服务商筛选的 `400` 会不带筛选再请求一次。其他实例通过 Valkey 重新加载。启动时，存储的快照和内置快照中较新的一个生效。由服务商或字段较少的版本存储的数据，会从内置快照补齐缺少的服务商，并立即重新获取，即使 KPMR 没有变化。

发布前刷新快照：

```bash
cargo xtask kpmr
```

该任务为 Kaeso 调用的服务商下载 `https://kpmr.kaeso.app/v1/catalogue`，用内置密钥验证签名，并检查网关能读取每个模型。`--url` 或 `KPMR_URL` 更改地址，`--public-keys` 或 `KPMR_PUBLIC_KEYS` 信任更多密钥。随后它按 KPMR 发送的原样写入目录，并写入 `crates/kaeso-core/data/README.md` 中的表格，测试会检查两者一致。

## 后台任务

每个网关都会运行 `crates/kaeso-server/src/jobs/mod.rs` 中的任务：每个任务先随机等待最多 30 秒，然后按各自的间隔运行。每个任务运行前都会获取一个 PostgreSQL advisory lock，因此一个安装中同一时间只有一个网关运行它，其他网关跳过这一轮。一个网关的所有锁都由连接池之外的一条连接持有（`crates/kaeso-store/src/pg/advisory.rs`）。`kaeso_job_runs_total` 按结果统计每次运行。

| 任务 | 间隔 | 作用 |
| --- | --- | --- |
| `webhooks` | 5 秒 | 发送到期的 Webhook 投递（[Webhook](../../console/webhooks.md)） |
| `log_jobs` | 30 秒 | 删除 ClickHouse 中某段时间的请求日志，并缩短其保留期 |
| `account_renewal` | 1 分钟 | 在 ChatGPT 和 Grok 账户的访问令牌到期之前为其续期 |
| `media_jobs` | 1 分钟 | 向服务商询问尚未计费的已启动视频和图片生成，为已结束的计费，并续期仍在运行的任务在硬性预算中占用的金额（[视频](../../api/videos.md#费用和日志)） |
| `notifications` | 1 分钟 | 在实例时区早上 8:31 发送等待中的摘要、每月成本报告和每周摘要（[邮件](emails.md#通知)） |
| `mcp_sync` | 1 分钟 | 同步 `mcp_servers.sync_interval` 已过的每个 MCP 服务器的工具 |
| `update_check` | 1 分钟 | 到期时检查新版本，并启动自动更新（[更新](updates.md)）；随后读取 Kaeso 维护者发布的公告 |
| `batches` | 5 分钟 | 向服务商询问未完成的批处理并记录其用量 |
| `kpmr_sync` | 1 分钟 | 到期时获取模型数据（[模型数据](#模型数据)） |
| `exchange_rates` | 5 分钟 | 在上次成功获取 6 小时后、或上次失败 15 分钟后获取欧洲央行的参考汇率（[货币](../../concepts/currencies.md)） |
| `model_lines` | 10 分钟 | 按各自的策略把每个项目的模型系列移到服务商最新的模型 |
| `org_deletion` | 10 分钟 | 删除到期应删除的组织 |
| `cleanup` | 1 小时 | 删除过期的会话、令牌和邀请、旧的智能体活动和 Webhook 投递、已结束的公告，以及 30 天前的用量写入 ID 和已存储响应的记录，移除由早期版本归档的密钥所遗留的限额，并撤销未使用的智能体 |
| `key_expiry_warnings` | 1 小时 | 在 API 密钥或平台密钥到期前 7 天和 1 天发送邮件 |
| `model_lifecycle` | 1 小时 | 发送模型停用的公告和警告，并在停用当天迁移到替代模型或添加替代模型（[模型生命周期](../../concepts/model-lifecycle.md)） |

## 用量和请求日志

模型 API 把每个结束的请求交给一个接收器。它把请求的用量加到内存中的一个批次里，按天、项目、密钥、成员、模型、路由以及付费的服务商密钥归类，并每 10 秒把该批次写入 PostgreSQL 的 `usage_daily`。同一个接收器还会在 Valkey 中计入限额计数器，这些计数器从 `usage_daily` 和该批次重建。重建会等待那些已加入批次但尚未计入计数器的请求（`limits::Charging`），因此每个请求只计一次。读取合计的语句同时返回这些合计已包含该网关的哪些写入，重建再从内存中加上其余的写入（`usage::Reading`），因此期间完成的写入或丢失了应答的写入也只计一次。读取之前，重建会标记缺失的计数器，并让其他网关写入它们持有的用量（`limits::others`，使用单独的频道，因为不认识某条消息的旧版本会清空其缓存）。遇到标记的计费会以其写入的 ID 暂存在标记旁，重建再加上合计中未包含其写入的那些计费。每个网关同一时间只发出一个询问，期间需要询问的请求共用下一个，因此一天刚开始时不会为每个预算各发一个询问。如果有网关没有应答，或询问无法发出，`limits::raise` 会在 15 秒后再比较一次，且绝不会调低计数器。请求按其结束时生效的限额计入；如果届时无法读取限额，则按请求开始时的限额计入（`Outcome::limits`）；它可能涉及的其他限额，其计数器会在再次读取前丢弃（`Distrusted`）。用量页面、Platform API 的 `usage` 端点以及实例中各组织的合计只读取 `usage_daily`；按实例日期读取时使用视图 `usage_local_days`。

`usage_daily` 按 UTC 日期保存。旁边的 `usage_zone_days` 按实例时区的日期保存（`kaeso_store::pg::zone_days`），每次写入都在同一事务中同时写入两者；`usage_local_days` 从前者读取 `usage_zone_runs.since` 之前的日期，其余从后者读取。每个时区是一次统计：任务 `usage_days` 根据一刻钟数据统计，每步一天，从最近一天往回直到一刻钟数据仍保留的第一天，期间继续显示原有的统计，完成后一次性替换。每一步持有所有用量写入共享的锁（`locks::USAGE_ZONE`），只持续统计一天所需的时间，并记录进度，因此网关停止时不会丢失任何数据，期间更改时区则重新开始统计。一刻钟数据不包含格式、付费密钥、媒体和无价格的请求，因此同一天中仅在这些方面不同的行按比例划分。之后该任务每分钟将今天、昨天以及轮流选取的一个更早日期与其一刻钟数据比较，并重新统计不一致的整天：更新期间旧版本的网关只写入其他表，而且可能延迟写入。重新统计后仍存在的差异会记录在 `usage_zone_gaps` 中，并在日志中警告一次；在差异发生变化之前，该日期保持不变。使用 UTC 的实例没有统计，也不会额外写入。

每次 flush 是一个事务，带一个 UUID，由 `usage_writes` 最先记录（`add_usage_once`），同时写入一并统计的工具调用。写入的 ID 在其批次开启时就已确定：批次的每个分片在统计的内容旁保存这个 ID，每次 flush 都会关闭当前批次并开启下一个。因 PostgreSQL 不可用或冲突而失败的写入会保留它的行和 ID 并首先重试，因此一次丢失了应答的写入第二次不会再增加任何内容；有写入在等待时关闭的批次会并入下一个尚未尝试过的写入，因此等待的始终是两次写入，而不是每次 flush 多一次。PostgreSQL 因数据而拒绝的写入会拆成每行一次的写入，其 ID 由批次的 ID 推导得出。分片统计的每一行还会在同一个加锁步骤中以当前批次的 ID 交给日志（`services/usage/spool.rs`），同一密钥和模型的行在那里累加。后台任务从收到第一条通知起收集 50 毫秒的用量数据，其中包括等待上一次同步的时间。然后把它们按每次写入一行追加到暂存文件夹中的 `journal-<uuid>/<写入 ID>.jsonl` 并同步到磁盘；一次写入只有在它的行都已落盘后才会发往 PostgreSQL，写入完成后删除它的文件。网关运行期间一直锁定（`flock`）该文件夹的 `lock` 文件，因此无论进程以何种方式结束，锁都会释放。启动时在后台读取能拿到锁的日志，把每次写入的行累加为其网关当时取走的那次写入，并读取旧版本在关闭时写入的文件；文件中的每次写入都完成后删除该文件。关闭时，`usage::flush_at_shutdown` 先等待正在进行的写入，然后与请求日志的最后一次 flush 同时重试 10 秒，剩余部分留在日志中。

有统计范围的限额，其计数器键包含该范围（`Limit::counter`）。范围改变时，限额改用新的计数器，按新范围的用量重建。进行中的请求、任务和批处理的预留保存在 `Limit::holds` 下，每个限额和周期一个键。范围扩大时它们继续计入，并由发起者在原处释放。

组织的限额是与每个项目的限额并列的独立缓存列表，请求会计入统计其项目的组织限额（`Limit::counts`）。它们的计数器从整个组织的 `usage_daily` 重建，并按其项目和范围筛选。

同一次写入还会写 `usage_quarter_hours`，按 UTC 15 分钟归类（每个时区的偏移都是 15 分钟的整数倍）且不含服务商密钥，每日清理会删除其中超过 95 天的行。`overview` 路由从中读取今天和平常的一天，按实例时区的日期计算（`kaeso_core::calendar`），调整时钟的日子有 92 或 100 个一刻钟，并将过去的日子在内存中保留 15 分钟，因为它们不再变化。限额的窗口（`Limit::start`、`Limit::instance`）是组织时区内的自然周期，在加载限额时确定；滚动窗口则是按完整 UTC 小时计的最近若干小时或天。从 UTC 午夜开始的窗口（例如 UTC 下使用默认开始时间的每个每日和每月限额）保留原有的计数器键和从 `usage_daily` 的重建，直到其时区第一次更改：此后窗口的键会带上时区最近一次更改的时间（`Limit::zone_changed`，由 `organizations` 和 `instance_settings` 上的触发器维护），因此改回原时区时会重新计数。其他窗口从 `usage_quarter_hours` 自窗口开始处重建；窗口更早时，从 `usage_quarter_hours_since` 起重建，之前的部分读取 `usage_daily` 中的完整天数。滚动计数器是由小时字段组成的哈希，准入时求和并裁剪（`REBUILD_ROLLING` 用 `used_by_hour` 填充）；其预留也按开始的小时记录，窗口移过该小时后这些预留不再计入；批处理除外，它在结果确定时才计费。计数器的键带有时区更改（`Limit::instance`），而预留只按窗口记录（`Limit::window`），因此不移动窗口的时区更改会保留它们。这类窗口的提醒在 `limit_alerts_sent` 中按窗口开始时间去重。

请求日志通过各自的缓冲区写入 ClickHouse 的 `request_log` 和 `request_content`。没有 `clickhouse.url` 时，`AppState::clickhouse` 为 `None`：网关不运行 ClickHouse 迁移，不启动日志写入器，不为日志保留请求体，日志端点返回 `404`。Anthropic Messages、Chat Completions、Responses 或 Gemini 格式的请求体，会把历史中每个不小于 512 字节的元素（`system`/`instructions`/`systemInstruction`、每条消息或输入 item、每个工具）在每个项目中只存一次到 `request_content_part`，以其 SHA-256 的前 16 字节为键，并在原位置保留 `{"$kaeso_part":"<hash>"}`；`request_parts` 记录其数量，读取时按字节原样拼回。按项目缓存已写入的哈希，同一部分每小时最多重写一次；按时间范围删除时，`last_at` 距范围结束不足一小时的部分会被保留。在写入之前，等待同一部分的各行共享一份副本，它只按一次计入 `logs.buffer_size`；日志写入器的批次不经过 ClickHouse 的异步插入，以免等待。用量迁移到 PostgreSQL 后，ClickHouse 迁移 0007 删除了 ClickHouse 自己的 `usage_daily`。通过 MCP 门户的工具调用写入 `tool_calls` 和 `tool_call_content`。

视频任务比启动它的请求存在得更久，因此 PostgreSQL 的 `videos` 表保存每个任务：其项目、服务商的任务 ID、启动时使用的服务商密钥和价格，以及最后看到的状态。启动任务时记录日志，不产生费用。第一个看到任务结束的获取或下载请求会在一条条件 `UPDATE` 中设置 `accounted_at`，只有设置成功的请求才把完成的任务交给接收器，因此并发请求对一个视频只计费一次（[视频 API](../../api/videos.md#费用和日志)）。`media_jobs` 任务在一天内每分钟询问一次尚未计费的任务；之后再询问最后一次，并在同一条条件 `UPDATE` 中把仍在运行或无法询问的任务以失败结束（`end_overdue`），后者不带用量单位，`kaeso-cost` 将其读作未知。`image_generations` 中的 ElevenLabs 图片生成也按同样方式处理。

## 运行中的请求

每个网关都在 `services::running::Running` 中保存它当前正在处理的请求：一个从请求 ID 到条目的映射，分为 64 个分片，每个分片有自己的锁。请求到达时添加自己的条目，它的 `Live` 句柄在被丢弃时移除条目，因此任何退出方式都会将其移除：回复、错误、应用断开连接、关闭或 panic。句柄会先记录状态（如果有），否则记为 499。请求的进度是一次原子写入：阶段、首次输出，以及每个流式批次一次的估算输出 token 数。只有发送一次尝试时才会短暂持有锁，用于更新条目的模型和服务商，因此请求路径不会等待任何查看者，也不会为每个 token 分配内存。当有控制台在查看时（无论在本网关还是其他网关），已结束的条目会保留 10 秒，每个分片最多 128 个，以便控制台仍能获知其状态；无人查看时，已结束的请求不会留下任何内容。

`GET …/logs/running` 以服务器发送事件的形式流式传输这些请求。每个流每 250 毫秒检查一次，读取其项目的条目，应用请求日志的筛选，并且只在有变化时写入事件：新增或变化的请求会完整发送，增长的输出作为 `progress` 发送，已结束的请求附带其状态。一个网关最多服务 256 个流（`MAX_WATCHERS`）。每个流在两分钟后结束，网关关闭时也会立即结束，因此会重新检查权限，关闭也不会等待任何流。

同一安装中的网关只在有控制台查看时才通过 Valkey 共享运行中的请求。控制台所在的网关在 `live:w:{project}` 中标记该项目，这是一个从网关到过期时间的哈希，每 2 秒续期一次。每 500 毫秒，在其他网关查看的项目中有请求的网关会把这些请求写入 `live:r:{project}` 中属于自己的字段。流每 500 毫秒读取其他网关的字段，并忽略超过 2 秒的字段。没有 Valkey 时，控制台只能看到自己网关上的请求。

## 记录的回复

开启内容记录后，网关把每个聊天回复以 `kaeso_kpp::Response` 的 serde JSON 形式，把图片、语音或转写回复以按其类别包裹的 `kaeso_kpp::Reply` 的 serde JSON 形式（格式 2，例如 `{"format": 2, "image": {…}}`），存入 ClickHouse 中 `request_content` 的 `reply` 列。控制台的日志查看器按存储的原样绘制它。组织最多可以保留内容 36,500 天，所以之后的每个控制台版本都必须还能读取今天记录的回复。未保留的媒体以 `{"kaeso_media": {"media_type", "bytes", "reason"}}` 的形式存储，取代其 base64 文本，图片还带有 `width` 和 `height`；`reason` 为 `not_kept`，超出请求 10 MiB 额度的文件则为 `too_large`。保留的媒体仍是收到时的 base64 文本。

- **第一种形式没有版本字段。** `crates/kaeso-server/src/services/snapshots/` 中的快照为有代表性的回复固定了这种形式，KPP 类型的 serde 变化会让 `logged_replies_keep_the_v0_1_form` 失败。
- **改变这种形式就是格式变更。** 从第一次变更起，网关会在回复中写入一个 `format` 编号，第二种形式为 `2`。控制台学会新形式，同时保留每种旧形式的渲染器。仅仅接受变化后的快照永远不够。
- **控制台只读取它认识的内容。** 没有 `format` 的回复用当前渲染器绘制；带任何 `format` 值的回复则显示为存储的 JSON 并附上说明（`apps/console/src/features/project/logs/render.ts` 中的 `isKnownReplyForm`）。

## 以 JSON 存储的设置

价格、模型覆盖、别名路由、防护规则、智能体防护和自定义服务商的决策 API 以 JSON 形式存储在 PostgreSQL 中。它们可能由较新的版本写入：有人回退到本版本之后，以及滚动更新期间两个版本同时运行时。

- **用 `kaeso_core::stored::read` 读取**，而不是 `serde_json::from_value`。它会略过本版本不认识的字段，而同一类型在 API 中会拒绝这些字段（`deny_unknown_fields`）。
- **用 `stored::keeping` 写回**，它会在更新修改的内容中保留这些字段。
- **限定适用范围的内容绝不会被单独略过**。带有未知条件的单位价格会整条略过，因此它所计价部分的费用为未知。限定价格档位的字段也是如此：新增这种字段时，请为 `price_tiers` 加上 `known_items`，因为目前档位中的未知字段会被略过。
- **带有未知规则或步骤的路由无法读取，但其别名保留名称**。`Catalogue::resolve` 会拒绝它，因此不会有请求绕过别名到达同名模型。凡是要查询哪些别名使用某个模型，都通过 `ProjectAliases`；它根据 JSON 中的 ID 找出无法读取的路由所用的模型。
- **类型新增字段、规则或步骤时，重命名 Valkey 中包含该类型的缓存**（`Caches::new`）：较旧版本写入的条目没有这些内容。
- **有些 JSON 要么完整读取，要么不读取**：预置密钥的请求、评估运行所用的评分器，以及自带版本号的用量暂存文件。

## 错误消息

控制台会把 Platform API 的 `message` 原样显示在提示消息中，所以每条消息都是一个简短的句子：

- 按代码中的写法最多 90 个字符（包括占位符），填入值后最多 120 个字符，并以句号结尾。
- 只有一句：两个意思用分号连接（`Your session has ended; sign in again.`），或者去掉第二个。不用“e.g.”之类的缩写，也不换行。
- 说明哪里出了问题，合适时说明该怎么做。字段名写成代码格式，并把字段放进 `param`。
- 不出现内部名称（例如 ClickHouse、Valkey、配置键或模块路径），也不在末尾附加技术细节。这些内容用 `tracing` 写入日志。
- 内部原因（例如 `ApiError::internal` 和日志行）以小写字母开头。给人看的消息以大写字母或代码格式开头。

`crates/kaeso-server/tests/server/error_copy.rs` 扫描 Platform API 背后的代码，发现违反这些规则的消息就会失败。集成测试会检查收到的每个回答（`crates/kaeso-server/tests/server/common/copy.rs`）。模型 API 沿用服务商的错误格式，所以这些规则不适用于它。
