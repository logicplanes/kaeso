---
title: Connect Gemini CLI
nav: Gemini CLI
description: Connect Gemini CLI to your install with a key instead of a Google account.
order: 5
---

Gemini CLI speaks the Gemini API, and Kaeso answers it with any model of your project. One command connects it:

```bash
kaeso setup gemini-cli --instance kaeso.example.com
```

## Set up in one command

`kaeso setup gemini-cli` makes a key for Gemini CLI and writes `GOOGLE_GEMINI_BASE_URL` and `GEMINI_API_KEY` to `~/.gemini/.env`, readable only by you, and the API key sign-in to `~/.gemini/settings.json` ([connect coding tools](../cli/setup.md)). Gemini CLI has no settings of a repository. `kaeso setup --undo` puts the files back.

## Set up by hand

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

## What Kaeso records

Every request names Gemini CLI and its version by its user agent. Gemini CLI sends no session, repository or branch. A [source](../sources/gemini-cli.md) can also count its requests and MCP tool calls.

When a limit refuses a request, the error names the limit and when it resets.

## Next steps

- [Connect coding tools](../cli/setup.md): See every file `kaeso setup` writes, and undo it.
- [Limits and budgets](../console/limits-and-budgets.md): Cap how many tokens or how much money a tool can spend.
- [Format translation](../concepts/format-translation.md): See what carries across when Gemini CLI calls another provider's model.
