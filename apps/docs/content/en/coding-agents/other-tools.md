---
title: Other tools
description: Connect Qwen Code, Aider, Cline, Continue, Crush, Copilot CLI, Goose, Kilo Code and other tools to your install.
order: 6
---

Connect any tool that lets you set an OpenAI or Anthropic base URL works the same way:

| The tool speaks | Base URL | Send the key as |
| --- | --- | --- |
| OpenAI Chat Completions or Responses | `https://kaeso.example.com/v1` | The API key or a bearer token |
| Anthropic Messages | `https://kaeso.example.com` | The API key (`x-api-key`) or a bearer token |

Some tools need more than the base URL. When a limit refuses a request, every tool gets an error that names the limit and when it resets.

## Qwen Code

[Qwen Code](https://github.com/QwenLM/qwen-code) speaks OpenAI Chat Completions. Choose OpenAI as its sign-in and the model with `-m`:

```bash
export OPENAI_BASE_URL=https://kaeso.example.com/v1
export OPENAI_API_KEY=sk-kso-…
qwen --auth-type openai -m claude-sonnet-5-5
```

## Aider

Run [Aider](https://aider.chat/docs/llms/openai-compat.html) with `--model openai/<model>` and `OPENAI_API_BASE=https://kaeso.example.com/v1`, or with `--model anthropic/<model>` and `ANTHROPIC_API_BASE=https://kaeso.example.com`. Add `--no-show-model-warnings` for models Aider doesn't know; its token counts are its own estimates.

Before you switch a chat to a Claude model, run `/clear`. Aider sends the readable reasoning of models such as DeepSeek back as text, and Claude may refuse that conversation.

## Cline

Run `cline auth`, choose **Bring your own provider** and then **OpenAI Compatible**, and enter `https://kaeso.example.com/v1` as the base URL, the API key and the model ([Cline CLI](https://docs.cline.bot/cline-cli/overview)). Cline takes a base URL only for its OpenAI-compatible provider, so Claude models go through Chat Completions too.

In a script, `cline auth -p openai -k <key> -b https://kaeso.example.com/v1 -m <model>` does the same. Other users of the machine can read the key in the process list while it runs.

## Continue

Add a model with `provider: openai` and `apiBase: https://kaeso.example.com/v1`, or with `provider: anthropic` and `apiBase: https://kaeso.example.com/v1/` ([Continue providers](https://docs.continue.dev/customize/model-providers/top-level/openai)).

## Crush

Add a provider with `type: "openai-compat"` and `base_url: "https://kaeso.example.com/v1"`, or with `type: "anthropic"` and `https://kaeso.example.com` ([Crush custom providers](https://github.com/charmbracelet/crush#custom-providers)). Give each model a `context_window` and a `default_max_tokens`.

## GitHub Copilot CLI

Set `COPILOT_PROVIDER_BASE_URL=https://kaeso.example.com/v1`, `COPILOT_PROVIDER_API_KEY` and `COPILOT_MODEL` ([Copilot CLI models](https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-llm-models)). For Anthropic Messages, add `COPILOT_PROVIDER_TYPE=anthropic` with `https://kaeso.example.com`; for OpenAI Responses, `COPILOT_PROVIDER_WIRE_API=responses`. `COPILOT_OFFLINE=true` skips the GitHub sign-in.

## Goose

Set `OPENAI_HOST=https://kaeso.example.com`, without `/v1`: [Goose](https://goose-docs.ai/docs/getting-started/providers/) adds `v1/chat/completions` itself. For Anthropic Messages, set `ANTHROPIC_HOST` instead.

To resume a session with another model, pass `--provider` and `--model` to `goose run --resume`. Otherwise the session keeps its model.

## Kilo Code

Add a provider in `~/.config/kilo/kilo.json` with `npm: "@ai-sdk/openai-compatible"` and `options.baseURL: "https://kaeso.example.com/v1"`, or `@ai-sdk/anthropic` with the same base URL ([Kilo Code](https://kilo.ai/docs)). Its **Custom provider** dialog lists your project's models once you enter the base URL and key.

## Next steps

- [API keys](../console/api-keys.md): Limit a tool's key to the models it needs, or give it an expiry date.
- [Limits and budgets](../console/limits-and-budgets.md): Cap how many tokens or how much money a tool can spend.
- [Format translation](../concepts/format-translation.md): See what carries across when a tool calls another provider's model.
