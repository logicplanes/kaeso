---
title: OpenAI Embeddings
description: How every field of the OpenAI Embeddings format maps to KPP and back.
order: 8
---

Look up any field of the OpenAI Embeddings format here: where it goes in KPP and the source of its mapping. Check it before you change how the codec reads or writes that field.

- **Codec:** `kaeso_codecs::openai_embeddings::OpenAiEmbeddings` (`crates/kaeso-codecs/src/openai_embeddings/`)
- **Endpoints:** `POST /v1/embeddings`, and the [models](#models) endpoints shared by every OpenAI codec
- **Fixtures:** `crates/kaeso-codecs/fixtures/openai_embeddings/`

**Sources.** The OpenAI OpenAPI spec at commit `e95c0fe615f45a19e8878af923a729948445a6bd` (`CreateEmbeddingRequest`, `CreateEmbeddingResponse`, `Embedding`, `ErrorResponse`), the [create reference](https://developers.openai.com/api/reference/resources/embeddings/methods/create) and the [error codes guide](https://developers.openai.com/api/docs/guides/error-codes).

## How to read the tables

- **typed**: a typed KPP field.
- **extras**: `Extras::fields`, bound to `openai_embeddings`; another dialect refuses them ([extras](cross-format.md#extras)).
- **form**: a codec-private `Extras::form` marker; `verbatim` keeps `null` spellings of declared keys.

## Request: `CreateEmbeddingRequest`

| Wire field | KPP | Notes |
|---|---|---|
| `model` | `EmbedRequest.model` typed | Required. |
| `input` string | `input = [EmbedInput::Text]` typed | The canonical spelling for one text. |
| `input` array of strings | `EmbedInput::Text` per string typed | One-element array: form `input: "array"`. |
| `input` array of token ids | `input = [EmbedInput::Tokens]` typed | The canonical spelling for one token array. |
| `input` array of token-id arrays | `EmbedInput::Tokens` per array typed | One-element array: form `input: "nested"`. |
| `input` empty array | `input = []` | Invalid for the API (`minItems: 1`); `EmbedRequest::validate()`, which the gateway runs after decoding, refuses it with `InvalidRequest`. |
| `input` any other shape (numbers that are not `u32`, mixed arrays) | `InvalidRequest` | |
| `encoding_format` `float`, `base64` or absent | `encoding` `Float`, `Base64` or `Float` typed | Explicit `float`: form `encoding_format: "float"`. Other values: `InvalidRequest`, because KPP has no place for them. |
| `dimensions` | `dimensions` typed | |
| `user` | `user` typed | |
| `null` values | form (`verbatim`) | |
| unknown keys | extras | A key that starts with `header:` or contains `.` can't be carried: `InvalidRequest` (`` the field `…` has a name Kaeso cannot carry; remove it ``). |
| header `openai-beta` | extras `header:openai-beta` | Forwarded to Embeddings only. |

The spec allows 1 to 2,048 inputs and at most 8,192 tokens per input. The codec does not enforce these limits, and the provider answers with its own 400 when they are exceeded.

`decode_request` refuses generation and token-count requests (`generation request`). `check()` refuses them too, and also requests that mix text and token inputs (`mixed text and token inputs`) and everything `cross::check_foreign` refuses, such as extras of other dialects ([requests](cross-format.md#requests)).

## Response: `CreateEmbeddingResponse`

| Wire field | KPP | Notes |
|---|---|---|
| `object` (`list`) | none | Another value: form `object`. |
| `model` | `EmbedResponse.model` typed | |
| `data[].index` | `Embedding.index` typed | |
| `data[].embedding` array of numbers | `EmbeddingVector::Float` (`f64`, printed back identically) typed | |
| `data[].embedding` string | `EmbeddingVector::Base64` (as received) typed | When the provider answered in the other encoding, replies are converted to the app's `encoding_format`, taken from `EncodeCtx::request`: floats become base64 of little-endian `f32`, and base64 becomes floats printed in their shortest `f32` form. Base64 that is not a whole number of `f32` values can't be converted: `ProviderError`. Without the app's request in `EncodeCtx`, vectors stay as received. |
| `data[].object` (`embedding`) | none | Another value: form `object` on the embedding. Unknown keys: extras of the embedding. |
| `usage.prompt_tokens` | `usage.input_tokens` typed | The usage object is kept in `usage.raw`. |
| `usage.total_tokens` | derived | Written as `prompt_tokens`, since embeddings have no output tokens; the raw usage object of this dialect wins. |
| `usage` `null` | form (`verbatim`) | |
| `usage` absent | form `no_usage` | No usage object is invented when the provider sent none. |
| unknown keys | extras | A key that starts with `header:` or contains `.` can't be carried: `ProviderError`. |

Generation replies cannot be written in this format, and a provider's reply is read only for an embeddings request (both `Unsupported`, `generation response`).

## Streaming

The endpoint does not stream. The stream encoder returns `Unsupported` (`streaming`) for every event; the stream decoder reports one `StreamEvent::Error` with `Unsupported` (`streaming`) and then nothing.

## Errors

Errors use the OpenAI error shape `{"error": {message, type, param, code, misalignment}}`. `misalignment`, when present, is kept in `KppError.raw` with the whole body and sent again unchanged to OpenAI Embeddings and Responses apps. Decoding and encoding follow the same tables as [the errors of OpenAI Responses](openai-responses.md#errors-errorresponse), and the implementation is shared with the Responses codec. Errors decoded here carry the origin `openai_embeddings`.

## Models

`GET /v1/models` and `GET /v1/models/{model}` use the same shape in every OpenAI API. This codec encodes and decodes it with the shared implementation described under [OpenAI model listings](openai-models.md), with the fixtures in `fixtures/openai_chat/models/`. Decoded extras carry the origin `openai_embeddings`.

## Providers that use this format

Providers other than OpenAI that serve Embeddings record into `fixtures/openai_embeddings/providers/<id>/` ([fixtures](fixtures.md)).

### Together AI

Sources: Together AI's [OpenAI compatibility](https://docs.together.ai/docs/inference/openai-compatibility) (`embeddings.create` is `POST /v1/embeddings`) and [serverless models](https://docs.together.ai/docs/serverless-models), read 2026-10-19, and `fixtures/openai_embeddings/providers/togetherai/`. Together AI serves embedding models only on dedicated endpoints; a key without one gets a 400 `model_not_available`. Its reply has no `usage`, which this codec reads already.

### OpenRouter

Source: OpenRouter's [embeddings reference](https://openrouter.ai/docs/api_reference/embeddings), read 2026-10-19, and the live recordings in `fixtures/openai_embeddings/providers/openrouter/`, with `nvidia/nemotron-3-embed-1b:free`. The reply's `model` names the served model, not the requested id; `usage.cost`, `usage.is_byok`, `usage.cost_details` and the top-level `provider` and `id` stay in extras and round-trip unchanged. An error from the upstream provider comes as a 400 whose `message` holds that provider's error body as text.

### OrcaRouter

Source: OrcaRouter's [OpenAI compatibility](https://docs.orcarouter.ai/native-formats/openai-compat.md) page, read 2026-12-28. `POST /v1/embeddings` serves OpenAI's and Google's embeddings models under ids such as `openai/text-embedding-3-small`. No reply is recorded: none of these models is free. Its replies never carry `cost_usd`, so Kaeso prices them from the catalogue.

### Mistral

Sources: Mistral's [API reference](https://docs.mistral.ai/api/) (`EmbeddingRequest`, `EmbeddingResponse`), read 2026-10-19, and the live recordings in `fixtures/openai_embeddings/providers/mistral/`, with `mistral-embed`. Mistral takes `encoding_format: base64` but answers with floats; for an app that asked for base64 the codec encodes them as base64. Mistral refuses OpenAI's `dimensions` and token-id input with a 422, and `output_dimension` on `mistral-embed` with a 400. Those error bodies have no `error` object, so apps get an OpenAI error with Mistral's message when the body has one as a string, and one that quotes the body otherwise.

### Vercel

Sources: Vercel's [embeddings](https://vercel.com/docs/ai-gateway/sdks-and-apis/openai-chat-completions/embeddings) page, read 2026-10-29, and the live recordings in `fixtures/openai_embeddings/providers/vercel/`, with `google/gemini-embedding-001` and `dimensions: 8`. A Vercel model is an embeddings model when KPMR gives it the kind `embedding`, as Vercel's listing does. The reply's `providerMetadata` (routing and cost) stays in extras and round-trips unchanged. A free-tier account may not call some embedding models, such as `openai/text-embedding-3-small`, which answer 403.

### Cohere

Sources: Cohere's [Compatibility API](https://docs.cohere.com/docs/compatibility-api) page, read 2026-10-30, and the live recordings in `fixtures/openai_embeddings/providers/cohere/`, with `embed-english-light-v3.0` and `embed-v4.0`. Cohere takes `encoding_format` `float` and `base64` and answers in the format asked. Its page lists `dimensions` as unsupported, but `embed-v4.0` honours it (`responses/recorded-embed-dimensions`, 256 floats); the v3 models refuse it with a 400. Token-id input is refused with a 422. Cohere's error bodies are `{"id", "message"}`, so apps get an OpenAI error with Cohere's message. KPMR lists no Cohere Embed model, so they are added as custom models that send as Embeddings.

### QwenCloud

Sources: Alibaba Cloud Model Studio's (now QwenCloud's) [embedding](https://www.alibabacloud.com/help/en/model-studio/embedding) page, read 2026-10-30, and the live recordings in `fixtures/openai_embeddings/providers/alibaba/`, with `text-embedding-v4` and `text-embedding-v3` in the international (Singapore) region. QwenCloud takes `encoding_format` `float` and `base64` and answers in the format asked, and `dimensions` from the sizes each model lists (`responses/recorded-embed-dimensions`, 256 floats); another size gets 400 naming them. A batch takes at most 10 inputs; 11 get 400 (`errors/recorded-embed-batch-eleven`). Token-id input gets 400, and a generation model 404. Replies carry a top-level `id`, which stays in extras. KPMR lists no QwenCloud embeddings model, so they are added as custom models that send as Embeddings.

### Azure

Sources: Azure's [embeddings guide](https://learn.microsoft.com/en-us/azure/foundry/openai/how-to/embeddings) and its v1 OpenAPI document (`CreateEmbeddingRequest`), read 2026-11-14, and `fixtures/openai_embeddings/providers/azure/`, with the guide's request and the error answered live with a made-up key. Embeddings go to each key's `{endpoint}/openai/v1/embeddings` with OpenAI's body (`input`, `model`, `dimensions`, `encoding_format`, `user`); `model` is the deployment's name, the model's `upstream_model` when it has one. The guide's reply is abridged, so no reply fixture is built from it.

### DeepInfra

Sources: DeepInfra's [OpenAPI document](https://api.deepinfra.com/openapi.json) (`OpenAIEmbeddingsIn`) and its [embeddings guide](https://docs.deepinfra.com/apis/embeddings.md), read 2026-11-14, and `fixtures/openai_embeddings/providers/deepinfra/`, built from them, with the error answered live without a valid key. DeepInfra's embeddings models, such as `BAAI/bge-m3` and `Qwen/Qwen3-Embedding-8B`, take `encoding_format` and `dimensions` from 32 up, padding a vector beyond the model's size with zeros. DeepInfra's own `input_type` and `task` stay in extras, and the content-part lists of its multimodal models go as written from an OpenAI Embeddings app.

### DigitalOcean

Sources: DigitalOcean's [OpenAPI document](https://github.com/digitalocean/openapi) (`embeddings_request.yml`) at `18ce775` and its [embeddings guide](https://docs.digitalocean.com/products/inference/how-to/generate-vector-embeddings/), read 2026-12-16, and `fixtures/openai_embeddings/providers/digitalocean/`, recorded live. The models are the knowledge base embeddings models, such as `qwen3-embedding-0.6b`, `bge-m3` and `e5-large-v2`, which take `input`, `encoding_format` and `user`. The document says unknown fields are refused, yet DigitalOcean takes them without a word and answers `dimensions: 256` with all 1,024 values, so the profile refuses `dimensions` (`without_dimensions()`).

### Fireworks AI

Sources: Fireworks' [create embeddings](https://docs.fireworks.ai/api-reference/creates-an-embedding-vector-representing-the-input-text) reference and [embeddings guide](https://docs.fireworks.ai/guides/querying-embeddings-models), read 2026-11-09, and `fixtures/openai_embeddings/providers/fireworks-ai/`, built from them, with the error answered live without a valid key. The serverless models are `qwen3-embedding-8b` (`fireworks/qwen3-embedding-8b`) and older models under their Hugging Face ids, such as `nomic-ai/nomic-embed-text-v1.5`; only resizable ones take `dimensions`. Fireworks' own `prompt_template`, `normalize` and `return_logits` stay request extras. Its schema has no `encoding_format`, so the codec encodes floats as base64 for an app that asks for it.

### Hetzner

Sources: Hetzner's [embeddings guide](https://docs.hetzner.com/ai/inference-api/api-usage/embeddings/), read 2026-12-23, and `fixtures/openai_embeddings/providers/hetzner/`, recorded live. `BAAI/bge-m3` takes texts and token ids, one or many, and `encoding_format`. Its 1,024 dimensions are fixed: `dimensions` gets a 400 that says so (`errors/recorded-dimensions`), so it is sent as the app wrote it. A text above 8,192 tokens gets vLLM's context-window error, and a chat model here a plain `route not found`.

### Nebius Token Factory

Sources: Nebius' [create embeddings](https://docs.tokenfactory.nebius.com/api-reference/inference/create-embeddings) reference, read 2026-11-09, and `fixtures/openai_embeddings/providers/nebius/`, built from it, with the error answered live without a valid key. Nebius' embeddings model is `Qwen/Qwen3-Embedding-8B`. It takes `encoding_format` and `dimensions`, and every reply carries `service_tier`, which stays in extras.

### Novita AI

Sources: Novita AI's [create embeddings](https://docs.novita.ai/api-reference/model-apis-llm-create-embeddings.md) reference, read 2026-11-14, and `fixtures/openai_embeddings/providers/novita-ai/`, built from it, with the error answered live without a key. Its embeddings models `baai/bge-m3` and `qwen/qwen3-embedding-8b` take `input`, `model` and `encoding_format` (`float` or `base64`); the reference names no `dimensions`, so Kaeso refuses it (`without_dimensions()`) rather than return vectors of the model's full size. Novita AI's errors come in its own `{"code", "reason", "message", "metadata"}` and reach apps in OpenAI's shape with Novita AI's message.

### Scaleway

Sources: Scaleway's [Generative APIs reference](https://www.scaleway.com/en/developers/api/generative-apis/) (`CreateEmbeddingResponse`), read 2026-11-09, and `fixtures/openai_embeddings/providers/scaleway/`, built from it, with the error answered live without a valid key. The serverless models are `bge-multilingual-gemma2` and `qwen3-embedding-8b`. Replies add `id`, `created` and `usage.completion_tokens: 0`, which stay in extras. `dimensions` takes only a model's largest size, so Scaleway answers other values itself.

### NVIDIA

Sources: NVIDIA's embeddings references, such as [`nvidia/nv-embedqa-e5-v5`](https://docs.api.nvidia.com/nim/reference/nvidia-nv-embedqa-e5-v5-infer), read 2026-11-10, and `fixtures/openai_embeddings/providers/nvidia/`, built from them, with the error answered live without a valid key. Its models include `nvidia/nemotron-3.5-embed-1b` and `nvidia/nv-embedqa-e5-v5`. Requests take `input_type`, `query` or `passage`, which the retrieval models require, and `truncate`, `NONE`, `START` or `END`; both stay in extras and go as written. NVIDIA's errors are problem documents, which apps get in OpenAI's shape with NVIDIA's body in the message.

### SiliconFlow

Sources: SiliconFlow's [create embeddings](https://docs.siliconflow.com/en/api-reference/embeddings/create-embeddings) reference, read 2026-11-10, and `fixtures/openai_embeddings/providers/siliconflow/`, built from it, with the error answered live without a valid key. Its models include `Qwen/Qwen3-Embedding-8B`, `-4B` and `-0.6B` and `BAAI/bge-m3`. Only the Qwen3 models take `dimensions`, and a request takes at most 32 strings. Replies carry `usage.completion_tokens: 0`, which stays in extras. SiliconFlow's errors have no `error` object; apps get them in OpenAI's shape with SiliconFlow's message.

### Cloudflare AI Gateway

Sources: Workers AI's [OpenAI compatibility](https://developers.cloudflare.com/workers-ai/configuration/open-ai-compatibility/) page and [model pages](https://developers.cloudflare.com/workers-ai/models/), read 2026-11-14, which show the request but no reply, and `fixtures/openai_embeddings/providers/cloudflare-ai-gateway/`, recorded live. Kaeso sends the request to `/client/v4/accounts/{account_id}/ai/v1/embeddings`, the key's account in place of `/v1`, with the key's gateway header when it names one. The reply has `object`, `data` and `model` and no `usage`, so Kaeso estimates the request's tokens. Workers AI ignores `dimensions` and answers the model's full size, so the provider's embeddings profile refuses it (`without_dimensions()`); it answers `encoding_format: "base64"` with floats, which the codec gives the app in the encoding it asked for. `@cf/google/embeddinggemma-2` answers this path 400 even with `input`, so Kaeso leaves it out of the catalogue it reads from KPMR.

### Upstage

Sources: Upstage's [embeddings reference](https://console.upstage.ai/api/embeddings) and [embeddings guide](https://console.upstage.ai/docs/capabilities/embed), read 2026-11-14, and `fixtures/openai_embeddings/providers/upstage/`, built from them, with the error answered live without a valid key. Its models are `solar-embedding-2-query` and `solar-embedding-2-passage`, and the Solar Embedding 1 aliases `embedding-query` and `embedding-passage`, which end on 2026-12-31. Queries and passages are separate models with 1,024-dimensional, normalized vectors. A request takes at most 100 strings. The reference documents no `dimensions`, `encoding_format` or `user`; Kaeso refuses `dimensions` (`without_dimensions()`), since every vector has the model's full size.

### IONOS AI Model Hub

Sources: IONOS's [create embeddings](https://docs.ionos.com/cloud/api-reference/ai/ai-model-hub/embeddings/create-embeddings) reference and the [BGE M3](https://docs.ionos.com/cloud/ai/ai-model-hub/models/embedding-models/bge-m3) model page, read 2026-11-14, and `fixtures/openai_embeddings/providers/ionos/`, built from them, with the error answered live without a valid token. IONOS's embeddings models, such as `BAAI/bge-m3` and `Qwen/Qwen3-VL-Embedding-8B`, take `encoding_format`, a model-specific `dimensions`, which IONOS answers with 400 itself when a model doesn't take it, and `user`. Errors come in IONOS's own `messages` shape, which apps get in OpenAI's shape with IONOS's message.

### OVHcloud AI Endpoints

Sources: the [OpenAPI document](https://oai.endpoints.kepler.ai.cloud.ovh.net/doc/bge-m3/openapi.json) of `bge-m3` (`EmbeddingParameters`), read 2026-11-14, and `fixtures/openai_embeddings/providers/ovhcloud/`, recorded live without a key, the error with a made-up key. OVHcloud's embeddings models are `bge-m3`, `Qwen3-Embedding-8B` and `bge-multilingual-gemma2`, which OVHcloud ends on 2027-01-21. They take `encoding_format` `float` or `base64`; `Qwen3-Embedding-8B` takes `dimensions` from 32 to 4096 (`responses/recorded-qwen3-dims`, 32 values each), and `bge-m3`, whose size is fixed, answers it with 400 (`errors/recorded-bge-m3-dimensions`), so the field goes as written. Replies carry no `id`. A wrong key gets 403 with a bare `message`, which Kaeso reports as a refused key.

### Tencent TokenHub

Sources: TokenHub's [embeddings](https://cloud.tencent.com/document/product/1823/133515) page, read 2026-11-14, and `fixtures/openai_embeddings/providers/tencent-tokenhub/`, built from it, with the error answered live without a valid key. Its text models `kinfra-text-embedding-0.6b` (1024 dimensions) and `kinfra-text-embedding-4b` (2560) serve `/v1/embeddings` with up to 2000 characters per text; their size is fixed, so the provider's embeddings profile refuses `dimensions` (`without_dimensions()`), and the page documents only `float` vectors. Replies add `usage.prompt_tokens_details` with text, image and video tokens, which stay in raw usage. The multimodal `kinfra-vl-embedding-*` answer at `/v1/embeddings/multimodal` with one vector for all inputs and aren't used.

### Venice

Sources: Venice's [OpenAPI document](https://docs.venice.ai/swagger.yaml) and [embeddings guide](https://docs.venice.ai/guides/features/embeddings), read 2026-11-14, and `fixtures/openai_embeddings/providers/venice/`: a reply another project's recorded tests publish, its vectors cut to three values, and the key error answered live without a valid key. Venice's nine embeddings models serve `/v1/embeddings`. `dimensions` works only on the models that take custom dimensions, such as `text-embedding-qwen3-8b` and `text-embedding-3-large`; Venice refuses it on the others itself, as it refuses fields it doesn't know and token arrays as input. Errors come as `{"error": "<text>"}` and reach apps in OpenAI's shape with the kind of their status.


### Jina AI

Sources: Jina AI's [OpenAPI document](https://api.jina.ai/openapi.json) (`info.version` `2026.10.13.1624`: `EmbeddingsV3Request`, `EmbeddingsV5Request`, `EmbeddingResponse`, `ErrorResponse`) and [API reference](https://docs.jina.ai/api.md), read 2026-11-14, and `fixtures/openai_embeddings/providers/jina/`: requests from the document's examples, replies built from its schema, the refused-key errors answered live and the public model listing. Jina AI's profile (`EmbeddingsProfile::JINA`) writes `encoding_format` as `embedding_type` (`with_encoding_as`) and refuses an app that sets both, and refuses `user` (`without_user()`) and token ids as input (`without_token_inputs()`), which no Jina schema has; Jina checks the key before the body, so whether it would refuse them itself couldn't be recorded. `dimensions` keeps its name. `task`, `normalized`, `truncate`, `late_chunking` and the other fields of Jina's schemas are extras, sent as written. Jina's object inputs, such as `{"image"}`, aren't valid OpenAI input and are refused by this codec. `usage.prompt_tokens` is read; for text it equals `total_tokens`. Errors come as `{"detail", "code", "request_id"}`; the codec reads `detail` as the message and lets `code` set the kind where it says more than the status, so `AUTHZ_INSUFFICIENT_BALANCE` (403) is a billing error. Listing ids carry `jina-ai/`, which requests leave out, so the listing is partial.

### Voyage AI

Sources: MongoDB's [OpenAPI document](https://www.mongodb.com/docs/api/doc/atlas-embedding-and-reranking-api.json) of the Atlas Embedding and Reranking API (version 1.1, `/embeddings`) and Voyage AI's [error codes](https://docs.voyageai.com/docs/error-codes), read 2026-11-14, and `fixtures/openai_embeddings/providers/voyage/`: the request and reply Anthropic's [embeddings guide](https://platform.claude.com/docs/en/build-with-claude/embeddings) publishes, its vectors cut to the two values shown, a base64 reply built from the schema, and errors answered live without a valid key. Voyage AI refuses every field it doesn't know with a 400, so its profile (`EmbeddingsProfile::VOYAGE`) writes `dimensions` as `output_dimension` and refuses sizes other than 256, 512, 1024 and 2048 (`with_dimensions_as`), refuses `user` (`without_user()`) and token ids as input (`without_token_inputs()`), and sends `encoding_format: "float"` as nothing, since Voyage AI takes only `base64` and sends floats by default (`without_float_encoding()`). `input_type`, `truncation` and `output_dtype` are extras, sent as written. Replies carry only `usage.total_tokens`, which the codec reads as the input tokens and an OpenAI app gets as `prompt_tokens` too. Errors come as `{"detail": "<text>"}` and reach apps in OpenAI's shape with that text. The byte order of Voyage AI's base64 vectors isn't documented; they are passed on as Voyage AI sends them.

### Baidu Qianfan

Sources: Qianfan's [embeddings](https://cloud.baidu.com/doc/qianfan-api/s/qmwbl45cf) reference, read 2026-11-14, and `fixtures/openai_embeddings/providers/qianfan/`: the reference's request and reply (its elided vector values left out) and the refused-key error answered live. Qianfan serves `/v2/embeddings`, under the provider's API root, with `float` vectors only; its models' sizes are fixed, so the profile refuses `dimensions` (`without_dimensions()`). Replies add `id` and `created`, which round-trip as extras.
