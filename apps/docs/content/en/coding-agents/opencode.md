---
title: Connect OpenCode
nav: OpenCode
description: Connect OpenCode to your install with your project's models.
order: 4
---

OpenCode takes Kaeso as an OpenAI-compatible provider, with the models of your project. One command connects it:

```bash
kaeso setup opencode --instance kaeso.example.com
```

## Set up in one command

`kaeso setup opencode` makes a key for OpenCode and writes `~/.config/opencode/opencode.json`: a `kaeso` provider with the project's chat models, and the key read through `{file:…}` from a file only you can read ([connect coding tools](../cli/setup.md)). It uses the `provider` form, with `npm` and `options`, which OpenCode 1 and 2 both read. It also writes the plugin `plugin/kaeso-repository.js` beside it, which names your repository and branch. `kaeso setup --undo` puts the files back.

## Set up by hand

[OpenCode](https://opencode.ai/docs/providers/) takes Kaeso as a provider. The example uses OpenCode 2's own form, `providers` with `package` and `settings`, which also marks decision models. List chat models with an empty entry. OpenCode calls decision models in the System One format, which Kaeso serves at `/v1/systemone`, so mark each [decision model](../api/decisions.md) with `type: "decision"`:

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

## What Kaeso records

OpenCode names its session in `x-opencode-session-id`. A subagent's session also names the session that started it, in `x-opencode-parent-session-id`, so a subagent's requests show as an agent of that session ([follow a session](../console/request-logs.md#follow-a-session)).

OpenCode 1 loads the plugin `kaeso setup` writes, which runs `kaeso setup headers` at most once a minute and adds the repository and branch only to requests for the `kaeso` provider. OpenCode 2 doesn't load it.

## Budget warnings

OpenCode shows a refusal by a Kaeso limit with its message, which names the limit and when it resets:

```text
Error: Budget used up: this key's daily request budget of 20 requests; it resets at …
```

OpenCode shows no limit headers, so it doesn't warn before the refusal.

## Model list

OpenCode lists the models of its settings, not your install's list. `kaeso setup` writes the project's chat models the key may call, and makes the first one OpenCode's model if you have none. Run it again after the project's models change.

## Next steps

- [Connect coding tools](../cli/setup.md): See every file `kaeso setup` writes, and undo it.
- [Limits and budgets](../console/limits-and-budgets.md): Cap how many tokens or how much money a tool can spend.
- [Decisions API](../api/decisions.md): See how Kaeso serves decision models in the System One format.
