---
title: 连接 Claude Code
nav: Claude Code
description: 将 Claude Code 连接到您的实例，并在其背后使用项目中的任意模型。
order: 1
---

Claude Code 使用 Anthropic Messages 格式，Kaeso 可以用项目中的任意模型应答它。一条命令即可连接：

```bash
kaeso setup claude-code --instance kaeso.example.com
```

## 用一条命令设置

`kaeso setup claude-code` 会为 Claude Code 创建密钥并写入 `~/.claude/settings.json`：基础 URL、模型发现、密钥命令、仓库 helper，以及显示 Kaeso 预算的状态栏（[连接编程工具](../cli/setup.md)）。Claude Code 会通过 `kaeso setup key claude-code` 获取密钥，因此密钥保存在系统的凭据存储中。`kaeso setup --undo` 会将该文件恢复原样。

## 手动设置

在 `~/.claude/settings.json` 中把 Claude Code 指向您的实例：

```json
{
  "env": {
    "ANTHROPIC_BASE_URL": "https://kaeso.example.com",
    "ANTHROPIC_AUTH_TOKEN": "sk-kso-…",
    "ANTHROPIC_DEFAULT_OPUS_MODEL": "claude-opus-5-5",
    "ANTHROPIC_DEFAULT_SONNET_MODEL": "claude-sonnet-5-5",
    "ANTHROPIC_DEFAULT_HAIKU_MODEL": "claude-haiku-4-5",
    "CLAUDE_CODE_GATEWAY_HINT_HEADERS": "1"
  }
}
```

- `ANTHROPIC_AUTH_TOKEN` 以 Bearer 令牌发送密钥，Kaeso 接受这种方式。Claude Code 随后会跳过自己的登录。
- 三个模型变量决定 `opus`、`sonnet` 和 `haiku` 选项调用哪个模型。Claude Code 还会用 Haiku 模型执行后台任务，因此这三个模型都必须在项目目录中。
- 模型变量也可以填写项目的别名或 OpenAI 模型，Kaeso 会转换请求。
- `CLAUDE_CODE_GATEWAY_HINT_HEADERS` 还会发送每个请求的用户提示词和类型，让请求日志能按提示词拆分会话（见[跟踪会话](../console/request-logs.md#跟踪会话)）。Claude Code 2.1.283 及更高版本会同时发送这两项。

> [!WARNING]
> 请把密钥放在用户设置或 shell 配置文件中。项目的设置文件会被提交，能读取该仓库的任何人都可能使用这个密钥。

## Claude Code 背后的其他模型

- **预发布字段。** 背后是 OpenAI 模型时，Claude Code 可能会发送 Kaeso 无法转换的 Anthropic 预发布字段，Kaeso 会返回一个指出这些字段的错误。对于上下文编辑和任务预算，错误还会写出对应的 beta 值，Claude Code 随后会不带它重新发送请求。对于其他字段，在 `env` 中加入 `"CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS": "1"` 即可不发送它们。
- **网页搜索。** Claude Code 的 `WebSearch` 会使用 GPT 和 Grok 模型自带的网页搜索。通过 Chat Completions 提供的模型（例如 Mistral）没有网页搜索，因此它们会在不搜索的情况下回答。
- **费用。** Claude Code 用它自己的 Claude 价格表计算 token 费用，因此对其他模型而言，它的 `/cost` 和 `total_cost_usd` 并不准确。开启请求日志时，日志会显示 Kaeso 根据模型价格算出的费用（[请求日志](../console/request-logs.md)）。

## Kaeso 记录的内容

Claude Code 会在每个请求的 `x-claude-code-session-id` 和 `x-claude-code-agent-id` 请求头中指明会话和子智能体；把 `CLAUDE_CODE_GATEWAY_HINT_HEADERS` 设为 `1` 后，还会指明用户提示词和每个请求的类型。请求日志会在同一时间轴上显示会话的提示词和智能体（[跟踪会话](../console/request-logs.md#跟踪会话)）。

使用 `kaeso setup` 后，Claude Code 还会发送它所在的仓库和分支。它的 `customHeadersHelper` 设置每五分钟运行一次 `kaeso setup headers --parent`，因此分支会跟上 `git checkout`。Claude Code 只从您自己的设置和管理员设置中读取此项。

## 预算提醒

Claude Code 会原样显示 Kaeso 限额的拒绝信息，其中注明限额及其重置时间，并且不会重试：

```text
API Error: Request rejected (429) · Budget used up: this key's daily request budget of 20 requests; it resets at …
```

Claude Code 只在使用自己的订阅或网关登录时读取用量请求头，使用 API 密钥或 `apiKeyHelper` 时从不读取。Kaeso 预算改为显示在其状态栏中：`kaeso setup` 会添加一个状态栏，显示类似 `Kaeso · 今日 $50 已用 78% · 00:00 重置` 的内容，用量达到 75% 时变黄、达到 95% 时变红，并保留您已有的状态栏；当您在终端中同意或传入 `--chain-status-line` 时，Kaeso 预算会显示在其后（[Claude Code 状态栏中的预算](../cli/setup.md#claude-code-状态栏中的预算)）。

## 模型列表

把 `CLAUDE_CODE_ENABLE_GATEWAY_MODEL_DISCOVERY` 设为 `1`（`kaeso setup` 会设置）后，Claude Code 会根据实例的模型列表填充其 `/model` 选择器。其中列出项目中该密钥可调用的模型，不含已停用的模型（[模型列表](index.md#模型列表)）。

## 下一步

- [连接编程工具](../cli/setup.md)：查看 `kaeso setup` 写入的每个文件，并撤销这些更改。
- [限额和预算](../console/limits-and-budgets.md)：限制 Claude Code 可以消耗的 Token 数量或金额。
- [格式转换](../concepts/format-translation.md)：了解 Claude Code 调用其他服务商的模型时哪些内容会保留。
