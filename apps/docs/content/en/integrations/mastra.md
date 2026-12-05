---
title: Mastra
description: Give Mastra agents a model of your project.
---

[Mastra](https://mastra.ai/docs) calls Kaeso as an OpenAI-compatible endpoint. Give the agent's `model` the base URL and the key:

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

Tools, `agent.stream()` and the usage of each reply work as they do with any other provider.

## Name the model

`id` is `kaeso/` followed by the model's name in your project, such as an alias or a model id. Mastra sends Kaeso only the part after `kaeso/`. To use another model, give the agent another `id`, or give each agent a model of its own.

## Pass the key

Mastra reads no key from the environment for a model with a `url`. Pass `apiKey` yourself, as above; without it, Kaeso answers 401. Give your Mastra app a key of its own, so that its usage and limits stay apart from your other apps.

## Next steps

- [Models and aliases](../console/models-and-aliases.md): Add the models your agents call, or an alias you can point at another model later.
- [API keys](../console/api-keys.md): Create a key for your Mastra app and limit it to the models it needs.
- [Format translation](../concepts/format-translation.md): See what carries across when an agent calls another provider's model.
