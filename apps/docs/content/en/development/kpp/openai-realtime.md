---
title: OpenAI Realtime
description: How Kaeso reads the events of OpenAI's Realtime API over WebSocket, and what it takes from each.
order: 8
---

Look up how Kaeso reads the events of OpenAI's Realtime API, as apps send them and as OpenAI answers them. Check it before you change the realtime codec or the gateway's session proxy.

- **Codec:** `kaeso_codecs::openai_realtime` (`crates/kaeso-codecs/src/openai_realtime/`)
- **Fixtures:** `crates/kaeso-codecs/fixtures/openai_realtime/`, built from the reference and the SDK's types, not recorded live

**Sources.** OpenAI's Realtime API reference, [client events](https://platform.openai.com/docs/api-reference/realtime-client-events) and [server events](https://platform.openai.com/docs/api-reference/realtime-server-events), read 2026-12-02, and the official `openai` Python SDK 3.57.0 (`types/realtime/`, `resources/realtime/realtime.py`).

## Decisions

- **No KPP type stands between the sockets.** A realtime socket reaches only OpenAI, so events aren't translated: the module reads them without I/O and the gateway passes them on as written. It is no `Codec` and adds no `DialectId`; errors before the socket opens use OpenAI's error format.
- **Four events are typed.** `session.update`, `response.create`, `response.done` and `error` carry what the gateway acts on. Three more are measured for the request log. Every other event is checked as a JSON object with a non-empty string `type` and named by it.
- **Every event has a size limit.** `MAX_EVENT_BYTES` is 16 MiB: OpenAI takes up to 15 MiB of audio in one `input_audio_buffer.append`, and the limit leaves room for the event around it.
- **Only the current interface.** The beta interface (`OpenAI-Beta: realtime=v1`) names events and session fields differently, so `Unserved::Beta` refuses it instead of guessing.

## Events an app sends

| Event | Read as | What Kaeso takes |
| --- | --- | --- |
| `session.update` | `ClientEvent::SessionUpdate` | `session.type`, `session.model`, `session.instructions`, `session.audio.input.format`, `session.audio.output.format`; `with_model` writes the provider's name for a model the event names, and `encode` writes the event with every other field as it was |
| `response.create` | `ClientEvent::ResponseCreate` | `response.instructions`, `response.max_output_tokens` when it is a number, `response.output_modalities`, and what `response.input` adds |
| `input_audio_buffer.append` | `ClientEvent::AudioAppend` | The bytes of `audio` once decoded, for the seconds of audio in the log |
| `conversation.item.create` | `ClientEvent::ItemCreate` | The `text` and `transcript` of a message item's content parts with their `role`, for a log that keeps content; `added` reads its text, audio and images, to count a response OpenAI doesn't |
| any other | `ClientEvent::Other` | Its `type` |

## Events OpenAI sends

| Event | Read as | What Kaeso takes |
| --- | --- | --- |
| `session.created`, `session.updated` | `ServerEvent::Session` | The session's type, model, instructions, tools and transcription model, and its audio formats, which the audio lengths are measured with |
| `response.done` | `ServerEvent::ResponseDone` | `response.id`, `response.status`, `response.usage` and the text and transcripts of `response.output` |
| `error` | `ServerEvent::Error` | `error.type`, `code`, `message`, `param` and `event_id` |
| `response.created` | `ServerEvent::ResponseCreated` | `response.id` |
| `response.output_audio.delta` | `ServerEvent::AudioDelta` | The bytes of `delta` once decoded; `response_id` reads its response |
| `response.output_text.delta`, `response.output_audio_transcript.delta`, `response.function_call_arguments.delta`, `response.mcp_call_arguments.delta` | `ServerEvent::TextDelta` | `response_id` and `delta` |
| `input_audio_buffer.speech_started`, `speech_stopped`, `committed` | `ServerEvent::SpeechStarted`, `SpeechStopped`, `InputCommitted` | `audio_start_ms` and `audio_end_ms` |
| `conversation.item.input_audio_transcription.completed` | `ServerEvent::InputTranscript` | `transcript`, as what the user said; `transcribed` reads `usage`: the transcription model's tokens or the seconds of audio |
| any other | `ServerEvent::Other` | Its `type` |

## Usage

`response.usage` (the SDK's `RealtimeResponseUsage`) counts cached tokens inside `input_tokens` and inside each of text, audio and image. KPP's `Usage` counts them apart, so the codec subtracts them.

| Wire field | KPP `Usage` |
| --- | --- |
| `input_tokens` less `input_token_details.cached_tokens` | `input_tokens` |
| `input_token_details.cached_tokens` | `cache_read_tokens` |
| `input_token_details.audio_tokens` less `cached_tokens_details.audio_tokens` | `input_audio_tokens` |
| `input_token_details.image_tokens` less `cached_tokens_details.image_tokens` | `input_image_tokens` |
| `cached_tokens_details.image_tokens` | `cache_read_image_tokens` |
| `cached_tokens_details.audio_tokens` | `cache_read_audio_tokens` |
| `output_tokens` | `output_tokens` |
| `output_token_details.audio_tokens` | `output_audio_tokens` |

Text tokens are what remains of each count. Cached audio tokens cost KPMR's `cache_read_audio` price, or its cache-read price where a model has none. For a model whose audio input has another price than its text, the cost is then marked as unknown.

A response without a `response.done` is counted from its deltas: 20 tokens for a second of the model's audio, 10 for a second of the app's, which is what OpenAI's [cost guide](https://developers.openai.com/api/docs/guides/realtime-costs) names, and about 4 characters a token of text.

## Audio formats

`AudioFormat` reads the SDK's `RealtimeAudioFormats`: `audio/pcm` is 16-bit PCM with one channel at `rate`, 24000 when absent, and `audio/pcmu` and `audio/pcma` are G.711 at 8000 bytes a second. `milliseconds` turns the decoded bytes of an event into a length, rounded up.

## Opening and closing

| Function | What it does |
| --- | --- |
| `read_subprotocols` | Reads `Sec-WebSocket-Protocol`: the key behind `openai-insecure-api-key.`, whether `realtime` is offered, and whether `openai-beta.` asks for the beta interface |
| `is_client_secret` | Tells an ephemeral client secret, `ek_…`, from a key |
| `Unserved::from_path`, `error` | Names the part of the API a path under `/v1/realtime/` belongs to (WebRTC, client secrets, SIP, translations) and gives the `Unsupported` error for it, for transcription-only sessions and for the beta interface |
| `event_id` | Reads the `event_id` an app gave its event |
| `cancel_event` | Writes the `response.cancel` for a response |
| `error_event` | Writes an `error` event in the shape of the SDK's `RealtimeErrorEvent`, whose `error.event_id` names the app's event it answers, and the close code for a session that ends with it: 1008 for what the app can fix, 1011 otherwise |

## Azure OpenAI

Azure OpenAI's realtime endpoint sends and takes the same events, so this module can read them unchanged. Only the opening differs: the address is `/openai/v1/realtime?model=…`, or `/openai/realtime?api-version=…&deployment=…` for a dated API version, and the key goes in `api-key` (the SDK's `lib/azure.py`, `_configure_realtime`). Kaeso doesn't open Azure's socket yet.
