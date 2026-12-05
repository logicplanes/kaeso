---
title: Pydantic AI
description: Lassen Sie Pydantic-AI-Agents mit jedem Modell Ihres Projekts laufen.
---

[Pydantic AI](https://ai.pydantic.dev/) ruft Kaeso über seinen OpenAI-kompatiblen Anbieter auf. Installieren Sie es mit `pip install "pydantic-ai-slim[openai]"`, und geben Sie einem Agent dann ein Modell Ihres Projekts:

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

Tools, strukturierte Ausgaben und `run_stream` funktionieren wie mit OpenAI, gleich welcher Anbieter das Modell bereitstellt.

## Profil des Modells wählen

Pydantic AI passt Tool-Schemas und strukturierte Ausgaben über ein Profil an jede Modellfamilie an. Das Profil wählt es nach dem Namen des Modells. Nennen Sie das Modell `provider/model`, etwa `anthropic/claude-haiku-4-5`, und der Agent erhält das Profil dieses Anbieters. Kaeso nimmt beide Namen für dasselbe Modell an ([Modellnamen](../api/model-api.md#modellnamen)).

## Responses API nutzen

`OpenAIResponsesModel` mit demselben Anbieter sendet stattdessen Anfragen im Format von OpenAI Responses. Auch die stellt Kaeso für jedes Modell des Projekts bereit:

```python
from pydantic_ai.models.openai import OpenAIResponsesModel

agent = Agent(OpenAIResponsesModel("claude-haiku-4-5", provider=provider))
```

## Nächste Schritte

- [Modelle aufrufen](../get-started/calling-models.md): Rufen Sie dieselben Modelle mit den SDKs von OpenAI und Anthropic auf.
- [Formatübersetzung](../concepts/format-translation.md): Sehen Sie, was erhalten bleibt, wenn ein Agent das Modell eines anderen Anbieters aufruft.
- [API-Schlüssel](../console/api-keys.md): Geben Sie jedem Agent einen eigenen Schlüssel mit eigenen Limits.
