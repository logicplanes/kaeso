# Fixtures: `openai_realtime`

OpenAI's Realtime API over WebSocket (`GET /v1/realtime?model=…`), as apps send its events and as OpenAI answers them. `client/` holds events an app sends, `server/` events OpenAI sends, and `turns/` what OpenAI sends for one `response.create`, one event per line; the mock provider's realtime socket replays these files.

## Sources

- OpenAI's Realtime API reference, client events (https://platform.openai.com/docs/api-reference/realtime-client-events) and server events (https://platform.openai.com/docs/api-reference/realtime-server-events), read 2026-12-02.
- The official `openai` Python SDK 3.57.0, `openai/types/realtime/` (the event and session types) and `openai/resources/realtime/realtime.py` (the connection).

No fixture here was recorded live: each one is built from the reference's example for its event and the SDK's type for it, with made-up ids, and the audio is silence. Usage numbers are chosen so that every count the usage object can carry is different from zero.

## Files

| file | what it covers | provenance |
| --- | --- | --- |
| `client/session-update.json` | `session.update` of a `realtime` session that names its model, audio formats and input transcription | spec-built: the reference's `session.update` example and the SDK's `RealtimeSessionCreateRequest` |
| `client/session-update-no-model.json` | `session.update` without a model, with G.711 formats | spec-built: the SDK's `RealtimeAudioFormats` (`audio/pcmu`, `audio/pcma`) |
| `client/session-update-transcription.json` | `session.update` that asks for the transcription-only session type | spec-built: the SDK's `RealtimeTranscriptionSessionCreateRequest` |
| `client/response-create.json` | `response.create` with instructions, modalities, a token limit and metadata | spec-built: the reference's `response.create` example and the SDK's `RealtimeResponseCreateParams` |
| `client/response-create-bare.json` | `response.create` with nothing but its type | spec-built: `response` is optional in the SDK's `ResponseCreateEvent` |
| `client/conversation-item-create.json` | a user message with text | spec-built: the reference's `conversation.item.create` example |
| `client/input-audio-buffer-append.json` | 100 ms of 24 kHz PCM silence (4800 bytes) | spec-built: the SDK's `InputAudioBufferAppendEvent` |
| `client/input-audio-buffer-commit.json` | `input_audio_buffer.commit` | spec-built: the reference's example |
| `server/session-created.json` | `session.created` with the session's defaults | spec-built: the reference's `session.created` example |
| `server/session-updated.json` | `session.updated` after `client/session-update.json` | spec-built: the reference's `session.updated` example |
| `server/response-done.json` | `response.done` of an audio response, with text, audio, image and cached tokens in its usage | spec-built: the reference's `response.done` example and the SDK's `RealtimeResponseUsage`; the last line of `turns/audio.jsonl` |
| `server/response-done-failed.json` | `response.done` of a failed response, without usage | spec-built: the SDK's `RealtimeResponseStatus` |
| `server/response-output-audio-delta.json` | 200 ms of PCM silence (9600 bytes) | spec-built: the SDK's `ResponseAudioDeltaEvent` |
| `server/input-audio-transcription-completed.json` | the transcript of an app's audio with its own token usage | spec-built: the SDK's `ConversationItemInputAudioTranscriptionCompletedEvent` |
| `server/rate-limits-updated.json` | `rate_limits.updated` | spec-built: the reference's example |
| `server/error.json` | an `error` event for a client event | spec-built: the reference's `error` example and the SDK's `RealtimeError` |
| `server/error-key.json` | an `error` event whose message quotes a masked provider key | spec-built: the message OpenAI's HTTP API answers a refused key with, in the `error` event's shape |
| `turns/audio.jsonl` | every event of one spoken response, `response.created` to `response.done` | spec-built: the reference's examples for each event, in the order its guide gives |
| `turns/text.jsonl` | every event of one text response | spec-built: as above, with `response.output_text.*` |
