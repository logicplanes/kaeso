---
title: 连接 Gemini CLI
nav: Gemini CLI
description: 用密钥而非 Google 账号将 Gemini CLI 连接到您的实例。
order: 5
---

Gemini CLI 使用 Gemini API，Kaeso 可以用项目中的任意模型应答它。一条命令即可连接：

```bash
kaeso setup gemini-cli --instance kaeso.example.com
```

## 用一条命令设置

`kaeso setup gemini-cli` 会为 Gemini CLI 创建密钥，把 `GOOGLE_GEMINI_BASE_URL` 和 `GEMINI_API_KEY` 写入仅您可读的 `~/.gemini/.env`，并把 API 密钥登录方式写入 `~/.gemini/settings.json`（[连接编程工具](../cli/setup.md)）。Gemini CLI 没有仓库设置。`kaeso setup --undo` 会将这些文件恢复原样。

## 手动设置

Gemini CLI 使用 Gemini API。先在 `~/.gemini/settings.json` 中让它用密钥登录，而不是用 Google 账号（[身份验证](https://geminicli.com/docs/get-started/authentication)）；否则已保存的 Google 登录会优先：

```json
{ "security": { "auth": { "selectedType": "gemini-api-key" } } }
```

然后设置不带版本的基础 URL（Gemini CLI 会自己加上 `/v1beta`），并用 `-m` 选择模型：

```bash
export GOOGLE_GEMINI_BASE_URL=https://kaeso.example.com
export GEMINI_API_KEY=sk-kso-…
gemini -m claude-sonnet-5-5
```

Gemini CLI 在每个请求中都发送 `topK`。没有 top-k 采样的模型（例如 GPT 和 DeepSeek）收到的请求不含它，回复的 `kaeso-left-out` 响应头会注明。

## Kaeso 记录的内容

每个请求都会根据其 User-Agent 注明 Gemini CLI 及其版本。Gemini CLI 不发送会话、仓库或分支。[来源](../sources/gemini-cli.md)还可以统计它的请求和 MCP 工具调用。

当限额拒绝请求时，错误会注明限额及其重置时间。

## 下一步

- [连接编程工具](../cli/setup.md)：查看 `kaeso setup` 写入的每个文件，并撤销这些更改。
- [限额和预算](../console/limits-and-budgets.md)：限制工具可以消耗的 Token 数量或金额。
- [格式转换](../concepts/format-translation.md)：了解 Gemini CLI 调用其他服务商的模型时哪些内容会保留。
