---
title: 从 LiteLLM 迁移
description: 把 LiteLLM 代理的模型、密钥、预算和路由对应到 Kaeso，并迁移您的应用。
order: 4
---

调用 LiteLLM 代理的应用迁移到 Kaeso 只需三处改动：基础 URL、密钥，以及名称不同时的模型名称。Kaeso 没有 `config.yaml`；模型、密钥和路由在控制台或通过 [Platform API](../api/platform-api.md) 设置。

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

调用 LiteLLM `/anthropic` 或 `/gemini` 路由的应用，改用同一地址下 Kaeso 自己的 [Anthropic 和 Gemini 端点](calling-models.md)。

## 对应 LiteLLM 的设置

### 模型和路由

| LiteLLM | Kaeso |
| --- | --- |
| `model_list` 中的一项 | 项目[目录](../console/models-and-aliases.md)中的一个模型 |
| `litellm_params.api_key` | 一个[服务商密钥](../console/provider-keys.md) |
| `model_name` | 一个[别名](../console/models-and-aliases.md#创建别名)，或模型本身的名称 |
| 同一 `model_name` 下的多个部署 | 带分流或最优步骤的别名 |
| `routing_strategy` | 按权重分流，或按 `cost`、`latency`、`throughput` 或 `least_busy` 的最优步骤 |
| `fallbacks`、`context_window_fallbacks` | 步骤的回退（[别名路由](../concepts/alias-routes.md#回退)） |
| `num_retries` | 项目的**重试**，或步骤的 `retries` |
| `timeout`、`request_timeout` | 步骤的超时，或 `kaeso-timeout` 请求头 |

### 密钥和限额

| LiteLLM | Kaeso |
| --- | --- |
| 虚拟密钥 | 一个 [API 密钥](../console/api-keys.md)，`sk-kso-…` |
| 主密钥和 `/key/generate` | 带**平台**访问权限的密钥和 Platform API |
| 密钥上的 `models` | 该密钥可调用的模型 |
| `max_budget`、`budget_duration` | 花费预算（[限额和预算](../console/limits-and-budgets.md)） |
| `rpm_limit`、`tpm_limit` | 请求速率、Token 速率 |
| `duration` | 密钥的过期时间 |
| 团队 | 一个[项目](../console/organizations-and-projects.md) |
| 内部用户 | 带角色的[成员](../console/members-and-roles.md) |

### 日志和功能

| LiteLLM | Kaeso |
| --- | --- |
| 花费日志 | [请求日志](../console/request-logs.md)和用量 |
| Langfuse、OpenTelemetry 等回调 | [OpenTelemetry 追踪](../self-hosting/monitoring.md#追踪) |
| 缓存 | [响应缓存](../console/response-cache.md) |
| 防护规则 | [防护规则](../console/guardrails.md) |
| 提示词管理 | [提示词](../console/prompts.md) |
| MCP 网关 | [MCP 门户](../concepts/mcp-portal.md) |
| `drop_params` | 无对应项：Kaeso 拒绝无法传递的字段，并在错误中指出该字段（[格式转换](../concepts/format-translation.md)） |

## 保留模型名称

为应用发送的每个 `model_name` 创建一个别名，应用就能继续发送原来的名称。别名不能包含空格或 `/`，因此 `openai/gpt-5-mini` 这样的 `model_name` 改用模型名称：对目录中的任意模型，Kaeso 都接受 `provider/model`（[模型名称](../api/model-api.md#模型名称)）。

## 逐个迁移应用

在应用仍调用 LiteLLM 期间，可以让它的通用 API 日志器把每个请求报告给 Kaeso 的 [LiteLLM 来源](../sources/litellm.md)。代理的流量随后会和已迁移的应用一起，出现在 Kaeso 的请求日志、用量和费用中。准备好后把各个应用指向 Kaeso，最后移除代理。

## 下一步

- [快速开始](quick-start.md)：安装 Kaeso 并连接第一个服务商。
- [别名路由](../concepts/alias-routes.md)：用路由重建回退和负载均衡。
- [限额和预算](../console/limits-and-budgets.md)：为密钥、成员和项目设置预算和速率。
- [LiteLLM](../sources/litellm.md)：迁移期间在 Kaeso 中统计代理的请求。
