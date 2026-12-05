---
title: 从 Helicone 迁移
description: 把应用从 Helicone 的网关迁移到 Kaeso，并找到每个 Helicone 请求头的对应项。
order: 5
---

调用 Helicone AI Gateway 或其代理的应用，换上新的基础 URL 和 Kaeso API 密钥即可迁移到 Kaeso。Helicone 的请求头对应 Kaeso 自己的请求头和项目设置。自 2026 年 3 月 Mintlify 收购 Helicone 以来，Helicone 的服务处于维护模式（[Helicone 的公告](https://web.archive.org/web/20260304080716/https://www.helicone.ai/blog/joining-mintlify)）。

```bash tab="curl"
curl https://kaeso.example.com/v1/chat/completions \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{
    "model": "claude-haiku-4-5",
    "messages": [{"role": "user", "content": "Write a haiku about gateways."}]
  }'
```

```python tab="Python"
import os
from openai import OpenAI

client = OpenAI(
    base_url="https://kaeso.example.com/v1",
    api_key=os.environ["KAESO_API_KEY"],
)

completion = client.chat.completions.create(
    model="claude-haiku-4-5",
    messages=[{"role": "user", "content": "Write a haiku about gateways."}],
)
print(completion.choices[0].message.content)
```

```ts tab="TypeScript"
import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "https://kaeso.example.com/v1",
  apiKey: process.env.KAESO_API_KEY,
});

const completion = await client.chat.completions.create({
  model: "claude-haiku-4-5",
  messages: [{ role: "user", content: "Write a haiku about gateways." }],
});
console.log(completion.choices[0].message.content);
```

从客户端中删除 `Helicone-Auth` 和其他 `Helicone-` 请求头。Kaeso 密钥放在原来服务商密钥或 Helicone 密钥的位置。

## 对应 Helicone 的请求头

### 请求

| Helicone | Kaeso |
| --- | --- |
| Helicone API 密钥或 `Helicone-Auth` | 作为 Bearer 令牌的 Kaeso [API 密钥](../console/api-keys.md) |
| 存放在 Helicone 中的服务商密钥 | 组织的[服务商密钥](../console/provider-keys.md) |
| `gpt-5-mini/openai`，只用一个服务商 | `openai/gpt-5-mini`（[模型名称](../api/model-api.md#模型名称)） |
| 用逗号分隔的模型列表作为回退 | 带回退的别名（[别名路由](../concepts/alias-routes.md#回退)） |
| `Helicone-Retry-Enabled` | 项目的**重试**，或步骤的 `retries` |
| `Helicone-RateLimit-Policy` | 密钥、成员和项目上的速率和预算（[限额和预算](../console/limits-and-budgets.md)） |
| `Helicone-Cache-Enabled`、`Cache-Control` | [响应缓存](../console/response-cache.md)，每个请求可用 `Cache-Control` 控制 |
| `prompt_id` 和 `inputs` | `kaeso-prompt` 和 `kaeso-prompt-variables`（[请求中的提示词](../api/prompts.md)） |

### 日志

| Helicone | Kaeso |
| --- | --- |
| `Helicone-Property-<Name>` | `kaeso-tags` 请求头，最多 10 个标签，例如 `checkout` |
| `Helicone-Session-Id` | 一个标签，例如 `session:4f2a` |
| `Helicone-User-Id` | 每个成员或服务账号一个密钥 |
| `Helicone-Omit-Request`、`Helicone-Omit-Response` | `kaeso-log-content: off`，两者同时生效 |
| 回复中的 `Helicone-Id` | `kaeso-request-id` |
| 反馈和评分 | `POST /v1/feedback`（[反馈评分](../api/model-api.md#反馈评分)） |
| 导出到其他工具 | [OpenTelemetry 追踪](../self-hosting/monitoring.md#追踪) |

Kaeso 的标签是值，不是带值的名称。标签由 1 到 64 个小写字母、数字、`.`、`_`、`:` 和 `-` 组成，因此用 `team:checkout` 代替 `Helicone-Property-Team: checkout`。带其他标签的请求会被 Kaeso 以 400 拒绝。

## 迁移不经代理记录日志的应用

不经 Helicone 代理、以异步方式向 Helicone 发送日志的应用，可以改为向 Kaeso 的[来源](../sources/index.md)报告。OpenTelemetry 来源接收 GenAI span 和事件（[OpenTelemetry](../sources/opentelemetry.md)）。这些请求随后计入项目的日志、用量和费用，但 Kaeso 无法为它们路由或施加限额。

## 下一步

- [快速开始](quick-start.md)：安装 Kaeso 并连接第一个服务商。
- [别名路由](../concepts/alias-routes.md)：用路由重建 Helicone 的回退。
- [请求日志](../console/request-logs.md)：按密钥、模型、标签或状态查找请求。
- [模型 API](../api/model-api.md)：查阅 Kaeso 读取和发送的每个请求头。
