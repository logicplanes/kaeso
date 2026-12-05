---
title: Pydantic AI
description: Run Pydantic AI agents on any model of your project.
---

[Pydantic AI](https://ai.pydantic.dev/) calls Kaeso through its OpenAI-compatible provider. Install it with `pip install "pydantic-ai-slim[openai]"`, then give an agent a model of your project:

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

Tools, structured output and `run_stream` work as they do with OpenAI, whichever provider serves the model.

## Choose the model's profile

Pydantic AI adapts tool schemas and structured output to each model family through its profile. It picks the profile from the model's name. Name the model `provider/model`, such as `anthropic/claude-haiku-4-5`, and the agent gets that provider's profile. Kaeso takes either name for the same model ([model names](../api/model-api.md#model-names)).

## Use the Responses API

`OpenAIResponsesModel` with the same provider sends OpenAI Responses requests instead. Kaeso serves them for every model of the project too:

```python
from pydantic_ai.models.openai import OpenAIResponsesModel

agent = Agent(OpenAIResponsesModel("claude-haiku-4-5", provider=provider))
```

## Next steps

- [Calling models](../get-started/calling-models.md): Call the same models with the OpenAI and Anthropic SDKs.
- [Format translation](../concepts/format-translation.md): See what carries across when an agent calls another provider's model.
- [API keys](../console/api-keys.md): Give each agent a key of its own, with its own limits.
