---
title: 入门
description: 安装 Kaeso 并发送第一个请求，或连接到团队已在运行的 Kaeso。
order: 1
---

Kaeso 运行在服务器上，应用和编程工具使用 Kaeso API 密钥调用它。从哪里开始，取决于您是否自己运行 Kaeso。

## 自己运行 Kaeso

按照[快速开始](quick-start.md)操作。它用一条命令在服务器上安装 Kaeso，连接第一个服务商，最后发送一个由 Kaeso 应答的请求。想先试用的话，也可以把 Kaeso 安装在自己的电脑上。

## 使用团队运行的 Kaeso

您需要以下三样东西，可以向运行它的人索取；如果您的角色允许，也可以在项目的 **API 密钥** 页面自己创建：

- 实例的地址，例如 `https://kaeso.example.com`。
- 您项目的 API 密钥，`sk-kso-…`。
- 该项目中某个模型的名称，例如 `claude-haiku-4-5`。

把密钥放入 shell，然后按照[编程智能体](../coding-agents/index.md)或[调用模型](calling-models.md)操作：

```bash
export KAESO_API_KEY=sk-kso-…
```

## 从其他网关迁移

目前调用 LiteLLM 或 Helicone 的应用，换上新的基础 URL 和密钥即可迁移。迁移指南列出每项设置和每个请求头在 Kaeso 中的对应项。

## 下一步

- [快速开始](quick-start.md)：安装 Kaeso，连接服务商，并从代码或编程工具发送第一个请求。
- [编程智能体](../coding-agents/index.md)：让 Claude Code、Codex、Grok Build（原 Cursor）、OpenCode 等工具使用 Kaeso。
- [调用模型](calling-models.md)：用 OpenAI、Anthropic 或 Google Gen AI 的 SDK 或 curl 调用项目中的任意模型。
- [从 LiteLLM 迁移](from-litellm.md)：把 LiteLLM 代理的模型、密钥、预算和路由对应到 Kaeso。
- [从 Helicone 迁移](from-helicone.md)：把应用从 Helicone 的网关迁移过来，并找到每个请求头的对应项。
