# Fixtures: Hetzner (`hetzner`) on `openai_embeddings`

Hetzner Inference's embeddings, `POST https://inference.hetzner.com/v1/embeddings`, with `Authorization: Bearer` and an inference token. Source: https://docs.hetzner.com/ai/inference-api/api-usage/embeddings/, read 2026-12-23.

The `recorded-` files were recorded live on 2026-12-23 with an inference token, their ids and signatures zeroed and their times set to one value.

| File | What it covers | Provenance |
|---|---|---|
| `requests/recorded-base64.json`, `responses/recorded-base64.json` | one text on `BAAI/bge-m3` as base64, 1,024 dimensions | live |
| `errors/recorded-dimensions.json` | 400 for `dimensions`: the model's size is fixed | live |
| `errors/recorded-context-length.json` | 400 for a text above 8,192 tokens | live |
| `plain/recorded-chat-model-404.txt` | a chat model on this path, as plain text | live |
