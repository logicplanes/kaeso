---
title: OpenClaw
description: Add Kaeso as a model provider of your OpenClaw agents.
---

[OpenClaw](https://docs.openclaw.ai/) takes Kaeso as a custom provider. Add it to `~/.openclaw/openclaw.json` with the models your agents use. OpenClaw reads the key from `KAESO_API_KEY`:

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

Run one agent turn to check the setup:

```bash
openclaw agent --local -m "Write a haiku about gateways."
```

The agent answers, and the request shows up in your project's [request logs](../console/request-logs.md).

## Add more models

Give each model your agents call an entry under `models`. Its `id` is the model's name in your project: an alias, `provider/model` or the model's id. Take `contextWindow` and `maxTokens` from `context_length` and `top_provider.max_completion_tokens` in [`GET /v1/models`](../api/model-api.md#listing-models). Then pick a model per run with `--model kaeso/<model>`, or as the default with `openclaw models set kaeso/<model>`.

`openclaw onboard` with a custom provider reads every model from Kaeso instead. It writes the key into the config file, though, and gives each model a context window of 128,000 tokens.

## Count tokens in streams

`compat: { supportsUsageInStreaming: true }` makes OpenClaw ask for the usage at the end of a stream. Kaeso sends it with the request's cost. Without it, OpenClaw warns that the provider returned no token usage and counts a streamed turn as zero tokens.

## Call Claude in Anthropic's format

For Claude models, a second provider can use `api: "anthropic-messages"`. Its base URL has no `/v1`, because OpenClaw adds `/v1/messages` itself:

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

## Next steps

- [Models and aliases](../console/models-and-aliases.md): Add the models your agents call to the project's catalogue.
- [API keys](../console/api-keys.md): Give OpenClaw a key of its own, limited to the models it needs.
- [Limits and budgets](../console/limits-and-budgets.md): Cap how much your agents can spend.
