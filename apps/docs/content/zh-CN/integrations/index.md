---
title: 集成
description: 把聊天应用、智能体框架和评估工具连接到您的实例。
order: 2
---

凡是接受 OpenAI 兼容服务商的应用和框架，都能使用 Kaeso。每个工具需要基础 URL `https://kaeso.example.com/v1`、一个 Kaeso API 密钥，以及项目中某个模型的名称。无论模型由哪个服务商运行，Kaeso 都以这种格式提供项目中的每个模型。

Claude Code、Codex 等编程工具见[编程工具](../get-started/coding-tools.md)，LangChain、LlamaIndex 和 LiteLLM 见[调用模型](../get-started/calling-models.md#使用框架)。

## 下一步

- [OpenClaw](openclaw.md)：把 Kaeso 添加为 OpenClaw 智能体的模型服务商。
- [LibreChat](librechat.md)：在 LibreChat 中以自定义端点提供项目中的模型。
- [Pydantic AI](pydantic-ai.md)：让 Pydantic AI 智能体使用项目中的任意模型。
- [Mastra](mastra.md)：为 Mastra 智能体指定项目中的模型。
- [Promptfoo](promptfoo.md)：在 Promptfoo 评估中比较项目中的模型。
