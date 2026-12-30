---
title: Kaeso 是什么
description: Kaeso 是一个部署在您自己服务器上的开源 AI 网关，位于您的应用与各家模型服务商之间。
---

Kaeso 是一个网关，位于您的应用与 OpenAI、Anthropic、Groq 等模型服务商之间，部署在您自己的服务器上。应用和编程工具继续使用已有的 SDK，只需改两项设置：基础 URL 和密钥。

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

## 从这里开始

- [快速开始](get-started/quick-start.md)：在服务器上安装 Kaeso，并通过它发送第一个请求。
- [编程智能体](coding-agents/index.md)：让 Claude Code、Codex、Grok Build（原 Cursor）或 OpenCode 使用 Kaeso。
- [调用模型](get-started/calling-models.md)：在代码中用 OpenAI、Anthropic 或 Google Gen AI 的 SDK 调用任意模型。
- [运维](self-hosting/index.md)：在生产环境中运行 Kaeso，包括登录、备份、升级和监控。

是否已有 Kaeso 在为您运行，例如在团队的服务器上？那么您的电脑上只需要 [`kaeso` 命令](cli/install.md)。它用一行命令即可安装，无需服务器和 Docker。

## Kaeso 为您做什么

- **一个 API 对接所有服务商。** 每个对话模型都能以 OpenAI、Anthropic 和 Gemini 的格式应答，因此 OpenAI SDK 也能调用 Claude（[格式转换](concepts/format-translation.md)）。
- **服务商密钥留在您的服务器上。** 应用拿到的是 Kaeso 密钥（`sk-kso-…`），您可以限制、设置过期或停用它们（[API 密钥](console/api-keys.md)）。
- **支出可控。** 可以为组织、项目、成员或单个密钥设置速率和预算（[限额和预算](console/limits-and-budgets.md)）。
- **每个请求都有记录。** 记录每个请求的状态、Token、费用和耗时，在您选择保留时还包括内容（[请求日志](console/request-logs.md)）。
- **名称比模型更长久。** 像 `fast` 这样的别名指向背后的模型，并支持回退和分流（[别名路由](concepts/alias-routes.md)）。
- **安全检查。** 防护规则在模型收到请求之前检查请求，在应用收到回复之前检查回复（[防护规则](console/guardrails.md)）。

Kaeso 还提供图像、视频、语音和转写，管理带版本的提示词和评测，并把您的 MCP 服务器的工具提供给 AI 客户端。侧边栏列出了所有指南。

## 各部分如何配合

```mermaid
flowchart TD
  accTitle: 各部分如何配合
  accDescr: 您的应用通过 /v1 调用网关的模型 API；用户使用控制台，控制台通过 /platform/v1 调用网关的 Platform API。网关把数据保存在您实例中的 PostgreSQL、ClickHouse 和 Valkey 里，并用您的服务商密钥调用模型服务商。
  people([浏览器中的用户]):::outside
  apps([您的应用]):::outside
  subgraph install [您的 Kaeso 实例]
    console[控制台]
    stores[(数据库)]
    gateway[网关]:::accent
  end
  providers([模型服务商]):::outside
  people --> console
  apps -- 模型 API，/v1 --> gateway
  console --> gateway
  stores <--> gateway
  gateway --> providers
```

- **网关** 是应用调用的服务器。它在 `/v1`、`/v1beta` 和 `/v2` 下提供模型 API，在 `/platform/v1` 下提供 Platform API。
- **控制台** 是网页界面，与网关使用同一个域名。它只使用 Platform API，因此脚本能做控制台能做的一切。
- **数据库** 都在您的实例上：PostgreSQL 保存 Kaeso 的数据和用量，ClickHouse 保存请求日志，Valkey 保存计数器。

[请求流程](concepts/request-flow.md)跟踪一个请求穿过网关的全过程。Kaeso 采用 MIT 许可证，全部代码都在一个仓库中：[logicplanes/kaeso](https://github.com/logicplanes/kaeso)。

## 下一步

- [入门](get-started/index.md)：安装 Kaeso，或连接到团队已在运行的 Kaeso。
- [指南](console/index.md)：连接服务商、添加模型、分发密钥并设置限额。
- [集成](integrations/index.md)：把聊天应用、智能体框架和评估工具连接到您的实例。
- [Kaeso CLI](cli/index.md)：用一个命令管理您使用的所有实例，无论是人还是智能体。
- [连接来源](sources/index.md)：记录编程工具绕过 Kaeso 直接发给服务商的请求。
- [概念](concepts/index.md)：了解 Kaeso 如何处理服务商、请求、格式和权限。
- [API](api/index.md)：查阅模型 API、Platform API 和 MCP 服务器。
- [运维](self-hosting/index.md)：规划、配置、升级、备份和监控一个实例。
- [KPMR](kpmr/index.md)：了解模型的价格、限制和能力从何而来。
- [开发](development/index.md)：构建、测试和修改 Kaeso 本身。
