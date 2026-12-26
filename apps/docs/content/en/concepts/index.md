---
title: Concepts
description: Learn the terms these pages use, and how Kaeso handles requests, formats and rights.
order: 4
---

These pages explain how Kaeso works, so you know what to expect before you rely on it. Every page of this documentation uses the terms below in the same sense.

## Terms

- **Install.** One Kaeso deployment: the gateway, the console and their databases, on one domain ([operations](../self-hosting/index.md)).
- **Instance admin.** A user who runs the install: its users, organizations and settings. Being one gives no rights inside organizations ([instance administration](../console/instance-administration.md)).
- **Organization.** Holds members, provider keys, platform keys and projects ([organizations and projects](../console/organizations-and-projects.md)).
- **Project.** Holds a model catalogue, API keys, service accounts, limits and request logs. An organization's projects are all alike, and a new organization has none.
- **Member.** A person in an organization. A member has an organization role, and a project role in each of their projects.
- **Service account.** A project member for software, such as a deployment or a job. Its keys keep working when the people who made them leave.
- **Right, role.** A right allows one kind of action, such as `keys.all.view`. A role is a named set of rights ([rights](rights.md)).
- **API key.** `sk-kso-…`, the key of a member or service account in one project. With **Models** checked it calls models, and with **Platform API** it manages the project ([API keys](../console/api-keys.md)).
- **Platform key.** `sk-kso-org-…`, a key that manages a whole organization on the Platform API. It never calls models.
- **Provider.** A company whose models Kaeso calls, such as OpenAI, Anthropic or Groq. Its id, such as `groq`, names it in model names and settings ([providers](providers.md)).
- **Provider key.** The organization's key for a model provider, such as OpenAI or Anthropic, which Kaeso uses to call the provider. Apps never see it ([provider keys](../console/provider-keys.md)).
- **Master key.** The install's own key, which encrypts the secrets it stores, such as provider keys ([backups and master keys](../self-hosting/backups.md)).
- **Catalogue.** The models a project may call, with their prices, limits and capabilities. They come from [KPMR](../kpmr/index.md), and a project can add custom models or override fields ([models and aliases](../console/models-and-aliases.md)).
- **KPMR.** The Kaeso Provider & Model Registry, which supplies every install with model data reviewed by Logicplanes ([KPMR](../kpmr/index.md)).
- **Alias.** A project's own name for a model in its catalogue, such as `fast`, with a route that can fall back to other models ([alias routes](alias-routes.md)).
- **Limit.** A request or token rate, or a token or spend budget, for a project, a member or a key. A hard budget refuses requests, and a soft one only alerts ([limits and budgets](../console/limits-and-budgets.md)).
- **Request log.** The record of one model request: status, tokens, cost, timing and, where kept, its content ([request logs](../console/request-logs.md)).
- **API format.** The shape of a request and its reply: OpenAI Chat Completions, Responses or Embeddings, Anthropic Messages, Gemini, or a media API such as OpenAI's Images API or ElevenLabs' ([APIs by provider](provider-apis.md)).
- **KPP.** The Kaeso Provider Protocol, the one format the gateway translates every API format into and out of ([format translation](format-translation.md)).
- **Model API, Platform API.** The two APIs of an install. Apps call models on `/v1`, `/v1beta` and `/v2`, and the console and scripts manage the install on `/platform/v1` ([API](../api/index.md)).
- **Source.** A client that calls providers without Kaeso, such as Claude Code, and reports its requests to a project, where they are logged and counted as observed ([sources](sources.md)).
- **MCP server, MCP portal.** An MCP server offers tools, such as posting to X. Every project has an MCP portal at `/mcp/<project id>` that offers its servers' tools to clients such as claude.ai ([MCP portal](mcp-portal.md)).

## Next steps

- [Providers](providers.md): See which providers Kaeso calls, how to use one and what differs between them.
- [Supported providers](supported-providers.md): Look up every provider's id, formats and keys.
- [Provider notes](provider-notes.md): Read what else to know about some providers, such as their keys, regions and models.
- [APIs by provider](provider-apis.md): See which model APIs reach each provider, with its models.
- [Request flow](request-flow.md): Follow a model request through the gateway, and learn which error it gets and what it is charged.
- [Alias routes](alias-routes.md): Send each request that names an alias to the right model, and fall back when one fails.
- [Format translation](format-translation.md): See what carries across when an app calls another provider's model.
- [How limits work](limits.md): See what a running request holds against budgets and rates, and which features a spend budget refuses.
- [Rights](rights.md): Look up every right, which roles hold it and the rules for giving it.
- [Model lifecycle](model-lifecycle.md): See how Kaeso warns projects about retiring models and moves them to the replacement.
- [Currencies](currencies.md): Show an organization's spend, prices and budgets in its own currency, at the ECB's daily rates.
- [MCP portal](mcp-portal.md): Give AI clients the tools of your MCP servers, with Kaeso's sign-in, rights, limits and logs.
- [Sources](sources.md): Count and log the requests that coding agents and other gateways send to providers without Kaeso.
