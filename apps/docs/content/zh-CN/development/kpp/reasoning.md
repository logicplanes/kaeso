---
title: 跨格式的推理
nav: 推理
description: 编解码器如何在各 API 格式之间传递推理内容、推理设置及其签名。
order: 3
---

Anthropic 对其思考块签名，OpenAI 对其推理 item 加密，Gemini 则在其回复的 part 上附加思考签名（thought signature）。不透明的推理（签名、加密内容、item ID）只会回放给能验证它的服务商。这指签发它的方言和服务商；对 Claude 模型的思考而言，则是任何提供 Claude 的平台（[跨模型的签名](#跨模型的签名)）。

## 哪些推理会被回放

- **在请求中**，发往另一方言的可读推理文本和摘要作为提示字段被丢弃。旁边的[推理数据块](#推理数据块)会在对话回到其服务商时恢复原始块。
- **没有签名时**，从 Anthropic Messages 读到的 Anthropic `thinking` 块会按收到时的样子发回，请求和回复都是如此。缺失的 `signature` 保持缺失，`signature: ""` 保持为 `""`。Claude 模型不会收到这样的块，因为 Claude 会拒绝它们（[Claude 拒绝的思考](#claude-拒绝的思考)）。不是从 Anthropic Messages 读到的无签名 Anthropic 推理（例如由代码构建的块）没有可回放的内容，会被省略。
- **在回复中**，其他方言的推理会以应用自己的推理形态展示（如果应用有这种形态）。此时原始块放在推理数据块中，因此它会在下一轮重新回到其来源。OpenAI Chat 应用没有这种形态，因此由网关在两轮之间保存它们的推理。

## 推理强度与预算

推理设置在推理强度和 Token 预算之间转换：

| 来源 | 目标 | 结果 |
| --- | --- | --- |
| 推理强度 `none` | Anthropic | 不发送 `thinking`，即 Anthropic 的默认行为；默认会思考的模型仍会思考 |
| 推理强度 `low` 到 `max` | 支持自适应思考的 Anthropic 模型 | 采用该推理强度的自适应思考 |
| 推理强度 `low` 到 `max` | 不支持自适应思考的 Anthropic 模型 | `enabled` 思考，预算取自下表 |
| 只有预算 | Anthropic | 采用该预算的 `enabled` 思考 |
| 只有预算 | 拒绝预算的 Claude Opus 4.7 及更新版本 | 自适应思考，推理强度取该预算对应的级别（见下表），除非请求已指定推理强度；推理强度为 `none` 时关闭思考 |
| Anthropic 预算 | OpenAI | 取自下表的推理强度 |
| Anthropic `thinking: {type: "disabled"}` | OpenAI | 推理强度 `none` |
| 推理强度 `minimal` 到 `high` | Gemini | 对应级别的 `thinkingLevel`；`xhigh` 和 `max` 对支持它的模型变为 `XHIGH`，对其他模型变为 `HIGH` |
| 只有预算 | Gemini | 对应预算的 `thinkingBudget`，Gemini 3 会把它映射到最接近的级别 |
| 推理强度 `none`，或关闭思考 | Gemini | `thinkingBudget: 0` |
| 没有推理强度的自适应思考 | Gemini | `thinkingBudget: -1`，即动态思考 |

两种 OpenAI 方言都把 `none` 记为它们共用的 `ReasoningEffort` 枚举中的最低值，因此禁用的 Anthropic 思考有对应的值，始终推理的模型除外（见[始终推理的模型](#始终推理的模型)）。推理强度 `minimal` 在表中没有对应的行，对 Anthropic 仍为 `Unsupported`。

转换逻辑位于 `kaeso_codecs::cross::reasoning_map`。

| Anthropic `budget_tokens` | OpenAI 推理强度 |
| --- | --- |
| 低于 4,096 | `low` |
| 4,096 到 16,383 | `medium` |
| 16,384 及以上 | `high` |

同一请求中显式的推理强度优先于预算。如果预算换算出的推理强度不在模型支持的推理强度级别中，网关会在发送前拒绝该请求。

拒绝时会指明 `thinking.budget_tokens`，并给出最接近的、能换算为该模型所支持级别的预算。若没有这样的预算，则改为要求关闭思考。例如，`mistral-small-latest` 只支持 `none` 和 `high`，因此需要 16,384 或更多的 `budget_tokens`。

| OpenAI 推理强度 | Anthropic `budget_tokens` |
| --- | --- |
| `low` | 2,048 |
| `medium` | 8,192 |
| `high`、`xhigh`、`max` | 24,576 |

此表只适用于目标模型不支持自适应思考的情况（Claude 4.5 及更早版本）。网关根据模型目录的 `adaptive_thinking` 字段，用 `EgressCtx::adaptive_thinking = Some(false)` 表明这一点；Claude 4.7 及更新版本拒绝 `enabled` 思考，改为得到采用该推理强度的自适应思考。

随后预算会按 Anthropic 的规则调整：至少为 1,024，且小于 `max_tokens`，因此当 `max_tokens − 1` 更小时，预算取 `max_tokens − 1`。当 `max_tokens` 不超过 1,024 时，不存在有效的预算，于是 `max_tokens` 增加 1,024，预算取 1,024：应用自己的 `max_tokens` 仍全部留给回答。`reasoning_map::budget_within` 负责调整和增加，`reasoning_map::fit_budget` 只负责调整。

第一个来源是 OpenAPI 规范中 OpenAI 的 `ReasoningEffort` 枚举：`none`、`minimal`、`low`、`medium`、`high`、`xhigh` 和 `max`，但并非每个模型都支持每个值。第二个来源是 Anthropic 的[扩展思考](https://platform.claude.com/docs/en/build-with-claude/extended-thinking)页面。该页面说明 `budget_tokens` 至少为 1,024 且小于 `max_tokens`。该页面还说明 Claude Sonnet 4.5、Opus 4.5、Haiku 4.5 以及更早的 Claude 4 模型不支持自适应思考。

## 没有推理强度等级的模型

Claude Code 会在每个请求中发送 `output_config.effort` 和自适应思考，Codex 会发送 `reasoning.effort`，且无法按模型关闭。如果拒绝这些设置，这些应用就无法使用任何没有推理强度等级的模型。因此，网关会省略以下设置，而不是拒绝请求：

- 发给目录条目未列出推理强度等级或不支持推理的模型的 `none` 以外的推理强度；
- 发给 Amazon Bedrock 上通过 [Converse](bedrock-converse.md) 回答的模型的 `none` 以外的推理强度，无论其目录条目列出哪些等级：那里的每个模型家族都用自己的字段接收推理强度，而 Kaeso 尚不写入这些字段。列出等级的模型（Claude Opus 4.5 和 4.6、Claude Sonnet 4.6 以及 Amazon Nova 2 Lite）只有在请求开启思考时才会思考，因此会不经思考直接回答。无论是否思考，[Claude 的推理强度](https://platform.claude.com/docs/en/build-with-claude/effort)还决定 Claude 写多少内容、调用多少工具。未指定时，这些 Claude 模型以 `high` 回答，因此 `low` 不会节省任何费用。在别名路由中，只要请求之后能[回退](../../concepts/alias-routes.md#回退)到接受该推理强度的模型，该步骤就会改为拒绝它；
- 发给不支持推理的模型的自适应思考，因为自适应思考允许模型不经思考直接回答。

模型的回答与没有该设置时相同。每个被省略的设置都会以应用中的字段名出现在回复的 `kaeso-left-out` 响应头中，例如 `output_config.effort` 或 `thinking`，也会记录在网关日志中；记录的请求正文保留应用的设置。网关在编码之前执行这一步，因此同一格式内也适用。

对于有推理强度等级的模型，其未列出的推理强度会变为它所列出的最近等级，例如 `kimi-k3`（`low`、`high`、`max`）上的 `medium` 变为 `low`：距离相同时取较低的等级，但绝不取会关闭推理的 `none`。只列出 `none` 和 `default` 的模型（例如 Groq 的 `qwen/qwen3.6-27b`）会得到 `default`，即服务商自己的等级。对不支持自适应思考的 Claude 模型（例如 Claude Haiku 4.5）使用的自适应思考，会变为带该推理强度所对应预算的 `enabled` 思考（[推理强度与预算](#推理强度与预算)），没有推理强度时为 8,192 个 token，`none` 时则关闭思考。反过来，发给拒绝预算的 Claude Opus 4.7 及更新版本的思考预算，例如 Gemini 应用的 `thinkingBudget`，会变为采用该预算所对应推理强度的自适应思考。目录将这些模型标记为只接受默认温度，因为 Anthropic 在同一批模型中同时取消了采样设置和预算；Claude 4.6 仍接受预算。这些改动都会以应用中的字段名出现在回复的 `kaeso-adapted` 响应头中，例如 `output_config.effort`、`thinking` 或 `generationConfig.thinkingConfig`。Claude Code 在对话中途系统消息的 `output_config` 中重复的推理强度会跟随请求的推理强度：随之改变，也随之以 `messages[i].output_config.effort` 的名义被省略。网关仍会拒绝它不认识的推理强度，以及发给不支持推理的模型的 `enabled` 思考和思考预算。

## 始终推理的模型

有些模型始终进行推理，其推理强度等级中没有 `none`，例如 GPT-OSS（`low`、`medium`、`high`）和 Kimi K3（`low`、`high`、`max`）。它们的服务商会拒绝 `reasoning_effort: "none"`。当应用关闭思考时（Anthropic 的 `thinking: {type: "disabled"}` 或推理强度 `none`），网关会改发该模型的最低推理强度等级。这是模型思考最少的设置，因此最接近应用的请求。

响应的 `kaeso-adapted` 头会以应用中的字段名说明这一调整，例如 `thinking` 或 `reasoning_effort`。网关在编码之前完成这一步，因此在同一格式内同样适用。Claude 模型会自行关闭思考，列出了 `none` 的模型会收到 `none`。

## 可读推理与摘要

`reasoning.summary` 和 `reasoning.include_encrypted` 在跨方言时属于提示字段：它们只控制返回哪些推理，因此在目标没有对应项时会被丢弃。Codex 在每个请求中都会发送这两项。

OpenAI 只有在请求设置了 `reasoning.summary` 时才返回可读推理，而 Claude Opus 4.7 及更新版本返回的思考块文本为空，除非请求设置了 `thinking.display: "summarized"`。因此，除 Token 计数请求外：

- 来自其他方言、带有推理摘要（`auto`、`concise`、`detailed`），或带有 OpenRouter `reasoning` 对象且未设 `exclude: true` 的 Chat Completions 请求，在开启了思考时，发往 Anthropic 时带上 `display: "summarized"`。带有 `none` 以外的 `reasoning_effort` 的 Chat Completions 请求也是如此，但仅限发往 Claude 模型；
- 开启了思考（`enabled`、`adaptive`，或 `none` 以外的推理强度）且 `display` 不是 `omitted` 的 Anthropic Messages 请求，或带有 OpenRouter `reasoning` 对象且未设 `exclude: true` 的 Chat Completions 请求，发往 OpenAI Responses 时带上 `summary: "auto"`。

网关还会告诉编码器目标模型是否推理（`EgressCtx::reasoning`，来自模型目录的 `reasoning`）。为 `Some(true)` 时：

- 没有推理强度、模式或预算的摘要（OpenAI 的 `reasoning: {summary: "auto"}`）会以模型的默认深度开启 Anthropic 思考。也就是不带推理强度的自适应思考，或者 `medium` 对应的预算，即 OpenAI 的默认推理强度；
- 没有推理强度的 Anthropic `adaptive` 思考或 OpenRouter `reasoning: {enabled: true}` 对 OpenAI Responses 而言算作推理：它会请求 `include: ["reasoning.encrypted_content"]`，并在未设 `exclude: true` 或 `display: "omitted"` 时请求摘要。

Gemini 只在 `includeThoughts: true` 时返回思考内容。来自其他方言的请求在带有推理摘要、带有 `display` 不为 `omitted` 的 Anthropic 思考，或在 Chat Completions 中带有 OpenRouter `reasoning` 对象且未设 `exclude: true` 时会得到它（[Gemini API](gemini.md#思考)）。

没有推理设置的请求、推理强度 `none`，以及不推理或未知的模型，都不会被开启推理。没有推理设置的 Chat 应用不请求摘要，回复中也不显示推理。发送 `none` 以外的 `reasoning_effort` 的 Chat 应用，会在 `message.reasoning_content` 和流式的 `delta.reasoning_content` 中收到 Claude 的思考摘要以及其他格式的可读推理。DeepSeek、vLLM 和 Grok Build TUI 使用这个字段。无论有没有摘要，Claude 计费的思考 Token 相同。对这些应用，发往 OpenAI Responses 的请求不带摘要，因为 OpenAI 拒绝向未经验证的组织提供摘要。发送 OpenRouter `reasoning` 对象且未设 `exclude: true` 的 Chat 应用会在 `message.reasoning` 和 `delta.reasoning` 中收到可读推理。设置 `exclude: true` 时不请求摘要，并在 Chat 和 Responses 回复中隐藏推理，同时保留用量中的 `reasoning_tokens`。

提供 Chat Completions 的服务商会在自己的字段中返回可读推理，例如 DeepSeek 的 `reasoning_content` 或 Groq 的 `reasoning`，无需请求摘要。它们的 Chat 配置会指明该字段（`reasoning_fields`，[服务商配置](openai-chat-providers.md#服务商配置)），因此推理会成为 KPP 推理块：Anthropic Messages 应用以 `thinking` 块得到它，Responses 应用以带摘要的推理项得到它，原始块都保存在[推理数据块](#推理数据块)中。

## 思考与采样

采样设置和强制工具在 OpenAI 应用中很常见。因此，当 Kaeso 为来自其他方言的请求开启思考时，会调整 Anthropic 禁止与思考同时使用的设置，而不是拒绝请求：

- 省略 `temperature`、`top_p` 和 `top_k`。开启思考时，Anthropic 拒绝 `temperature` 和 `top_k`，并把 `top_p` 限制在 0.95 到 1 之间，而 Claude Opus 4.7 及更新版本拒绝任何非默认值。
- `enabled` 思考不会与强制工具（`tool_choice` 为 `required` 或指定名称的工具）一起发送，因为 Anthropic 会拒绝这种组合。在 Anthropic 接受强制工具的情况下，即自适应思考，回复以工具调用开头，本来就不含思考，因此不会损失什么。带自适应思考的强制工具原样发送。

Anthropic 应用自己的设置按收到时的样子发送。

## 没有思考的工具轮次

如果请求使用 `enabled` 思考，而其最后一个助手轮次进行了工具调用，前面却没有可回放的思考块，Anthropic 会拒绝该请求。该块必须是签名思考块或 `redacted_thinking` 块，拒绝消息为“a final assistant message must start with a thinking block”。这样的请求在该轮次中不带 `thinking` 发往 Anthropic。自适应思考保持不变，因为自适应模型不需要开头的思考块。

由于推理会随对话传递，这种情况很少见。但在以下三种情况下仍会发生：

- 该轮次确实来自另一个服务商，即在工具循环中途切换了模型。
- 应用丢弃了推理 item、思考块或推理数据块。
- 网关不再持有某个 Chat 应用的推理，因为它已过期，或该轮次由另一个密钥发送。

## 推理的延续

如果不加处理，应用在另一服务商的模型上运行时，每个工具循环轮次都会丢失该模型的推理。预算思考会在每个后续轮次被关闭，自适应思考则会丢失之前推理的内容。`kaeso_codecs::continuity` 让推理随对话传递：对 Responses 和 Anthropic 应用，借助推理数据块；对 Chat 应用，由网关保存。

### 推理数据块

对于 OpenAI Responses 和 Anthropic Messages 应用，KPP 会把另一方言的整个推理块包装成一个推理数据块，包括可读文本、摘要、签名、加密内容、`redacted_thinking` 数据和 item ID。推理数据块是 `continuity::REASONING_BLOB_PREFIX`（`kpp:reasoning:v1:`），后接该块去掉形式标记后的 KPP JSON，以无填充的 base64url 编码。

| 应用 | 得到 | 推理数据块所在位置 |
| --- | --- | --- |
| OpenAI Responses | 一个 ID 为 `rs_kaeso_…` 的推理 item，思考内容作为一段摘要文本，流中以 `response.reasoning_summary_*` 事件发送 | `encrypted_content` |
| Anthropic Messages | 一个 `thinking` 块，其中摘要和推理文本作为思考内容，段落之间以空行分隔 | `signature`，在块结束时以一个 `signature_delta` 流式发送 |

Gemini 应用收不到推理数据块：`google-genai` SDK 把 `thoughtSignature` 当作 Base64 读取，而前缀不是 Base64。它们的推理会像 OpenAI Chat 应用一样被省略。

两个请求解码器都能在任何位置识别推理数据块（`continuity::unwrap_reasoning`），并恢复原始块及其来源。随后编码器会像对待其他推理一样，把它回放给它自己的方言和服务商。

- **总是发送。** 无论应用是否请求了 `include: ["reasoning.encrypted_content"]`，也无论其 `store` 设置如何，推理数据块都会发送。Kaeso 不存储任何内容，而 SDK 的 agent 循环会把输出 item 和内容块原样发回。这些循环包括 openai-agents 的 `to_input_list()`、Codex、Claude Code 和 Anthropic tool runner。
- **以推理数据块为准。** 推理数据块中再次包含了可读文本，因为它必须精确恢复原始块（Anthropic 会根据签名校验思考文本）。应用可能会编辑或丢弃可读的副本。应用把两者都发回时，以推理数据块为准。
- **绝不会与服务商数据混淆。** 前缀包含 `:`，它既不在 Anthropic 签名所用的 base64 字母表中，也不在 OpenAI 加密内容所用的 base64url 字母表中。带有该前缀但无法解码的值会作为服务商自己的不透明数据保留，随后由服务商拒绝，因此不会有任何内容被静默丢弃。
- **Kaeso 不对它加密或签名。** 其中只有应用已经看到的内容，以及只有签发它的服务商才能校验的数据。

当应用自身方言的推理不是由该格式的厂商自己写出时，它也放在推理数据块中传递（[封存的推理](#封存的推理)）。

来自其他方言的请求如果设置了 `none` 以外的推理强度或思考预算，会向 OpenAI Responses 请求 `include: ["reasoning.encrypted_content"]`。为网关已知会推理的模型开启思考的请求也会这样做（[可读推理与摘要](#可读推理与摘要)）。否则 Kaeso 无法判断模型是否推理，而 OpenAI 会对不推理的模型拒绝加密推理。由于这些请求带有 `store: false`（[Responses 的存储与 ID](cross-format.md#responses-的存储与-id)），没有加密内容的推理不会发给 OpenAI，因为 OpenAI 无法解析它的 item ID。

### 由网关保存的推理

Chat Completions 没有推理字段，KPP 也不会凭空创造一个。回复中省略推理，由网关保存它，并以推理之后的工具调用作为键。工具调用 ID 是唯一的，由服务商签发，每个 Chat 客户端都会将其发回，因此可以在不改变应用格式的情况下作为推理的键。对于模型使用另一种格式的 Gemini 应用，网关也这样做（`kaeso_server::services::continuity::applies`），因为 Gemini 的思考 part 无法承载[推理数据块](#推理数据块)。

1. 回复之后，`continuity::reasoning_for_tool_calls`（完整回复）或 `continuity::ReasoningCollector`（流）为每个前面有可回放推理的工具调用返回一个 `CarriedReasoning`：Anthropic 的签名思考或 `redacted_thinking`、OpenAI 的加密推理，或 Gemini 的思考签名。最后一个工具调用之后的推理不会保存。
2. 网关把这些条目存入 Valkey，保存时长为 `KAESO_CONTINUITY_REASONING_TTL`（默认一小时），并用主密钥加密。它只把这些条目返还给使用发出该请求的 API 密钥的请求。
3. 在应用的下一个请求中，解码之后、`check` 和编码之前，`continuity::tool_calls_missing_reasoning` 列出需要查找的工具调用 ID，`continuity::restore_reasoning` 把找到的内容放回助手轮次：轮次中第一个工具调用的推理放在轮次开头，后续调用的推理紧跟在前一个调用之后。推理只会恢复到与其来源回复的工具调用完全相同的应用轮次中（`CarriedReasoning::turn_calls`），因为 Anthropic 把思考绑定到产生它的轮次；把两个回复合并为一个轮次的应用不会得到这些推理。已经含有推理的轮次保持不变。

编码器只把恢复的块回放给它们自己的服务商。对于 Anthropic，回放这些块的请求会让 Anthropic 丢弃对话已改变的块，而不是拒绝请求（[Anthropic Messages](anthropic-messages.md)）。

未发送 `store: false` 的 Responses 应用可以用 `item_reference` 指向某个回复的推理和消息，而不是把它们发回。对于这类应用，网关会保留工具调用之前的每个推理块（`continuity::items_for_tool_calls`、`ReasoningCollector::every`），即其回复以推理 item 形式携带的那些块，无论是否签名，因为例如 DeepSeek 需要取回其普通推理。它还会以纯文本形式保留每次调用之前紧接着的文本，每个消息 item 一个片段列表（`CarriedReasoning::messages`），前提是项目允许在服务商处存储回复（`Carry::text`）；最后一次调用之后的文本不保留。Responses 解码器把指向推理 item 的 `item_reference` 读作 `Block::Reasoning`，把指向消息的读作空的 `Block::Text`，由它们代表所指内容（`openai_responses::reference`）。网关会先放回文本（`continuity::resolve_message_references`），早于请求的防护规则，防护规则会像检查其他文本一样检查它。每次调用之前的引用取该调用之前紧接着保留的文本。`continuity::resolve_kept_references` 把该轮次工具调用所保留的推理放在每次调用之前，并把每条保留的消息按顺序放在其引用所在的位置。它会省略没有工具调用的轮次中指向推理的引用，并给出第一个无内容可放回的引用（`continuity::Unresolved`），网关会拒绝该请求：未保留的推理或文本，或工具轮次之外的消息。不保留该请求任何内容的 Responses 服务商只能按 ID 查找推理，因此既没有文本也没有加密内容的已保留推理在那里会满足其引用，但不会被发送。

## 跨模型的签名

每个推理块都记录其来源：方言、服务商，以及模型目录中的模型系列，例如 `claude-opus` 或 `deepseek-flash`（`Origin::family`）。网关在每个请求上根据 KPMR 设置模型系列（`EgressCtx::with_family`）。之后，一个块只会回到能验证它的模型（`cross::reasoning_replayable`）：

| 推理来自 | 回放给 |
| --- | --- |
| Claude 模型 | 任何平台上的任何 Claude 模型：Anthropic、Amazon Bedrock、Google Cloud，或提供 Claude 的网关 |
| 其他模型 | 它自己的服务商，绝不回放给 Claude 模型 |
| 应用，未记录来源 | 其方言的任何服务商 |

Anthropic 的文档说明，思考签名在任何提供 Claude 的平台上都有效。Claude 模型会丢弃另一个 Claude 模型中它读不了的块，而不会拒绝请求。但对它无法解密的签名，它总是返回 400（[思考](https://platform.claude.com/docs/en/build-with-claude/thinking#thinking-encryption)）。

### 封存的推理

应用会把收到的内容原样发回，并不知道是谁写的。因此，Anthropic Messages 应用的 `signature` 中的原始数据会被当作 Claude 的，OpenAI Responses 应用的 `encrypted_content` 中的原始数据会被当作 OpenAI 的。所以，由其他模型写出、属于应用自身方言的推理，会以封存的形式到达应用（`ReplyPolicy::Seal`、`cross::sealed_reasoning`）：

- 对 Anthropic Messages 应用：非 Claude 模型带签名的思考，例如 DeepSeek 或 Kimi 通过其 Messages API 给出的思考。目录没有给出家族的模型，在每个从不提供 Claude 的服务商（包括[本地服务器](../../console/model-servers.md)）那里都算作这类模型（`without_claude()`）。在提供 Claude 的平台上，以及在没有指定服务器的自定义服务商那里，它的签名保持原样，因为它可能是 Claude 的。
- 对 OpenAI Responses 应用：来自 OpenAI 以外服务商、带加密内容的推理，例如 xAI 的推理。

封存的块看起来与服务商发出的一样，只是它的签名或加密内容换成了[推理数据块](#推理数据块)。请求解码器会从中恢复原始块，原始块只会回到它自己的服务商；在 OpenAI Responses 中，还只会回到写出它的厂商的模型：OpenAI、Anthropic、xAI 或其他厂商，以目录中的家族为准。因此在同一个网关上，GPT 和 Grok 不会收到对方的推理。没有家族的模型可能属于任何厂商：它会收到同一服务商其他模型写出的推理，其他模型也会收到它的。没有签名的思考无需封存，按原样发送。含有封存推理的流不会原样透传（`passthrough::for_stream`）。

应用可能把推理数据块移到另一种格式的字段里。Grok Build TUI（原 Cursor CLI）就会这样做：从 Grok 切换到 Claude 后，它把每个 Grok 推理 item 的 `encrypted_content` 作为思考块的 `signature` 发送。Kaeso 在那里认出自己的推理数据块，并为 Claude 省略这些推理。

反方向也是如此：从 Claude 切换到 Grok 后，TUI 会把 Claude 思考块的每个 `signature` 作为推理 item 的 `encrypted_content` 发送。推理以封存形式到达应用的服务商从未写出过应用发来的原始加密内容，因此发往它的请求会省略这类 item，而不是得到 400 “Could not decrypt the provided encrypted_content”。OpenAI 对无法解密的内容返回 400 `invalid_encrypted_content`，因此只会收到可能属于它自己的内容：Fernet 令牌，或另一段至少 64 个字符、不间断的 base64。明文（例如 Ollama 在那里写出的内容）不会发送。

网关上的 GPT 模型或 Grok 加密出的内容与 OpenAI 加密的无法区分，而只有写出它的服务商才能读取。因此，目录没有给出家族的模型（例如使用自定义名称的 Azure 部署，或手动添加的 Grok 模型），在 OpenAI 以外的每个 Responses 服务商那里都算作其他模型：它的推理以封存形式到达应用，未封存的加密内容不会发给它。在流中，OpenAI 的模型在 `response.output_item.added` 里就已给出该内容；它在那里会被省略，只有完成的 item 带有封存。对这类服务商，被省略的推理之后的消息和调用不带 id 发送：保留回复的服务商认得它们，缺少前面的推理时可能会拒绝。有两类服务商不需要封存，因此它们的流会原样透传：

- **带有 `without_openai_encrypted_reasoning()` 的服务商**，即每个[本地服务器](../../console/model-servers.md)和 Hetzner，写出的内容不会被误认为 OpenAI 的。它自己的 `encrypted_content` 保持原样，例如 Ollama 的明文。对其他服务商加密的 item，它会收到其文本或摘要，作为该 item `content` 的一个部分（`with_readable_reasoning()`）。llama.cpp 和 Jan 会拒绝任何在那里没有文本的 item，未加密的也不例外，例如 Ollama 只有摘要的 item：其摘要会放在那里；两者都没有的 item 会被省略，并在 `kaeso-left-out` 中列出（`reasoning_needs_text()`）。vLLM 拒绝任何 `encrypted_content`，因此每个这类 item 都以这种方式发给它（`without_encrypted_reasoning()`）；回答与 vLLM 相同的 Hetzner，以及可能运行 vLLM 的 NVIDIA NIM 和 Docker Model Runner 也是如此。
- **没有指定服务器的自定义服务商**可能是代理后面的 OpenAI，因此每个 item 都按原样发给它。如果它不是，请选择它的服务器。

### Claude 拒绝的思考

发往 Claude 模型的请求还会省略以下 `thinking` 块：

- 没有签名或带有 `signature: ""` 的块，例如 Grok Build TUI 为 DeepSeek 的 `reasoning_content` 发送的块；
- 签名是 OpenAI 加密推理的块，即以 `gAAAAA` 开头的 Fernet 令牌；
- 签名只由十六进制数字和连字符组成的块，例如 vLLM 的随机 id 和 MiniMax 的哈希。Claude 的签名是数百字节的 base64。

对于其他原始签名，Kaeso 无法判断其来源，因此按收到时的样子发送，Claude 可能以 400 拒绝。Kaeso 不会去掉它再重发请求，因为被拒绝的请求它从不重发（[重试](../../api/errors.md#重试)）。

与目标无法回放的其他推理一样，被省略的思考不会在 `kaeso-left-out` 中列出。一次长的 agent 会话包含数百个思考块，多到无法在一个标头中列出。
