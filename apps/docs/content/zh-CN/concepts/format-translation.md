---
title: 格式转换
description: 了解应用调用其他服务商的模型时哪些内容能够保留，以及 Kaeso 会拒绝什么。
order: 3
---

应用可以用自己的格式调用任意聊天模型：OpenAI SDK 可以调用 Claude，Anthropic SDK 也可以调用 OpenAI 模型。本页说明哪些内容能够保留、Kaeso 会拒绝什么，以及推理设置如何在服务商之间转换。

```mermaid
flowchart TD
  accTitle: 格式转换
  accDescr: 使用 OpenAI SDK 的应用发送 Chat Completions 请求。在网关中，KPP 的 Chat Completions 编解码器把请求解码为 KPP 的规范请求，Messages 编解码器再把它编码给 Anthropic。回复沿同一条路返回。
  app[您的应用，使用 OpenAI SDK]:::outside
  subgraph kpp [KPP，位于网关中]
    decode[Chat Completions 编解码器]
    canonical[规范请求]:::accent
    encode[Messages 编解码器]
  end
  provider[Anthropic]:::outside
  app -- Chat Completions --> decode
  decode -- 解码 --> canonical
  canonical -- 编码 --> encode
  encode -- Messages --> provider
```

KPP（Kaeso Provider Protocol）为每种 API 格式都提供一个编解码器：OpenAI Chat Completions、Responses 和 Embeddings，Anthropic Messages，以及 Gemini 及其嵌入。回复沿同一条路返回，流式回复则逐个事件处理。嵌入请求只会发往嵌入模型，而只有部分[服务商](supported-providers.md)提供嵌入模型。OpenAI、TypeSafe 和 Gemini 决策格式的决策只在这三种格式之间转换，并且只发往决策模型（[决策 API](../api/decisions.md)）。[模型 API](../api/model-api.md) 列出了每种格式的端点。

## 三条规则

