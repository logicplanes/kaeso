---
title: 编程智能体
nav: 概览
description: 将 Claude Code、Codex、Grok Build（原 Cursor）、OpenCode、Gemini CLI 和其他编程智能体连接到您的实例。
order: 2
---

只需两项设置就能让编程智能体使用 Kaeso：基础 URL 和 Kaeso API 密钥。之后，它的请求会显示在请求日志中，并计入该密钥的限额和预算。

对于 Claude Code、Codex、OpenCode 和 Gemini CLI，一条命令即可完成。`kaeso setup` 为每个工具创建专属密钥并写入其设置，`kaeso setup --undo` 则会将设置恢复原样（[连接编程工具](../cli/setup.md)）：

```bash
kaeso setup --instance kaeso.example.com
```

`kaeso` 命令在您的电脑上运行，[用一行命令即可安装](../cli/install.md)，无需服务器和 Docker。

每个工具使用一种 API 格式，Kaeso 会针对您选择的模型进行转换：

| 工具 | 使用的格式 | 基础 URL |
| --- | --- | --- |
| [Claude Code](claude-code.md) | Anthropic Messages | `https://kaeso.example.com` |
| [Codex](codex.md) | OpenAI Responses | `https://kaeso.example.com/v1` |
| [Grok Build（原 Cursor）桌面应用](grok-build.md#设置桌面应用) | Chat Completions | `https://kaeso.example.com/v1` |
| [Grok Build TUI](grok-build.md#设置-tui) | Messages、Responses 或 Chat Completions | `https://kaeso.example.com/v1` |
| [OpenCode](opencode.md) | Chat Completions | `https://kaeso.example.com/v1` |
| [Gemini CLI](gemini-cli.md) | Gemini API | `https://kaeso.example.com` |
| [Qwen Code](other-tools.md#qwen-code) | Chat Completions | `https://kaeso.example.com/v1` |

## 为每个工具创建密钥

为每个人和每个工具分别创建 [API 密钥](../console/api-keys.md)，让各自的用量和限额互不影响。密钥所属项目的目录中，必须包含工具会请求的每个模型。`kaeso setup` 会为您创建这些密钥，并以工具和机器命名。

## Kaeso 记录的内容

每个请求都会根据其 User-Agent 注明所用工具及其版本。请求日志还会保存工具关于其工作的说明，并把它们放在一起显示（[跟踪会话](../console/request-logs.md#跟踪会话)）：

- **会话、提示词和智能体。** Claude Code、Codex 和 OpenCode 会指明会话，Claude Code 和 Codex 还会指明用户提示词以及发送每个请求的智能体。
- **仓库和分支。** 经 `kaeso setup` 设置后，Claude Code 和 OpenCode 会发送这两项，Codex 会指明其仓库。Kaeso 把仓库保存为不含凭据的主机和路径；对于本地路径，只保留最后一个文件夹的名称。
- **任何其他工具**都可以发送 `kaeso-session-id`、`kaeso-prompt-id`、`kaeso-agent-id`、`kaeso-parent-agent-id`、`kaeso-agent-type`、`kaeso-request-class`、`kaeso-repository` 和 `kaeso-branch` 请求头。Kaeso 从不把它们转发给服务商。

[来源](../sources/index.md)还会报告 Claude Code、Codex、Gemini CLI 和 Grok Build 的会话。

## 预算提醒

当[限额或预算](../console/limits-and-budgets.md)拒绝请求时，错误会以工具使用的格式注明是哪项限额以及何时重置。在此之前，响应会带上各格式用于速率限制的请求头，数值取自剩余最少的那项限额：Anthropic Messages 为 `anthropic-ratelimit-*`，OpenAI 为 `x-ratelimit-*`。只有有权查看限额的密钥才会收到这些请求头，支出部分还需要有权查看费用。

各工具对它们的处理不同：Codex 会在预算快用完时提醒，Claude Code 会在 `kaeso setup` 为其设置的状态栏中显示 Kaeso 预算，OpenCode 只显示拒绝信息。每个工具的页面都说明了它显示的内容。

## 模型列表

模型列表（`GET /v1/models` 以及 Anthropic 和 Gemini 格式的列表）包含该密钥可调用的模型。已停用的模型不会列出，除非项目用替代模型应答其请求（[列出模型](../api/model-api.md#列出模型)）。根据该列表填充模型选择器的工具，只会提供能应答的模型。

## 下一步

- [Claude Code](claude-code.md)：连接 Claude Code，并了解预算用完时它显示的内容。
- [Codex](codex.md)：连接 Codex，让其他模型使用它的编辑工具，并了解它的预算提醒。
- [Grok Build](grok-build.md)：连接 Grok Build（原 Cursor）桌面应用及其 TUI。
- [OpenCode](opencode.md)：用项目中的模型连接 OpenCode。
- [Gemini CLI](gemini-cli.md)：用密钥而非 Google 账号连接 Gemini CLI。
- [其他工具](other-tools.md)：连接 Qwen Code、Aider、Cline 以及任何可设置 OpenAI 或 Anthropic 基础 URL 的工具。
- [Open WebUI](open-webui.md)：连接 Open WebUI，并把每个人的聊天归属到其本人。
- [MCP 服务器](../api/mcp.md)：让编程工具按您选择的权限管理实例。
