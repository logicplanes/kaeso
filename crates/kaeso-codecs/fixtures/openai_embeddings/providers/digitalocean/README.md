# openai_embeddings / providers / digitalocean (DigitalOcean)

DigitalOcean, provider id `digitalocean`, base URL `https://inference.do-ai.run`, `POST /v1/embeddings` with `Authorization: Bearer` and a model access key. Reference: DigitalOcean's OpenAPI document, `embeddings_request.yml`, `embeddings_response.yml` and `embedding_data_item.yml` at commit `18ce77514a9f2b66d65d659de2fb78c07e9f8afc` (https://github.com/digitalocean/openapi), read on 2026-12-16.

| file | what it covers | provenance |
|---|---|---|
| `requests/hello-world-doc.json`, `responses/hello-world-doc.json` | one string to `qwen3-embedding-0.6b` with `encoding_format` and `user`; OpenAI's reply shape | doc (the request example; the reply from the schema's examples, its token counts written for the fixture) |
| `requests/recorded-two-strings.json`, `responses/recorded-two-strings.json` | two strings to `qwen3-embedding-0.6b`; 1,024 values each, cut to their first three | live, 2026-12-16 |
| `errors/recorded-invalid-api-key.json` | 401 `{"id": "Unauthorized", "message": "Unable to authenticate you" }` | live, without a key and with a made-up one |

The OpenAPI document says "Unknown fields in the request body are rejected" and has no `dimensions`. Live, DigitalOcean takes unknown fields without a word and answers `dimensions: 256` with 1,024 values, so Kaeso refuses `dimensions` before sending.
