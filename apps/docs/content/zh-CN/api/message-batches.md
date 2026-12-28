---
title: 消息批处理 API
description: 使用 Anthropic 的 Message Batches API，以半价运行大量 Messages 请求，同时遵守您的密钥和限额。
order: 9
---

消息批处理会在 24 小时内运行发给同一个 Claude 模型的大量 Messages 请求，价格为实时价格的一半。Kaeso 提供 Anthropic 的 Message Batches API，因此 Anthropic SDK 的批处理流程无需改动即可使用：创建批处理、查询其状态，然后读取结果（见 [batch processing](https://platform.claude.com/docs/en/build-with-claude/batch-processing)）。OpenAI 的批处理格式见[批处理 API](batches.md)。

```bash tab="curl"
curl https://kaeso.example.com/v1/messages/batches \
  -H "x-api-key: $KAESO_API_KEY" \
  -H "anthropic-version: 2023-06-01" \
  -H "content-type: application/json" \
  -d '{
    "requests": [
      {
        "custom_id": "request-1",
        "params": {
          "model": "claude-haiku-4-5",
          "max_tokens": 1024,
          "messages": [{"role": "user", "content": "Hello"}]
        }
      }
    ]
  }'
```

```python tab="Python"
import os
from anthropic import Anthropic

client = Anthropic(base_url="https://kaeso.example.com", api_key=os.environ["KAESO_API_KEY"])

batch = client.messages.batches.create(
    requests=[
        {
            "custom_id": "request-1",
            "params": {
                "model": "claude-haiku-4-5",
                "max_tokens": 1024,
                "messages": [{"role": "user", "content": "Hello"}],
            },
        }
    ]
)
batch = client.messages.batches.retrieve(batch.id)
if batch.processing_status == "ended":
    for line in client.messages.batches.results(batch.id):
        print(line.custom_id, line.result.type)
```

```typescript tab="TypeScript"
import Anthropic from "@anthropic-ai/sdk";

const client = new Anthropic({
  baseURL: "https://kaeso.example.com",
  apiKey: process.env.KAESO_API_KEY,
});

let batch = await client.messages.batches.create({
  requests: [
    {
      custom_id: "request-1",
      params: {
        model: "claude-haiku-4-5",
        max_tokens: 1024,
        messages: [{ role: "user", content: "Hello" }],
      },
    },
  ],
});
batch = await client.messages.batches.retrieve(batch.id);
if (batch.processing_status === "ended") {
  for await (const line of await client.messages.batches.results(batch.id)) {
    console.log(line.custom_id, line.result.type);
  }
}
```

## 支持哪些模型

消息批处理使用项目的 Anthropic 密钥在 Anthropic 处运行，价格为实时价格的一半。一个批处理中的每个请求都指定同一个模型，且该模型必须是 Anthropic 的模型。Kaeso 暂不在格式之间转换批处理，因此其他服务商的模型会被拒绝。

## 端点

| 方法和路径 | 作用 |
| --- | --- |
| `POST /v1/messages/batches` | 根据 `requests` 创建批处理，每项包含一个 `custom_id` 和一个 Messages 请求的 `params` |
| `GET /v1/messages/batches` | 列出项目的消息批处理，最新的在前，显示 Kaeso 最近一次从 Anthropic 读取的状态（`limit`、`after_id`、`before_id`） |
| `GET /v1/messages/batches/{message_batch_id}` | 读取批处理，同时向 Anthropic 查询其状态 |
| `POST /v1/messages/batches/{message_batch_id}/cancel` | 取消批处理 |
| `DELETE /v1/messages/batches/{message_batch_id}` | 删除已结束的批处理，Anthropic 处也一并删除 |
| `GET /v1/messages/batches/{message_batch_id}/results` | 以 JSONL 流式返回已结束批处理的结果，每个请求一行 |

批处理有自己的 Kaeso ID（`msgbatch_…`）。其 `results_url` 指向您的模型 API 的地址（`api_url`，未设置时为 `public_url`），从不指向 Anthropic。它只响应创建它的项目的密钥；对其他密钥而言它不存在。它保存在 Anthropic 处、创建它的服务商密钥之下：一旦项目改用 Anthropic 的其他密钥，Kaeso 就无法再访问它。

Kaeso 不保留结果的副本。应用每次请求时，Kaeso 都从 Anthropic 流式读取结果，并在每行到达时重新写出；Anthropic 会在批处理创建后保留结果 29 天。删除批处理会同时删除 Anthropic 处的结果，因此 Kaeso 只删除已结束的批处理，并且先记录其结果。仍在记录时，该调用会得到 409 `conflict_error`，Anthropic SDK 会自行重试。请先取消正在运行的批处理。

## Kaeso 检查什么

在任何内容到达 Anthropic 之前，Kaeso 会像 `/v1/messages` 读取实时请求那样读取每个请求：

- 每个请求都有自己的 `custom_id`，由 1 到 64 个字母、数字、`_` 或 `-` 组成，其 `params` 是有效的 Messages 请求。
- 按照 Anthropic 对批处理的要求，请求不含 `stream`、`speed` 和 `fallbacks`，且 `max_tokens` 至少为 1。与实时请求一样，`thread` 会被拒绝。
- 模型的解析方式与实时请求相同，可以是名称、`provider/model` 或 ID，且密钥必须有权使用它。别名会被拒绝：批处理只能指定一个模型。已停用的模型，或 Anthropic 不向项目密钥提供的模型，同样会被拒绝。
- 请求指定的其他模型（例如某个工具的模型）也必须是密钥有权使用的（[模型](../concepts/request-flow.md#模型)）。
- 模型支持每个请求要求的功能，例如工具或思考，且每个工具结果都跟在其工具调用之后。
- 项目的 Anthropic 密钥是 API 密钥。
- 项目未使用[防护规则](../console/guardrails.md)。防护规则在每个请求和回复经过时逐一检查，而批处理的请求和回复不会逐一经过。

任何一个请求违反规则，整个批处理都会被拒绝，并指出是哪个请求，例如 `requests.3.params.max_tokens`。Kaeso 会为 Anthropic 重新写出每个请求，并把模型改写为 Anthropic 使用的名称，因此**服务商模型 ID** 不同的模型会以该 ID 运行。与实时请求一样，响应的 `kaeso-left-out` 和 `kaeso-adapted` 头各列出一次 Kaeso 在任一请求中省略或调整的内容。

请求体大小必须在模型 API 的请求体上限之内（`body_limits.model_api`）。与发往模型 API 的任何请求一样，请求体可以用 `gzip` 或 `zstd` 压缩。

## 费用、限额和日志

- 创建批处理计为一次请求，计入密钥的速率。其中的请求不计入每分钟速率。创建批处理会按上限令牌数和半价费用检查并预占硬性令牌预算与支出预算，直至批处理结束，并拒绝支出预算无法计价的功能。
- 批处理结束时，Kaeso 把每个实际运行的请求记录为发给批处理模型的请求，按实时价格的一半计价。[请求日志](../console/request-logs.md)中每个请求各有一条记录，包含 Anthropic 报告的用量、费用、付费的服务商密钥，并以其 `custom_id` 作为服务商请求 ID。网页搜索按全价计费，与 Anthropic 的[计费方式](https://platform.claude.com/docs/en/agents-and-tools/tool-use/web-search-tool#batch-requests)一致。
- 每个请求只记录一次。如果某个网关在记录批处理时停止，下一个网关只记录剩余部分。
- Anthropic 处理失败的请求会以其状态记录，不含用量。被取消或已过期的请求从未运行，不会被记录。
- Kaeso 每五分钟向 Anthropic 查询一次未结束的批处理，应用查询某个批处理或其结果时也会查询。Kaeso 记录结果时，应用无需等待。
