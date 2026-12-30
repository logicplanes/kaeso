---
title: 快速开始
description: 安装 Kaeso，连接服务商，并从代码或编程工具发送第一个请求。
order: 1
steps: true
---

在服务器上安装 Kaeso，连接 OpenAI、Anthropic 等模型服务商，并用 curl、SDK 或编程工具通过它发送第一个请求。

要使用已在运行的 Kaeso，只需在您的电脑上安装 [`kaeso` 命令](../cli/install.md)。

## 准备工作

- 一台服务器，2 个 vCPU、4 GB 内存和 20 GB 磁盘，并装有 Docker Engine 和 Docker Compose 2.24 或更高版本（[系统要求](../self-hosting/requirements.md)）。在 Linux 上，如果缺少 Docker，安装脚本会提议为您安装。
- 一个域名，例如 `kaeso.example.com`，其 DNS 记录指向该服务器，并且 80 和 443 端口向互联网开放。
- 一个 [Kaeso 所调用的模型服务商](../concepts/supported-providers.md)（如 OpenAI 或 Anthropic）的 API 密钥。

> [!TIP]
> 想在自己的电脑上试用，可以用 `--domain localhost` 安装，然后打开 `https://localhost`。[在自己的电脑上试用](../self-hosting/installation.md#在自己的电脑上试用)介绍如何让 curl 和 SDK 信任它的证书。

## 安装 Kaeso

在服务器上运行安装脚本：

```bash
curl -fsSL https://kaeso.app/install.sh | sh -s -- --domain kaeso.example.com
```

安装脚本会创建 `kaeso` 文件夹，把您的设置和主密钥写入其中，并启动所有服务。首次启动需要一两分钟，期间会下载镜像。最后它会输出一个设置链接。[安装脚本](../self-hosting/installation.md#安装脚本)介绍了每个步骤及其选项。

> [!IMPORTANT]
> 将 `kaeso/master-keys` 的副本保存在安全的地方，并与数据库备份分开存放。没有它，Kaeso 无法解密已保存的服务商密钥，您只能重新输入。

## 创建您的账户

打开设置链接。输入您的姓名、电子邮件、一个 12 到 128 个字符的密码和组织名称，然后选择 **设置 Kaeso**。

Kaeso 会打开您组织的 **概览**。您是该组织的所有者，也是这个实例的实例管理员。

链接只能使用一次，须在 24 小时内使用。要输出新链接，请在 `kaeso` 文件夹中运行：

```bash
docker compose exec gateway kaeso-instance setup-link
```

## 连接服务商

Kaeso 使用组织的服务商密钥调用服务商：

1. 在侧边栏或手机的菜单中打开 **服务商**，选择 **添加服务商密钥**。
2. 选择服务商，粘贴它提供的密钥。
3. 为它命名，例如 `Production`，然后选择 **添加密钥**。

某个服务商的第一个密钥会成为其默认密钥，每个项目都使用它。Kaeso 不会再次显示该密钥（[服务商密钥](../console/provider-keys.md)）。

## 创建项目

模型、API 密钥和请求日志都属于某个项目：

1. 在组织的 **概览** 中，选择 **创建项目**。
2. 按用途为它命名，例如 `Support bot`，然后选择 **创建项目**。

Kaeso 会打开新项目，您是它的管理员。

## 添加模型

请求只能使用项目目录中的模型：

1. 在项目中，选择 **模型**，然后选择 **添加模型**。
2. 选择服务商，搜索一个模型，例如 Anthropic 的 `claude-haiku-4-5` 或 OpenAI 的 `gpt-5-mini`。
3. 添加它。

模型会带上来自 [KPMR](../kpmr/index.md) 的价格、限制和能力（[模型和别名](../console/models-and-aliases.md)）。

## 创建 API 密钥

应用和工具在每个请求中都会发送一个 Kaeso API 密钥：

1. 在项目中选择 **API 密钥**，然后选择 **创建密钥**。
2. 以将要使用它的应用命名，例如 `support-bot`。
3. 保留 90 天的有效期和访问权限 **模型**，然后创建密钥。

请立即复制密钥：Kaeso 只显示它一次，并且只保存它的哈希值。把它放入 shell：

```bash
export KAESO_API_KEY=sk-kso-…
```

## 发送第一个请求

用 curl 调用模型，或使用 Python 版（`pip install openai`）或 TypeScript 版（`npm install openai`）OpenAI SDK。OpenAI SDK 调用的是您添加的 Claude 模型，Kaeso 会转换请求和回复：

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

SDK 会输出模型写的俳句，curl 则以 JSON 输出完整回复，俳句在 `output` 中。如果您添加的是其他模型，请改用它的 ID。在项目中打开 **请求日志**，可以看到这个请求及其状态、Token、费用和耗时。

## 连接编程工具

编程工具像普通应用一样调用 Kaeso。Claude Code 从环境变量读取设置；Codex 读取 `~/.codex/config.toml`，Grok Build TUI 读取 `~/.grok/config.toml`，OpenCode 读取 `~/.config/opencode/opencode.json`。它们都从 `KAESO_API_KEY` 读取密钥：

```bash tab="Claude Code"
export ANTHROPIC_BASE_URL=https://kaeso.example.com
export ANTHROPIC_AUTH_TOKEN=$KAESO_API_KEY
export ANTHROPIC_MODEL=claude-haiku-4-5
export ANTHROPIC_DEFAULT_HAIKU_MODEL=claude-haiku-4-5
```

```toml tab="Codex"
model = "claude-haiku-4-5"
model_provider = "kaeso"

[model_providers.kaeso]
name = "Kaeso"
base_url = "https://kaeso.example.com/v1"
env_key = "KAESO_API_KEY"
wire_api = "responses"
```

```toml tab="Grok Build"
[model_providers.kaeso]
base_url = "https://kaeso.example.com/v1"
api_backend = "messages"
env_key = "KAESO_API_KEY"

[model.haiku]
model = "claude-haiku-4-5"
model_provider = "kaeso"

[models]
default = "haiku"
session_summary = "haiku"
```

```json tab="OpenCode"
{
  "$schema": "https://opencode.ai/config.json",
  "model": "kaeso/claude-haiku-4-5",
  "providers": {
    "kaeso": {
      "name": "Kaeso",
      "env": ["KAESO_API_KEY"],
      "package": "@opencode/ai/providers/openai-compatible",
      "settings": { "baseURL": "https://kaeso.example.com/v1" },
      "models": { "claude-haiku-4-5": {} }
    }
  }
}
```

用 `claude`、`codex`、`grok` 或 `opencode` 启动工具，问它一个问题。它的请求会像其他请求一样出现在 **请求日志** 中。对于自身目录之外的模型，Codex 会提示缺少元数据，但仍能正常工作（[Codex](../coding-agents/codex.md)）。Grok Build 桌面应用则在其设置中填写密钥和基础 URL（[Grok Build 桌面应用](../coding-agents/grok-build.md#设置桌面应用)）。

## 下一步

- [编程智能体](../coding-agents/index.md)：为每个工具选择模型，并设置 Gemini CLI、Grok Build 桌面应用等工具。
- [调用模型](calling-models.md)：使用 Anthropic 或 Google Gen AI SDK，流式接收回复，并在日志中找到请求。
- [限额和预算](../console/limits-and-budgets.md)：限制一个密钥或项目可以花费多少。
- [运维](../self-hosting/index.md)：规划登录、备份、升级和监控。
