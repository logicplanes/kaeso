---
title: Chat Completions 模型厂商
description: 通过 Chat Completions 提供自家模型的模型厂商增加了什么，以及编解码器如何适配它们。
order: 6
nav: 模型厂商
---

提供自家模型的模型厂商（例如 DeepSeek、Moonshot 和 Cohere）使用 [OpenAI Chat Completions](openai-chat.md)，但各有差异。在修改它们的配置之前，请先在这里查看每个厂商增加的内容；它们的配置在[服务商配置](openai-chat-providers.md#服务商配置)表中，其他服务商见 [Chat Completions 服务商](openai-chat-providers.md)。

它们的 fixture 位于 `fixtures/openai_chat/providers/<id>/`（[fixtures](fixtures.md)）。

## DeepSeek

来源：DeepSeek 的 [API 参考](https://api-docs.deepseek.com/api/create-chat-completion)、[思考模式指南](https://api-docs.deepseek.com/guides/thinking_mode/)和[错误码](https://api-docs.deepseek.com/quick_start/error_codes)（2026-10-19 阅读），以及 `fixtures/openai_chat/providers/deepseek/` 中的实时录制。

| DeepSeek 字段 | KPP | 说明 |
|---|---|---|
| `thinking`（请求） | extras | 请求发往其他方言时会被拒绝，与其他仅限 Chat 的字段相同。 |
| `message.reasoning_content`、`delta.reasoning_content` | `Block::Reasoning` | 通过配置的 `reasoning_fields`。Chat 应用会原样收到它们；Chat 应用带有该字段的助手轮次会将其发回 DeepSeek。Anthropic Messages 应用得到 `thinking` 块，Responses 应用得到推理项；它们发回时，该推理会以 `reasoning_content` 返回给 DeepSeek（[推理](reasoning.md)），这正是其思考模式在工具调用轮次中所期望的。 |
| `usage.prompt_cache_hit_tokens`、`prompt_cache_miss_tokens` | 用量的 `raw` | 命中数等于 `prompt_tokens_details.cached_tokens`，后者按缓存读取类型化。 |

当模型可以调用工具时，DeepSeek 会编译工具参数 schema 中的每个 `pattern`，其引擎读不懂某个 pattern 时就以 400 `Invalid schema for function '<name>': "<pattern>" is not a "regex"` 拒绝请求；`tool_choice: "none"` 时它不检查这些 pattern。2026-11-07 通过 Kaeso 网关实时探测，每个请求一个 pattern：它接受 `\x00`、`\u0000`、`\u{41}`、`\cA`、`\p{L}`、`\p{Letter}`、前瞻和后顾、指向已存在分组的编号反向引用、占有量词 `a++` 和嵌套量词；它拒绝 `\0`（Claude Code 的 Artifact 工具发送 `^[^\0]*$`）、八进制 `\07`、没有分组的 `\1`、`\Z`、`\x0`、原子分组 `(?>a)`、`[\b]`、`[]`、裸露的 `a{`、未闭合的分组和 `(?<x>a)\k<x>`。配置中的 `tool_patterns(ToolPatterns::Compiled)` 改写其中含义不变的 ECMAScript 转义（`\0` → `\x00`，`[\b]` → `[\x08]`），并省略带命名反向引用或空字符类的 pattern；其余的本身也不是合法的 ECMAScript，会原样到达 DeepSeek（[服务商配置](openai-chat-providers.md#服务商配置)）。
| 服务器繁忙时发送的 `: keep-alive` 行和空行 | `Extra` | 与其他 SSE 注释一样，仅限同一方言。 |
| HTTP 402 | `Billing` | 余额不足，无论 `code` 为何。 |
| `developer` 消息导致的 HTTP 422 | `InvalidRequest` | DeepSeek 不认识该角色；应用会收到 DeepSeek 的错误。 |
| 额外的模型字段（`name`、`context_window`、`max_output_tokens`、`input_modalities`、`output_modalities`、`effort`、`api_capabilities`） | 模型 extras | DeepSeek 的模型列表没有 `created`。 |

## SpaceX

来源：xAI 的 [Chat Completions 参考](https://docs.x.ai/developers/rest-api-reference/inference/chat-completions)和[模型参考](https://docs.x.ai/developers/rest-api-reference/inference/models)（2026-10-19 阅读），以及 `fixtures/openai_chat/providers/xai/` 中的实时录制。SpaceX 自身的格式是 [OpenAI Responses](openai-responses.md#使用此格式的服务商)；模型通过其 `egress_dialect` 使用 Chat Completions。

| SpaceX 字段 | KPP | 说明 |
|---|---|---|
| `message.reasoning_content`、`delta.reasoning_content` | `Block::Reasoning` | 通过配置的 `reasoning_fields`。Chat 应用会原样收到它们；Anthropic Messages 应用得到 `thinking` 块，Responses 应用得到推理项（[推理](reasoning.md)）。 |
| `citations`、`system_fingerprint`、`service_tier` | extras | 发往其他方言时省略。 |
| `max_completion_tokens`（请求） | `sampling.max_output_tokens` | SpaceX 只把它用于可见输出，不用于推理 token（Chat Completions 参考；`responses/recorded-max-completion-tokens-reasoning`：要求 20，可见 18 个、推理 271 个 token）。用量两者都计入，因此输出可能超过上限；在硬性预算和 Token 速率下，网关为 Grok 5 之前的 SpaceX 推理模型（`PROVIDERS` 中的 `reasoning_beyond_output_limit`）预留模型自身的输出上限（[限额与预算](../../console/limits-and-budgets.md)）。 |
| `usage.num_sources_used`、`cost_in_usd_ticks`、`prompt_tokens_details.text_tokens` 和 `image_tokens` | 用量的 `raw` | Token 数按上文的类型化字段处理。SpaceX 的 `completion_tokens` 不含推理，推理计入 `total_tokens`，因此输出为 `completion_tokens` 加 `reasoning_tokens`。 |
| `{"error": "<message>"}`，400 时带有 `"code": "invalid-argument"` | `KppError` | 该字符串即为错误消息，应用以 OpenAI 错误格式和 SpaceX 的状态码收到它。密钥错误时返回 400，消息以 `Incorrect API key provided` 开头；SpaceX 的 `refused_key_messages` 列出了该消息，因此网关会报告密钥被拒绝。 |
| 推理模型的 `presence_penalty`、不支持推理的模型的 `reasoning_effort` | | SpaceX 返回 400，应用会收到该错误。对于目录中标为不支持推理的模型，网关会省略推理强度（[没有推理强度等级的模型](reasoning.md#没有推理强度等级的模型)）。 |
| `search_parameters`（请求） | extras | 实时搜索已弃用，SpaceX 返回 410；应用会收到这个 410。 |
| 额外的模型字段（`aliases`、以美分计的每 1 亿 Token 价格、`capabilities.reasoning_effort`、图像的 `pricing`） | 模型 extras | |

## Moonshot

来源：Moonshot 的 [Chat Completions](https://platform.kimi.ai/docs/api/chat)、[模型参数](https://platform.kimi.ai/docs/api/models-overview)、[思考模型](https://platform.kimi.ai/docs/guide/use-thinking-models)、[Partial Mode](https://platform.kimi.ai/docs/guide/use-partial-mode-feature-of-kimi-api)和[错误](https://platform.kimi.ai/docs/api/errors)页面（2026-10-30 阅读），以及 `fixtures/openai_chat/providers/moonshotai/` 中用 `kimi-k2.6` 和 `kimi-k3` 录制的实时记录。

| Moonshot 字段 | KPP | 说明 |
|---|---|---|
| `message.reasoning_content`、`delta.reasoning_content` | `Block::Reasoning` | 通过配置中的 `reasoning_fields`，与 DeepSeek 相同。关闭思考时，Moonshot 发送 `reasoning_content: ""`，它保留为 extras。其他格式的应用发回的推理会以助手轮次中的 `reasoning_content` 送达 Moonshot，这正是 Moonshot 对其思考模型的要求。 |
| `thinking: {type}`（请求） | extras | `kimi-k2.6` 的开关；`kimi-k2.7-code` 只接受 `enabled`（否则返回 400）。Chat 应用发送的按原样发送；请求发往其他方言时被拒绝，与其他仅限 Chat 的字段相同。 |
| `reasoning_effort` | `reasoning.effort` | K3 模型的文档列出 `low`、`high` 和 `max`，KPMR 也是如此，因此 Kaeso 在发送前拒绝其他级别。Moonshot 本身也接受 `none`，此时关闭思考（`responses/recorded-reasoning-effort-none`）。`kimi-k2.6` 在 `none` 时关闭思考；`kimi-k2.7-code` 始终思考，对 `none` 返回 400。 |
| `temperature`、`top_p`、`n`、`frequency_penalty`、`presence_penalty` | `sampling` | 每个模型只接受一个值：`temperature` 为 1（关闭思考的 `kimi-k2.6` 为 0.6），`top_p` 为 0.95，`n` 为 1，惩罚参数为 0。其他值会得到 400 `invalid temperature: only 1 is allowed for this model`（`errors/recorded-temperature`、`errors/recorded-top-p`）。目录将这些模型标记为不接受 `temperature`，因此 Kaeso 会省略 1 以外的值，并在 `kaeso-left-out` 中列出；其他值按发送时的原样到达 Moonshot。 |
| `max_tokens`、`max_completion_tokens` | `max_output_tokens` | 两者都生效（`responses/recorded-max-tokens-honoured`、`responses/recorded-max-completion-tokens-honoured`）；思考内容计入上限。 |
| 最后一条 assistant 消息中的 `partial: true` | 消息 extras | Partial Mode：回复接着该消息续写，不含预填内容。`partial_prefill()` 为其他格式的应用加上它；没有它时，Moonshot 会重新回答并重复预填内容（`responses/recorded-prefill-without-partial`）。 |
| `developer` 角色 | `Role::System` | 返回 400 被拒绝；`system_role()` 改为发送 `system`。 |
| `usage.cached_tokens`（与 `usage.prompt_tokens_details.cached_tokens` 并列）以及 `prompt_tokens_details.cache_write_tokens` | `Usage` | 缓存数量从 `prompt_tokens_details` 读取；顶层的副本保留在原始用量中。 |
| `logprobs`、`top_logprobs`、`stop`、`seed`、`response_format`、`tool_choice`、`prediction`、`user`、`safety_identifier`、`prompt_cache_key`、消息中的 `name` | 发送 | Moonshot 接受这些字段。模型思考时，它对 `tool_choice: "required"` 返回 400（`errors/recorded-tool-choice-required-thinking`）。 |
| `logit_bias`、`functions`、助手消息中的 `refusal` 内容部分 | 发送 | Moonshot 返回 400，应用会以自己的格式收到（`errors/recorded-logit-bias-refused`）。 |
| `audio`、`metadata`、`modalities`、`parallel_tool_calls`、`service_tier`、`store`、`verbosity`、`web_search_options` | 拒绝 | Moonshot 返回 200 并忽略它们；配置在发送前拒绝它们。`parallel_tool_calls: true` 则会被省略（[服务商配置](openai-chat-providers.md#服务商配置)）。 |
| OpenAI 格式的错误，带有 Moonshot 自己的 `type`，例如 `invalid_authentication_error`、`resource_not_found_error` 或 `rate_limit_reached_error` | `KppError` | 类型取决于状态码；根据 Moonshot 的错误页面，`exceeded_current_quota_error`（余额用尽时的 429）属于计费拒绝，`engine_overloaded_error`（429）属于过载（`errors/exceeded-current-quota`、`errors/engine-overloaded`）。速率限制消息中含有账户的组织和密钥 ID（`ak-…`）；网关会从每条服务商错误消息中去掉两者。 |
| `GET /v1/models`：OpenAI 的列表，`owned_by: "moonshot"`，每个模型还带有 `context_length`、`supports_reasoning`、`reasoning`、`modalities` 等字段 | `ModelList`、extras | 错误的密钥会得到 401，因此模型检查能发现它。 |

## Perplexity

来源：Perplexity 的 [OpenAPI 文档](https://docs.perplexity.ai/openapi.json)（`POST /v1/sonar`）、其[迁移指南](https://docs.perplexity.ai/docs/agent-api/migrate-from-sonar/how-to.md)和[速率限制](https://docs.perplexity.ai/docs/admin/rate-limits-usage-tiers.md)页面，以及其 [Python SDK](https://github.com/perplexityai/perplexity-py) 在提交 `1a79c5d` 中的类型，查阅于 2026-11-12。由于没有密钥，`fixtures/openai_chat/providers/perplexity/` 中的 fixtures 根据这些来源构建，而非录制。Perplexity 已于 2026-09-27 结束对 Sonar Chat Completions 的支持；它仍通过 Agent API 作答。

| Perplexity 字段 | KPP | 说明 |
|---|---|---|
| `POST /v1/sonar` | `ChatProfile::at_path` | Perplexity 没有 `/v1/chat/completions`。 |
| `search_mode`、`search_domain_filter`、`search_language_filter`、`search_recency_filter`、日期过滤器、`return_images`、`return_related_questions`、`enable_search_classifier`、`disable_search`、`language_preference`、`web_search_options` | extras | 对 Chat 应用按原样发送；来自没有这些字段的其他格式时为 `Unsupported`。 |
| `citations`、`search_results`、`images`、`related_questions` | extras | 按原样返回给 Chat 应用；对其他方言省略，这些应用收到带 `[1]` 标记的文本。 |
| `usage.cost`、`citation_tokens`、`num_search_queries`、`search_context_size` | `raw` 用量 | Kaeso 按目录中的 token 价格记录成本；搜索费用 `cost.request_cost` 不包含在内。 |
| 回复选项中 `message` 旁的 `delta` | extras | 对 Chat 应用往返保持不变。 |
| 流式块带有 `delta`、目前为止的消息、引用、累计的 `usage`、`status` 和 `type`，没有 `[DONE]` | 事件、`Usage` | 文本来自 `delta`；以最后一次用量为准。`stream_mode: "concise"` 被拒绝。 |
| 429 `{"error": {"type": "request_rate_limit_exceeded", "code": 429}}`，带 `Retry-After` | 种类为 `RateLimited` 的 `KppError` | `token_rate_limit_exceeded` 会指明时间窗口 `TPM` 或 `TPH`。 |
| 422 `{"detail": [{"loc", "msg", "type"}]}` | 种类为 `InvalidRequest` 的 `KppError` | 第一个条目给出消息和字段。 |
| `GET /v1/models` | `ModelList` | 列出 Agent API 的模型，例如 `perplexity/sonar` 和 `anthropic/claude-opus-5`，而不是 `/v1/sonar` 接受的 ID，因此该服务商的模型列表不完整。 |

## Cohere

来源：Cohere 的 [Compatibility API](https://docs.cohere.com/docs/compatibility-api) 页面（2026-10-30 查阅），以及 `fixtures/openai_chat/providers/cohere/` 中使用 `command-a-03-2025`、`command-a-reasoning-08-2025` 和 `command-a-vision-07-2025` 的实时录制。Kaeso 的基础 URL 为 `https://api.cohere.ai/compatibility`，使用 `Authorization: Bearer`。

| Cohere 字段 | KPP | 说明 |
|---|---|---|
| `developer` 消息、`max_completion_tokens`、`seed`、`tool_choice`（`auto`、`none`、`required`、指定函数）、严格工具、带 JSON Schema 的 `response_format`、视觉模型上的 `image_url` 部分 | 与 OpenAI 相同 | 录制于 `responses/`。`developer` 消息的作用与 `system` 消息相同。 |
| `message.reasoning_content`、`delta.reasoning_content` | `Block::Reasoning` | 通过配置的 `reasoning_fields`；`completion_tokens_details.reasoning_tokens` 计入其中。 |
| `reasoning_effort` | `reasoning.effort` | 仅 `none` 和 `high`；目录为 Cohere 的推理模型提供这两个级别，因此 Kaeso 会在发送前拒绝或映射其他级别。Cohere 对 `medium` 和 `low` 返回 422（`errors/recorded-reasoning-effort-medium`）。 |
| Cohere 未声明的字段 | — | Cohere 以 200 回答并忽略它们，因此配置会拒绝应用所依赖的字段，例如 `functions` 和 `web_search_options`。 |
| `usage`，含为零的 `audio_tokens` 和预测 token 明细 | `Usage`、`raw` 用量 | 流只有在设置 `stream_options.include_usage`（网关会设置）时才发送用量，位于 `choices: []` 的最后一个块中（`streams/recorded-stream`；`streams/recorded-stream-no-options` 没有）。 |
| 错误：`{"id", "message"}`，有时带 `error_type` | `KppError` | 没有 OpenAI 的 `error` 对象。错误类型取决于状态码：密钥错误为 401，未知模型为 404，Cohere 拒绝的请求为 400 和 422。应用会收到带有 Cohere 消息的 OpenAI 错误，即 ``The provider returned an error (HTTP 404): model '…' not found, …``；`openai_chat::tests::cohere_error_bodies_reach_apps_with_cohere_message_and_status` 代替往返测试检查每个录制的响应体。有些值要到发送后才被 Cohere 拒绝：同时使用 `frequency_penalty` 和 `presence_penalty`、大多数模型上的 `logprobs`、超过模型输出上限的 `max_tokens`、发给无视觉能力模型的图像，以及 `file` 和 `input_audio` 部分。 |
| `GET /v1/models`、`GET /v1/models/{model}` | `ModelList`、`ModelInfo` | OpenAI 的格式，带 `owned_by: "cohere"`；两者都以 401 拒绝错误的密钥（`errors/list-invalid-api-key`）。 |

Cohere 自身 Chat API 的字段（`documents`、`citation_options`、`connectors`）和重排序无法通过 Compatibility API 使用。录制时，Cohere 有时会流式返回与问题无关的 token，还有一次返回 422 `NO_VALID_RESPONSE_GENERATED`（`errors/recorded-no-valid-response`）；两种情况重试后都恢复正常。

## QwenCloud

来源：阿里云百炼（Model Studio，现为 QwenCloud）的 [OpenAI 兼容](https://www.alibabacloud.com/help/en/model-studio/compatibility-of-openai-with-dashscope)、[深度思考](https://www.alibabacloud.com/help/en/model-studio/deep-thinking)和 [API 密钥](https://www.alibabacloud.com/help/en/model-studio/get-api-key)页面（2026-10-30 查阅），以及 `fixtures/openai_chat/providers/alibaba/` 中在国际站（新加坡）地域使用 `qwen3.7-flash`、`qwen3.8-flash`、`qwen-flash` 和 `qwen3-vl-plus` 的实时录制。Kaeso 的基础 URL 为 QwenCloud 的 `https://ap-southeast-1.maas.qwencloudapi.com/compatible-mode`，使用 `Authorization: Bearer`。录制是在百炼的 `https://dashscope-intl.aliyuncs.com/compatible-mode` 上进行的，它提供相同的 API，使用相同的密钥。

| QwenCloud 字段 | KPP | 说明 |
|---|---|---|
| `max_completion_tokens`、`seed`、`stop`、两种惩罚参数、`logprobs`、`tool_choice`（`auto`、`none`、`required`、指定函数）、`parallel_tool_calls`、带 JSON Schema 的 `response_format`、旧版 `functions`、预填的助手消息、视觉模型上的 `image_url` 部分 | 与 OpenAI 相同 | 录制于 `responses/`。指定函数的 `tool_choice` 以 `finish_reason: "tool_calls"` 回答；`tool_choice` 为 `allowed_tools` 时返回 400（`errors/recorded-allowed-tools`）。 |
| `enable_thinking`、`thinking_budget`（请求） | `reasoning.mode`、`reasoning.budget_tokens` | 通过配置的 `thinking_switch`。QwenCloud 以 400 拒绝为 0 或超过 131072 的预算、不小于 `max_completion_tokens` 的预算、`kimi-k3` 上的 `thinking_budget`（`errors/recorded-thinking-budget-*`），以及只能思考的模型上的 `enable_thinking: false`（`errors/recorded-thinking-only-model-off`）。 |
| `reasoning_effort` | `reasoning.effort` | 与 `enable_thinking: true` 一起发送给目录条目列出了强度级别的模型，例如 `qwen3.8-max` 和 `kimi-k3`；对于其他模型，网关会省略强度（[没有推理强度等级的模型](reasoning.md#没有推理强度等级的模型)）。QwenCloud 自己也会检查取值（`errors/recorded-reasoning-effort-max`）。 |
| `message.reasoning_content`、`delta.reasoning_content` | `Block::Reasoning` | 通过配置的 `reasoning_fields`。思考块旁带有 `content: ""`，不会开启文本块。应用回传的思考以助手轮次上的 `reasoning_content` 发送给 QwenCloud，QwenCloud 会接受（`responses/recorded-reasoning-sent-back`）。 |
| `max_tokens` | `max_output_tokens` | 只限制回答：开启思考时 `max_tokens: 50` 得到 453 个 completion token（`responses/recorded-max-tokens-beyond-reasoning`），而 `max_completion_tokens` 同时限制两者（`responses/recorded-max-completion-tokens-thinking`）。除非 Chat 应用写了 `max_tokens`，Kaeso 都发送 `max_completion_tokens`；预留花费时，对思考模型按模型的输出上限计算。 |
| `usage.prompt_tokens_details.text_tokens`、`image_tokens`、`completion_tokens_details.text_tokens` | `raw` 用量 | QwenCloud 自己的 token 明细。 |
| `system_fingerprint`、错误顶层的 `request_id` | 扩展字段 | 发往其他方言时省略。 |
| 流中 `id: ""`、随后 `id: null` 的参数块 | `Delta::ToolCall` | 它们延续第一个块开启的调用（`streams/recorded-tools-stream`）。 |
| QwenCloud 未声明的字段 | — | QwenCloud 以 200 回答并忽略它们，因此配置会拒绝应用所依赖的字段，例如 `logit_bias`、`store` 和 `web_search_options`。 |
| OpenAI 格式的错误，`code` 例如 `invalid_api_key`、`model_not_found` 或 `invalid_parameter_error` | `KppError` | 错误类型取决于状态码：密钥错误为 401，免费额度账号用完某个模型的免费额度时为 403（`errors/recorded-free-tier-exhausted`），未知模型为 404，其余为 400，其中包括只回答流式请求的模型（`errors/recorded-stream-only-model`）。 |
| `GET /v1/models`、`GET /v1/models/{model}` | `ModelList`、`ModelInfo` | OpenAI 的格式，带 `owned_by: "system"`，所有模型在一页中返回，`first_id` 为 `model-id-0`；两者都以 401 拒绝错误的密钥（`errors/list-invalid-api-key`）。 |

在这个地域，QwenCloud 还在 `/compatible-mode/v1/responses` 提供 OpenAI Responses，在 `/apps/anthropic/v1/messages` 提供 Anthropic Messages；只有 Chat Completions 和 Embeddings 经过录制并列出。密钥只能在其所属地域使用：中国（北京）地域为 `https://dashscope.aliyuncs.com/compatible-mode`，使用该地域自己的密钥。

## Upstage

来源：Upstage 的 [API reference](https://console.upstage.ai/api/chat) 及其 [reasoning](https://console.upstage.ai/docs/capabilities/generate/reasoning)、[structured outputs](https://console.upstage.ai/docs/capabilities/generate/structured-outputs)、[tool calling](https://console.upstage.ai/docs/capabilities/generate/tool-calling) 和 [error codes](https://console.upstage.ai/docs/resources/error-codes) 页面，2026-11-14 阅读。未经成功调用测试：`fixtures/openai_chat/providers/upstage/` 中的回复和流是参考和指南中的示例，错误是在没有有效密钥的情况下实时返回的。Upstage 的指南把基础 URL 写作 `https://api.upstage.ai/v1`，因此 Kaeso 的基础 URL 为 `https://api.upstage.ai`，使用 `Authorization: Bearer`；较旧的 `/v1/solar/…` 路径仍然可用。韩国区域是主机 `kr.api.upstage.ai`，路径相同。

| Upstage 字段 | KPP | 说明 |
|---|---|---|
| `message.reasoning`、`delta.reasoning` | `Block::Reasoning` | 通过配置的 `reasoning_fields`。除非 `reasoning_effort` 为 `low` 到 `max`，否则思考关闭；`none` 和 `minimal` 会关闭思考。 |
| `max_completion_tokens` | `max_tokens` | 参考只有 `max_tokens`（`max_tokens()`）。 |
| `developer` 角色 | `Role::System` | 参考列出 `system`、`user`、`assistant` 和 `tool`，因此 `system_role()` 发送 `system`。 |
| 终端用户的 ID | 省略 | 参考没有 `user` 或 `safety_identifier`（`without_end_user()`）。 |
| `stop`、`seed`、`logprobs`、`logit_bias`、`metadata`、`store` 以及参考未列出的其他字段 | 拒绝 | 文档没有说明 Upstage 会拒绝还是丢弃未声明的字段，因此配置拒绝它们。 |
| 纯 UUID 形式的 `id`、`system_fingerprint: null`、`logprobs: null`、带日期快照的 `model` | 原样往返 | `responses/greeting-doc`。 |
| 带 `param: ""` 的 401 `invalid_api_key` | `KppError` | 密钥被拒绝；缺少密钥时返回相同的正文（`errors/recorded-invalid-api-key`）。 |
| `GET /v1/models` | `ModelList` | 需要密钥且不在参考中，因此列表不完整；没有 `GET /v1/models/{model}`（404 `text/plain`）。 |

Upstage 还提供无状态的 Responses API 和 Anthropic Messages 端点，Kaeso 不使用它们：Responses 和 Anthropic 应用通过 Chat Completions 访问 Upstage。它没有 Token 计数，因此 Kaeso 自行估算 Token 计数。它的嵌入使用 OpenAI 的形式（[OpenAI Embeddings](openai-embeddings.md#upstage)）；它的文档解析和 OCR API 不是 OpenAI 格式。

## StepFun

来源：StepFun 的 [Chat Completions 参考](https://platform.stepfun.ai/docs/en/api-reference/chat/chat-completion-create)，其[推理](https://platform.stepfun.ai/docs/en/guides/developer/reasoning)、[提示缓存](https://platform.stepfun.ai/docs/en/guides/developer/prompt-cache)、[工具调用](https://platform.stepfun.ai/docs/en/guides/developer/tool-call)和[视频](https://platform.stepfun.ai/docs/en/guides/developer/video-chat)指南及[错误码](https://platform.stepfun.ai/docs/en/api-reference/error-codes)，以及其中国服务的[参考](https://platform.stepfun.com/docs/zh/api-reference/chat/chat-completion-create)和[错误码](https://platform.stepfun.com/docs/zh/api-reference/error-codes)，2026-11-14 阅读。由于没有可用的密钥：`fixtures/openai_chat/providers/stepfun-ai/` 中的回复和文本流是参考和指南中的示例，带推理的回复和流据参考构建，密钥错误是在没有有效密钥的情况下实时返回的。Kaeso 的基础 URL 为 `https://api.stepfun.ai`（中国服务为 `https://api.stepfun.com`），使用 `Authorization: Bearer`。

| StepFun 字段 | KPP | 说明 |
|---|---|---|
| `message.reasoning`、`delta.reasoning`，以及 `reasoning_format: "deepseek-style"` 时的 `reasoning_content` | `Block::Reasoning` | 通过配置的 `reasoning_fields`。中国服务的参考会同时发送两个内容相同的字段：读取第一个，另一个保留为 extra（`responses/both-reasoning-fields-schema`）。 |
| `reasoning_format`（请求） | extras | 当请求发往其他方言时被拒绝，与其他仅限 Chat 的字段相同。 |
| 与各项计数并列的 `usage.cached_tokens` | `cache_read_tokens` | 当缺少中国服务参考中列出的 `prompt_tokens_details.cached_tokens` 时读取（`responses/cached-doc`）；`prompt_tokens` 包含缓存的 token。 |
| `max_completion_tokens`、`developer` 角色 | `max_tokens`、`Role::System` | 参考只有 `max_tokens`，角色为 `system`、`user`、`assistant` 和 `tool`（`max_tokens()`、`system_role()`）。 |
| `video_url` 部分 | `Block::Video` | `with_video_url()`。 |
| `user`、`safety_identifier`、Responses 应用的 `prompt_cache_key` | 省略 | 参考没有终端用户或缓存键字段，StepFun 会自行缓存提示（`without_end_user()`、`without_cache_key()`）。 |
| `stream_options` | 省略 | 每个块都会主动带上累计用量（`without_stream_options()`、`streams/text-doc`）。 |
| `presence_penalty`、`seed`、`logprobs`、`logit_bias`、`parallel_tool_calls`、`prompt_cache_key`、`store` 以及参考中没有的其他字段 | 拒绝 | 文档没有说明 StepFun 会拒绝还是丢弃未声明的字段，因此配置会在发送前拒绝它们；`parallel_tool_calls: true` 只是允许并行调用，会被省略，`store: false` 这样的[中性值](sampling.md#中性值)和消息中的 `name`（[参与者名称](openai-chat.md#参与者名称)）也一样。StepFun 指南中发送的 `tool_choice` 会照常发送。 |
| 最后一个块之前的 `finish_reason: ""` 和 `role: ""` | 无 | 与其他服务商一样，按没有值读取。 |
| 带 `finish_reason: "stop"` 的工具调用 | `StopReason::EndTurn` | 文档中的两个工具调用回复都这样结束（`responses/tools-doc`）。Anthropic 应用会收到带 `stop_reason: "tool_use"` 的 `tool_use` 块（[回复](anthropic-messages.md#回复)）。 |
| 没有 `code` 的 `{"error": {"message", "type"}}` 错误 | `KppError` | 错误类型取决于状态码，StepFun 的标识位于 `type`。中国服务的 429 `project_credit_limit_exceeded` 和 `member_project_credit_limit_exceeded` 属于计费拒绝，而不是速率限制。 |
| `GET /v1/models` | `ModelList` | 需要密钥，并同时列出对话模型和语音模型（`models/list-doc`），因此模型检查能发现错误的密钥。 |

StepFun 的 Anthropic Messages 端点、Responses API 和 Token 计数（`/v1/token/count`）不被使用：所有应用都通过 Chat Completions 访问 StepFun，Kaeso 自行估算 Token 计数。`input_audio` 接受不带 `format` 的 data URL，用于 KPMR 未收录的 StepFun 音频对话模型；它的语音合成、转写和实时 API 也不被使用。

## Volcengine Ark

来源：方舟的 [Base URL 及鉴权](https://docs.volcengine.com/docs/zh/ark/base-url-and-authentication.md)页面、[Chat API](https://docs.volcengine.com/docs/zh/ark/chat-api.md) 参考（更新于 2026-11-12）、[深度思考](https://docs.volcengine.com/docs/zh/ark/deep-thinking.md)指南、[模型列表](https://docs.volcengine.com/docs/zh/ark/models-api.md)和[错误码](https://docs.volcengine.com/docs/zh/ark/error-codes.md)，阅读于 2026-11-14。未经成功调用测试：`fixtures/openai_chat/providers/volcengine/` 中的回复、流和列表是参考与指南中的示例，一个流发布在另一个项目的 issue 中，密钥错误是在没有有效密钥时实时得到的。Kaeso 的基础 URL 是 `https://ark.cn-beijing.volces.com/api/v3`，使用 `Authorization: Bearer`。

| Volcengine Ark 字段 | KPP | 说明 |
|---|---|---|
| `<base>/chat/completions`、`<base>/models` | 服务商的 API 根路径 | 方舟的 API 位于 `/api/v3`，而不是 `/v1`；基础 URL 以此结尾，根路径为空（[API 根路径](openai-chat-inference-clouds.md#api-根路径)）。 |
| `thinking: {"type": "enabled" \| "disabled"}` | `reasoning` | `thinking_type()`：模型默认思考，而 `minimal` 会关闭 Seed 的思考，在 DeepSeek V4.1 Flash 上却是 `low`，因此关闭思考只以开关发送。 |
| `reasoning_effort`（`none` 到 `max`） | `reasoning.effort` | 每个可调节思考的模型都接受全部 7 档取值，并映射到自己的档位。 |
| `message.reasoning_content`、`delta.reasoning_content` | `Block::Reasoning` | 通过配置的 `reasoning_fields`；助手消息会收回它。 |
| `message.encrypted_content`、`delta.encrypted_content` | extras 以及推理块的 opaque | `encrypted_reasoning_field`：Chat 应用原样收到并发回；其他应用在自己的推理载体中携带它，Kaeso 把它写回助手消息，这是方舟在多轮工具调用中的要求（`responses/tools-encrypted-content-doc`、`requests/tools-encrypted-content-replay-doc`）。 |
| `max_completion_tokens`、`max_tokens` | `max_output_tokens` | `max_completion_tokens` 计入思考和回答，最大 65536；在大多数模型上 `max_tokens` 只计回答。按应用的写法发送，Kaeso 自己的上限以 `max_completion_tokens` 发送；服务商设有 `reasoning_beyond_output_limit`。 |
| 终端用户的 ID | 省略 | 没有 `user` 或 `safety_identifier`（`without_end_user()`）。 |
| `service_tier`（`auto`、`default`、`fast`、`flex`） | extras | 原样发送；OpenAI 的 `priority` 和 `scale` 被拒绝（`refusing_values`）。 |
| `web_search_options` | extras | 仅限豆包搜索；`{}` 即开启。`search_context_size` 和 `user_location` 不生效，因此被拒绝。回复带有不含偏移的 `url_citation` 标注和 `usage.tool_usage.web_search`（`responses/web-search-doc`）。 |
| `seed`、`n`、`metadata`、`store`、`modalities`、`audio`、`prediction`、`prompt_cache_retention`、`functions`、`function_call` | 拒绝 | 不在 schema 中，且方舟没有说明是否拒绝未声明的字段。 |
| `prompt_cache_key`、`video_url` 部分、`logprobs`、`logit_bias`、`parallel_tool_calls` | 原样发送 | 在 schema 中；推理模型会自行拒绝其中一些。 |
| 不带 `chatcmpl-` 的 ID、回复中的 `service_tier`、`usage.prompt_tokens_details.audio_tokens` | extras 和原始 usage | 对 Chat 应用往返保留。 |
| OpenAI 信封中的错误，带方舟的 `code` 和类似 HTTP 的 `type`，消息末尾是请求 ID | `KppError` | 类别由状态码决定：401 表示密钥被拒绝（`errors/recorded-*-api-key`）。 |
| `GET /models`，带方舟的 `name`、`version`、`domain`、`token_limits`、`modalities` 和 `features`，没有 `owned_by` | `ModelList` | 需要密钥。它列出基础模型版本，不含账户的接入点（`ep-…`），因此列表不完整（`models/list-doc`）。 |

方舟的嵌入只提供 `/embeddings/multimodal`，整段输入只返回一个向量，因此该服务商没有嵌入方言。它的 Responses 和 Anthropic Messages 端点不被使用，也没有 Token 计数。BytePlus ModelArk 在 `https://ark.ap-southeast.bytepluses.com/api/v3` 提供相同的 API，有自己的密钥和模型 ID，通过基础 URL 使用。
