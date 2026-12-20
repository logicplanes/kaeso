---
title: Connect Grok Build (formerly Cursor)
nav: Grok Build
description: Connect the Grok Build (formerly Cursor) desktop app and the Grok Build TUI to your install.
order: 3
---

Grok Build (formerly Cursor) reaches Kaeso from its desktop app as an OpenAI endpoint, and from its terminal app, the Grok Build TUI, in the format you choose. `kaeso setup` doesn't set up either; both take the base URL and a Kaeso API key in their own settings.

## Set up the desktop app

The Grok Build desktop app (formerly Cursor) calls Kaeso as an OpenAI endpoint, on the Grok Build plans that take your own API keys ([bring your own API key](https://grok.com/help/models-and-usage/api-keys)). Grok Build sends every request from its own servers, so your install must be reachable from the internet at the address you enter.

1. Open **Grok Build Settings** › **Models**. The Agents Window has settings of its own: open them with the gear at its bottom left, then **Models** › **API Keys**.
2. Enter a Kaeso API key as the OpenAI API key, and `https://kaeso.example.com/v1` under **Override OpenAI Base URL**.
3. Under **Add or search model**, choose **Add Custom Model** and add each model by its name in your project, one at a time.

Grok Build sends every request as Chat Completions, and Kaeso translates it for the model's provider.

Grok Build sends the names of Claude and Gemini models, such as `claude-opus-5-5`, to its own Anthropic and Google keys instead of your base URL. Give such a model an [alias](../console/aliases.md#create-an-alias), such as `opus-5.5`, and add the alias. When Grok Build sends the alias as its display name, `Opus 5.5`, Kaeso finds it too ([names as apps show them](../console/aliases.md#names-as-apps-show-them)).

## Set up the TUI

The Grok Build TUI (`grok`) speaks Anthropic Messages, OpenAI Responses and Chat Completions, one per provider ([Grok Build settings](https://docs.grok.com/build/settings)). Add Kaeso as a provider in `~/.grok/config.toml`, and a model for each model of your project you want:

```toml
[model_providers.kaeso]
base_url = "https://kaeso.example.com/v1"
api_backend = "messages"
env_key = "KAESO_API_KEY"

[model.claude-sonnet]
model = "claude-sonnet-5-5"
model_provider = "kaeso"

[models]
default = "claude-sonnet"
session_summary = "claude-sonnet"
```

- **One base URL for every format.** Kaeso translates between them, so `messages` works for every model. Add a second provider with `responses` for GPT and Grok models if you want their own format.
- **Session titles.** Set `session_summary` too. Otherwise the TUI writes session titles with its own Grok model, which your project may not have.
- **Reasoning effort.** To send one, such as with `--reasoning-effort`, give the model its levels with `reasoning_efforts = ["low", "medium", "high"]`. Without them the TUI sends none.

## What Kaeso records

Every request names Grok Build by its user agent. A [source](../sources/grok.md) can also count the Grok Build TUI's requests, their cost and its MCP tool calls.

When a limit refuses a request, the error names the limit and when it resets.

## Next steps

- [Connect coding tools](../cli/setup.md): See every file `kaeso setup` writes, and undo it.
- [Limits and budgets](../console/limits-and-budgets.md): Cap how many tokens or how much money a tool can spend.
- [Aliases and model names](../console/aliases.md): Give a Claude or Gemini model a name the desktop app sends to your install.
