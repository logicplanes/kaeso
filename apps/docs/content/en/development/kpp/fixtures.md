---
title: Fixtures and recordings
nav: Fixtures
description: The real payloads the codecs are tested against, and how to record new ones from the providers.
order: 10
---

Every codec change starts with a fixture: a real request body, reply, stream or error, in `crates/kaeso-codecs/fixtures`. Every fixture round-trips through its own codec, and the cross-dialect matrix runs every generation fixture through every other dialect. The [SDK conformance suite](../testing.md#sdk-conformance) serves the fixtures to the official SDKs, the gateway's mock provider answers with them, and the fuzz targets start from them.

## Layout

| Folder | Dialect |
| --- | --- |
| `anthropic_messages/` | Anthropic Messages (`/v1/messages`, `/v1/messages/count_tokens`) |
| `openai_chat/` | OpenAI Chat Completions (`/v1/chat/completions`) |
| `openai_responses/` | OpenAI Responses (`/v1/responses`, `/v1/responses/input_tokens`) |
| `openai_embeddings/` | OpenAI Embeddings (`/v1/embeddings`) |
| `gemini/` | Gemini API (`{models}/{model}:generateContent`, `:streamGenerateContent`, `:countTokens`) |
| `gemini_embeddings/` | Gemini embeddings (`{models}/{model}:embedContent`, `:batchEmbedContents`) |
| `openai_images/` | OpenAI Images (`/v1/images/generations`, `/v1/images/edits`); uploads as `requests/<name>.multipart` with the content type in `<name>.meta.json` |
| `minimax_images/` | MiniMax image generation (`/v1/image_generation`) |
| `openai_speech/` | OpenAI speech (`/v1/audio/speech`); the audio reply as `responses/<name>.mp3` with its content type in `<name>.mp3.meta.json` |
| `openai_transcriptions/` | OpenAI transcriptions and translations (`/v1/audio/transcriptions`, `/v1/audio/translations`); uploads as `requests/<name>.multipart`, text forms as `.txt`, `.srt` and `.vtt` |
| `minimax_speech/` | MiniMax text to speech (`/v1/t2a_v2`) |
| `deepgram/` | Deepgram (`/v1/listen`, `/v1/speak`); each request's query and content type in `<name>.meta.json`, an upload as `.wav`, the speech reply as `.mp3`, a plain-text error as `.txt` |
| `elevenlabs/` | ElevenLabs; each request's path and query in `<name>.meta.json`, audio replies as `.mp3` and `.pcm`, the timestamped stream as `.ndjson`; video generations in `video/` |
| `openai_videos/` | OpenAI's Videos API; uploads as `requests/<name>.multipart`, listings and deletions in `lists/`, a made video's file in `content/` |
| `system_one/` | TypeSafe's System One API (`/v1/systemone`); a request that needs a header has `<name>.headers.json`, every reply a request of the same name, and `requests/multipart/` the JSON part of an upload |
| `openai_decisions/` | OpenAI's Decisions API (`/v1/decisions`); every reply has a request of the same name |
| `gemini_decisions/` | Gemini's Decisions API (`/v1beta/decisions`); every reply has a request of the same name |
| `cohere_rerank/` | Cohere's rerank format (`/v1/rerank`, `/v2/rerank`); `requests/object-documents.json` is the one request Kaeso writes to Cohere in another form |
| `jina_rerank/` | Jina AI's rerank format (`/v1/rerank` at Jina AI) |
| `assemblyai/` | AssemblyAI's Sync API; `responses/` the transcripts of `/v1/transcribe`, `plain/` an error answered as plain text |
| `voyage_rerank/` | Voyage AI's rerank format (`/v1/rerank` at Voyage AI) |
| `replicate/` | Replicate's predictions; `requests/images/` and `requests/videos/` with the model in `<name>.meta.json`, `predictions/` the predictions Replicate answers with, `models/` the official models collection |
| `cartesia/` | Cartesia's API; `requests/speech/` the bodies of `/tts/bytes`, `responses/stt/` the transcripts of `/stt`, `plain/` an error answered as plain text |
| `xai_videos/`, `minimax_videos/`, `zai_videos/`, `openrouter_videos/`, `veo/`, `gemini_interactions/`, `dashscope/` | The providers' video APIs; `responses/` holds the replies that start a job, `polls/` the providers' answers when a job is asked about, `minimax_videos/files/` a file id turned into a link; `dashscope/` also holds images, speech and transcriptions under `requests/`, `responses/` and `streams/` in folders of their own |
| `fal/` | fal's queue; `requests/images/` and `requests/videos/` with the model in `<name>.meta.json`, `queue/` the submit and status answers, `results/` the models' outputs, `moderated/` FLUX's black safety image |

Each dialect folder has `requests/`, `responses/`, `streams/` where the endpoint streams, and `errors/`.

| File | Holds |
| --- | --- |
| `requests/<name>.json` | The exact request body |
| `requests/<name>.headers.json` | Allowlisted forwarded headers sent with that request |
| `requests/<name>.meta.json` | Gemini only: the `model` and the method (`action`, such as `streamGenerateContent`) the path of that request names, where they aren't `--model` and `generateContent` (`embedContent` for embeddings) |
| `responses/<name>.json` | The exact 200 body |
| `streams/<name>.sse` | The exact SSE bytes |
| `errors/<name>.json` and `errors/<name>.meta.json` | An error body, and `{"status": …, "headers": {…}}`. When the codec answers apps with another body, such as the OpenAI error shape for SpaceX's string `error`, `"encoded"` holds that body and the round trip compares against it |

Some endpoints have subfolders of their own: `count_tokens/` for Anthropic and Gemini and `input_tokens/` for OpenAI Responses, inside `requests/` and `responses/`, and `models/` for model listings (`anthropic_messages/models/`, `gemini/models/`, and `openai_chat/models/`, which all three OpenAI codecs use). Anthropic's Message Batches have `anthropic_messages/batches/`, with `.jsonl` files for results.

Recordings from other providers that speak a dialect, such as an OpenAI-compatible API, go into `<dialect>/providers/<id>/`, named by the provider's id in `crates/kaeso-core/src/provider.rs`. That folder has the same `requests/`, `responses/`, `streams/` and `errors/` subfolders, each only where the provider has files. `requests/` holds requests that only this provider accepts; every name in it must differ from the dialect's own request fixtures.

The round-trip tests, the decoder tests and the cross-dialect matrix read every provider folder along with the dialect's own, and name its files `providers/<id>/<name>`. A new provider recording therefore adds entries to the matrix snapshots; review them and accept them with `INSTA_UPDATE=always cargo test -p kaeso-codecs --test cross_matrix`. The SDK conformance suite serves only the dialect's own fixtures; the gateway's mock provider serves a provider's file when a test names it as `providers/<id>/<name>`.

- `unknown-*` fixtures carry made-up fields, blocks or events on purpose, to test `Extras` and `Unknown` handling.
- Fixtures a codec must refuse (`stateful-*`, `n-2*`) are tested for their error instead of a round trip: `Unsupported` for a request, `ProviderError` for a reply with several choices.

## Provenance

Every dialect folder and its `requests/`, `responses/`, `streams/`, `errors/` and `models/` folders have a `README.md` that lists each file, what it covers and where it came from:

| Mark | Source |
| --- | --- |
| `doc:` | An example from the provider's documentation |
| `sdk:` | A test or recording from an official SDK |
| `schema:` | A body built from the pinned OpenAPI schemas |
| `RECORDED.md` | A live recording made with `cargo xtask record`, with the model and the time |

A dialect folder's `README.md` also names the pinned specifications and SDK versions its fixtures follow. Its fixtures follow the [conventions](#conventions) below. Add a row there with every new fixture.

A provider folder has one `README.md` of its own. It holds:

- the provider's name and id;
- its API reference, with the date you read it;
- the base URL and models you recorded with;
- a row for every file in its subfolders.

Each subfolder's `RECORDED.md` names the provider in its first lines.

## Conventions

Constructed fixtures follow the [fixture conventions](fixture-conventions.md), so that the tests can compare them exactly.

## Recording live responses

`cargo xtask record` sends request fixtures to the real provider and stores what comes back. It is opt-in, runs only on your machine and never in CI, and needs the provider's API key in the environment:

```bash
export ANTHROPIC_API_KEY=…
cargo xtask record anthropic_messages tools-single thinking-enabled-budget
cargo xtask record anthropic_messages --count --all
```

```bash
export OPENAI_API_KEY=…
cargo xtask record openai_chat --all --dry-run
cargo xtask record openai_responses --count --all
```

Gemini fixtures record from Google AI Studio, the provider `google`, with the key in `GOOGLE_API_KEY`. A Gemini request names its model in the path, so pass `--model` or put the model in the fixture's `.meta.json`:

```bash
export GOOGLE_API_KEY=…
cargo xtask record gemini --model gemini-3.5-flash text-simple stream-text
cargo xtask record gemini_embeddings --model gemini-embedding-2 batch
```

Any other provider in `crates/kaeso-core/src/provider.rs` records the same way with `--provider`, usually with `--model` because the request fixtures name OpenAI and Anthropic models:

```bash
export <ID>_API_KEY=…
cargo xtask record openai_chat --provider <id> --model <model> --dry-run \
  tools-single stream-include-usage
cargo xtask record openai_chat --provider <id> --model <model> \
  tools-single stream-include-usage
```

| Option | What it does |
| --- | --- |
| `<dialect>` | `anthropic_messages`, `openai_chat`, `openai_responses`, `openai_embeddings`, `gemini` or `gemini_embeddings` |
| `<names>` | Request fixtures to send, without `.json` |
| `--all` | Every request fixture of the dialect except `stateful-*`, `unknown-*`, `n-2*` and `input-audio*`, which a provider would refuse or which carry made-up fields |
| `--count` | The token-count endpoint and its fixtures in `requests/count_tokens/` or `requests/input_tokens/`; `anthropic_messages`, `openai_responses` and `gemini` only, and only for a provider whose `count_tokens` is that dialect |
| `--dry-run` | Prints what would be sent and sends nothing |
| `--provider <id>` | The provider to record from, by its id; it must list the dialect in its `dialects`. `anthropic` for `anthropic_messages`, `google` (Google AI Studio, the only source of `gemini` and `gemini_embeddings`) and `openai` for the others by default |
| `--model <id>` | Sends this model instead of the one each request fixture names, and records it in `RECORDED.md`; for Gemini it wins over the model in `.meta.json` |

- It reads `requests/<name>.json`, and for another provider also `providers/<id>/requests/<name>.json`, and, when it exists, `<name>.headers.json`, whose allowlisted headers (`anthropic-beta`, `anthropic-version`, `openai-beta`) are sent along. Anthropic requests carry `anthropic-version: 2023-06-01` unless that file names another version.
- It writes a 2xx reply to `responses/recorded-<name>.json`, or to `responses/count_tokens/` or `responses/input_tokens/` with `--count`. A request with `"stream": true`, or a Gemini request for `streamGenerateContent`, gets `streams/recorded-<name>.sse`, the raw bytes as received. An error gets `errors/recorded-<name>.json` (`.txt` when the body isn't JSON) and `recorded-<name>.meta.json` with the status and any `retry-after`. Each recording adds a row with the model and the UTC time to `RECORDED.md` in that folder. `openai`, `anthropic`, `google` and, for System One, `typesafe` record into the dialect's folders, every other provider into `providers/<id>/`. JSON bodies are indented by two spaces and keep the provider's key order.
- The key comes from `<ID>_API_KEY`, the provider's id in capitals with underscores for hyphens: `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, and `FIREWORKS_AI_API_KEY` for a provider `fireworks-ai`. `<ID>_BASE_URL` replaces the provider's default base URL, which is the one the gateway uses. The key goes into the provider's auth header: `authorization: Bearer`, `x-api-key`, or `x-goog-api-key` for Google AI Studio.
- API keys are read from the environment and never written, and request headers are never stored.
- Before anything is written, it removes the query string from every URL that carries a cloud signing credential: AWS Signature Version 4, Google Cloud signed URLs and Azure shared access signatures. A web search can return such presigned links. Everything else stays byte for byte.

The code is in `crates/xtask/src/record.rs`. Review every recorded file before committing it: it holds whatever the model said, and it must not contain personal data. The round-trip tests pick recorded fixtures up by themselves.
