---
title: OpenAI model listings
nav: OpenAI models
description: How OpenAI's model listing, shared by the Chat Completions, Responses and Embeddings codecs, maps to KPP and back.
order: 8
---

`GET /v1/models` and `GET /v1/models/{model}` are implemented in `crates/kaeso-codecs/src/openai_models.rs`, shared by the Chat, Responses and Embeddings codecs, because all OpenAI APIs list models in one shape. The fixtures are in `fixtures/openai_chat/models/`, and all three codecs round-trip them. Sources: the spec's `Model` and `ListModelsResponse` schemas and the `listModels` and `retrieveModel` operations, whose `x-oaiMeta` examples serve as fixtures. An app's request is OpenAI when it carries no header that names another format (`dispatch::models_dialect`, see [model listings](codec-design.md#model-listings)); the gateway then encodes with `openai_chat`.

## Query parameters

`listModels` documents none. Every parameter, percent-decoded, is kept as an extra `query.<name>` of the decoding dialect: a string, or an array when it is repeated. Malformed escapes are `InvalidRequest`.

OpenAI does not page, so the gateway calls `ModelList::page` without a default limit, and an OpenAI app always gets the whole list. The `{model}` path segment arrives percent-encoded, since fine-tuned ids contain `:`, and the gateway's router decodes it.

## `Model` ⇄ `kaeso_kpp::ModelInfo`

| Wire field | KPP | Encoded when KPP has no value |
|---|---|---|
| `id` | `id` | (required) |
| `object` (`"model"`, optional) | form `object`, only when it differs | `"model"` |
| `created` (Unix seconds) | `created_at` | `0` |
| `owned_by` | `owned_by` | `"kaeso"`: the owner is unknown, as for a model listed by Anthropic, and the model is served by the Kaeso gateway. |
| `shutdown_date` (`YYYY-MM-DD` or `null`) | `retires_at` (that date at 00:00 UTC) | `null` |
| `name` (written only) | `display_name` | left out |
| `context_length`, `top_provider` `{context_length, max_completion_tokens}` (written only) | `context_window`, `max_output_tokens` | left out |
| `architecture` `{modality, input_modalities, output_modalities}` (written only) | `input_modalities`, `output_modalities`; `modality` joins them as `text+image->text` when both are known and not empty | left out |
| `pricing` `{prompt, completion, input_cache_read, input_cache_write, internal_reasoning}`, USD per token as decimal strings (written only) | `prices` `input`, `output`, `cache_read`, `cache_write`, `reasoning`, USD per million tokens, divided by a million exactly (`"3.00"` is `"0.000003"`) | left out |
| `supported_parameters` (written only) | `features`: `Tools` is `tools` and `tool_choice`, `Reasoning` is `reasoning`, `ReasoningEffort` is `reasoning_effort`, `StructuredOutput` is `response_format` and `structured_outputs`, `Temperature` is `temperature` | left out; `[]` when `features` is empty |
| unknown keys | extras fields | |

The gateway lists models from its catalogue: it sets `owned_by` to the provider id and `created_at` to the model's release date when the catalogue has one, the first of the month for a date that names only the month (`YYYY-MM`). It fills the written-only fields from the catalogue too ([listing models](../../api/model-api.md#listing-models)). They are the fields of OpenRouter's listing (fixture `providers/openrouter/models/list-recorded.json`), which apps that read OpenAI-format listings take a model's name, limits, modalities and prices from. The codec doesn't read them: a listing that sends them, such as OpenRouter's, keeps them as extras and gets them back as sent, and the gateway's provider detection reads `context_length` from there.

A field received absent, or `null` where the default is a value, is recorded in form `none` and written the same way; `shutdown_date` is optional in the spec. `object` is required in the spec, but OpenRouter's listing ([`GET /api/v1/models`](https://openrouter.ai/docs/guides/overview/models)) leaves it out of the list and of every model, so it is read the same way (fixture `providers/openrouter/models/list-recorded.json`). A `shutdown_date` that is not a `full-date` is `ProviderError`. Extras from any of the three OpenAI dialects are honoured by all three encoders.

## `ListModelsResponse` ⇄ `ModelList`

| Wire field | KPP |
|---|---|
| `object` (`"list"`, optional) | form `object`, only when it differs; absent or `null` in form `none` |
| `data` | `models` |
| unknown keys | extras fields |
| a bare array of models instead of the object, as Together AI sends it | `models`, form `bare_list` |
| `models` with a `slug` per model instead of `data`, as `GET /v1/models` answers a ChatGPT plan's access token ([models and inference](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference)) | `models`, each `slug` the `id` and the other fields extras fields; form `plan_list` |

Towards OpenAI apps some data is lost: `lifecycle`, `deprecated_at`, `has_more` and other dialects' extras (Anthropic `capabilities`, `line`) have no field and are left out ([replies](cross-format.md#replies)). A `retires_at` that is not midnight UTC is cut to its UTC date, and one after the year 9999 is written as `shutdown_date: null`. `created` is an integer and is written as stored, so a millisecond value stays one.

`encode_model_request` builds `GET /v1/models/{model}` without headers or body (the spec's `retrieveModel`); the gateway adds the key. `encode_models_request` builds `GET /v1/models` (the spec's `listModels`, which takes no query parameters, so a query with `limit`, `after_id`, `before_id`, `lifecycle` or other parameters is `Unsupported`). In `decode_models` and `decode_model`, a status other than 2xx goes to `decode_error`. The id `.` or `..` is `InvalidRequest`, because URL parsers drop such a segment even when it is percent-encoded.
