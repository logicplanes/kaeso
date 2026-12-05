---
title: OpenClaw
description: 把 Kaeso 添加为 OpenClaw 智能体的模型服务商。
---

[OpenClaw](https://docs.openclaw.ai/) 可以把 Kaeso 作为自定义服务商。在 `~/.openclaw/openclaw.json` 中添加它，并列出智能体要用的模型。OpenClaw 从 `KAESO_API_KEY` 读取密钥：

```json5
{
  models: {
    providers: {
      kaeso: {
        baseUrl: "https://kaeso.example.com/v1",
        apiKey: "${KAESO_API_KEY}",
        api: "openai-completions",
        models: [
          {
            id: "claude-haiku-4-5",
            name: "Claude Haiku 4.5",
            input: ["text", "image"],
            contextWindow: 200000,
            maxTokens: 64000,
            compat: { supportsUsageInStreaming: true },
          },
        ],
      },
    },
  },
  agents: { defaults: { model: { primary: "kaeso/claude-haiku-4-5" } } },
}
```

运行一轮智能体来检查配置：

```bash
openclaw agent --local -m "Write a haiku about gateways."
```

智能体给出回答，该请求出现在项目的[请求日志](../console/request-logs.md)中。

## 添加更多模型

为智能体调用的每个模型在 `models` 下添加一项。其 `id` 是该模型在项目中的名称：别名、`provider/model` 或模型 ID。`contextWindow` 和 `maxTokens` 取自 [`GET /v1/models`](../api/model-api.md#列出模型) 中的 `context_length` 和 `top_provider.max_completion_tokens`。之后用 `--model kaeso/<model>` 为单次运行选择模型，或用 `openclaw models set kaeso/<model>` 设为默认模型。

使用自定义服务商运行 `openclaw onboard` 时，会改为从 Kaeso 读取所有模型。但它会把密钥写进配置文件，并给每个模型 128,000 Token 的上下文窗口。

## 统计流式输出的 Token

`compat: { supportsUsageInStreaming: true }` 让 OpenClaw 在流结束时请求用量。Kaeso 会连同请求的费用一起发送用量。不设置时，OpenClaw 会警告服务商没有返回 Token 用量，并把流式的一轮计为零 Token。

## 以 Anthropic 格式调用 Claude

对于 Claude 模型，可以再添加一个使用 `api: "anthropic-messages"` 的服务商。它的基础 URL 不带 `/v1`，因为 OpenClaw 会自己加上 `/v1/messages`：

```json5
{
  models: {
    providers: {
      "kaeso-anthropic": {
        baseUrl: "https://kaeso.example.com",
        apiKey: "${KAESO_API_KEY}",
        api: "anthropic-messages",
        models: [
          {
            id: "claude-haiku-4-5",
            name: "Claude Haiku 4.5",
            input: ["text", "image"],
            contextWindow: 200000,
            maxTokens: 64000,
          },
        ],
      },
    },
  },
}
```

## 下一步

- [模型和别名](../console/models-and-aliases.md)：把智能体调用的模型加入项目的目录。
- [API 密钥](../console/api-keys.md)：给 OpenClaw 一个专用密钥，并限制为它需要的模型。
- [限额和预算](../console/limits-and-budgets.md)：限制智能体的花费上限。
