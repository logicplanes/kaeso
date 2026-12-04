---
title: 简介
description: Kaeso 是一个部署在您自己服务器上的开源 AI 网关。
---

Kaeso 是一个网关，部署在您的应用与 OpenAI、Anthropic、Groq 等模型服务商之间。应用继续使用已有的官方 SDK，只需改两项设置：基础 URL 和密钥。Kaeso 按您的密钥、模型和限额检查每个请求，用您的服务商密钥调用服务商，并记录每个请求的费用。

下面是一个用 OpenAI SDK 通过 Kaeso 调用 Claude 的应用：

```bash tab="curl"
curl https://kaeso.example.com/v1/responses \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{"model": "claude-haiku-4-5", "input": "Write a haiku about gateways."}'
```

```python tab="Python"
import os
from openai import OpenAI

client = OpenAI(
    base_url="https://kaeso.example.com/v1",
    api_key=os.environ["KAESO_API_KEY"],
)

response = client.responses.create(
    model="claude-haiku-4-5",
    input="Write a haiku about gateways.",
)
print(response.output_text)
```

```ts tab="TypeScript"
import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "https://kaeso.example.com/v1",
  apiKey: process.env.KAESO_API_KEY,
});

const response = await client.responses.create({
  model: "claude-haiku-4-5",
  input: "Write a haiku about gateways.",
});
console.log(response.output_text);
```

本文档描述的是 Kaeso {{version}}。

## Kaeso 提供什么

- **一个 API 对接所有服务商。** Kaeso 提供 OpenAI 的 Chat Completions、Responses 和 Embeddings，Anthropic 的 Messages、Gemini API 以及 ElevenLabs API，还有用于[重排序](api/rerank.md)的 Cohere 格式和用于[决策](api/decisions.md)的三种格式。每种聊天格式都能调用目录中的任意聊天模型，无论由哪个[服务商](concepts/providers.md)提供，因此 OpenAI SDK 也能调用 Claude。
- **媒体。** 通过 OpenAI 的 [Images](api/images.md)、[Audio](api/audio.md) 和 [Videos](api/videos.md) API 以及 [ElevenLabs API](api/elevenlabs.md) 生成图片、视频、语音、音效和音乐，以及转写音频，覆盖所有提供这些功能的服务商。
- **服务商密钥留在您手中。** 应用拿到的是 Kaeso API 密钥（`sk-kso-…`），您可以为它设置限额和到期时间，也可以停用它。您的服务商密钥用只有本实例持有的主密钥加密。
- **组织和项目。** 成员、角色、权限和服务账号，以及每个项目各自的模型目录，价格和能力来自 [KPMR](kpmr/index.md)。
- **别名和路由。** 别名指定其背后的模型，支持回退、条件和按权重分流（[别名路由](concepts/alias-routes.md)）。
- **限额和预算。** 请求速率和 Token 速率，以及按小时、天、周、月或滚动窗口计算的 Token 预算、支出预算和请求预算，可针对组织、项目、成员或单个密钥设置（[限额和预算](console/limits-and-budgets.md)）。
- **防护规则。** 内置规则和您自己的服务会在模型收到之前检查每个带文本的请求，并在应用收到之前检查回复（[防护规则](console/guardrails.md)）。
- **请求日志。** 每个请求的状态、Token、费用和耗时，正在运行的请求，应用和成员给出的反馈评分；您选择保留时，还包括请求内容（[请求日志](console/request-logs.md)）。
- **提示词、数据集和评估。** 请求按名称填入的版本化提示词、由测试请求组成的数据集，以及用这些数据集为模型和提示词版本打分的评估（[提示词](console/prompts.md)、[评估](console/evals.md)）。
- **MCP 门户。** 每个项目通过一次登录，把您的 MCP 服务器的工具提供给 claude.ai、ChatGPT、Grok Build（原 Cursor）和任何 MCP 客户端（[MCP 门户](concepts/mcp-portal.md)）。
- **控制台。** 管理以上一切的 Web 界面，带有可并排比较最多四个模型的[试验场](console/playground.md)，提供英语、德语和简体中文。

## 各部分如何配合

```mermaid
flowchart TD
  accTitle: 各部分如何配合
  accDescr: 您的应用通过 /v1 调用网关的模型 API；用户使用控制台，控制台通过 /platform/v1 调用网关的 Platform API。网关把数据保存在您实例中的 PostgreSQL、ClickHouse 和 Valkey 里，并用您的服务商密钥调用模型服务商。
  apps[您的应用]:::outside
  people[浏览器中的用户]:::outside
  subgraph install [您的 Kaeso 实例]
    console[控制台]
    gateway[网关]:::accent
    stores[(PostgreSQL、ClickHouse<br>和 Valkey)]
  end
  providers[模型服务商]:::outside
  people --> console
  apps -- 模型 API，/v1 --> gateway
  console -- Platform API，/platform/v1 --> gateway
  gateway --> stores
  gateway -- 您的服务商密钥 --> providers
```

| 部分 | 说明 |
| --- | --- |
| 网关 | 您的应用调用的服务器。它在 `/v1`、`/v1beta` 和 `/v2` 下提供模型 API，在 `/platform/v1` 下提供 Platform API。数据和用量保存在 PostgreSQL，请求日志保存在 ClickHouse（实例可以将其关闭），计数器保存在 Valkey。 |
| 控制台 | Web 界面，与网关使用同一域名。它只使用 Platform API，因此控制台能做的，脚本都能做。 |
| KPP | Kaeso Provider Protocol：一种模型请求的规范格式，每种 API 格式都有一个与它双向转换的编解码器。 |

[请求流程](concepts/request-flow.md)跟随一个请求走完网关。[格式转换](concepts/format-translation.md)说明 KPP 在格式之间能传递什么、会拒绝什么。

Kaeso 采用 MIT 许可证。网关、KPP、控制台、UI 组件库和本文档都在同一个仓库中：[logicplanes/kaeso](https://github.com/logicplanes/kaeso)。

## 下一步

- [快速开始](get-started/quick-start.md)：在服务器上安装 Kaeso，并发送第一个请求。
- [调用模型](get-started/calling-models.md)：用 OpenAI、Anthropic 和 Google Gen AI 的 SDK 在代码中调用模型。
- [编程工具](get-started/coding-tools.md)：将 Claude Code 或 Codex 指向您的实例。
- [概念](concepts/index.md)：了解 Kaeso 如何处理服务商、请求、格式和权限。
- [使用控制台](console/index.md)：熟悉控制台。
- [API](api/index.md)：查阅模型 API 和 Platform API。
- [自托管](self-hosting/index.md)：规划、运行和升级一个实例。
- [KPMR](kpmr/index.md)：了解模型数据从何而来、实例如何保持其最新，以及如何自己使用注册表。
- [开发](development/index.md)：构建、测试和修改 Kaeso 本身。