1. **格式相同，没有损失。** 以原格式到达服务商的请求与发送时完全一致。只有模型名称会改为服务商的模型 ID。流始终会请求用量，但只有应用自己请求时才会看到。例外有五个。对于服务商在任何形式下都不接受其 schema 的工具，其参数根部的联合会变为一个对象，回复的 `kaeso-adapted` 响应头会注明它；没有 `type` 的根部会加上 `type: "object"`（[联合类型的工具 schema](../development/kpp/cross-format.md#联合类型的工具-schema)）。发给没有推理强度等级的模型的推理强度，以及发给不支持推理的模型的自适应思考会被省略（[没有推理强度等级的模型](../development/kpp/reasoning.md#没有推理强度等级的模型)）。Claude Opus 4.7 及更新的模型只接受默认采样设置，因此 Kaeso 会省略 `temperature`、`top_p` 和 `top_k`，思考预算则会变为自适应思考。忽略 `top_k` 的 Anthropic 格式服务商（例如 DeepSeek 或 MiniMax）不会收到它（[top K](../development/kpp/sampling.md#top-k)）。根为对象的 JSON schema，如果发给不支持结构化输出、且其服务商在该格式中有 JSON 模式的模型，会以 JSON 模式加上系统提示词中的 schema 发送（[结构化输出](../development/kpp/cross-format.md#结构化输出)）。
2. **拒绝，而不丢弃。** 请求跨格式转换时，如果目标格式无法支持某个字段，Kaeso 会拒绝请求，并在错误中注明该字段。只有不改变模型输出内容的提示信息、目标缺少的少数可选工具、模型无法接受的推理设置，以及取值本就是 API 所用值的设置会被省略；回复的 `kaeso-left-out` 响应头会注明这些内容（[省略的工具](../development/kpp/cross-format.md#省略的工具)、[中性值](../development/kpp/sampling.md#中性值)）。
3. **签名的推理只回到原处。** Kaeso 只会把加密或签名的推理内容发回签发它的格式和服务商。

## 能够保留的内容

- **对话。** 系统指令、用户和助手轮次、文本、图像和文档，以及目标接受时的音频和视频（[音频和视频](../development/kpp/media.md#音频和视频)）。Anthropic 对话中间的系统消息到达 OpenAI 时，会成为一条位置靠后的系统消息；OpenAI 对话中间的系统消息到达 Anthropic 时，会成为下一个用户轮次的文本。
- **工具。** 函数工具、工具选择、并行工具调用、工具调用和工具结果。工具返回的图像和文件会出现在结果之后的用户消息中到达 Chat Completions 模型，因为它的工具消息只包含文本（[工具结果中的媒体](../development/kpp/media.md#工具结果中的媒体)）。
- **工具名称和调用 ID。** 目标不接受某个名称或 ID 时，Kaeso 会以固定方式改写它，并在回复中映射回原值。其他字符变为 `_`，名称被截短以符合长度要求，并附加原值的哈希。OpenAI 接受最多 64 个由字母、数字、`_` 和 `-` 组成的字符，Anthropic 最多 128 个。
- **结构化输出。** JSON schema，以及 JSON 模式：没有 JSON 模式的模型（例如 Claude）会在系统提示词中收到一句话。不支持结构化输出的模型（例如 DeepSeek 的模型）在其服务商有 JSON 模式时，会以该 JSON 模式加上系统提示词中的 schema 收到 schema：回复是 JSON，但 schema 只是通过指令要求，而非强制（[结构化输出](../development/kpp/cross-format.md#结构化输出)）。
- **采样。** 温度、Top P、最大 Token 数和停止序列，前提是目标支持。值的含义不变，但会按目标的写法写出，因此 `1` 可能以 `1.0` 到达。对于通过 OpenAI Responses 提供的模型（例如 Grok），Kaeso 会在停止序列处或低于 16 个 Token 的上限处自行结束回复（[网关中的 OpenAI Responses](../development/kpp/sampling.md#网关中的-openai-responses)）。
- **最终用户的 ID。** Anthropic 的 `metadata.user_id` 和 OpenAI 的 `safety_identifier`。OpenAI 最多接受 128 个字符，并要求发送用户 ID 的哈希，因此更长的 Anthropic ID（例如 Claude Code 的 ID）会以 SHA-256 哈希发送给 OpenAI，回复的 `kaeso-adapted` 响应头会注明这一点。
- **推理。** 推理强度和思考预算会相互转换（[推理](#推理)）。
- **流。** Kaeso 会把流逐个事件转换为应用的格式。
- **音频回复。** 在 Chat Completions 和 Gemini 之间：当双方都有对应的声音和格式时，OpenAI 的音频模型可以回答 Gemini 应用，Gemini 的语音模型可以回答 Chat 应用（[音频和图像回复](../development/kpp/media.md#音频和图像回复)）。

## Kaeso 拒绝的内容

请求跨格式转换时，Kaeso 会拒绝以下内容，并在错误中注明该字段。每个列表都适用于 Kaeso 以该格式调用的所有服务商，有些服务商还会拒绝更多字段（[服务商之间的差异](providers.md#服务商之间的差异)）。

### 发往 Anthropic 的请求

- `seed`、不为 0 的频率惩罚和存在惩罚，以及大于 1 的温度
- 没有列出任何键的 JSON schema
- 历史中的拒绝回复
- JPEG、PNG、GIF 和 WebP 以外的图像，以及 PDF 和纯文本以外的文档
- 音频，以及 MiniMax 以外的视频
- 音频和图像输出
- 推理强度 `minimal`

### 发往 OpenAI Chat Completions 的请求

- 超过四个的停止序列
- 文本文档、文档 URL、文档标题、上下文和引用
- 图像文件 ID，以及用户消息之外的图像、文档和音频
- base64 WAV 和 MP3 以外的音频，以及视频，文档中写明支持更多的服务商除外
- 图像输出，以及 OpenAI 未列出的声音

### 发往 OpenAI Responses 的请求

- 不为 0 的惩罚参数
- 文本文档、文档标题、上下文和引用
- 音频和视频，以及音频和图像输出

### 发往任何服务商的请求

无论哪种格式，即使格式不变，Kaeso 也会拒绝以下内容：

- 多个候选结果（`n`）
- 存储状态：`conversation` 和 `background`，以及 `store: true` 和 `previous_response_id`（在允许它的项目中发给保留回复的服务商时除外，见[存储的回复](../console/organizations-and-projects.md#存储的回复)）

### 跨格式的请求

- KPP 中没有对应位置的应用格式字段，例如 Chat Completions 的 `logprobs`、`logit_bias` 和 `service_tier`，除非它们取 API 在没有该字段时使用的值
- Chat Completions 已弃用的函数调用：`functions`、`function_call` 和 `function` 消息
- 其他格式的内置工具（例如网页搜索）及其结果
- 引用，以及来自其他服务商的文件 ID

### Token 计数

`/v1/messages/count_tokens`、`/v1/responses/input_tokens` 和 Gemini 的 `:countTokens` 会向模型的服务商请求计数。如果服务商没有计数 Token 的端点，Kaeso 会按模型接收请求的方式检查请求，然后不发送任何内容，以应用的格式返回自己的估算。由于估算值永远无法与服务商自己的计数完全一致，响应带有 `kaeso-adapted: count_estimated`。估算如何计算文本、工具、图片和文档，见 [Token 计数](providers.md)。Kaeso 不读取音频和视频的时长，因此无法估算：这类请求返回 400。

## 提示词缓存

请求切换格式时，Kaeso 会让提示词缓存继续生效：

- Claude 只缓存请求要求它缓存的内容，而 Codex 等使用 OpenAI 格式的应用从不提出这种要求。Kaeso 会替它们提出：在工具之后、系统提示词之后以及对话末尾。这样每一轮都能以缓存价格从 Claude 的缓存读取之前的轮次，而不必再次全价支付。自行标记缓存点的应用会原样保留这些标记。
- 当应用通过 `prompt_cache_retention` 或 `prompt_cache_options` 要求 OpenAI 将缓存保留超过五分钟时，Claude 会保留一小时。
- 当 Chat Completions 请求发往 Responses 模型或反过来时，应用的 `prompt_cache_key` 会一并传递，使服务商继续把该会话发往同一个缓存。
- [ChatGPT 账户](../console/provider-keys.md#使用-chatgpt-账户登录)通过会话而不是 `prompt_cache_key` 找到已缓存的输入。Kaeso 会为每个对话发送一个会话值：优先由 Codex 的会话派生，其次由应用的 `prompt_cache_key` 派生，再次由应用指明的会话（例如 Claude Code 的会话）派生。

## Kaeso 省略的内容

当目标没有对应位置时，Kaeso 会省略不改变模型输出内容的提示信息：

- 缓存提示和提示词缓存键
- beta 和版本请求头
- 图像细节和文件名
- Anthropic 的 `thinking.display`，以及只清除先前思考内容的 Anthropic 上下文管理
- OpenAI 没有的工具结果错误标记；工具结果的文本仍会说明失败的内容
- 通过 OpenAI Responses 提供的模型的 `seed`，因为那里没有对应字段
- 取值就是 API 在没有该字段时所用值的设置，例如 `frequency_penalty: 0`、`logprobs: false` 或 `store: false`，NextChat 等聊天应用会在每个请求中发送它们；回复的 `kaeso-left-out` 响应头会列出它们（[中性值](../development/kpp/sampling.md#中性值)）
- Chat Completions 消息的 `name`，它用于区分同一角色的参与者，其他格式都没有；回复的 `kaeso-left-out` 响应头会列出它（[参与者名称](../development/kpp/openai-chat.md#参与者名称)）

转换为 Responses 的请求带有 `store: false`，因此 OpenAI 不会保存任何内容。

## 推理

Kaeso 这样转换推理设置：

| 来自应用 | 发往 | 转换为 |
| --- | --- | --- |
| 思考预算 | OpenAI | 推理强度：低于 4,096 个 Token 为 `low`，4,096 到 16,383 为 `medium`，16,384 及以上为 `high` |
| 思考预算 | Claude Opus 4.7 及更新的模型 | 采用该预算所对应推理强度的自适应思考，与发往 OpenAI 时相同 |
| 关闭思考 | OpenAI | 推理强度 `none` |
| 从 `low` 到 `max` 的推理强度 | 支持自适应思考的 Claude | 采用该推理强度的自适应思考 |
| 从 `low` 到 `max` 的推理强度 | 不支持自适应思考的 Claude | 预算：`low` 为 2,048，`medium` 为 8,192，`high`、`xhigh` 和 `max` 为 24,576 个 Token |
| 推理强度 `none` | Claude | 不发送思考设置，模型仅在默认会思考时才思考 |

- **推理强度和预算。** 同一请求中的推理强度优先于预算。目录条目注明时，Claude 模型不支持自适应思考。Claude 4.5 及更早版本都不支持。
- **调整预算。** Kaeso 会按 Anthropic 的规则调整预算：至少 1,024 个 Token，且小于 `max_tokens`。当 `max_tokens` 为 1,024 或更小时，预算为 1,024，Kaeso 会把 `max_tokens` 增加 1,024，为回答保留空间。
- **思考和采样。** 当 Kaeso 为来自其他格式的请求开启 Claude 的思考时，会省略 `temperature`、`top_p` 和 `top_k`，因为 Anthropic 会拒绝将它们与思考一起使用。Anthropic 应用自身的设置会按收到的原样发送，但发往 Claude Opus 4.7 及更新的模型时除外：这些模型不接受其中任何一项，Kaeso 会为所有应用省略它们，并在 `kaeso-left-out` 中注明。
- **强制工具调用。** Anthropic 会拒绝预算思考与强制工具调用（`required` 或指定的工具）同时使用。这时 Kaeso 会不带思考发送请求。自适应思考则保留强制工具。DeepSeek 拒绝任何思考与强制工具调用同时使用，因此对这类请求，Kaeso 会关闭 DeepSeek 的思考，并在 `kaeso-adapted` 中注明，除非请求设置了 DeepSeek 自己的 `thinking` 字段。
- **来自其他地方的工具轮次。** 开启预算思考时，上一个助手轮次的工具调用中可能没有 Claude 可以重放的思考内容，例如这些调用由另一个服务商发出。这时 Kaeso 会不带思考发送请求。自适应思考保持开启。
- **何时开启推理。** 目录会说明模型是否支持推理（KPMR 的 `capabilities.reasoning`）。对这样的模型，不带推理强度的 `reasoning: {summary: "auto"}` 或 OpenRouter 的 `reasoning: {enabled: true}` 会以默认深度开启 Claude 的思考：自适应思考，或 8,192 个 Token 的预算。Anthropic 应用不带推理强度开启思考时，会在下一轮收到 OpenAI 的加密推理。Kaeso 从不为不支持推理或未知是否支持推理的模型开启推理。发给这类模型的推理强度或自适应思考会被省略，`enabled` 思考或预算则会被拒绝。
- **OpenRouter 的 `reasoning` 对象。** Chat Completions 和 Responses 应用都可以向任意模型发送 OpenRouter 的 `reasoning` 对象（`effort`、`max_tokens`、`enabled`、`exclude`）。`effort`、`max_tokens` 和 `enabled` 会像上面的原生设置一样跨格式转换；相互冲突的组合（例如同时设置 `effort` 与 `max_tokens`，或 `enabled: false` 与预算）返回 400。`exclude: true` 会在回复中隐藏推理内容，同时在用量中保留 `reasoning_tokens`。

## 轮次之间的推理

来自其他服务商的推理会以应用自身的格式返回，原始内容封装在其中，以便应用把它发回。Responses 应用会收到一个推理项，原始内容保存在 `encrypted_content` 中。Anthropic 应用会收到一个 `thinking` 块，原始内容保存在 `signature` 中。

应用把它发回时，KPP 会为写出它的服务商还原原始内容。推理强度不为 `none` 的转换请求会向 OpenAI 请求其加密推理，使它也能返回。

### Chat Completions

Chat Completions 没有推理字段。当 Claude，或经由 Responses 的 OpenAI 模型，为 Chat Completions 应用提供服务时，网关会保存每次工具调用之前的推理。应用发送工具结果时，网关会把这段推理放回，让模型在工具循环中保持思路。

- 网关把它保存在 Valkey 中，时长为 `KAESO_CONTINUITY_REASONING_TTL`，默认 1 小时，设为 `0s` 即关闭。它用主密钥加密，只返还给使用发出该请求的 API 密钥的请求，并且从不记入日志。
- 最后一次工具调用之后的推理不会保存，失败的流中的推理也不会保存。
- 推理已不存在时（已过期、由其他密钥发送该轮次，或无法连接 Valkey），请求会在没有它的情况下继续。

指标 `kaeso_reasoning_continuity_total` 统计已保存、已还原、缺失和不可用的推理（[健康状态和指标](../self-hosting/monitoring.md)）。

### Gemini 应用

Gemini 应用收不到其他服务商的推理，因为思考 part 无法承载它：`google-genai` 会把 `thoughtSignature` 当作 base64 读取。当 Claude，或经由 Responses 的 OpenAI 模型，为 Gemini 应用提供服务时，网关会按工具调用的 ID 保存每次工具调用之前的推理，并像对 Chat Completions 一样把它放回。当 Gemini 模型为 Gemini 应用提供服务时，它的思考签名会按 Gemini 写出的原样到达应用并返回。

### 保持 `store` 开启的 Responses 应用

保持 `store` 开启的 Responses 应用（Vercel AI SDK 默认如此）会把回复中的推理和消息作为指向其 ID 的 `item_reference` 发回。Kaeso 不保留回复，因此网关会为这类应用保留工具循环会回指的内容。这包括每次工具调用之前的推理（与 Chat Completions 相同），以及模型在调用之前紧接着写下的文本，例如“我来查一下巴黎的天气。”两者都会被放回引用所指的位置。没有工具调用的轮次中指向推理的引用会被省略并在 `kaeso-left-out` 中注明，因为没有模型需要取回那里的推理。

两者都用主密钥加密保留，只返还给使用同一 API 密钥的请求，保留时间为 `continuity.reasoning_ttl`，默认一小时（[推理连续性](../self-hosting/configuration.md#推理连续性)）。只有在项目允许在服务商处存储回复时才会保留文本；设为 `0s` 即两者都关闭，Chat Completions 和 Gemini 应用的推理连续性也随之关闭。如果防护规则会在回复中恢复被遮盖的值，保留的文本就含有这些值。Kaeso 不保留其他文本：指向工具轮次之外消息的引用（例如聊天中较早的回答）会以 `400` 被拒绝。推理或文本已不在时（已过期、由另一个密钥发送该轮次，或应用此前发送了 `store: false`），引用同样会被拒绝。拒绝信息会要求直接发送这些 item，就像 SDK 在 `store: false` 时那样。指向其他内容的引用仍会被拒绝（[存储的回复](../console/organizations-and-projects.md#存储的回复)）。

### 可读的推理

应用能看到哪些推理内容，取决于它在自身格式中请求了什么：

- 设置了 `reasoning.summary` 的 Responses 应用会以推理摘要的形式收到 Claude 的思考，并以 `response.reasoning_summary_text.delta` 事件流式传输。网关会向 Claude 请求摘要形式的思考，否则 Claude Opus 4.7 及更高版本会隐藏它。
- 开启了思考的 Anthropic 应用会以思考文本的形式收到 OpenAI 模型的推理摘要。除非应用把 `thinking.display` 设为 `omitted`，网关都会向 OpenAI 请求这些摘要。OpenAI 可能拒绝向未经其验证的组织提供摘要，Kaeso 会把它的错误原样传回。
- 使用 OpenRouter `reasoning` 对象且未设 `exclude: true` 的 Chat Completions 应用会在 `message.reasoning` 和 `delta.reasoning` 中收到可读推理。网关会向 Claude 请求摘要思考、向 OpenAI Responses 请求 `summary: "auto"`、向 Gemini 请求思考内容。设置 `exclude: true` 时，回复中不包含推理。其他 Chat Completions 应用看不到推理内容，Gemini 应用看不到其他服务商的推理内容。
