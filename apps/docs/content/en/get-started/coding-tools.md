---
title: Coding tools
description: Point Claude Code, Codex, Grok Build (formerly Cursor), OpenCode, Gemini CLI and other coding tools at your install.
order: 2
---

Point your coding tool at Kaeso with two settings: the base URL and a Kaeso API key. Its requests then show up in the request logs and count against the key's limits and budgets.

Each tool speaks one API format, and Kaeso translates it for whichever model you choose:

| Tool | Speaks | Base URL |
| --- | --- | --- |
| [Claude Code](#set-up-claude-code) | Anthropic Messages | `https://kaeso.example.com` |
| [Codex](#set-up-codex) | OpenAI Responses | `https://kaeso.example.com/v1` |
| [Grok Build desktop app](#set-up-the-grok-build-desktop-app) | Chat Completions | `https://kaeso.example.com/v1` |
| [Grok Build TUI](#set-up-the-grok-build-tui) | Messages, Responses or Chat Completions | `https://kaeso.example.com/v1` |
| [OpenCode](#set-up-opencode) | Chat Completions | `https://kaeso.example.com/v1` |
| [Gemini CLI](#set-up-gemini-cli) | Gemini API | `https://kaeso.example.com` |
| [Qwen Code](#set-up-qwen-code) | Chat Completions | `https://kaeso.example.com/v1` |

## Create a key for each tool

Give each person and each tool an [API key](../console/api-keys.md) of its own, so their usage and limits stay apart. The key's project needs every model the tool asks for in its catalogue.

## Set up Claude Code

Point Claude Code at your install in `~/.claude/settings.json`:

```json
{
  "env": {
    "ANTHROPIC_BASE_URL": "https://kaeso.example.com",
    "ANTHROPIC_AUTH_TOKEN": "sk-kso-…",
    "ANTHROPIC_DEFAULT_OPUS_MODEL": "claude-opus-5-5",
    "ANTHROPIC_DEFAULT_SONNET_MODEL": "claude-sonnet-5-5",
    "ANTHROPIC_DEFAULT_HAIKU_MODEL": "claude-haiku-4-5",
    "CLAUDE_CODE_GATEWAY_HINT_HEADERS": "1"
  }
}
```

- `ANTHROPIC_AUTH_TOKEN` sends the key as a bearer token, which Kaeso accepts. Claude Code then skips its own sign-in.
- The three model variables choose what the `opus`, `sonnet` and `haiku` choices call. Claude Code also uses the Haiku model for background tasks, so all three must be in the project's catalogue.
- A model variable can also name an alias of the project or an OpenAI model. Kaeso translates the requests.
- `CLAUDE_CODE_GATEWAY_HINT_HEADERS` also sends each request's user prompt and kind, so the request log can split a session by prompt ([follow a session](../console/request-logs.md#follow-a-session)). Claude Code 2.1.283 and later send both.

> [!WARNING]
> Keep the key in your user settings or your shell profile. A project's settings file gets committed, and everyone who can read the repository could use the key.

What to know with other models behind Claude Code:

- **Pre-release fields.** With an OpenAI model, Claude Code may send pre-release Anthropic fields that Kaeso can't translate, and Kaeso answers with an error that names them. For context editing and task budgets the error also names the beta value, and Claude Code sends the request again without it. For the other fields, add `"CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS": "1"` to `env` to leave them out.
- **Web search.** Claude Code's `WebSearch` uses the web search of GPT and Grok models. Models served through Chat Completions, such as Mistral, have no web search, so they answer without searching.
- **Cost.** Claude Code prices tokens with its own table of Claude prices, so its `/cost` and `total_cost_usd` are wrong for other models. Where request logs are on, they show the cost Kaeso works out from the model's prices ([request logs](../console/request-logs.md)).

## Set up Codex

Add Kaeso as a model provider in `~/.codex/config.toml`:

```toml
model = "gpt-5-mini"
model_provider = "kaeso"

[model_providers.kaeso]
name = "Kaeso"
base_url = "https://kaeso.example.com/v1"
env_key = "KAESO_API_KEY"
wire_api = "responses"
```

`model` can name any model in the project's catalogue, including a Claude model or an alias. Codex reads the key from the environment, so set it before you start Codex:

```bash
export KAESO_API_KEY=sk-kso-…
codex
```

Codex sends OpenAI-only parts with every turn. Kaeso translates them for other models: it turns Codex's tool groups and MCP tools into plain tools, and its web search into the model's own web search. A thread can switch models, and the history of a GPT model's tools carries over.

> [!NOTE]
> Kaeso stores no responses between turns. It refuses a request that asks the provider to store or continue a response (`store: true`, `previous_response_id`), with an error that says so, unless the project allows [responses stored at the provider](../console/organizations-and-projects.md#stored-responses).

### Give other models the editing tool

Codex knows its own catalog of OpenAI models only. For any other model it warns that the model's metadata is missing and leaves out `apply_patch`, its editing tool, so the model edits files through shell commands.

To give the model `apply_patch`, describe the model in a catalog file of your own and name the file in `~/.codex/config.toml` ([Codex configuration reference](https://learn.chatgpt.com/docs/config-file/config-reference)):

```toml
model_catalog_json = "/home/you/.codex/kaeso-models.json"
```

The file replaces Codex's catalog, so list every model you use, each in this shape:

```json
{
  "models": [
    {
      "slug": "claude-sonnet-5-5",
      "display_name": "claude-sonnet-5-5",
      "description": "Claude Sonnet 5.5 through Kaeso",
      "default_reasoning_level": "medium",
      "supported_reasoning_levels": [
        { "effort": "low", "description": "low" },
        { "effort": "medium", "description": "medium" },
        { "effort": "high", "description": "high" }
      ],
      "shell_type": "shell_command",
      "visibility": "list",
      "supported_in_api": true,
      "priority": 0,
      "base_instructions": "",
      "supports_reasoning_summaries": true,
      "default_reasoning_summary": "auto",
      "support_verbosity": false,
      "apply_patch_tool_type": "freeform",
      "truncation_policy": { "mode": "bytes", "limit": 10000 },
      "context_window": 200000,
      "max_context_window": 200000,
      "effective_context_window_percent": 95,
      "supports_parallel_tool_calls": true,
      "experimental_supported_tools": [],
      "input_modalities": ["text", "image"]
    }
  ]
}
```

Codex then sends `apply_patch` as a freeform tool. Kaeso gives it to the model as a function tool and hands the model's calls back to Codex as freeform calls ([freeform tools](../development/kpp/cross-format.md#freeform-tools)).

### Web search in Codex

Models without web search, such as Mistral, get the request without it. Claude and Grok search only live, while Codex's default, `web_search = "cached"`, asks for OpenAI's cache of pages, so with that default they get no web search either. Set `web_search = "live"` to let them search.

## Set up the Grok Build desktop app

The Grok Build desktop app (formerly Cursor) calls Kaeso as an OpenAI endpoint, on the Grok Build plans that take your own API keys ([bring your own API key](https://grok.com/help/models-and-usage/api-keys)). Grok Build sends every request from its own servers, so your install must be reachable from the internet at the address you enter.

1. Open **Grok Build Settings** › **Models**. The Agents Window has settings of its own: open them with the gear at its bottom left, then **Models** › **API Keys**.
2. Enter a Kaeso API key as the OpenAI API key, and `https://kaeso.example.com/v1` under **Override OpenAI Base URL**.
3. Under **Add or search model**, choose **Add Custom Model** and add each model by its name in your project, one at a time.

Grok Build sends every request as Chat Completions, and Kaeso translates it for the model's provider.

Grok Build sends the names of Claude and Gemini models, such as `claude-opus-5-5`, to its own Anthropic and Google keys instead of your base URL. Give such a model an [alias](../console/aliases.md#create-an-alias), such as `opus-5.5`, and add the alias. When Grok Build sends the alias as its display name, `Opus 5.5`, Kaeso finds it too ([names as apps show them](../console/aliases.md#names-as-apps-show-them)).

## Set up the Grok Build TUI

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

## Set up OpenCode

[OpenCode](https://opencode.ai/docs/providers/) takes Kaeso as a provider. List chat models with an empty entry. OpenCode calls decision models in the System One format, which Kaeso serves at `/v1/systemone`, so mark each [decision model](../api/decisions.md) with `type: "decision"`:

```jsonc
{
  "$schema": "https://opencode.ai/config.json",
  "providers": {
    "kaeso": {
      "name": "Kaeso",
      "env": ["KAESO_API_KEY"],
      "package": "@opencode/ai/providers/openai-compatible",
      "settings": { "baseURL": "https://kaeso.example.com/v1" },
      "models": {
        "claude-sonnet-5-5": {},
        "jev-latest": {
          "type": "decision",
          "compatibility": { "mediaInput": "assets" },
        },
      },
    },
  },
}
```

The model's key is its name in your Kaeso project. `mediaInput: "assets"` makes OpenCode send images as System One assets, the form Kaeso reads; Kaeso places them where the model's provider takes them.

## Set up Gemini CLI

Gemini CLI speaks the Gemini API. First tell it to sign in with a key instead of a Google account, in `~/.gemini/settings.json` ([authentication](https://geminicli.com/docs/get-started/authentication)); otherwise a saved Google sign-in wins:

```json
{ "security": { "auth": { "selectedType": "gemini-api-key" } } }
```

Then set the base URL without a version, since Gemini CLI adds `/v1beta` itself, and choose the model with `-m`:

```bash
export GOOGLE_GEMINI_BASE_URL=https://kaeso.example.com
export GEMINI_API_KEY=sk-kso-…
gemini -m claude-sonnet-5-5
```

Gemini CLI sends `topK` with every request. Models without top-k sampling, such as GPT and DeepSeek, get the request without it, and the reply's `kaeso-left-out` header names it.

## Set up Qwen Code

[Qwen Code](https://github.com/QwenLM/qwen-code) speaks OpenAI Chat Completions. Choose OpenAI as its sign-in and the model with `-m`:

```bash
export OPENAI_BASE_URL=https://kaeso.example.com/v1
export OPENAI_API_KEY=sk-kso-…
qwen --auth-type openai -m claude-sonnet-5-5
```

## Set up other tools

Any tool that lets you set an OpenAI or Anthropic base URL works the same way:

| The tool speaks | Base URL | Send the key as |
| --- | --- | --- |
| OpenAI Chat Completions or Responses | `https://kaeso.example.com/v1` | The API key or a bearer token |
| Anthropic Messages | `https://kaeso.example.com` | The API key (`x-api-key`) or a bearer token |

Some tools need more than the base URL.

### Aider

Run [Aider](https://aider.chat/docs/llms/openai-compat.html) with `--model openai/<model>` and `OPENAI_API_BASE=https://kaeso.example.com/v1`, or with `--model anthropic/<model>` and `ANTHROPIC_API_BASE=https://kaeso.example.com`. Add `--no-show-model-warnings` for models Aider doesn't know; its token counts are its own estimates.

Before you switch a chat to a Claude model, run `/clear`. Aider sends the readable reasoning of models such as DeepSeek back as text, and Claude may refuse that conversation.

### Cline

Run `cline auth`, choose **Bring your own provider** and then **OpenAI Compatible**, and enter `https://kaeso.example.com/v1` as the base URL, the API key and the model ([Cline CLI](https://docs.cline.bot/cline-cli/overview)). Cline takes a base URL only for its OpenAI-compatible provider, so Claude models go through Chat Completions too.

In a script, `cline auth -p openai -k <key> -b https://kaeso.example.com/v1 -m <model>` does the same. Other users of the machine can read the key in the process list while it runs.

### Continue

Add a model with `provider: openai` and `apiBase: https://kaeso.example.com/v1`, or with `provider: anthropic` and `apiBase: https://kaeso.example.com/v1/` ([Continue providers](https://docs.continue.dev/customize/model-providers/top-level/openai)).

### Crush

Add a provider with `type: "openai-compat"` and `base_url: "https://kaeso.example.com/v1"`, or with `type: "anthropic"` and `https://kaeso.example.com` ([Crush custom providers](https://github.com/charmbracelet/crush#custom-providers)). Give each model a `context_window` and a `default_max_tokens`.

### GitHub Copilot CLI

Set `COPILOT_PROVIDER_BASE_URL=https://kaeso.example.com/v1`, `COPILOT_PROVIDER_API_KEY` and `COPILOT_MODEL` ([Copilot CLI models](https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-llm-models)). For Anthropic Messages, add `COPILOT_PROVIDER_TYPE=anthropic` with `https://kaeso.example.com`; for OpenAI Responses, `COPILOT_PROVIDER_WIRE_API=responses`. `COPILOT_OFFLINE=true` skips the GitHub sign-in.

### Goose

Set `OPENAI_HOST=https://kaeso.example.com`, without `/v1`: [Goose](https://goose-docs.ai/docs/getting-started/providers/) adds `v1/chat/completions` itself. For Anthropic Messages, set `ANTHROPIC_HOST` instead.

To resume a session with another model, pass `--provider` and `--model` to `goose run --resume`. Otherwise the session keeps its model.

### Kilo Code

Add a provider in `~/.config/kilo/kilo.json` with `npm: "@ai-sdk/openai-compatible"` and `options.baseURL: "https://kaeso.example.com/v1"`, or `@ai-sdk/anthropic` with the same base URL ([Kilo Code](https://kilo.ai/docs)). Its **Custom provider** dialog lists your project's models once you enter the base URL and key.

### Open WebUI

Set `OPENAI_API_BASE_URL=https://kaeso.example.com/v1` and `OPENAI_API_KEY` ([Open WebUI settings](https://docs.openwebui.com/reference/env-configuration)).

For its document search through Kaeso, also set `RAG_EMBEDDING_ENGINE=openai`, `RAG_OPENAI_API_BASE_URL=https://kaeso.example.com/v1` and `RAG_OPENAI_API_KEY`; it doesn't take the chat connection's. Name an embeddings model of the project in `RAG_EMBEDDING_MODEL`.

To attribute chats to each person, forward their OAuth access token from Open WebUI. Use the same OIDC issuer for both services and an API audience reserved for Kaeso.

1. In Kaeso, open the project’s **API keys**, then **Identity provider tokens**. Choose **Add token entry**, enter a name and the exact API audience, and copy the project header value. Set any shared model restrictions or limits, then turn on **Accept tokens**.
2. In [Open WebUI's connection settings](https://docs.openwebui.com/getting-started/quick-start/connect-a-provider/starting-with-openai-compatible/), select **OAuth** authentication and add the `x-kaeso-project` header. You can also configure it in the environment. Replace `<project-id>` and `<kaeso-api-scope>` with your values.

```dotenv
OPENAI_API_BASE_URL=https://kaeso.example.com/v1
OPENAI_API_KEY=
OPENAI_API_CONFIGS={"0":{"enable":true,"auth_type":"system_oauth","headers":{"x-kaeso-project":"<project-id>"}}}
OAUTH_SCOPES=openid email profile offline_access <kaeso-api-scope>
```

3. Sign in to Kaeso through SSO once before opening a chat. Kaeso matches the token’s issuer and subject to the linked account. Each person needs **Call models** in the project. Removed members lose access even if a token is still valid.

Open WebUI loads models with the person’s token. They see the models allowed by the project, member and entry. Title, tag and follow-up generation also count towards that person’s usage. Choose an inexpensive **Task Model** in Open WebUI if these tasks use a costly model.

Request `offline_access` where your provider uses it to issue refresh tokens. Without a refresh token, users must sign in again after expiry. Open WebUI can refresh within five minutes of expiry, so a lifetime of 15 minutes avoids refreshing on every request. Open WebUI API-key calls need a stored OAuth session for that user and depend on the Open WebUI version.

- Microsoft Entra ID issues access tokens for an exposed API scope. Request v2 access tokens on the API registration and use the exact tenant-specific issuer. Entra subjects can differ between app registrations. The access token must carry the same `sub` as Kaeso’s sign-in.
- Okta, Auth0, Keycloak and Authentik need an API or resource with the entry’s audience. Configure them to issue the same subject for access and sign-in tokens.
- Google’s opaque access tokens and organizations connected only through SAML do not support this setup.

Use the token for model listing, Chat Completions, embeddings or stateless Responses with `store: false`. Use a Kaeso API key for the Platform API, MCP portal and stored model jobs.

## Next steps

- [API keys](../console/api-keys.md): Limit a tool's key to the models it needs, or give it an expiry date.
- [Limits and budgets](../console/limits-and-budgets.md): Cap how many tokens or how much money a tool can spend.
- [Format translation](../concepts/format-translation.md): See what carries across when a tool calls another provider's model.
- [MCP server](../api/mcp.md): Let a coding tool manage your install, with the rights you choose.
