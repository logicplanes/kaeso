---
title: Connect Claude Code
nav: Claude Code
description: Connect Claude Code to your install, with any model of your project behind it.
order: 1
---

Claude Code speaks Anthropic Messages, and Kaeso answers it with any model of your project. One command connects it:

```bash
kaeso setup claude-code --instance kaeso.example.com
```

## Set up in one command

`kaeso setup claude-code` makes a key for Claude Code and writes `~/.claude/settings.json`: the base URL, model discovery, a key command, the repository helper and a status line with Kaeso's budget ([connect coding tools](../cli/setup.md)). Claude Code asks `kaeso setup key claude-code` for its key, so the key stays in your system's credential store. `kaeso setup --undo` puts the file back.

## Set up by hand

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

## Other models behind Claude Code

- **Pre-release fields.** With an OpenAI model, Claude Code may send pre-release Anthropic fields that Kaeso can't translate, and Kaeso answers with an error that names them. For context editing and task budgets the error also names the beta value, and Claude Code sends the request again without it. For the other fields, add `"CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS": "1"` to `env` to leave them out.
- **Web search.** Claude Code's `WebSearch` uses the web search of GPT and Grok models. Models served through Chat Completions, such as Mistral, have no web search, so they answer without searching.
- **Cost.** Claude Code prices tokens with its own table of Claude prices, so its `/cost` and `total_cost_usd` are wrong for other models. Where request logs are on, they show the cost Kaeso works out from the model's prices ([request logs](../console/request-logs.md)).

## What Kaeso records

Claude Code names its session and subagents in the `x-claude-code-session-id` and `x-claude-code-agent-id` headers of every request, and with `CLAUDE_CODE_GATEWAY_HINT_HEADERS` set to `1` also the user prompt and the kind of each request. The request log shows a session's prompts and agents on one time axis ([follow a session](../console/request-logs.md#follow-a-session)).

With `kaeso setup`, Claude Code also sends the repository and branch it works in. Its `customHeadersHelper` setting runs `kaeso setup headers --parent` every five minutes, so the branch follows `git checkout`. Claude Code reads that setting only from your own and the administrator's settings.

## Budget warnings

Claude Code shows a refusal by a Kaeso limit as it comes, with the limit and when it resets, and doesn't retry it:

```text
API Error: Request rejected (429) · Budget used up: this key's daily request budget of 20 requests; it resets at …
```

Claude Code reads usage headers only for its own subscription and gateway sign-ins, never with an API key or `apiKeyHelper`. Kaeso's budget shows in its status line instead: `kaeso setup` adds one that reads `Kaeso · 78 % of today's $50 · resets 00:00`, turns yellow at 75 % and red at 95 %, and keeps a status line you already have, showing Kaeso's budget after it when you agree in the terminal or pass `--chain-status-line` ([budget in Claude Code's status line](../cli/setup.md#budget-in-claude-codes-status-line)).

## Model list

With `CLAUDE_CODE_ENABLE_GATEWAY_MODEL_DISCOVERY` set to `1`, which `kaeso setup` sets, Claude Code fills its `/model` picker from your install's list of models. It offers the project's models the key may call, without retired ones ([model lists](index.md#model-lists)).

## Next steps

- [Connect coding tools](../cli/setup.md): See every file `kaeso setup` writes, and undo it.
- [Limits and budgets](../console/limits-and-budgets.md): Cap how many tokens or how much money Claude Code can spend.
- [Format translation](../concepts/format-translation.md): See what carries across when Claude Code calls another provider's model.
