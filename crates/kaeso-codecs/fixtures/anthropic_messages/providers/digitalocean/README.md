# anthropic_messages / providers / digitalocean

DigitalOcean (`digitalocean`), `POST https://inference.do-ai.run/v1/messages` with `Authorization: Bearer` and a model access key, recorded live on 2026-12-16. Kaeso sends an Anthropic app's request there as it came for the Claude models (`anthropic-*`), which DigitalOcean documents for Claude Code (https://docs.digitalocean.com/products/inference/how-to/use-messages-api/); the other models go through Chat Completions.

| file | what it covers | provenance |
|---|---|---|
| `requests/recorded-glm.json`, `responses/recorded-glm.json` | `glm-5.3-flash` on the Messages API: a `thinking` block without a signature, Anthropic's usage with `cache_creation`, and the Chat Completions id it came from, zeroed | live |
