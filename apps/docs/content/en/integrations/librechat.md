---
title: LibreChat
description: Offer your project's models in LibreChat as a custom endpoint.
---

[LibreChat](https://www.librechat.ai/docs) takes Kaeso as a custom endpoint in its `librechat.yaml`. Put the key in LibreChat's `.env` as `KAESO_API_KEY`, then add the endpoint:

```yaml
version: 1.3.19
cache: true
endpoints:
  custom:
    - name: "Kaeso"
      apiKey: "${KAESO_API_KEY}"
      baseURL: "https://kaeso.example.com/v1"
      models:
        default: ["claude-haiku-4-5"]
        fetch: true
      titleConvo: true
      titleModel: "claude-haiku-4-5"
      modelDisplayLabel: "Kaeso"
```

Restart LibreChat. **Kaeso** shows in its model menu with every model the key may call. Replies stream as the model writes them, and LibreChat names each conversation with `titleModel`. With Docker, mount the file as [LibreChat's guide](https://www.librechat.ai/docs/configuration/librechat_yaml) describes.

## Choose the models

`fetch: true` lists the models from Kaeso's [`GET /v1/models`](../api/model-api.md#listing-models): the catalogue models the key may call, then the project's aliases. `default` is the list LibreChat shows when it can't fetch them.

To offer fewer models, limit the key to them when you [create it](../console/api-keys.md#create-a-key). Or set `fetch: false` and list the models in `default`.

## Find a chat in the logs

Each message is one request in your project's [request logs](../console/request-logs.md), with its model, tokens and cost. The titles LibreChat asks for are requests too, with `titleModel` as their model. Give LibreChat a key of its own so that its usage and limits stay apart from your other apps.

## Next steps

- [API keys](../console/api-keys.md): Create a key for LibreChat and limit it to the models it offers.
- [Limits and budgets](../console/limits-and-budgets.md): Cap how much LibreChat can spend.
- [Alias routes](../concepts/alias-routes.md): Offer one model name that falls back to another model when the first fails.
