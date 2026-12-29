---
title: Codec design
description: The types, streams, wire structs and model listings the KPP codecs are built from.
order: 1
---

The codecs stay lossless because of how KPP's types, streams and wire structs are built. This page explains each of them; [KPP internals](index.md) has the path of a request and the design principles behind them.

## Types

The types are shaped by what the codecs need to stay lossless:

- **`Extras`** has three fields: `origin`, `fields` (raw JSON, byte for byte) and `form` (presentation markers). Same-dialect round trips must reproduce spellings KPP normalises away. Examples are `content` as a string or an array, `null` or absent, `1` or `1.0`, chunk boundaries, and the `id` and `retry` fields of an SSE frame. Those markers carry no meaning, so unlike unknown `fields` they never make another dialect refuse a request. Two empty `Extras` are equal whatever their origin.
- **Forwarded headers** (`anthropic-beta`, `anthropic-version`, `openai-beta`) are stored in `Extras::fields` under keys starting with `header:`; repeated headers are joined with `", "`. They are bound to their dialect like any other extra. A body key starting with `header:` would look like a forwarded header. The codecs that read bodies through `wire::Ext`, Anthropic Messages, OpenAI Chat Completions and OpenAI Embeddings, therefore refuse it ([wire structs](#wire-structs)). OpenAI Responses keeps such keys in the body and forwards only real headers.
- **Raw items.** `Box<RawValue>` is wrapped in `RawJson`, which compares byte for byte. Unknown blocks, tools, tool choices, stream events and deltas are `RawItem { origin, raw }`; citations are `Citation { origin, raw }`, since citation formats share almost nothing across dialects.
- **Media bytes.** Inline images, audio and video are `Source::Base64(Base64Source { media_type, data })`, and `data` holds the bytes once, decoded, in a shared `bytes::Bytes` buffer. Cloning a request shares them instead of copying them. An upload read from a `Bytes` request body (`limits::RequestBody`) is a slice of that body, so a 25 MiB transcription upload is never copied while it is decoded; the multipart writer sizes its body once. The OpenAI Chat Completions and Anthropic Messages decoders read messages, their content and each part or block borrowed from the body, as `&RawValue`. A data URL or base64 field is read in place, so an image's base64 is decoded straight into its bytes and never copied as text. The request encoders of OpenAI Chat Completions, OpenAI Responses and Anthropic Messages build parts and messages with a short marker in place of each file. They then write its base64 once, into a body allocated at its final size. A file the OpenAI Responses codec keeps as the app spelled it, such as base64 without padding, is written in place. Other encoders write base64 straight into their output (`Base64Source::base64`, `Base64Text` through `Serializer::collect_str`), or a data URL into a string sized once. Decoding and encoding a request with an 18 MiB image in a 24 MiB body hold 1.75 times the body at most: the body and the decoded image, then the image and the body sent. Base64 that an app or provider writes is decoded with or without padding and always written padded; text that isn't base64 is `InvalidRequest` with the field in `param` for a request, and a provider error for a reply. KPP's JSON form is unchanged: `{"base64": {"media_type": …, "data": "<base64>"}}`. Stream deltas (`AudioDelta`, `SpeechEvent::audio`) stay base64 text, since they are small pieces passed on as they arrive.
- **Audio length.** `audio_length::audio_duration` reads how long a file lasts from its container's headers, never decoding audio: WAV's `fmt ` and `data` chunks, FLAC's `STREAMINFO`, an MP3's Xing, Info or VBRI frame (less LAME's encoder delay and padding) or two matching constant-bitrate frames and the file's size, the granule position of an Ogg Opus or Vorbis file's last page, MP4's `mvhd` or `mdhd`, and Matroska's or WebM's `Duration`. It reads at most 1 MiB from the start (`MAX_SCAN`) and 64 KiB from the end (`MAX_TAIL`), answers `None` for anything else or a length over a day, and has a fuzz target of its own.
- **Image sizes.** `image_size::image_info` reads an image's format, width and height from its header, never decoding pixels: PNG's `IHDR` (and an `acTL` chunk before the image data for an animated PNG), a JPEG's first start-of-frame marker, WebP's first chunk and GIF's logical screen. It reads at most 64 KiB (`MAX_SCAN`), and answers `None` for anything else. Decision codecs refuse an image a provider would refuse with it, before sending.
- **Decisions.** `Request::Decide(DecideRequest)` holds an input, typed questions in order and the assets they reference; `Reply::Decide(DecideResponse)` holds one `Answer` per question, in the same order. Keyed formats send each question under a key, and `EgressCtx` keeps the keys sent, so a reply is read back by position. An option is answered by its index, never its value, so `true` and `"true"` stay apart. Probabilities are `Option<f64>` per option or level, never renormalised.
- **Replies.** `Reply` is `Generate`, `CountTokens`, `Embed`, `Image`, `Speech`, `Transcription`, `Video` or `Decide`, and `RequestKind` names the same kinds.
- **Tools.** `ToolDef` is a function tool or an unknown tool kept whole; `ToolChoice` is `Auto`, `None`, `Required`, a named tool, or unknown. A function tool's `parameters` are optional, as OpenAI allows.
- **Output and reasoning settings.** `OutputSpec::JsonSchema` has an optional name (Anthropic schemas have none) and a description. `ReasoningConfig` holds the mode, effort, budget, summary and whether to include encrypted reasoning; its enums keep values they don't know in `Other(String)`, since providers add effort levels often.
- **Reasoning blocks** hold the origin, summaries, text parts and opaque parts. An OpenAI reasoning item carries both an id and encrypted content and may have several text parts. A summary-only block still needs its origin to decide where it may be replayed.
- **Usage.** `Usage::input_tokens` excludes cache reads and writes, which are fields of their own ([usage](cross-format.md#usage)). `Usage::raw` keeps the provider's usage object with its origin, so an encoder overlays it only for its own dialect. Embedding vectors are `f64`, so provider values print back unchanged.
- **Errors.** `ErrorKind::Billing` exists for Anthropic `billing_error` (402) and OpenAI `insufficient_quota`, which no other kind describes faithfully.

## Streams

A KPP stream is `ResponseStart → (BlockStart → BlockDelta* → BlockStop)* → ResponseDelta* → ResponseStop`, with `Error` possible at any point and `Extra` carrying dialect events KPP does not model.

```mermaid
flowchart TD
  accTitle: The order of a KPP stream's events
  accDescr: A stream starts with ResponseStart. Then come any number of blocks, each BlockStart, any number of BlockDelta and BlockStop, then any number of ResponseDelta, and ResponseStop ends it. Error may come at any point.
  start[ResponseStart]:::accent
  subgraph blocks [Any number of blocks]
    bstart[BlockStart] --> bdelta[BlockDelta<br>any number] --> bstop[BlockStop]
  end
  start --> bstart
  bstop -- next block --> bstart
  bstop --> rdelta[ResponseDelta<br>any number]
  start -- no blocks --> rdelta
  rdelta --> stop[ResponseStop]:::accent
```

- **Block indexes** are KPP's own: 0, 1, 2, … in the order blocks start. Blocks may interleave (OpenAI streams parallel tool calls this way), so every event names its block.
- **Every lifecycle event carries `Extras`**, so a same-dialect replay reproduces the original events exactly, including per-event fields such as OpenAI's `obfuscation`.
- **Failures are reported in band:** the events decoded so far, then a final `StreamEvent::Error`, so nothing decoded earlier in the same chunk is lost.
- **Order never changes, but events may be held back.** OpenAI-compatible providers can send the response `id` and `model`, or a tool call's `id` and `name`, in a later chunk than the first. The OpenAI Chat Completions decoder then holds back the `ResponseStart` and the chunks without content until a chunk carries those values or content. It also holds back a tool call's `BlockStart` and every event after it. They wait until both the call's `id` and `name` have arrived, the block ends, or the stream ends or breaks ([OpenAI Chat Completions](openai-chat.md#streams-createchatcompletionstreamresponse)). No hold lasts past 1,024 events or 1 MiB of data: a held event takes far more memory than its bytes on the wire, so past that the decoder releases everything it holds, and a call still without an `id` gets a generated one. Usage that a provider sends while blocks are still open is held until they stop, so `ResponseDelta`s always come after the last `BlockStop`. When a stream ends early, because the provider's connection broke, the app left or the gateway ended it, `StreamDecoder::flush` releases what a decoder still holds without adding an error, and the gateway logs it with the reply and counts it in the usage estimate.

### Stream encoders

Every stream encoder can also write a keepalive frame; [keepalives](cross-format.md#keepalives) says when.

**Anthropic Messages.** Anthropic streams one content block at a time, while KPP streams from other dialects may interleave blocks: OpenAI streams parallel tool calls that way and closes every block at the end. The encoder is an explicit state machine:

- the first block that starts is active and is written as it arrives;
- blocks that start while another is active are pending and buffered in start order;
- when the active block stops, the next pending block is written, with its start, its buffered deltas, and its stop if it already came;
- a `ResponseDelta` with a stop reason, or `ResponseStop`, closes every open block first, and several `ResponseDelta`s merge into one `message_delta`, because the SDKs overwrite `stop_reason` with each one;
- a `ResponseDelta` of another dialect without a stop reason only updates the usage that the final `message_delta` reports, and leaves the blocks open.

Anthropic indexes are assigned in the order blocks are written. A stream that doesn't start with `ResponseStart` gets a `message_start` with an empty id.

**OpenAI Chat Completions.** Events decoded from Chat are grouped into their original chunks again with the chunk form markers, so a same-dialect replay reproduces every frame. A chunk's envelope keys are `id`, `object`, `created`, `model`, `service_tier` and `system_fingerprint`. When they differ from the envelope rebuilt from `ResponseStart`, the chunk records the differences as `env` and `env_absent`. Events from other dialects become one chunk each:

- the stream opens with a role chunk as soon as the response starts (`delta: {"role": "assistant", "content": "", "refusal": null}`, OpenAI's own first chunk), so the app hears from the stream while the model thinks;
- a tool call starts with a header chunk followed by argument chunks;
- usage is sent only when the app asked for it (`stream_options.include_usage`), as a last chunk with `choices: []`;
- `ResponseStop` writes `data: [DONE]`; an `Error` writes `data: {"error": …}` and ends the stream without `[DONE]`.

**OpenAI Responses.** For each KPP event, the stream engine produces the SSE events in the order OpenAI sends them, and assigns `sequence_number`s. These include every redundant one: `.done` events, part events, item events, and the final response object with all output items. The decoder runs the same engine as a shadow:

- every SSE event the engine would produce at that point is attached to the KPP event, with differences recorded as scoped overrides;
- attached events the original did not have are recorded in the form marker `skip`;
- events that arrive where the engine would not produce them are passed on as `Extra`.

A same-dialect stream is reproduced exactly, and a stream from another dialect becomes a complete, valid Responses stream.

## Wire structs

Wire structs must keep every field, including ones the struct does not declare, and must keep raw payloads (`RawValue`) byte for byte. `#[serde(flatten)]` can't do both: flattening buffers the input, and `RawValue` can't be read from a buffer, so tool arguments and schemas would lose their bytes. `wire::Ext<T>` does the same job without buffering:

- Every key of the JSON object that `T` does not declare is kept raw in `Ext::extra` and becomes KPP `Extras::fields`. A key whose name starts with `header:` or contains `.` would be mistaken for a forwarded header or a nested key path. Such an object is refused (`` the field `…` has a name Kaeso cannot carry; remove it ``): `InvalidRequest` in a request, `ProviderError` in a provider's reply.
- Every declared key whose received spelling `T` can't reproduce is kept raw in `Ext::verbatim` and becomes KPP `Extras::form`. Examples are `"x": null` for an `Option` skipped when `None`, `"flag": false` for a `bool` skipped when false, and `"list": []` for a `Vec` skipped when empty.

Serializing an `Ext<T>` writes `T`, then the verbatim keys `T` did not write, then the extra keys. A decode and encode round trip is therefore exact. A codec that changes a typed field, for example when translating from another dialect, always wins over a stale verbatim spelling. `wire::Maybe<T>` tells absent from `null` where the codec must see the difference.

Wire structs used inside `Ext` follow these rules:

- no `#[serde(flatten)]`, `alias`, `deny_unknown_fields`, untagged or internally tagged enums;
- tagged unions are dispatched on `"type"` with `wire::type_tag`;
- JSON objects with duplicate keys are refused;
- a field is declared only when the codec maps it to a typed KPP field; everything else stays undeclared on purpose and travels as extras.

The OpenAI Responses codec reads typed values with plain serde structs and writes with an ordered JSON tree (`openai_responses::node::Node`) that can embed raw JSON byte for byte; `serde_json::Value` sorts object keys and would reformat raw payloads. [How exact spellings survive](openai-responses.md#how-exact-spellings-survive) describes how it reproduces them.

## Request limits

Decoding a request costs far more memory than its body: every message, content block and tool becomes typed KPP values with their extras. A body of tiny items therefore used to take over 100 times its size. Every codec's `decode_request` first runs `limits::request_shape`, which counts the body and allocates nothing for it: a conversation without whitespace between its tokens, as SDKs and coding agents write it, usually in one scan, and any other body with serde's `IgnoredAny`. A request over a limit is refused with `InvalidRequest`, status 400, and the field in `param`, before any of it is decoded:

| Limit | Value | Counts | Source |
| --- | --- | --- | --- |
| `MAX_MESSAGES` | 100,000 | `messages` (Anthropic Messages, Chat Completions) or `input` items (Responses, OpenAI Decisions) | Anthropic's limit of 100,000 messages per request |
| `MAX_BLOCKS_PER_MESSAGE` | 10,000 | Content blocks of one message, input item or system prompt, with the blocks inside its tool results, or of a Gemini Decisions `input` | Far above any provider's image or document limit per request |
| `MAX_TOOLS` | 10,000 | `tools`, and Chat's `functions` | The catalog size of Anthropic's tool search |
| `MAX_EMBEDDING_INPUTS` | 2,048 | Inputs of an OpenAI Embeddings `input` array | OpenAI's limit of 2,048 inputs |
| `MAX_DECISION_QUESTIONS` | 1,000 | Questions of a decision request | Gemini's limit, the largest of the decision formats |
| `MAX_DECISION_OPTIONS`, `MAX_DECISION_LEVELS` | 255 | Options of one choice question (`criteria` or `choices`), levels of one score question (`criteria` or `levels`) | The largest limit of the decision formats |
| `MAX_DECISION_ASSETS` | 64 | Images in a decision request's `assets` | A memory guard; providers allow fewer |
| `MAX_DEPTH` | 127 | Levels of objects and arrays anywhere in the body, the outermost object included | The most serde_json parses whole under its recursion limit of 128 |

serde skips ignored and raw values without its recursion limit, so the codecs could otherwise walk a raw value of any depth one stack frame per level. `request_shape` counts the depth in one pass over the bytes, outside strings, and refuses a deeper body without `param`. The Responses codec's diff against its canonical encoding also stops at `MAX_DEPTH` and keeps the rest of a provider's reply raw, so a deep reply can't overflow the stack either.

A body that isn't JSON, or isn't shaped like the dialect's request, is counted as far as it can be read, and decoding it reports what is wrong. An escaped key such as `"messages"` counts like the key it spells. `request_shape` also returns the counts, the token ids of embedding inputs and the body's bytes, as `RequestShape`, so the gateway can estimate a request's memory before it decodes it. The gateway checks a body once with `limits::Checked::new`, which keeps the body with its shape, and decodes it with `dispatch::decode_checked_request`, which doesn't count it again.

The bytes leave out the whitespace that decoding drops, so padding there adds nothing. That is the whitespace between the tokens of the request object, its messages, items and inputs, their content blocks and the list of tools. Whitespace inside any other value counts, because a value kept raw, such as a tool's `parameters`, keeps it byte for byte.

All whitespace also counts inside a message or block that its decoder keeps whole as raw JSON:

- a Chat Completions `function` message;
- a content part that isn't an object or is of a type its message's role doesn't take;
- a Messages block that isn't an object or is of a type or `source` the codec doesn't know.

In an OpenAI Responses input item, all whitespace counts. That decoder keeps any item or part raw that doesn't parse as its type, which only decoding can tell.

## Server-sent events

`sse::SseParser` follows the [WHATWG event-stream algorithm](https://html.spec.whatwg.org/multipage/server-sent-events.html#event-stream-interpretation) for lines, comments, multi-line data, `id` (a value containing NUL is not an id) and `retry` (only ASCII digits that fit a `u64`). It differs on purpose where the specification would lose something:

- a frame without any `data:` line, such as `retry: 3000` or `event: ping` alone, is no event in the specification. The parser still returns it, with `has_data: false` and empty `data`, and the writer writes it back without a `data:` line;
- comments and unknown fields are reported instead of ignored, and an `id` or `retry` value the specification ignores is kept as an unknown field (`SseEvent::other`);
- a last frame that no blank line closes is still reported;
- a stream that ends in the middle of a line is reported as `SseError::Truncated` instead of being discarded;
- a frame whose first line is a field named with a leading U+FEFF is written after a blank line. A reader would otherwise take those bytes at the start of a stream for a byte order mark and drop them.

Every stream decoder passes a frame without data on as an `Extra` whose raw JSON has no `data` key. Every encoder writes such an `Extra` back without a `data:` line. In OpenAI Chat Completions, an `event: error` frame without data is such an `Extra`, not an error.

When a frame is decoded into KPP events, its `id`, `retry` and unknown fields are recorded as `{"id", "retry", "other": [[name, value], …]}` and written back. Anthropic Messages keeps them in the form marker `sse`, OpenAI Chat Completions in `sse` inside the `chunk` marker, and OpenAI Responses in the scoped form override `~sse`. A frame passed on as an `Extra` keeps them in the `Extra`.

Bytes can be fed in any chunks: lines may be split anywhere, even between the `\r` and `\n` of a CRLF line ending. A frame larger than the parser's limit (`sse::DEFAULT_MAX_FRAME_BYTES`, 16 MiB) is an error, which bounds the memory each stream can take.

## Model listings

Model listing (`GET /v1/models`, `GET /v1/models/{id}`) is part of KPP, with `ModelInfo`, `ModelLifecycle`, `ModelList` and `ModelsQuery`, so the gateway never has to know the wire shapes itself.

- **Ingress.** Every dialect uses the same path, so the path can't name the dialect: `dispatch::models_dialect` picks it from the headers (`anthropic-version` means Anthropic, `xi-api-key` ElevenLabs, `x-goog-api-key` without `authorization` Gemini, anything else OpenAI). `ModelList::page` applies `before_id`, `after_id`, `limit` and the lifecycle filter the same way for every dialect.
- **Egress.** To learn whether a provider serves a model to a key, the gateway sends the `GET /v1/models/{id}` that `dispatch::encode_model_request` builds, with the id as one percent-encoded path segment. The id `.` or `..` is `InvalidRequest`, because URL parsers drop such a segment even when it is percent-encoded. Any other id, `a/../b` included, stays one encoded segment. The Platform API is stricter when an id enters a catalogue: it also refuses `.` or `..` between slashes ([models and aliases](../../console/models-and-aliases.md#add-models)). It reads the answer with `decode_model`, and a 404 decodes as `NotFound`. A 404 there may also mean the provider has no such endpoint, so the gateway then reads the provider's listing. `dispatch::encode_models_request` builds `GET /v1/models` from a `ModelsQuery`, with only the paging and filters the dialect sends; anything else is `Unsupported`. `decode_models` reads each page.
- **Query strings** are split on `&` and `=` and percent-decoded as `application/x-www-form-urlencoded` (`+` is a space). Unknown parameters become extras under `query.<name>`.
- **Dates.** KPP stores Unix seconds. RFC 3339 date-times (Anthropic) and full dates (OpenAI `shutdown_date`) are converted with the proleptic Gregorian calendar, without a date library. Sub-second digits and offsets don't survive the conversion, so the exact received text is kept in the form marker `spelling` whenever encoding again would not reproduce it. A date after the year 9999 can't be written in RFC 3339: Anthropic `created_at` then gets the documented unknown value (the epoch), and other dates get `null`.
- **Absent or `null` fields.** An encoder fills a field KPP has no value for with the documented default; when the received body spelled that field differently, the form marker `none` says so.
