---
title: Promptfoo
description: Compare your project's models in Promptfoo evaluations.
---

[Promptfoo](https://www.promptfoo.dev/docs/intro/) calls Kaeso through its OpenAI provider. List each model you want to compare as a provider with Kaeso's base URL, and Promptfoo reads the key from `KAESO_API_KEY`:

```yaml
prompts:
  - "Answer in one short sentence: {{question}}"
providers:
  - id: openai:chat:claude-haiku-4-5
    config:
      apiBaseUrl: https://kaeso.example.com/v1
      apiKeyEnvar: KAESO_API_KEY
  - id: openai:chat:gpt-5-mini
    config:
      apiBaseUrl: https://kaeso.example.com/v1
      apiKeyEnvar: KAESO_API_KEY
tests:
  - vars:
      question: What is the capital of France?
    assert:
      - type: icontains
        value: Paris
```

Save it as `promptfooconfig.yaml` and run the evaluation:

```bash
npx promptfoo@latest eval
```

Promptfoo prints a table with each model's answer and whether it passed. `npx promptfoo@latest view` opens the results in the browser.

## Compare models across providers

The part after `openai:chat:` is the model's name in your project: an alias, `provider/model` or the model's id. Kaeso serves every model in OpenAI's format, so one config compares models of different providers side by side. Use an [alias](../concepts/alias-routes.md) to test a route as your apps will call it.

## Tag the evaluation's requests

Add a `kaeso-tags` header to each provider's `config` to tell an evaluation's requests apart from your apps' traffic:

```yaml
config:
  apiBaseUrl: https://kaeso.example.com/v1
  apiKeyEnvar: KAESO_API_KEY
  headers:
    kaeso-tags: eval-capitals
```

The [request logs](../console/request-logs.md#find-a-request) then find the evaluation's requests with the **Tag** filter. A tag has 1 to 64 lowercase letters, digits, `.`, `_`, `:` and `-`. Kaeso refuses any other tag with 400, and Promptfoo shows that error for each test.

## Next steps

- [Models and aliases](../console/models-and-aliases.md): Add the models you want to compare to the project's catalogue.
- [Evals](../console/evals.md): Score models on a dataset inside Kaeso instead.
- [Limits and budgets](../console/limits-and-budgets.md): Cap how much an evaluation key can spend.
