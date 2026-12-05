---
title: Pydantic AI
description: 让 Pydantic AI 智能体使用项目中的任意模型。
---

[Pydantic AI](https://ai.pydantic.dev/) 通过其 OpenAI 兼容服务商调用 Kaeso。用 `pip install "pydantic-ai-slim[openai]"` 安装，然后为智能体指定项目中的模型：

```python
import os

from pydantic_ai import Agent
from pydantic_ai.models.openai import OpenAIChatModel
from pydantic_ai.providers.openai_compatible import OpenAICompatibleProvider

provider = OpenAICompatibleProvider(
    "kaeso",
    base_url="https://kaeso.example.com/v1",
    api_key=os.environ["KAESO_API_KEY"],
)
agent = Agent(OpenAIChatModel("claude-haiku-4-5", provider=provider))

result = agent.run_sync("Write a haiku about gateways.")
print(result.output)
```

无论模型由哪个服务商提供，工具、结构化输出和 `run_stream` 的用法都和使用 OpenAI 时一样。

## 选择模型的配置档

Pydantic AI 通过配置档让工具 schema 和结构化输出适配各个模型系列。它根据模型名称选择配置档。把模型写成 `provider/model`，例如 `anthropic/claude-haiku-4-5`，智能体就会使用该服务商的配置档。对同一个模型，Kaeso 两种名称都接受（[模型名称](../api/model-api.md#模型名称)）。

## 使用 Responses API

使用同一服务商的 `OpenAIResponsesModel` 会改为发送 OpenAI Responses 请求。Kaeso 同样为项目中的每个模型提供该格式：

```python
from pydantic_ai.models.openai import OpenAIResponsesModel

agent = Agent(OpenAIResponsesModel("claude-haiku-4-5", provider=provider))
```

## 下一步

- [调用模型](../get-started/calling-models.md)：用 OpenAI 和 Anthropic 的 SDK 调用同样的模型。
- [格式转换](../concepts/format-translation.md)：了解智能体调用其他服务商的模型时哪些内容可以保留。
- [API 密钥](../console/api-keys.md)：给每个智能体一个专用密钥，并设置各自的限额。
