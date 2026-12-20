---
title: 连接 Grok Build（原 Cursor）
nav: Grok Build
description: 将 Grok Build（原 Cursor）桌面应用和 Grok Build TUI 连接到您的实例。
order: 3
---

Grok Build（原 Cursor）的桌面应用把 Kaeso 当作 OpenAI 端点访问，它的终端应用 Grok Build TUI 则使用您选择的格式。`kaeso setup` 不会设置这两者；两者都在各自的设置中填写基础 URL 和 Kaeso API 密钥。

## 设置桌面应用

在允许使用自有 API 密钥的 Grok Build 套餐中，Grok Build 桌面应用（原 Cursor）可以把 Kaeso 作为 OpenAI 端点调用（见 [Bring your own API key](https://grok.com/help/models-and-usage/api-keys)）。Grok Build 从它自己的服务器发送每个请求，因此您的实例必须能在您填写的地址上从互联网访问。

1. 打开 **Grok Build Settings** › **Models**。Agents Window 有自己的设置：点击其左下角的齿轮打开，然后进入 **Models** › **API Keys**。
2. 将 Kaeso API 密钥填为 OpenAI API 密钥，并在 **Override OpenAI Base URL** 中填写 `https://kaeso.example.com/v1`。
3. 在 **Add or search model** 中选择 **Add Custom Model**，按模型在项目中的名称逐个添加。

Grok Build 把每个请求都作为 Chat Completions 发送，Kaeso 会为模型的服务商转换它。

Claude 和 Gemini 模型的名称（例如 `claude-opus-5-5`）会被 Grok Build 发给它自己的 Anthropic 和 Google 密钥，而不是您的基础 URL。请为这类模型创建[别名](../console/aliases.md#创建别名)，例如 `opus-5.5`，并添加该别名。Grok Build 以显示名称 `Opus 5.5` 发送该别名时，Kaeso 同样能找到它（见[应用显示的名称](../console/aliases.md#应用显示的名称)）。

## 设置 TUI

Grok Build TUI（`grok`）支持 Anthropic Messages、OpenAI Responses 和 Chat Completions，每个服务商使用其中一种（参见 [Grok Build 设置](https://docs.grok.com/build/settings)）。在 `~/.grok/config.toml` 中把 Kaeso 添加为服务商，并为您要使用的每个项目模型添加一个模型：

```toml
[model_providers.kaeso]
base_url = "https://kaeso.example.com/v1"
api_backend = "messages"
env_key = "KAESO_API_KEY"

[model.claude-sonnet]
model = "claude-sonnet-5-5"
model_provider = "kaeso"

[models]
default = "claude-sonnet"
session_summary = "claude-sonnet"
```

- **所有格式使用同一个基础 URL。** Kaeso 会在它们之间转换，所以 `messages` 适用于所有模型。如果您希望 GPT 和 Grok 模型使用它们自己的格式，再添加一个使用 `responses` 的服务商。
- **会话标题。** 也请设置 `session_summary`。否则 TUI 会用它自己的 Grok 模型生成会话标题，而您的项目中可能没有该模型。
- **推理强度。** 要发送推理强度（例如使用 `--reasoning-effort`），请用 `reasoning_efforts = ["low", "medium", "high"]` 为模型列出它的级别。没有这项时，TUI 不发送推理强度。

## Kaeso 记录的内容

每个请求都会根据其 User-Agent 注明 Grok Build。[来源](../sources/grok.md)还可以统计 Grok Build TUI 的请求、费用及其 MCP 工具调用。

当限额拒绝请求时，错误会注明限额及其重置时间。

## 下一步

- [连接编程工具](../cli/setup.md)：查看 `kaeso setup` 写入的每个文件，并撤销这些更改。
- [限额和预算](../console/limits-and-budgets.md)：限制工具可以消耗的 Token 数量或金额。
- [别名和模型名称](../console/aliases.md)：为 Claude 或 Gemini 模型取一个桌面应用会发送到您实例的名称。
