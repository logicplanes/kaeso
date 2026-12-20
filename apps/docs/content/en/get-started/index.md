---
title: Get started
description: Install Kaeso and send your first request, or connect to a Kaeso your team already runs.
order: 1
---

Kaeso runs on a server, and apps and coding tools call it with a Kaeso API key. Where you start depends on whether you run Kaeso yourself.

## Run Kaeso yourself

Follow the [quick start](quick-start.md). It installs Kaeso on a server with one command, connects your first provider and ends with a request that Kaeso answers. To try Kaeso first, you can install it on your own computer instead.

## Use a Kaeso your team runs

You need three things, from the person who runs it or from your project's **API keys** page, if your role lets you open it:

- The address of the install, such as `https://kaeso.example.com`.
- An API key for your project, `sk-kso-…`.
- The name of a model in that project, such as `claude-haiku-4-5`.

Put the key in your shell, then follow [coding tools](../coding-agents/index.md) or [calling models](calling-models.md):

```bash
export KAESO_API_KEY=sk-kso-…
```

## Move from another gateway

Apps that call LiteLLM or Helicone today switch with a new base URL and key. The guides map each setting and header to its counterpart in Kaeso.

## Next steps

- [Quick start](quick-start.md): Install Kaeso, connect a provider and send your first request from code or your coding tool.
- [Coding agents](../coding-agents/index.md): Point Claude Code, Codex, Grok Build (formerly Cursor), OpenCode and other tools at Kaeso.
- [Calling models](calling-models.md): Call any model in your project with the OpenAI, Anthropic or Google Gen AI SDK, or with curl.
- [Move from LiteLLM](from-litellm.md): Map a LiteLLM proxy's models, keys, budgets and routing to Kaeso.
- [Move from Helicone](from-helicone.md): Switch apps from Helicone's gateway and find each header's counterpart.
