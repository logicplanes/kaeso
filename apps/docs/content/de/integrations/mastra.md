---
title: Mastra
description: Geben Sie Mastra-Agents ein Modell Ihres Projekts.
---

[Mastra](https://mastra.ai/docs) ruft Kaeso als OpenAI-kompatiblen Endpunkt auf. Geben Sie dem `model` des Agents die Basis-URL und den Schlüssel:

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

Tools, `agent.stream()` und die Nutzung jeder Antwort funktionieren wie bei jedem anderen Anbieter.

## Modell benennen

`id` ist `kaeso/`, gefolgt vom Namen des Modells in Ihrem Projekt, etwa einem Alias oder einer Modell-ID. Mastra sendet Kaeso nur den Teil nach `kaeso/`. Für ein anderes Modell geben Sie dem Agent eine andere `id` oder jedem Agent ein eigenes Modell.

## Schlüssel übergeben

Für ein Modell mit `url` liest Mastra keinen Schlüssel aus der Umgebung. Übergeben Sie `apiKey` selbst, wie oben; ohne ihn antwortet Kaeso mit 401. Geben Sie Ihrer Mastra-App einen eigenen Schlüssel, damit ihre Nutzung und ihre Limits von Ihren anderen Apps getrennt bleiben.

## Nächste Schritte

- [Modelle und Aliasse](../console/models-and-aliases.md): Fügen Sie die Modelle hinzu, die Ihre Agents aufrufen, oder einen Alias, den Sie später auf ein anderes Modell richten können.
- [API-Schlüssel](../console/api-keys.md): Erstellen Sie einen Schlüssel für Ihre Mastra-App, und beschränken Sie ihn auf die Modelle, die sie braucht.
- [Formatübersetzung](../concepts/format-translation.md): Sehen Sie, was erhalten bleibt, wenn ein Agent das Modell eines anderen Anbieters aufruft.
