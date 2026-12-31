---
title: Connect Codex
nav: Codex
description: Connect Codex to your install, give other models its editing tool and see its budget warnings.
order: 2
---

Codex speaks OpenAI Responses, and Kaeso answers it with any model of your project, Claude models included. One command connects it:

```bash
kaeso setup codex --instance kaeso.example.com
```

## Set up in one command

`kaeso setup codex` makes a key for Codex and writes `~/.codex/config.toml`: `model_provider = "kaeso"` and a `[model_providers.kaeso]` provider that asks `kaeso setup key codex` for its key, so the key stays in your system's credential store ([connect coding tools](../cli/setup.md)). `--no-web-search` also turns off Codex's web search; while a spend budget applies, Kaeso caps a search Codex sends without a cap at the project's setting ([a web search without a cap](../concepts/limits.md#a-web-search-without-a-cap)). `kaeso setup --undo` puts the file back.

## Set up by hand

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
> Kaeso stores no responses between turns. It refuses a request that asks the provider to store or continue a response (`store: true`, `previous_response_id`), and the error says so. A project can allow [responses stored at the provider](../console/organizations-and-projects.md#stored-responses) instead.

## Switch models in a thread

You can change the model in the middle of a thread, from GPT to Kimi, Claude or Grok and back. Two things stay with OpenAI's models, because OpenAI encrypts them:

- **A summary made by OpenAI.** When Codex compacts a thread at OpenAI itself, another model is told that an earlier part is missing. If the thread should go on elsewhere, switch the model first and then compact it, so that the new model writes a summary every model can read.
- **A GPT model's messages to its subagents.** If a GPT model starts a subagent on another model, that model can't read its task, and Kaeso refuses the request. Run such subagents on GPT models too, or let Codex pass on tasks in plain text. The setting applies to new threads:

  ```toml
  [features.multi_agent_v2]
  non_code_mode_only = false
  ```

  Once a subagent has finished its task, its thread goes on with any model.

If Kaeso refuses a request with `compaction_trigger`, Codex takes your provider for OpenAI, by its `name` or a setting. Let Codex have the model write the summaries:

```toml
[model_providers.kaeso.capabilities]
remote_compaction = "unsupported"
```

## Give other models the editing tool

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

## Web search in Codex

Models without web search, such as Mistral, get the request without it. Claude and Grok search only live, while Codex's default, `web_search = "cached"`, asks for OpenAI's cache of pages, so with that default they get no web search either. Set `web_search = "live"` to let them search.

## What Kaeso records

Codex names its session in `session-id`, each subagent's thread in `thread-id`, and the user's turn, the agent's name and the kind of request in `x-codex-turn-metadata`. Its turns show as user prompts in the request log ([follow a session](../console/request-logs.md#follow-a-session)).

With a [ChatGPT account](../console/provider-keys.md#sign-in-with-a-chatgpt-account) as the provider key, OpenAI finds a conversation's cached input by its session. Kaeso sends one derived from Codex's `session-id`, and passes on the `x-codex-turn-state` with which OpenAI keeps a turn's requests together. Codex gets it sealed, and it counts only for the same Kaeso key and the same account. There is nothing to set.

The same metadata names the repository Codex works in, by its `origin` remote, so Kaeso records it without any setting. Codex sends no branch.

## Budget warnings

Codex reads the usage headers Kaeso sends on every answer: `x-codex-primary-*` for the budget most used, and `x-codex-secondary-*` for the rate most used. It shows them below its prompt and warns at 75, 90 and 95 % used:

```text
Heads up, you have less than 25% of your daily limit left
```

When a budget refuses a request, Codex 0.178 and later show Kaeso's message, which names the limit and when it resets. Codex sends no output cap, so a request is also refused once the rest of a spend budget is below what the model could cost at most.

## Next steps

- [Connect coding tools](../cli/setup.md): See every file `kaeso setup` writes, and undo it.
- [Limits and budgets](../console/limits-and-budgets.md): Cap how many tokens or how much money Codex can spend.
- [Format translation](../concepts/format-translation.md): See what carries across when Codex calls another provider's model.
