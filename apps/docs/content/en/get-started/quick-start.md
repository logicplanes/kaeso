---
title: Quick start
description: Install Kaeso, connect a provider, and send your first request from code or your coding tool.
order: 1
steps: true
---

Install Kaeso on a server, connect a model provider such as OpenAI or Anthropic, and send your first request through it from curl, an SDK or your coding tool.

To use a Kaeso that already runs, install only the [`kaeso` command](../cli/install.md) on your computer.

## Before you begin

- A server with 2 vCPUs, 4 GB of memory and 20 GB of disk, with Docker Engine and Docker Compose 2.24 or newer ([requirements](../self-hosting/requirements.md)). On Linux, the installer offers to install Docker when it's missing.
- A domain, such as `kaeso.example.com`, whose DNS record points at the server, with ports 80 and 443 open to the internet.
- An API key from a [model provider Kaeso calls](../concepts/supported-providers.md), such as OpenAI or Anthropic.

> [!TIP]
> To try Kaeso on your own computer, install it with `--domain localhost` and open `https://localhost`. [Trying it on your computer](../self-hosting/installation.md#trying-it-on-your-computer) shows how curl and the SDKs trust its certificate.

## Install Kaeso

Run the installer on the server:

```bash
curl -fsSL https://kaeso.app/install.sh | sh -s -- --domain kaeso.example.com
```

The installer creates a folder `kaeso`, writes your settings and a master key into it, and starts every service. The first start takes a minute or two while the images download. It ends by printing a setup link. [The installer](../self-hosting/installation.md#the-installer) explains each step and its options.

> [!IMPORTANT]
> Keep a copy of `kaeso/master-keys` somewhere safe, apart from your database backups. Without it, Kaeso can't decrypt the stored provider keys, and you have to enter them again.

## Create your account

Open the setup link. Enter your name, your email, a password of 12 to 128 characters and a name for your organization, then choose **Set up Kaeso**.

Kaeso opens your organization's **Overview**. You own the organization and are the install's instance admin.

The link works once, within 24 hours. To print a new one, run this in the `kaeso` folder:

```bash
docker compose exec gateway kaeso-instance setup-link
```

## Connect a provider

Kaeso calls providers with your organization's provider keys:

1. Open **Providers** in the sidebar, or in the menu on a phone, and choose **Add provider key**.
2. Choose the provider and paste its key.
3. Name it, for example `Production`, and choose **Add key**.

The first key of a provider becomes its default, which every project uses. Kaeso never shows the key again ([provider keys](../console/provider-keys.md)).

## Create a project

Models, API keys and request logs belong to a project:

1. On the organization's **Overview**, choose **Create project**.
2. Name it after what it is for, such as `Support bot`, and choose **Create project**.

Kaeso opens the new project, with you as its admin.

## Add a model

A request can only name a model in the project's catalogue:

1. In the project, choose **Models**, then **Add models**.
2. Choose the provider and search for a model, such as `claude-haiku-4-5` from Anthropic or `gpt-5-mini` from OpenAI.
3. Add it.

The model comes with its prices, limits and capabilities from [KPMR](../kpmr/index.md) ([models and aliases](../console/models-and-aliases.md)).

## Create an API key

Apps and tools send a Kaeso API key with every request:

1. In the project, choose **API keys**, then **Create key**.
2. Name the key after the app that will use it, such as `support-bot`.
3. Keep the expiry of 90 days and the access **Models**, and create the key.

Copy the key now: Kaeso shows it once and keeps only a hash of it. Put it in your shell:

```bash
export KAESO_API_KEY=sk-kso-…
```

## Send your first request

Call the model with curl, or with the OpenAI SDK for Python (`pip install openai`) or TypeScript (`npm install openai`). The OpenAI SDK calls the Claude model you added, and Kaeso translates the request and the reply:

```bash tab="curl"
curl https://kaeso.example.com/v1/responses \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{"model": "claude-haiku-4-5", "input": "Write a haiku about gateways."}'
```

```python tab="Python"
import os
from openai import OpenAI

client = OpenAI(
    base_url="https://kaeso.example.com/v1",
    api_key=os.environ["KAESO_API_KEY"],
)

response = client.responses.create(
    model="claude-haiku-4-5",
    input="Write a haiku about gateways.",
)
print(response.output_text)
```

```ts tab="TypeScript"
import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "https://kaeso.example.com/v1",
  apiKey: process.env.KAESO_API_KEY,
});

const response = await client.responses.create({
  model: "claude-haiku-4-5",
  input: "Write a haiku about gateways.",
});
console.log(response.output_text);
```

The SDKs print the model's haiku, and curl prints the whole reply as JSON with the haiku in its `output`. If you added another model, use its id instead. Open **Request logs** in the project: the request is there, with its status, tokens, cost and timing.

## Connect your coding tool

Coding tools call Kaeso like any app. Claude Code takes its settings from the environment; Codex reads `~/.codex/config.toml`, the Grok Build TUI `~/.grok/config.toml`, and OpenCode `~/.config/opencode/opencode.json`. Each reads the key from `KAESO_API_KEY`:

```bash tab="Claude Code"
export ANTHROPIC_BASE_URL=https://kaeso.example.com
export ANTHROPIC_AUTH_TOKEN=$KAESO_API_KEY
export ANTHROPIC_MODEL=claude-haiku-4-5
export ANTHROPIC_DEFAULT_HAIKU_MODEL=claude-haiku-4-5
```

```toml tab="Codex"
model = "claude-haiku-4-5"
model_provider = "kaeso"

[model_providers.kaeso]
name = "Kaeso"
base_url = "https://kaeso.example.com/v1"
env_key = "KAESO_API_KEY"
wire_api = "responses"
```

```toml tab="Grok Build"
[model_providers.kaeso]
base_url = "https://kaeso.example.com/v1"
api_backend = "messages"
env_key = "KAESO_API_KEY"

[model.haiku]
model = "claude-haiku-4-5"
model_provider = "kaeso"

[models]
default = "haiku"
session_summary = "haiku"
```

```json tab="OpenCode"
{
  "$schema": "https://opencode.ai/config.json",
  "model": "kaeso/claude-haiku-4-5",
  "providers": {
    "kaeso": {
      "name": "Kaeso",
      "env": ["KAESO_API_KEY"],
      "package": "@opencode/ai/providers/openai-compatible",
      "settings": { "baseURL": "https://kaeso.example.com/v1" },
      "models": { "claude-haiku-4-5": {} }
    }
  }
}
```

Start the tool with `claude`, `codex`, `grok` or `opencode` and ask it something. Its requests show up in **Request logs** like any other. Codex warns that it lacks metadata for models outside its own catalog, and still works ([Codex](../coding-agents/codex.md)). The Grok Build desktop app takes the key and the base URL in its settings instead ([Grok Build desktop app](../coding-agents/grok-build.md#set-up-the-desktop-app)).

## Next steps

- [Coding agents](../coding-agents/index.md): Choose models per tool, and set up Gemini CLI, the Grok Build desktop app and others.
- [Calling models](calling-models.md): Use the Anthropic or Google Gen AI SDK, stream replies and find a request in the logs.
- [Limits and budgets](../console/limits-and-budgets.md): Cap how much a key or a project may spend.
- [Operations](../self-hosting/index.md): Plan sign-in, backups, upgrades and monitoring.
