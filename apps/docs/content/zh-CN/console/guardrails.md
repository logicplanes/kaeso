---
title: 防护规则
description: 让您自己的服务在模型收到请求之前检查请求，并在应用收到回复之前检查回复。
order: 10
---

防护规则是您组织的一个 HTTP 服务。请求发送给模型之前，以及在您选择时模型的回复返回之前，Kaeso 都会询问它。它可以放行请求、拦截请求或改写请求中的文本。[内置规则](#内置规则)无需您自己的服务，就能在 Kaeso 内完成最常见的检查。Kaeso 知道每个请求由哪个密钥、哪个成员和哪个项目发送，请求日志会保留每一次判定。

您需要 `guardrails.view` 才能查看**设置** › 您的组织 › **防护规则**（每个地址的路径和查询参数会做掩码处理，因为地址可能包含您的服务的密钥），需要 `guardrails.manage` 才能查看完整地址或进行修改。

## 添加防护规则

1. 打开**设置** › 您的组织 › **防护规则**，选择**添加防护规则**。
2. 保留**您的服务**，输入名称以及 Kaeso 发送请求的地址，例如 `https://guardrail.example.com/check`。防护规则拦截应用时，应用会看到这个名称。
3. 选择它检查的内容：**请求**、**回复**或两者。对于回复，选择流式回复是不经检查直接发出（**不检查直接流式输出**），还是等待检查（**暂扣并检查**）。
4. 设置超时时间，默认 2000 毫秒，最多 10000 毫秒。
5. 选择防护规则无法回答时的处理方式：**拒绝请求**或**放行**。
6. 选择**添加防护规则**并复制签名密钥。它只显示一次。

位于私有网络的地址只有在安装允许其网络（`guardrails.allowed_networks`，见[配置](../self-hosting/configuration.md#防护规则)）时才可用。纯 `http` 只能用于这些网络，Kaeso 也从不跟随重定向。

每行的菜单中有**编辑**、**测试**、**新密钥**和**删除**。**新密钥**会立即替换签名密钥。**测试**会像真实请求一样，为您选择的端点发送一段示例提示词，或一段提示词加一条回复，并显示判定结果；示例的任何内容都不会被保存。

## 选择项目

在有项目使用之前，防护规则不会检查任何内容。打开项目的**设置**，在**防护规则**下点击**选择防护规则**；已有防护规则时，点击铅笔图标。勾选防护规则并排好顺序：请求按从上到下的顺序经过它们，每一条看到的都是上一条处理后的文本。

只有在组织中拥有 `guardrails.manage` 的人才能选择防护规则。项目自己的管理员可以看到列表，但不能移除防护规则：它是组织的策略。

## 内置规则

内置规则无需您自己的服务，就能找出请求中的机密和个人数据。选择**添加防护规则**，再选择**内置规则**，为其命名并选择每个检测器的操作：**遮盖**会把每个值替换为 `[EMAIL_1]` 这样的占位符，**拦截**会以 400 拒绝请求并说明找到了什么（从不包含值本身），**仅计数**会放行请求并统计这些值。

| 检测器 | 查找内容 |
| --- | --- |
| 机密和 API 密钥 | Kaeso 支持的服务商的密钥和 Kaeso 自己的 `sk-kso-…` 密钥、AWS 访问密钥 ID、GitHub 和 GitLab 令牌，记为 `[API_KEY_1]`；私钥 PEM 块记为 `[PRIVATE_KEY_1]`；JSON Web Token 记为 `[TOKEN_1]` |
| 电子邮件地址 | 例如 `ada@example.com` 的地址，记为 `[EMAIL_1]` |
| 电话号码 | E.164 格式的号码，例如 `+4930123456`，记为 `[PHONE_1]` |
| IBAN | 通过 mod-97 校验的 IBAN，记为 `[IBAN_1]` |
| 支付卡号 | 13 到 19 位数字（也可带空格或连字符）且通过 Luhn 校验，记为 `[CARD_1]` |
| IP 地址 | IPv4 和 IPv6 地址，记为 `[IP_1]` |

在同一个请求中，相同的值始终得到相同的占位符，因此模型仍能区分两个人。如果一个请求中需要遮盖的不同值（无论在请求中遮盖还是仅在日志中遮盖）超过 250,000 个，该请求会被拒绝，如同被规则拦截一样，日志也不保留其内容。两个检测器找到的值重叠时，拦截的检测器仍会拒绝请求，遮盖的检测器也仍会遮盖位于另一检测器仅计数的值之内的值。在对话中，规则读取[下表](#kaeso-检查哪些请求)为聊天列出的全部内容，并且只更改被遮盖的值；媒体和工具定义保持不变。在其他请求中，规则读取[请求](#请求)列出的每段文本；其中被遮盖的值以占位符的形式到达模型，因此语音会读出占位符，嵌入向量代表的也是占位符。

最多可添加 20 个自定义模式：名称由小写字母、数字和 `_` 组成，正则表达式最多 500 个字符，使用 Rust `regex` crate 的语法，其匹配时间与文本长度成线性关系。`order_id` 的匹配会变为 `[ORDER_ID_1]`。

- **在请求日志中遮盖**会在[请求日志](request-logs.md)中保存占位符，仅计数的值也一样。请求会原样发出，而日志中不保留任何值。日志中已有的条目保持存储时的原样；如果其中包含不应保留的值，请[删除这些条目](log-retention.md#删除日志)。
- **在回复中还原**会在回复到达应用之前，把模型回复中出现的占位符换回原始值。在流中，Kaeso 最多暂扣一个占位符的长度，因此跨两段的占位符也能被找到。流会还原文本，完整回复还会还原工具调用参数。没有文本的回复（例如向量、分数、图像、音频和视频）以及批处理的输出不会还原任何内容。

**试用规则**会在保存规则之前检查一段示例文本；Kaeso 不会保存其中任何内容。姓名、邮寄地址和其他自由形式的个人数据需要语言模型来识别：请为此使用[您自己的服务](#添加防护规则)。检查器会显示每种类型找到的值的数量（从不显示值本身），`kaeso_masked_values_total{detector, action}` 会统计它们。

## Kaeso 检查哪些请求

请求阶段检查每个带有文本的请求：

| 请求 | Kaeso 检查的文本 |
| --- | --- |
| 聊天：OpenAI Chat Completions 和 Responses、Anthropic Messages、Gemini 以及 Playground | 系统提示词、消息、工具结果、工具调用的参数、引用，以及只有某个应用或服务商会写的 item 和字段中的文本，例如 Codex 的目标、补丁和智能体之间的消息、搜索结果或预测输出 |
| Token 计数 | 与聊天请求相同 |
| 嵌入 | 每个文本输入；以 token ID 发送的输入不经读取直接通过 |
| 重排序 | 查询和每个文档 |
| 决策 | 输入，以及每个问题的指令和描述 |
| 图像和视频 | 提示词和反向提示词 |
| 语音和对话 | 要朗读的文本、对话的每一行以及指令 |
| 音效和音乐 | 描述 |
| OpenAI 格式的批处理 | 上传文件时，批处理文件的每一行 |

以下内容不经检查直接通过：

- 实时会话。
- 转录、音频翻译和变声。
- 请求中的图像、音频、视频和文档内容；防护规则收到它们的类型和大小，以及文档的标题和上下文。
- 此类 item 和字段中的名称、文件名、ID 和地址。
- 工具定义、结构化回复的 schema，以及以 token ID 发送的嵌入输入。
- 请求或回复中模型的推理内容；防护规则只知道它存在。
- 加密内容，例如加密的推理内容、搜索结果或 Codex 钩子的输出。只有其服务商能读取。
- 消息之外的设置和标签，例如 `metadata`、`user` 或搜索的位置。
- 不含文本的非聊天请求，例如图像变体；不会就它们询问任何防护规则。

批处理的输出以文件形式返回，没有任何防护规则会读取它。因此，防护规则检查回复的项目不运行任何格式的批处理：Kaeso 会拒绝 OpenAI 格式批处理文件的上传和批处理的创建，也会拒绝 Anthropic 格式的[消息批处理](../api/message-batches.md)。使用任何防护规则的项目都不运行消息批处理，因为其请求同样不受检查。

回复阶段只检查聊天回复。其他任何请求的回复都不经检查直接通过。

请求阶段每个请求只运行一次：在 Kaeso 读取请求并确认调用方可以使用该模型之后，在[响应缓存](response-cache.md)和[别名路由](../concepts/alias-routes.md)的第一步之前。被拦截的请求永远不会由缓存回答，缓存以防护规则处理后的文本作为键，路由的每一步收到的都是检查后的文本。

已超出某项请求速率的调用方会在 Kaeso 询问防护规则之前被拒绝。被拦截的请求不会到达任何服务商，也不产生费用，但会作为一个请求记入日志并计入请求速率。被拦截的回复按服务商的收费计费。

批处理文件的各行在您上传文件时、发送给服务商之前接受检查。Kaeso 先检查每一行格式是否正确，因此格式有误的文件在询问任何防护规则之前就会被拒绝；然后每次将 16 行交给防护规则检查。被拦截的行会使整个文件被拒绝，错误会指出第一处这样的行，并计入请求速率。被防护规则改写的行会根据检查后的请求重新写出；其他行按您写的原样发出。只有当项目当前使用的每条请求防护规则都在上传时检查过某个文件，批处理才会接受该文件；添加防护规则后，请重新上传这样的文件。

回复阶段在 Kaeso 为应用写出完整回复之前运行，来自响应缓存的回复也包括在内。只有当防护规则暂扣流时，流式回复才会被检查：Kaeso 会读取服务商的完整流，检查后再以流的形式发给应用，因此应用等待第一个 token 的时间会更长。服务商以错误结束的流，会检查已收到的部分。被防护规则改写的回复发出时不带其 token 的概率（`logprobs`），因为这些概率会逐一拼出原来的文本。

## 请求

Kaeso 向防护规则的地址发送 JSON：

```json
{
  "id": "req_01KA2Z8M3C0Y6V1W9T4H5J7Q2E.request",
  "phase": "request",
  "endpoint": "chat",
  "request_id": "req_01KA2Z8M3C0Y6V1W9T4H5J7Q2E",
  "organization": "org_01K9ZB2M7VQ6CG3N8R4T5W1X2Y",
  "project": "proj_01K9ZB3D1F8H2J4K6M8N0P2Q4R",
  "key": "key_01K9ZB4E2G9J3K5M7P9R1T3V5X",
  "member": "usr_01K9ZB1A6C8E0G2J4L6N8Q0S2U",
  "service_account": null,
  "model": "claude-haiku-4-5",
  "format": "anthropic_messages",
  "source": "api",
  "messages": [
    { "role": "system", "content": [{ "type": "text", "text": "Answer in one sentence." }] },
    {
      "role": "user",
      "content": [
        { "type": "text", "text": "What is in this picture?" },
        { "type": "image", "media_type": "image/png", "size": 48213 }
      ]
    }
  ]
}
```

- `phase` 为 `request` 或 `reply`。检查回复时会附加 `reply`，即包含回复各部分的一条 `assistant` 消息。
- `endpoint` 说明请求要做什么：`chat`、`token_count`、`embedding`、`rerank`、`decision`、`image`、`video`、`speech`、`sound_effect` 或 `music`。在此字段出现之前编写的服务看到的消息和部分与以前相同。
- `model` 是应用发送的名称，包括别名。`format` 是应用的格式，`source` 为 `api`、`playground`、`eval`、`batch` 或 `test`；测试不会给出项目，并给出大多数应用调用其端点时使用的格式。
- 部分可以是 `text`、`refusal`、`tool_call`（带 `id`、`name` 以及作为 JSON 文本的 `arguments`）、`tool_result`（带 `call_id`、`is_error` 和自己的 `content`）、`json`、`reasoning` 或 `other`。只有某个应用或服务商会写的内容，例如 Codex 的 `agent_message`、引用或 Kaeso 不认识的字段，其每段文本各为一个 `text` 部分，位于所属部分之后；请求消息之外的字段中的文本（例如预测输出）作为最后一条 `user` 消息发送。图像、音频、视频和文档分别为 `image`、`audio`、`video` 和 `document`，只带 `media_type` 和以字节计的 `size`，从不包含其字节内容。

聊天以外的请求同样以消息的形式到达：

| `endpoint` | `messages` |
| --- | --- |
| `embedding` | 一条 `user` 消息，每个输入一个 `text` 部分；以 token ID 发送的输入为 `other` |
| `rerank` | 一条包含查询的 `user` 消息，然后是一条 `user` 消息，每个文档一个 `text` 部分 |
| `decision` | 输入作为一条带 `text` 或 `json` 部分的 `user` 消息，或其自身的消息；然后每个问题一条 `system` 消息，包含其指令和描述 |
| `image`、`video` | 一条 `user` 消息，包含提示词以及（如有）反向提示词 |
| `speech`、`sound_effect`、`music` | 如有指令，则为一条 `system` 消息；然后是一条 `user` 消息，包含文本和对话的每一行 |

## 回答

防护规则以 JSON 对象和 2xx 状态码回答：

```json
{ "action": "allow" }
```

```json
{ "action": "block", "message": "Customer data can't go to a model.", "category": "pii" }
```

```json
{
  "action": "replace",
  "category": "pii",
  "messages": [
    { "role": "system", "content": [{ "type": "text", "text": "Answer in one sentence." }] },
    {
      "role": "user",
      "content": [
        { "type": "text", "text": "What is in this picture?" },
        { "type": "image", "media_type": "image/png", "size": 48213 }
      ]
    }
  ]
}
```

- 每种操作都可以带可选的 `category`，它会保存在日志中，最多 64 个字符。
- `message` 是可选的；Kaeso 会把它附加到应用收到的错误中，最多 300 个字符。
- `replace` 返回 Kaeso 发送的消息，角色和部分相同、顺序相同。Kaeso 采用其中的文本、工具调用参数和工具结果，媒体、ID 和名称保持不变。对于回复，`messages` 中只有那一条 `assistant` 消息。暂扣的流无法改写。

Kaeso 会忽略它不认识的字段。不属于以上任何一种的回答、非 2xx 状态码、形状不同的 `replace`，或在超时时间内没有回答，都视为失败：此时由防护规则的**出错时**设置决定。

## 校验签名

Kaeso 像 [Standard Webhooks](https://www.standardwebhooks.com) 的投递一样为每个请求签名。请求头 `webhook-id`、`webhook-timestamp` 和 `webhook-signature` 分别携带投递 ID、以 Unix 秒计的时间，以及 `v1,` 加上 `id.timestamp.body` 的 base64 编码 HMAC-SHA256。密钥是去掉 `whsec_` 前缀后经 base64 解码的签名密钥。任何 Standard Webhooks 库都能校验它；请拒绝时间戳超过几分钟的请求。

## 应用看到的内容

被拦截的请求会以应用自身的格式收到 400，错误类型为内容过滤；Cohere 的重排序格式与 Cohere 一样将其写为 498，ElevenLabs 的格式则写为 `bad_prompt`。消息会写明防护规则并附上其原因，例如 "The guardrail `PII check` blocked this request: Customer data can't go to a model." 被拦截的回复则会写 "blocked the model's reply"。Kaeso 不会回退到路由的其他步骤，因为每一步收到的都是同一个请求。

设为出错时拒绝的防护规则失败时，应用会收到 503（OpenAI 格式中为 500）："The guardrail `PII check` could not check this request, so Kaeso refused it; try again shortly."

每个经过检查的回复都带有 `kaeso-guardrails`，这是一个结构化字段列表，每条防护规则一项：名称、`phase`、`action`、`category`、`failure` 以及以毫秒计的 `dur`。上传批处理文件的回复不带此头，因为文件可能有很多行。

```http
kaeso-guardrails: "PII check";phase=request;action=replace;category="pii";dur=18
```

[请求日志](request-logs.md)的检查器在**防护规则**下显示相同的内容，**防护规则**筛选可以找出被防护规则放行、拦截或改写的请求。`kaeso_guardrail_runs_total{phase, action}` 和 `kaeso_guardrail_duration_seconds{phase}` 在[指标](../self-hosting/monitoring.md)中统计它们。

## 后续步骤

- [请求日志](request-logs.md)：找出被防护规则拦截或改写的请求。
- [请求流程](../concepts/request-flow.md)：了解防护规则在网关各项检查中的位置。
- [错误](../api/errors.md)：了解防护规则拒绝请求时应用收到的错误。
