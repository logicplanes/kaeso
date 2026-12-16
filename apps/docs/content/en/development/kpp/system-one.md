---
title: System One
description: How every field of TypeSafe's System One decision format maps to KPP and back.
order: 8
---

Look up any field of TypeSafe's System One format here: where it goes in KPP, how each provider takes it, and the source of its mapping. Check it before you change how the codec reads or writes that field.

- **Codec:** `kaeso_codecs::system_one::SystemOne` (`crates/kaeso-codecs/src/system_one/`)
- **Endpoints:** `POST /v1/systemone`, as JSON or as a `multipart/form-data` upload, and the OpenAI [models](#models) endpoints
- **Fixtures:** `crates/kaeso-codecs/fixtures/system_one/`, spec-built from TypeSafe's OpenAPI document and documentation; TypeSafe's two refused-key replies in `providers/typesafe/` and Cloudflare's Clef replies and refusals in `providers/cloudflare-ai-gateway/` are recorded

**Sources.** TypeSafe's OpenAPI document `https://api.typesafe.ai/openapi.json`, version 0.2.0 (`SystemOneRequest`, `Question`, `NoulCriteria`, `Asset`, `SystemOneResponse`, `Answer`, `HTTPBadRequestError`, `HTTPValidationError`), and its pages on [System One](https://docs.typesafe.ai/api/system-one), [images](https://docs.typesafe.ai/images), [errors](https://docs.typesafe.ai/api/errors) and [confidence](https://docs.typesafe.ai/confidence), read on 2026-11-12.

## How to read the tables

- **typed**: a typed KPP field.
- **extras**: `Extras::fields`, bound to `system_one`; another dialect refuses them ([extras](cross-format.md#extras)).
- **form**: a codec-private `Extras::form` marker; `verbatim` keeps `null` spellings of declared keys.

## Request: `SystemOneRequest`

A decision request decodes to `Request::Decide(DecideRequest)`. Its questions keep their order, and `answers[i]` of the reply answers `questions[i]`.

| Wire field | KPP | Notes |
|---|---|---|
| `model` | `DecideRequest.model` typed | Required. |
| `state` string | `input = DecisionInput::Text` typed | |
| `state` object or array | `input = DecisionInput::Json` typed | Kept byte for byte, key order included. |
| `state` with `image_url` parts | `input = DecisionInput::Json` and `assets` typed | Each part, at any depth, becomes an asset under a new reference, `kaeso-image-<n>-ref`, written where the part stood; the part's own fields stay extras of the asset, form `state_part`. Perplexity, OpenRouter and Baseten take images this way ([images](#images)). |
| `questions` | `questions` typed | An object of named questions; anything else is `InvalidRequest`. Each key is `Question.name`. |
| `questions.*.type` | `Question.kind` typed | `noul` is `Predicate`, `choice`, `score` and `box` keep their names. Another type is `InvalidRequest`. |
| `questions.*.instructions` string | `Instructions::Text` typed | |
| `questions.*.instructions` object or array | `Instructions::Json` typed | |
| `questions.*.instructions` `null` | none, form (`verbatim`) | |
| noul `criteria` object | `Predicate.when_true`, `.when_false` typed | `true` and `false` as `Description::Text` or `Description::Json`; `null` is form (`verbatim`). The object itself is form `criteria_object`, so `{}` comes back. |
| noul `criteria` `null` | form (`verbatim`) | |
| choice `criteria` object | `Choice.options` typed | Each key is `ChoiceValue::Text`, in order; its description as for noul. A `null` description is form `null` on the option. |
| score `criteria` array | `Score.levels` typed | Each item is the level's `description`; level `i` scores `i`. A `null` item is refused (`InvalidRequest`), since it couldn't be written back. |
| box `criteria` | extras | A box question has no criteria; one sent anyway stays on the question. |
| `assets` | `assets` typed | Keyed by reference, in order. |
| `assets.*.type` | none | Must be `image`, else `InvalidRequest`; absent is form `no_type`. |
| `assets.*.format` | the source's media type | `png` is `image/png`, `jpg` and `jpeg` are `image/jpeg`, kept as written in form `format`. Another value is `InvalidRequest`. |
| `assets.*.data_base64` | `Asset.source = Source::Base64` typed | Needs `format`. Text that isn't base64 is `InvalidRequest`. |
| `assets.*.part` | `Asset.source = Source::Base64` typed | In an upload only: the bytes of the named part, a slice of the body. Form `part`, `part_type` and `filename`. A `data_base64` beside it stays extras, as TypeSafe ignores it. |
| unknown keys | extras | At every level: request, question, criteria, asset. |
| header `typesafe-danger-zone-images` | extras `header:typesafe-danger-zone-images` | Forwarded to System One only. |
| header `typesafe-danger-zone-long-context` | extras `header:typesafe-danger-zone-long-context` | Forwarded to System One only. Kaeso also sends it to TypeSafe itself when a request needs it ([TypeSafe](#typesafe)). |

An upload's first part is `request`, the JSON request. Every other part is an image that exactly one asset names in `part`, with the type `image/png`, `image/jpeg`, `image/jpg`, `application/octet-stream` or none. A missing, unused or repeated part, or another type, is `InvalidRequest`. Uploads are re-sent as uploads only to TypeSafe; other providers get the images as base64.

`DecideRequest::validate()` asks for a model, at least one question, at least one option and level, and every asset referenced from a string of the state, the instructions or the descriptions. Object keys never count, as TypeSafe doesn't replace them. `decode_request` refuses requests of every other kind.

## Images

Every image is an asset that strings reference. Where it goes depends on the provider's `SystemOneProfile` in `EgressCtx::system_one_profile`:

| `MediaPlacement` | Written as | Refused |
|---|---|---|
| `Assets` | `assets` with `data_base64`, or the upload's parts again | Image URLs |
| `State` | An `image_url` part with a data URL in place of every whole-string reference in the state | A reference inside a longer string, in instructions or in descriptions |
| `StateOrAssets` | Parts where the app sent parts, `assets` for the rest | Image URLs in `assets` |
| `Conversation` | A user message under `state.messages`: each string a `text` part, each image an `image_url` part | Images in any other state than text, a list of strings or `{"messages": …}` |
| `Root` | A top-level `images` list of data URLs, taken out of a state array in order; an image that followed other items moves before the state, named in `adapted` as `image_order` | A reference anywhere but as a whole item of a state array |
| `None` | Nothing | Every image |

Before sending, the codec reads each image's format and size from its header without decoding it (`kaeso_codecs::image_size`) and refuses what the profile refuses: its formats, its bytes per image and per request, its pixels per side or per image. Images are never converted or resized. The refusals name `image URL`, `image format`, `image size` or `animated image`, with the field in `param`.

## Questions and options

| KPP | Written as | Notes |
|---|---|---|
| `Question.name` | the question's key | Kept when every question has a name, used once and valid for the provider; otherwise every question is sent as `q0`…`qN-1`, named in `adapted` as `names`. The reply is read back by position. |
| `Instructions::Blocks` | a string, or an array of strings, JSON values and image references | Images become assets. |
| `ChoiceValue::Bool` | `"true"`, `"false"` | Named in `adapted` as `booleans`. `true` and `"true"` in one question are `Unsupported` (`repeated choice value`). |
| `Level` with `label` and a text `description` | `"label: description"` | Named in `adapted` as `levels`. A label alone is written as the level. |
| `QuestionKind::Box` | `box` | `Unsupported` (`box question`) where the profile answers none. |
| `Choice.options`, `Score.levels` | `criteria` | Fewer than the profile's `min_options` or `min_levels`, or more than its `max_options` or `max_levels`, is `Unsupported` (`options`, `levels`). |
| `Question.instructions` | `instructions` | A question without them, or with empty text, is `Unsupported` (`question without instructions`) where the profile's `instructions_required` is set. |
| `DecideRequest.cache`, `Block.cache` | none | Hints System One has no place for, named in `left_out` as `cache`. |
| `DecideRequest.user` | none | A hint, named in `left_out` as `user`. |
| `DecisionInput::Messages` | the state | One user message only; its text, JSON and image blocks become a string or an array. More messages are `Unsupported` (`conversation input`). |

## Response: `SystemOneResponse`

The decoder reads each answer under the key its question was sent with, from `EgressCtx`. An answer to a question that wasn't asked, a missing answer, an option or level that wasn't asked, or an answer of another type is a provider error.

| Wire field | KPP | Notes |
|---|---|---|
| `model` | `DecideResponse.model` typed | The model that answered, such as `jev-1.14.0` for `jev-latest`. A short name the profile's `ModelField::ShortName` wrote gets its prefix back, so Cloudflare's `clef` reads as `@cf/cloudflare/clef`. |
| `answers.*` noul | `AnswerValue::Predicate(PredicateAnswer { probability })` typed | `noul` is the probability of yes. |
| `answers.*` choice | `AnswerValue::Choice(ChoiceAnswer { option, probabilities })` typed | `option` is the chosen option's index; `probabilities` has one entry per option, `None` where the reply has none. |
| `answers.*` score | `AnswerValue::Score(ScoreAnswer { score, probabilities })` typed | `probabilities` by level, from the keys `"0"`, `"1"`, …. |
| `answers.*.legend` | form `legend` | Rebuilt from the request's levels when the reply crosses formats. |
| `answers.*` box | `AnswerValue::Box(BoxAnswer)` typed | Edges as fractions; `confidence: null` is form `null_confidence`. |
| `answers.*.confidence` | `Answer.confidence` typed | See [confidence](#confidence). |
| `answers.*` refusal | `AnswerValue::Refusal` typed | TypeSafe never sends one; written for an answer another format refused. |
| numbers written as integers | form `integers` | Written as integers again while the value is unchanged. |
| `usage.input_tokens` | `usage.input_tokens` typed | Images included. |
| `usage.output_tokens` | `usage.output_tokens` typed | TypeSafe counts them and doesn't charge for them. |
| `usage` | `usage.raw` | Other keys, such as OpenRouter's `cost`, come back in the same format. |
| unknown keys | extras | At every level. |

Answers are written in question order under the app's own keys, which the encoder takes from the app's request in `EncodeCtx::request`.

### Confidence

A reply from a System One provider keeps its `confidence` as sent. An answer that comes from another format gets TypeSafe's [documented formulas](https://docs.typesafe.ai/confidence): `(p_max − 1/n) / (1 − 1/n)` for a choice and `max(0, 1 − Σ p_i·|i − m| / MAD_unif)` for a score, 1 for one option or level. A yes/no answer carries none, and a box keeps the provider's or `null`.

Perplexity computes a score's confidence against the distances from the top level instead of from the middle, so its values differ from TypeSafe's. Its replies keep them as sent.

## Streaming

Decisions don't stream. The stream encoder returns `Unsupported` (`streaming`) for every event; the stream decoder reports one `StreamEvent::Error` with `Unsupported` (`streaming`) and then nothing.

## Errors

| Status | Body | KPP |
|---|---|---|
| 400 | `{"detail": "…"}` or `{"detail": {"message": …}}` | `InvalidRequest`; `ContextTooLong` when the body names `max_tokens_exceeded` |
| 401, or 403 with `detail.error_type` `authentication_error` | `{"detail": …}` | `Authentication`; TypeSafe answers a request without a key with that 403 |
| 413 | `{"detail": …}` | `RequestTooLarge` |
| 415 | `{"detail": …}` | `InvalidRequest` |
| 422 | `{"detail": [{"loc", "msg", "type", "input"?, "ctx"?}]}` | `InvalidRequest`, the first problem's location without `body` in `param` |
| 429 | `{"detail": …}`, `retry-after`, `retry-after-ms` | `RateLimited` with its wait |
| 529 | `{"detail": …}` | `Overloaded` |

A body without `detail` is read like an OpenAI error, which covers OpenRouter's and Perplexity's `error` envelope and Cloudflare's. A System One error reaches a System One app as sent. Any other error is written as `{"detail": message}` with the status of its kind: 422 with `detail[{loc, msg, type: "value_error"}]` for an `InvalidRequest` with a `param`, 400 for other invalid or unsupported requests, 402 for billing, 529 for an overloaded provider.

## Models

TypeSafe's `GET /v1/models` answers `{"models": [{name, description, release_date}]}`, and no header tells TypeSafe's SDK from OpenAI's. This codec reads and writes OpenAI's listing, as described under [OpenAI model listings](openai-models.md). From a provider it also reads TypeSafe's own listing: each `name` is a model id, and `description` and `release_date` stay in extras. TypeSafe has no `GET /v1/models/{model}`.

## Providers that use this format

Each provider has a `SystemOneProfile` and keeps what only it sends in `fixtures/system_one/providers/<id>/` ([fixtures](fixtures.md)).

### TypeSafe

`SystemOneProfile::TYPESAFE`, `POST /v1/systemone`. Images go in `assets` or as upload parts, PNG and JPEG of 280 to 1568 pixels a side and at most 16 MiB, still images only, with `TypeSafe-Danger-Zone-Images: true` whenever a request has an image or a box question. Box questions need Jev 1.14. Up to 255 options and 10 levels.

Without `TypeSafe-Danger-Zone-Long-Context: true`, a request gets 64k tokens for the state and every question and 32k for the state and any one question; with it, 262k for both ([models](https://docs.typesafe.ai/models#long-context)). The profile's `long_context` holds the default limits. When the encoder estimates the state and its questions beyond either one, at 4 bytes of text a token and without images, for which TypeSafe publishes no count yet, it sends the header and names `long_context` in `adapted`. A header the app sent itself is forwarded as it is, and nothing is adapted. Long context costs the same per token.

### OpenRouter

`SystemOneProfile::OPENROUTER`, `POST /v1/systemone` under `https://openrouter.ai/api`. Sources: the [Jev guide](https://openrouter.ai/docs/guides/community/jev), the [Decisions API reference](https://openrouter.ai/docs/api/api-reference/alphadecisions/submit-a-decisions-request) and the multimodal decisions guide, read on 2026-11-12. OpenRouter takes images as `image_url` parts in the state and as `assets`, but not as uploads. Its reply adds `id`, `provider` and `usage.cost`, which stay in extras.

### Perplexity

`SystemOneProfile::PERPLEXITY`, `POST /v1/decisions` with a System One body. Source: the [Decisions API quickstart](https://docs.perplexity.ai/docs/decisions/quickstart), read on 2026-11-12. Images are `image_url` parts with PNG, JPEG or WebP data URLs anywhere in the state, at most 8. Perplexity answers no box questions and refuses a top-level field it doesn't document, so an app's own fields are `Unsupported` before sending. `mode` and `max_staleness` aren't sent.

### Baseten

`SystemOneProfile::BASETEN`, `POST /v1/systemone`. Source: the [System One reference](https://docs.baseten.co/reference/inference-api/system-one), read on 2026-11-12. Images go in a user message under `state.messages`, PNG, JPEG or WebP, at most 16; `service_tier` stays in extras. No box questions.

### Fireworks AI

`SystemOneProfile::FIREWORKS`, `POST /v1/systemone` under `https://api.fireworks.ai/inference`, text only and no box questions. The model is in private preview, so the profile follows LiteLLM's provider page rather than Fireworks' own.

### DigitalOcean

`SystemOneProfile::DIGITALOCEAN`, `POST /v1/systemone` under `https://inference.do-ai.run`, which passes the request on to TypeSafe. Source: [How to send requests using the System One API](https://docs.digitalocean.com/products/inference/how-to/use-system-one-api/), read on 2026-12-16. Jev (`typesafe-jev-1.13.0`) takes text only and answers no box questions; a request has 64K tokens and a question 32K, with no long-context header past them.

### Cloudflare Workers AI

`SystemOneProfile::CLOUDFLARE_WORKERS_AI`, for Cloudflare's Clef models. Sources, read on 2026-11-13: the model pages of [Clef](https://developers.cloudflare.com/workers-ai/models/clef/), [Clef-flash](https://developers.cloudflare.com/workers-ai/models/clef-flash/) and [Clef-omni](https://developers.cloudflare.com/workers-ai/models/clef-omni/) with their `schema-input.json` and `schema-output.json`, Workers AI's [errors](https://developers.cloudflare.com/workers-ai/platform/errors/), and AI Gateway's [REST API](https://developers.cloudflare.com/ai-gateway/usage/rest-api/#call-a-workers-ai-model), which keeps the Workers AI path with the model in it and routes it through the gateway named in `cf-aig-gateway-id`.

- **Path.** `/run/@cf/cloudflare/{model}` beside the key's `/v1` root: `POST /client/v4/accounts/{account_id}/ai/run/@cf/cloudflare/clef`. The body names the model by its short name, `clef`, `clef-flash` or `clef-omni`; another name is a 422.
- **Limits.** 1 to 64 questions with instructions, keys of letters, digits, `_`, `.` and `-` up to 100 characters, 2 to 255 options and 2 to 10 levels; no box questions. Cloudflare refuses a field it doesn't document, so an app's own fields are `Unsupported` before sending.
- **Images.** A top-level `images` list of PNG, JPEG or WebP data URLs, at most 4, each at most 4 MiB and 16 megapixels, 8 MiB together. Clef-omni also takes `audio` and `videos`, which KPP has no place for.
- **Replies.** The answer is the `result` of Cloudflare's envelope, `{"result", "success", "errors", "messages"}`. A yes/no answer has no `confidence`. Errors come in the envelope with `success: false`, such as 401 code 10000 for a refused token, 422 code 3030 naming the schema rule a request broke, and 400 code 2001 for a gateway the account doesn't have.

Live checks on 2026-11-13: the documented request answered 200 on all three models, with and without `cf-aig-gateway-id`; the limits above came back as the refusals recorded in `providers/cloudflare-ai-gateway/errors/`; and a 10,350-token state was read whole, so the state is truncated only to fit the model's context, as the model pages say, not at about 2,000 tokens.

### Other servers

`SystemOneProfile::GENERIC` takes every question type, sends image URLs where its placement writes parts, and checks no image limits. Its path comes from `EgressCtx::with_base_path`, and its image placement from `SystemOneProfile::with_media`, for vLLM, llama.cpp and other servers of the format.
