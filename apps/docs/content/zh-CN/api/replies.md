---
title: 费用、响应头和反馈
description: Kaeso 为每个回复附加的内容：费用和响应头，以及应用事后如何为回复评分。
order: 2
---

除了模型的回答，每个回复还带有 Kaeso 附加的信息：费用多少、发往哪里以及如何处理。应用还可以事后用反馈评分为回复打分。

## 回复中的费用

回复的用量对象会写明请求的费用，因此编程工具、SDK 和评测工具显示的是 Kaeso 实际收取的金额，而不是自行按 Token 计价。Chat Completions 和 Responses 以 `usage.cost` 携带，与 OpenRouter 相同；Messages API 写在 `usage` 中，Gemini API 写在 `usageMetadata` 中。

流式回复只写明一次，写在它结束时的用量中：`stream_options.include_usage` 请求的 Chat Completions 数据块、`response.completed`、`message_delta` 或 Gemini 的最后一个数据块。使用 `stream_options.continuous_usage_stats` 时，每个数据块上的用量不含费用，末尾的用量数据块包含费用。如果请求还指定了其他模型，流中不写明费用，除非服务商事先说明由哪个模型作答，因为这要到结束时才能知道；请求日志中有该费用。

| 成员 | 值 |
| --- | --- |
| `cost` | 以美元计的金额，为数字，与请求日志条目一致；响应缓存命中时为 `0` |
| `cost_partial` | 请求的某一部分没有价格、`cost` 因而低于全部费用时为 `true`；否则不出现 |
| `cost_currency`、`cost_in_currency` | 组织的货币以及按当日汇率折算的金额，仅在货币不是美元时出现（见[货币](../concepts/currencies.md)） |

Gemini API 将后三个写作 `costPartial`、`costCurrency` 和 `costInCurrency`。模型完全没有价格时，没有 `cost`。服务商未报告用量时，Kaeso 会估算 Token 数。此时非流式回复写明估算的费用；流式回复不写费用，因为 Kaeso 在流结束后才估算。嵌入、图片、音频、重排序和决策只在 `kaeso-cost` 响应头中写明费用。[实时会话](realtime.md)两处都不写：其事件不含费用，费用见其请求日志条目。

试验场以及所有者在项目中拥有 `costs.view` 的密钥会收到这些成员；其他密钥不会收到。服务商写入自身用量的费用成员不会原样到达应用：Kaeso 会写入自己的费用，对 OpenRouter 而言即 OpenRouter 声明的收费（[服务商补充说明](../concepts/provider-notes.md)）。OpenAI 和 Anthropic 的 SDK 将这些成员保留为额外字段，例如 Python 中的 `usage.cost`。Google 的 Gen AI SDK 会丢弃其类型未定义的成员；此时原始响应体和 `kaeso-cost` 响应头会写明费用。

