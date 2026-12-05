---
title: Mastra
description: 为 Mastra 智能体指定项目中的模型。
---

[Mastra](https://mastra.ai/docs) 把 Kaeso 当作 OpenAI 兼容端点调用。在智能体的 `model` 中填入基础 URL 和密钥：

```ts
import { Agent } from "@mastra/core/agent";

const agent = new Agent({
  id: "haiku-agent",
  name: "Haiku agent",
  instructions: "You write short poems.",
  model: {
    id: "kaeso/claude-haiku-4-5",
    url: "https://kaeso.example.com/v1",
    apiKey: process.env.KAESO_API_KEY,
  },
});

const result = await agent.generate("Write a haiku about gateways.");
console.log(result.text);
```

工具、`agent.stream()` 和每次回复的用量，都和使用其他服务商时一样。

## 指定模型名称

`id` 是 `kaeso/` 加上该模型在项目中的名称，例如别名或模型 ID。Mastra 只把 `kaeso/` 之后的部分发给 Kaeso。要换用其他模型，给智能体另一个 `id`，或为每个智能体指定各自的模型。

## 传入密钥

对于带 `url` 的模型，Mastra 不会从环境变量读取密钥。请像上面那样自己传入 `apiKey`；不传时 Kaeso 返回 401。给 Mastra 应用一个专用密钥，让它的用量和限额与其他应用分开。

## 下一步

- [模型和别名](../console/models-and-aliases.md)：添加智能体调用的模型，或添加一个以后可以改指其他模型的别名。
- [API 密钥](../console/api-keys.md)：为 Mastra 应用创建密钥，并限制为它需要的模型。
- [格式转换](../concepts/format-translation.md)：了解智能体调用其他服务商的模型时哪些内容可以保留。
