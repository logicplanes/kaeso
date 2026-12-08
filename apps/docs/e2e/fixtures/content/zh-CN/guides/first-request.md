---
title: 第一个请求
description: 一步一步通过网关发送第一个请求。
order: 3
steps: true
---

通过 Kaeso 发送第一个请求并阅读回复。

## 准备工作

- 来自[密钥和限额](keys-and-limits.md)的 API 密钥。

## 设置您的工具

让您的工具指向实例：

```json tab="Claude Code" title="~/.claude/settings.json"
{ "env": { "ANTHROPIC_BASE_URL": "https://kaeso.example.com" } }
```

```toml tab="Codex" title="~/.codex/config.toml"
model_provider = "kaeso"
```

## 发送请求

用 curl 发送请求：

```bash
curl https://kaeso.example.com/v1/responses \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{"model": "claude-haiku-4-5", "input": "Write a haiku about gateways."}'
```

回复包含文本及其用量：

```json collapsed
{
  "id": "resp_01JAR2N7",
  "object": "response",
  "model": "claude-haiku-4-5",
  "status": "completed",
  "output": [
    {
      "type": "message",
      "role": "assistant",
      "content": [{ "type": "output_text", "text": "Requests pass the gate." }]
    }
  ],
  "usage": { "input_tokens": 12, "output_tokens": 9 }
}
```

## 下一步

- [服务商密钥](provider-keys.md)：连接网关调用的服务商。