所有项目默认开启这些成员。如果项目的应用拒绝服务商 API 未定义的成员，可在项目设置中用**回复中的费用**将其关闭（见[项目设置](../console/organizations-and-projects.md#更改项目设置)）。`kaeso-cost` 响应头和请求日志保持不变。

## 响应头

#### `kaeso-request-id`

请求的 ID，`req_…`，每个响应都有。请求日志显示同一 ID。

#### `kaeso-upstream-request-id`

服务商为其响应给出的 ID（其 `request-id`、`x-request-id`，或 Cloudflare AI Gateway 的 `cf-aig-log-id`），供其支持团队使用。出现在回复和服务商已作答的错误中，取自作答的路由步骤；命中响应缓存、尚无服务商作答或服务商未发送时没有此头。请求日志将其显示为**上游请求**。

#### `kaeso-cost`

非流式回复的费用，与其请求日志条目将记录的相同；项目设置了[自己的价格](../concepts/currencies.md#项目价格)时按该价格计算：以美元计的金额，命中响应缓存时为 `0`，模型对其产出没有价格时为 `unknown`。仅当密钥所有者在项目中拥有 `costs.view` 时才有；视频任务或图像生成的开始请求没有此头，它们在结束时计费。

#### `kaeso-provider`

处理该请求的服务商，例如 `anthropic`；确定模型后即带有，错误响应也包括在内。

#### `kaeso-model`

服务商的模型 ID；确定模型后即带有，错误响应也包括在内。

#### `kaeso-left-out`

Kaeso 因模型没有对应项而省略的内容，按请求中的名称列出，例如 `tools[1], text.verbosity`、只接受默认温度的模型的 `temperature`，若该模型是 Claude（例如 Claude Opus 4.7 及更新版本），还有 `top_p` 和 `top_k`，或系统消息推理强度的 `messages[4].output_config.effort`；格式没有惩罚参数的模型的值为 `0` 的 `frequency_penalty`；Chat Completions 消息的参与者名称为 `messages[1].name`；通过 OpenAI Responses 提供的模型的 `seed`；不通过它提供的模型的 `service_tier`（来自 Codex）；没有 top-k 的模型的 `top_k` 或 Gemini 应用的 `generationConfig.topK`；对话中的项按类型和 ID 列出，例如 `web_search_call ws_67c9…`。对话会随每一轮完整发送，因此对于其中的项和消息，本头部和 `kaeso-adapted` 对每一种只列出前三个，其余只计数，例如 `agent message (9 more)`。两个头部都不会超过 1 KiB，因为代理为一个响应的所有头部只留出几 KiB：更长时会少列名称、多用计数，例如 `agent message (12)`，并以其余数量结尾，例如 `37 more`。ID 中的逗号以及头部无法包含的字符写作 `_`。只出现在省略了内容的响应上（[省略的工具](../development/kpp/cross-format.md#省略的工具)、[没有推理强度等级的模型](../development/kpp/reasoning.md#没有推理强度等级的模型)、[中性值](../development/kpp/sampling.md#中性值)、[top K](../development/kpp/sampling.md#top-k)）。

#### `kaeso-adapted`

因模型不接受参数 schema 根部的联合、Kaeso 把参数 schema 合并为一个对象的工具，按它们在请求中的路径列出，例如 `tools[0].tools[3]`。模型会在工具描述中看到各个变体，它的调用原样到达应用。还包括对话中 Kaeso 为只接受对象的模型把参数变为对象的工具调用，以 `tool call` 加调用 ID 列出，例如 `tool call call_abc`。还包括 Kaeso 因适用支出预算而为应用未设上限的网页搜索设置上限时的 `max_uses` 或 `max_tool_calls`（[没有次数上限的网页搜索](../concepts/limits.md#没有次数上限的网页搜索)）。

还包括 Kaeso 为 Chat Completions 模型把图像和文件移到下一条用户消息中的工具结果，以 `tool result` 加调用 ID 列出，例如 `tool result call_abc`。还包括 Kaeso 以 SHA-256 哈希发送的 Anthropic 应用的 `metadata.user_id`，因为服务商接受的最终用户 ID 更短，例如 OpenAI 的 128 个字符。还包括来自其他格式的请求中高于模型自身上限、被 Kaeso 降到模型最大值的输出上限，以应用中的字段名列出，例如 `max_tokens`。

还包括发往 ChatGPT 套餐的请求的输出上限：该路由拒绝这个字段，因此 Kaeso 在估算的输出达到上限时自行结束回复，并使用该格式对应的停止原因（例如 `max_tokens`），以应用中的字段名列出。还包括其他格式发往通过 OpenAI Responses 提供的模型的请求中的停止序列和低于 16 个 Token 的输出上限：Kaeso 在第一个停止序列处或上限处自行结束回复，以应用中的字段名列出，例如 `stop`（[网关中的 OpenAI Responses](../development/kpp/sampling.md#网关中的-openai-responses)）。还包括对始终推理的模型关闭的思考，改发该模型的最低推理强度等级，以应用中的字段名列出，例如 `thinking`。

还包括模型未列出、被改为其所列最近等级的推理强度，以应用中的字段名列出，例如 `output_config.effort`，以及对不支持自适应思考的 Claude 模型使用、被改为带预算的 `enabled` 思考的自适应思考，列为 `thinking`；还包括发给拒绝预算的 Claude Opus 4.7 及更新版本、被改为采用预算对应推理强度的自适应思考的思考预算，列为 `thinking`，Gemini 应用则列为 `generationConfig.thinkingConfig`。还包括 Anthropic 应用系统消息中的 `tool_addition` 和 `tool_removal` 块，Kaeso 把它们的工具变更应用到了其他格式的模型所收到的工具列表上，以块的路径列出，例如 `messages[4].blocks[1]`。还包括参数 schema 中含有 Kaeso 为编译 pattern 的服务商改写过的 `pattern` 的工具，以其路径列出，例如 `tools[2]`。

还包括发往没有 JSON 模式的格式（例如 Claude）的模型的 JSON 模式，Kaeso 通过系统提示词末尾的一句话来要求 JSON，以应用中的字段名列出，例如 `response_format`。还包括 `count_estimated`：因模型所属服务商无法计数而由 Kaeso 估算的 Token 计数（[Token 计数](../concepts/providers.md)）。还包括 Kaeso 改写为 Claude 所接受子集的输出 schema，或为 Claude 或 Gemini 把描述或 `strict: false` 纳入 schema 的输出 schema，以应用中的字段名列出，例如 `response_format`；以及 Kaeso 为 Claude 改写了 schema 的严格工具，以其路径列出（[来自其他方言的请求](../development/kpp/anthropic-messages.md#来自其他方言的请求)）。

只出现在调整了工具、调用、结果、工具变更、最终用户 ID、输出上限、输出格式或推理强度，或估算了计数的响应上（[结构化输出](../development/kpp/cross-format.md#结构化输出)、[始终推理的模型](../development/kpp/reasoning.md#始终推理的模型)、[联合类型的工具 schema](../development/kpp/cross-format.md#联合类型的工具-schema)、[工具调用参数](../development/kpp/cross-format.md#工具调用参数)、[工具结果中的媒体](../development/kpp/media.md#工具结果中的媒体)、[内联工具](../development/kpp/cross-format.md#内联工具)、[服务商配置](../development/kpp/openai-chat-providers.md#服务商配置)）。

#### `kaeso-route`

请求在别名路由中到达的每个步骤，按顺序以结构化字段列表（[RFC 9651](https://www.rfc-editor.org/rfc/rfc9651)）给出：步骤的路径、以 `provider/model` 表示的 `model`、`status`（服务商返回的状态，或 Kaeso 为自身失败给出的状态：无法连接服务商或服务商拒绝 Kaeso 的密钥时为 502，未及时应答时为 504），以及失败时的耗时 `dur`（毫秒）。响应本身在应用的格式中可能带有不同的状态，例如 Anthropic 的 529 发给 OpenAI 应用时为 503。密钥无权使用的步骤带 `skipped`，不带模型；因刚刚失败而被跳过的步骤带 `skipped` 和它的模型。

最优步骤的一项带 `by`、先尝试的分支 `branch`，以及各分支的数值 `b0`、`b1`……（[最优](../concepts/alias-routes.md#最优)）。分类步骤的一项带 `classify`、其决策模型 `model`、给出的类别 `label` 或 `else`、类别的概率百分比 `p`、表示沿用先前请求类别的 `cached`、写明请求未得到类别而走 `else` 的原因的 `else`（例如 `timeout`），以及请求等待类别的时长 `dur`（[分类](../concepts/alias-routes.md#分类)）。步骤多次发送请求时，`tries` 给出发送次数，其中包括重试和尝试过的项目在该服务商下的密钥。例如 `"route";model="anthropic/claude-sonnet-5-5";status=529;dur=1204, "route.fallback";model="openai/gpt-5";status=200`。

只出现在别名请求的响应中（[别名路由](../concepts/alias-routes.md#应用和日志看到的内容)）。

#### `kaeso-limits`

每项适用的速率限制和硬性预算还剩多少，采用结构化字段列表：限额的层级（`org`、`project`、`member`、`key`、`group` 或 `group_each`）、统计的内容（`requests`、`tokens`、`input_tokens`、`output_tokens`、`cached_tokens`、`spend` 或 `tool_calls`）和窗口（`minute`、`hour`、`day`、`week`、`month`、`total`，或滚动窗口的长度，例如 `24h` 或 `7d`），例如 `"key.requests.minute"`，指定模型的限额带 `model`，指定服务商的限额带 `provider`，另有 `limit`、`remaining` 和以秒计的 `reset`：距离窗口重置的时间，滚动窗口则为距离其最早用量离开的时间（总预算没有）。花费为美元字符串。`remaining` 为本次请求之前的值，只有请求速率已计入本次请求。仅当密钥所有者有权查看项目限额（`limits.view`）时返回，花费还需 `costs.view`；Kaeso 返回的 429 带有拒绝它的限额，`remaining=0`（[限额和预算](../console/limits-and-budgets.md#应用看到的内容)）。

#### 速率限制响应头

与 `kaeso-limits` 相同的限额，写在各 API 格式自己的限额响应头里，供读取它们的应用和编程工具使用。每个值都来自统计该项的限额中剩余最少的那个，并与服务商的响应头一样，给出本次请求之后的剩余量：

- Anthropic Messages：`anthropic-ratelimit-requests-limit`、`-remaining` 和 `-reset`，`tokens`、`input-tokens` 和 `output-tokens` 同理，重置时间为 RFC 3339 时间。
- OpenAI 格式：`x-ratelimit-limit-requests`、`x-ratelimit-remaining-requests` 和 `x-ratelimit-reset-requests`，`tokens` 同理，重置时间为时长，例如 `17s` 或 `6m0s`。
- OpenAI Responses 另有：最常用预算的 `x-codex-primary-used-percent`、`-window-minutes` 和 `-reset-at`，以及最常用速率的 `x-codex-secondary-*`。Codex 在输入框下方显示它们，并在 75%、90% 和 95% 时提醒。窗口以分钟计，一个月按 30 天计。

重试也无法通过的拒绝（例如预算已用完）以 `usage_limit_reached`（代码 `spend_limit_reached`）发给 Codex 0.178 及更高版本，这样 Codex 显示 Kaeso 的消息，而不是它自己的。Kaeso 通过 User-Agent 识别 Codex。其他应用收到 OpenAI 的 `insufficient_quota`。Gemini 没有这类响应头。发送条件与 `kaeso-limits` 相同。

#### `x-codex-turn-state`

OpenAI 为通过 [ChatGPT 账户](../console/provider-keys.md#使用-chatgpt-账户登录)发送的请求给出的轮次状态，由 Kaeso 密封。应用在同一轮次的后续请求中原样发回它（Codex 就是这样做的），有助于 OpenAI 找到该轮次已缓存的输入。它只对同一个 Kaeso 密钥和同一个账户有效；此请求头中的其他任何内容都会被省略。仅出现在 OpenAI Responses 格式的回复中。

#### `kaeso-cache`

[响应缓存](../console/response-cache.md)应答时为 `hit`，请求发往服务商时为 `miss`，请求无法缓存或应用发送了 `Cache-Control: no-store` 时为 `bypass`。只出现在开启缓存的项目中。

#### `age`

缓存的回复存储以来的秒数。只出现在 `kaeso-cache: hit` 时。

#### `kaeso-guardrails`

检查过请求或回复的每条[防护规则](../console/guardrails.md#应用看到的内容)各占一项：其名称、`phase`、`action`、`category`、`failure` 以及以毫秒计的 `dur`。只出现在请求经过防护规则的项目中。

#### `Deprecation`

与 `Sunset` 和 `Link` 一起发送。弃用日期、停用日期，以及指向替代模型和服务商公告的链接。只出现在服务商即将停用的模型上（[模型生命周期](../concepts/model-lifecycle.md#响应中带有日期)）。

#### `server-timing`

`upload;dur=…`：应用发送请求体所用的毫秒数。随后是 `kaeso;dur=…`：Kaeso 调用服务商之前自身花费的毫秒数，不含上传，也不含别名中失败步骤等待服务商的时间；请求未到达服务商时，则是到 Kaeso 作出响应为止的时间。最后是 `upstream;dur=…`：服务商返回第一个字节所用的时间，得知后即带有。流式回复随响应头一起发送它，因此 Kaeso 转换流所花的时间只记录在[请求日志](../console/request-logs.md#查看请求)中。

## 反馈评分

应用通过 `POST /v1/feedback` 告诉 Kaeso 某个回复的质量，并用回复的 `kaeso-request-id` 标头中的 ID 指明请求。项目中任何可以调用模型的密钥都可以为该项目的任何请求评分，包括 Playground 的请求和上报的请求。使用 OpenAI SDK：

```bash tab="curl"
curl https://kaeso.example.com/v1/feedback \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{
    "request_id": "req_01m7h88803ep3sk3rt84ynzy2c",
    "name": "helpful",
    "score": true,
    "comment": "Solved it on the first try.",
    "user": "customer-481"
  }'
```

```python tab="Python"
import os
from openai import OpenAI

client = OpenAI(
    base_url="https://kaeso.example.com/v1",
    api_key=os.environ["KAESO_API_KEY"],
)

raw = client.chat.completions.with_raw_response.create(
    model="claude-haiku-4-5",
    messages=[{"role": "user", "content": "Write a haiku about gateways."}],
)
client.post(
    "/feedback",
    body={"request_id": raw.headers["kaeso-request-id"], "name": "helpful", "score": True},
    cast_to=object,
)
```

```ts tab="TypeScript"
import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "https://kaeso.example.com/v1",
  apiKey: process.env.KAESO_API_KEY,
});

const { response } = await client.chat.completions
  .create({
    model: "claude-haiku-4-5",
    messages: [{ role: "user", content: "Write a haiku about gateways." }],
  })
  .withResponse();
await client.post("/feedback", {
  body: { request_id: response.headers.get("kaeso-request-id"), name: "helpful", score: true },
});
```

使用 Anthropic SDK 时，其基础 URL 不带 `/v1`：

```python tab="Python"
import os
from anthropic import Anthropic

client = Anthropic(
    base_url="https://kaeso.example.com",
    api_key=os.environ["KAESO_API_KEY"],
)

raw = client.messages.with_raw_response.create(
    model="claude-haiku-4-5",
    max_tokens=200,
    messages=[{"role": "user", "content": "Write a haiku about gateways."}],
)
client.post(
    "/v1/feedback",
    body={"request_id": raw.headers["kaeso-request-id"], "name": "accuracy", "score": 0.8},
    cast_to=object,
)
```

```ts tab="TypeScript"
import Anthropic from "@anthropic-ai/sdk";

const client = new Anthropic({
  baseURL: "https://kaeso.example.com",
  apiKey: process.env.KAESO_API_KEY,
});

const { response } = await client.messages
  .create({
    model: "claude-haiku-4-5",
    max_tokens: 200,
    messages: [{ role: "user", content: "Write a haiku about gateways." }],
  })
  .withResponse();
await client.post("/v1/feedback", {
  body: { request_id: response.headers.get("kaeso-request-id"), name: "accuracy", score: 0.8 },
});
```

| 字段 | 值 |
| --- | --- |
| `request_id` | 请求的 ID，`req_…`。必须是该密钥所属项目中的请求 |
| `score` | 0 到 1 之间的数字，或 `true`、`false`，分别计为 1 和 0 |
| `name` | 可选。评分的名称：1 到 64 个小写字母、数字、`.`、`_`、`:` 和 `-`；省略时为 `score` |
| `comment` | 可选。最多 2,000 个字符 |
| `user` | 可选。您为给出评分的人起的名称，最多 256 个字符 |

每个请求的每个名称只保留一个评分：再次发送同一名称会替换该评分，重复发送相同的评分不会改变任何内容。Kaeso 返回存储的评分：`request_id`、`name`、`score`、`kind`（`number` 或 `boolean`）和 `updated_at`。该调用不是模型请求：不产生费用，也不计入任何限额。

错误采用 OpenAI 的格式。Kaeso 无法接受的请求体返回状态 400，并在 `param` 中给出字段。不在该密钥所属项目中的请求返回状态 404。

回复结束后，Kaeso 即可找到该请求。在有多个网关的安装上，请求可能需要多一秒才会进入日志。因此，针对最近 10 分钟内请求的 404 会带有 `x-should-retry: true` 和 `retry-after: 1`，OpenAI 和 Anthropic 的 SDK 会自动重试。

[请求日志](../console/request-logs.md#为请求评分)会显示、筛选和导出评分，并与其请求保留同样长的时间。凡是可以查看日志元数据的人都能看到评分和 `user` 标签；备注需要查看内容的权限。即使项目不记录内容，Kaeso 也会保留备注，因此请勿在其中填写个人数据。
