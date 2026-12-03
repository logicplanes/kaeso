---
title: OpenAI Chat Completions
description: How every field of the OpenAI Chat Completions format maps to KPP and back.
order: 5
nav: OpenAI Chat
---

Look up any field of the OpenAI Chat Completions format here: where it goes in KPP and the source of its mapping. Check it before you change how the codec reads or writes that field.

- **Codec:** `kaeso_codecs::openai_chat::OpenAiChat` (`crates/kaeso-codecs/src/openai_chat/`)
- **Endpoints:** `POST /v1/chat/completions` (JSON and SSE), and the [models](#models) endpoints shared by every OpenAI codec
- **Fixtures:** `crates/kaeso-codecs/fixtures/openai_chat/`
- **Other providers:** [Chat Completions providers](openai-chat-providers.md) covers how the codec adapts to each provider that speaks this format

**Sources.** The OpenAI OpenAPI spec at commit `e95c0fe615f45a19e8878af923a729948445a6bd` (schema names below), the [create reference](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create), the [streaming events reference](https://developers.openai.com/api/reference/resources/chat/subresources/completions/streaming-events) and the [error codes guide](https://developers.openai.com/api/docs/guides/error-codes).

## How to read the tables

- **typed**: a typed KPP field.
- **extras**: `Extras::fields` of the named item, bound to `openai_chat`. They stay within this dialect; another dialect refuses them with `Unsupported` ([extras](cross-format.md#extras)). Nested keys use key paths (`image_url.detail`).
- **form**: a codec-private `Extras::form` marker, presentation only, which other dialects ignore. `verbatim` markers keep `null` and `[]` spellings of declared keys, and of undeclared keys whose value is `null`.
- **Unsupported**: decoding or `check()` fails with `ErrorKind::Unsupported { feature }`; the feature is named in brackets.

**Numbers.** Typed numeric fields go through `u32`, `u64`, `i64` (`seed`) or `f64`. A value outside their range fails to decode, as `InvalidRequest` in a request and `ProviderError` in a reply, rather than being changed. Unknown fields are kept byte for byte, except keys whose names Kaeso can't carry ([below](#keys-kaeso-cant-carry)).

## Request: `CreateChatCompletionRequest`

| Wire field | KPP | Notes |
|---|---|---|
| `model` | `GenerateRequest.model` typed | |
| `messages` | `system` + `messages` typed | See [messages](#messages-chatcompletionrequestmessage). |
| `temperature`, `top_p` | `sampling.temperature`, `sampling.top_p` typed | Written as integers (`1`): form `integers`, the list of keys so written. The encoder writes such a key as an integer while its value is still a whole number, so `temperature: 1` comes back as `1`, not `1.0`; a changed value is written as the new value. From other dialects: the `f64` spelling (`1.0`). |
| `max_completion_tokens` | `sampling.max_output_tokens` typed | The spelling written for requests from every source dialect, unless the provider's profile asks for `max_tokens` ([provider profiles](openai-chat-providers.md#provider-profiles)). `CreateChatCompletionRequest` sets no minimum for it or for `max_tokens`, so every non-negative integer is kept, `0` included; a negative one is `InvalidRequest`. |
| `max_tokens` (deprecated) | `sampling.max_output_tokens` typed | Form `max_tokens: "max_tokens"`. Both present with the same value: form `"both"`. With different values `max_completion_tokens` wins and `max_tokens` becomes the extra `max_tokens (differs from max_completion_tokens)`, sent back as `max_tokens`; the key names the conflict when another dialect refuses it. |
| `stop` | `sampling.stop` typed | String spelling: form `stop: "string"`; `[]`: form `"array"`. More than four sequences: `Unsupported` (`stop`). |
| `seed` | `sampling.seed` typed | Sent as `random_seed` when the provider's profile says so ([provider profiles](openai-chat-providers.md#provider-profiles)). |
| `frequency_penalty`, `presence_penalty` | `sampling.*` typed | Integer spelling as for `temperature` (form `integers`). `0` is left out for a target without penalties ([neutral values](sampling.md#neutral-values)). |
| `n` | form `n` when `1` | `n > 1`: `Unsupported` (`n`, see [sampling](sampling.md)), as Kaeso's limit: one choice per request, so the app sends several requests for more; `0`: `InvalidRequest`. |
| `reasoning_effort` | `reasoning.effort` typed | From other dialects ([effort and budget](reasoning.md#effort-and-budget)): an explicit effort as is; Anthropic `thinking.disabled` becomes `none`; a budget becomes `low` (below 4,096), `medium` (4,096 to 16,383) or `high` (16,384 and more). Values `none` to `max`; unknown values are kept as `ReasoningEffort::Other` and passed through for Chat apps, while for requests from other dialects `check()` refuses values outside the spec enum (`reasoning.effort`). |
| `reasoning` `{effort, max_tokens, enabled, exclude}` (OpenRouter) | `reasoning` typed (`effort`, `budget_tokens`, `mode`, `exclude`) | OpenRouter's unified reasoning object. `max_tokens` (positive integer) sets `mode = Enabled` and `budget_tokens`; `enabled: true` sets `Adaptive` without forcing an effort; `enabled: false` sets `Disabled`; `exclude: true` hides reasoning from replies and streams while keeping `reasoning_tokens`. Conflicting combinations (`reasoning_effort` differing from `reasoning.effort`, `effort` with `max_tokens`, `enabled: false` with an effort or budget, `enabled: true` with `effort: "none"`, `max_tokens: 0`) are `InvalidRequest`. Unknown keys are extras `reasoning.<key>`, refused for providers without `with_reasoning_object()` and across dialects. Providers with `with_reasoning_object()` (OpenRouter, Vercel, Ollama Cloud) get the `reasoning` object back; OpenAI and other Chat providers get `reasoning_effort` (or their thinking switch). |
| `output_config` `{effort}` (Anthropic's) | `reasoning.effort` typed | Grok Build (formerly Cursor) sends it, and the Anthropic shapes below, for Claude models. Same as `reasoning_effort`; a different value beside it → `InvalidRequest`; other keys → `Unsupported`. |
| `response_format` `{type: text}` | `output = Text` typed | Form `response_format_text`; unknown keys are extras `response_format.<key>`. |
| `response_format` `{type: json_object}` | `output = JsonObject` typed | Unknown keys are extras `response_format.<key>`. |
| `response_format` `{type: json_schema, json_schema: {name, description, schema, strict}}` | `output = JsonSchema` typed | Unknown keys are extras (`json_schema.<key>` for nested ones). Missing `schema`: `{}` + form `schema_absent`; missing `json_schema` object: `InvalidRequest`. A schema from another dialect without a name is sent as `name: "response"` ([structured output](cross-format.md#structured-output)). |
| `response_format` other types | extras `response_format` | Same dialect only. |
| `tools[]` `{type: function, function: FunctionObject}` | `ToolDef::Function` typed (`name`, `description`, `parameters` raw, `strict`) | Unknown keys are extras (`function.<key>` nested). Names outside `[a-zA-Z0-9_-]{1,64}` from other dialects are rewritten deterministically (`EgressCtx::tool_names`). |
| `tools[]` other types (`custom`) | `ToolDef::Unknown` | Same dialect only. |
| `tool_choice` `"auto"`, `"none"`, `"required"` | `ToolChoice::Auto`, `None`, `Required` typed | |
| `tool_choice` `{type: function, function: {name}}` | `ToolChoice::Tool(name)` typed | With unknown keys: `ToolChoice::Unknown`. |
| `tool_choice` `{type: auto \| none \| any}`, `{type: tool, name}` (Anthropic's) | `ToolChoice::Auto`, `None`, `Required`, `Tool(name)` typed | Another key, or `name` on the wrong type → `InvalidRequest`. |
| `tool_choice` `allowed_tools`, `custom`, other strings | `ToolChoice::Unknown` | Same dialect only. |
| `parallel_tool_calls` | `parallel_tool_calls` typed | |
| `safety_identifier` | `user` typed | KPP `user` is the end-user id for abuse monitoring, which is what `safety_identifier` is. |
| `user` (deprecated) | `user` typed when `safety_identifier` is absent (form `user`); otherwise the extra `user (sent alongside safety_identifier)`, sent back as `user` | KPP `user` from other dialects is sent as `safety_identifier`. A provider whose profile has no end-user field gets neither ([provider profiles](openai-chat-providers.md#provider-profiles)). |
| `stream` | `stream` typed | `false`: form `stream_false`. |
| `modalities` | `output_modalities` typed | `[]`: form `modalities_empty`. Other dialects: `["text", "audio"]` when they ask for audio, because Chat's text is then the audio's transcript (`ResponseModalities`), otherwise `["text"]`; an image or other modality is `Unsupported`. |
| `audio.voice`, `audio.format` | `audio_output.voice`, `.format` typed | A custom voice object (`{"id": "voice_…"}`) and other keys: extras of `audio_output`. Other dialects: a voice must be one of `VoiceIdsShared` and the description's built-in voices (`alloy`, `ash`, `ballad`, `coral`, `echo`, `fable`, `nova`, `onyx`, `sage`, `shimmer`, `verse`, `marin`, `cedar`), and audio needs one; without a format Kaeso asks for `wav`, or `pcm16` when the request streams, and the reply decoder takes the media type from it. |
| `stream_options.include_usage` | `StreamMode::On { include_usage }` typed | `stream_options` absent: form `stream_options: "absent"`; without `include_usage`: form `"no_include_usage"`; other keys (`include_obfuscation`) are extras `stream_options.<key>`; with `stream` off: the whole object as form `stream_options_off`. Requests from other dialects always ask for `include_usage: true`. The gateway needs usage, so it sets `include_usage: true` on every streaming request and keeps the app's own request in `EncodeCtx`; the app's stream encoder then hides the usage chunk from apps that did not ask for it. |
| `functions` and `function_call` (deprecated, top level), `logit_bias`, `logprobs`, `metadata`, `moderation`, `prediction`, `prompt_cache_key`, `prompt_cache_options`, `prompt_cache_retention`, `service_tier`, `store`, `top_logprobs`, `verbosity`, `web_search_options` | extras | No KPP equivalent; refused across dialects ([extras](cross-format.md#extras), [sampling](sampling.md)), except `prompt_cache_key`, which is on the [extras allowlist](cross-format.md#extras): OpenAI Responses gets it, other formats drop it; and `prompt_cache_options` and `prompt_cache_retention`, which set how long Anthropic keeps the cache ([cache hints](cross-format.md#cache-hints)); and the [neutral values](sampling.md#neutral-values) `logprobs: false`, `top_logprobs: 0`, an empty `logit_bias` or `metadata`, `store: false`, `service_tier: "auto"` and `verbosity: "medium"`, which are left out and named in `kaeso-left-out`. `null` values are form. Towards Anthropic, for example, `functions` fails with `` `functions` comes from an OpenAI Chat Completions request and has no equivalent in Anthropic Messages. Remove it, or send the request to a model served through its original format. `` |
| unknown keys | extras | A key that starts with `header:` or contains `.` is refused ([keys Kaeso can't carry](#keys-kaeso-cant-carry)). |
| header `openai-beta` | extras `header:openai-beta` | Forwarded only when the request goes to Chat; on the [extras allowlist](cross-format.md#extras), so other dialects drop it. |

### Messages (`ChatCompletionRequestMessage`)

| Wire | KPP | Notes |
|---|---|---|
| leading `system` and `developer` messages | `GenerateRequest.system` blocks | The first block of each message carries form `message: {role, content}`, which keeps message boundaries, the role and the string or array spelling; the message's `name` and unknown keys are extras `message.<key>` on that block. A leading message whose first part is unknown stays a `Role::System` message and ends the leading run. From other dialects: one `system` message. |
| later `system` and `developer` messages | `Message { role: System }` ([system messages](cross-format.md#system-messages)) | `developer`: form `role: "developer"`. |
| `user` | `Message { role: User }` | `name` and unknown keys: message extras. |
| `assistant` | `Message { role: Assistant }`: content parts, then `refusal`, then `tool_calls` | `content` absent: form `content: "absent"`; `null`: verbatim; `[]`: no content, as for `null` (form `content: "array-empty"`); `name`, `function_call`: extras; `audio: {id}`, an earlier audio reply OpenAI keeps, becomes a `Block::Audio` with `Source::FileId` after the text, which works only at OpenAI ([files](cross-format.md#files)). `annotations` is not in the request schema, but the SDKs send it back with every reply: `[]` is verbatim (form), so the conversation can move to another provider; a non-empty value becomes `TextBlock.citations` of the first text block, bound to Chat (without text: extras `annotations`), which other dialects refuse (`citations`) and Chat sends back as `annotations`. From other dialects, text blocks go to `content`, the first refusal to `refusal` and tool calls to `tool_calls`, because Chat cannot interleave them; reasoning is dropped ([reasoning](reasoning.md)); a turn left with nothing Chat can show, such as reasoning only, is sent as `content: ""`, so the conversation keeps its turns and Chat's rule that an assistant message needs content unless it has `tool_calls` is met. |
| assistant `refusal` | `Block::Refusal` | |
| assistant `function_call` (deprecated) | extras `function_call` of the message | `null` is kept verbatim. Written back as it came; other dialects refuse it (`messages[i].function_call`). |
| assistant `reasoning_content`, `reasoning` (strings) and `reasoning_details` (OpenRouter's list of `reasoning.text`, `reasoning.summary` and `reasoning.encrypted` items) | `Block::Reasoning` before the content whenever one of them is there, with the first readable one's text, or none (`reasoning_details`: its `text` as text, its `summary` as summary), and all three as sent in form `replayed` | Apps send back the reasoning a Chat provider streamed them (Qwen Code, opencode, and the Grok Build TUI, formerly Grok CLI). Chat providers get the fields back as sent, except under `thinking_parts()` ([Chat providers](openai-chat-providers.md)); other dialects drop the readable reasoning ([reasoning](reasoning.md)). A request is never refused for them, whatever their value; `null` is kept verbatim. |
| `tool` messages | `Block::ToolResult` in a `Role::User` message; consecutive tool messages share one KPP message | `tool_call_id` becomes `call_id`; content parts become nested text blocks; unknown keys are extras of the tool result. `is_error` from other dialects is dropped, because Chat reports errors in the content ([tool errors](cross-format.md#tool-errors)). From other dialects, the tool results of a user message become `tool` messages, followed by a `user` message with the remaining blocks. |
| `function` messages (deprecated) | `Message { role: User }` holding one `Block::Unknown` with the whole message, plus message form `role: "function"` | Written back as it came; other dialects refuse it (`` `function` message ``). |
| `content` as string or array | form `content: "array"` (message or tool result); `[]`: form `"array-empty"` | A string is the default for one plain text block. `[]` is no content on an assistant message and one empty text block elsewhere ([empty content](cross-format.md#empty-content)). |
| a message without `role`, or with another role | `InvalidRequest` (`param` `messages[i]`) | |

Legacy function calling has no tool call ids, so its turns do not become KPP tool calls and results. Within this dialect they round-trip instead, with the top-level `functions` and `function_call` parameters as extras. The fixture is `fixtures/openai_chat/requests/legacy-functions.json`.

Other dialects refuse all of it with `Unsupported`, naming the parts as follows:

- the top-level parameters as `functions` and `function_call`;
- an assistant's `function_call` as `messages[i].function_call`;
- a `function` message as `` `function` message ``, with the hint `Remove the message, or send the request to a model served through its original format.`

### Participant names

A message's `name` tells apart participants of one role. Multi-agent frameworks set it: AutoGen on user messages, CrewAI on tool messages. No other format has the field, and OpenAI's own Responses API has none either.

So Kaeso leaves it out for every other format, and for a Chat provider whose profile refuses `name` on system, user and assistant messages, such as Groq. The reply's `kaeso-left-out` header names it by the message the app sent, such as `messages[1].name` (`openai_chat::names`).

At such a Chat provider, tool messages keep their `name`, as Mistral's recorded reply shows they may; other formats get none. Other Chat providers get every name as sent. A `name` sent as `null` is form: it's left out wherever a name is, without a header entry. Fixtures: `requests/autogen-user-name.json`, `requests/crewai-tool-name.json`.

### Content parts

| Wire | KPP | Notes |
|---|---|---|
| `text` | `Block::Text` | Unknown keys: block extras. |
| `prompt_cache_breakpoint` (text, image and file parts) | `cache: CacheHint { ttl: None }` bound to Chat | Both mark the end of a reusable prefix; the TTL comes from `prompt_cache_options`. Only hints from Chat are sent back; hints from other dialects are dropped ([cache hints](cross-format.md#cache-hints)). `mode` other than `explicit`: form `mode`. |
| `cache_control` `{type: ephemeral, ttl?}` on a text part (OpenRouter's, Anthropic's) | `TextBlock.cache` | Chat providers get the part as written; other values → `Unsupported` for other formats. |
| `image_url.url` (`https:`) | `Block::Image { source: Url }` | |
| `image_url.url` (`data:<type>[;params];base64,<data>`, RFC 2397, scheme and `base64` in any case) | `Block::Image { source: Base64 }` | A header other than `data:<type>;base64`, such as parameters (`;name=a.png`) or upper case, is kept exactly in form `data_url`, also for `file.file_data`. Data URLs that are not base64 or have no media type stay `Url`. |
| `image_url.detail` | extras `image_url.detail` | On the [extras allowlist](cross-format.md#extras): dropped silently for other dialects. |
| `file.file_data` (`data:` URL) | `Block::Document { source: Base64 }` | Bare base64 is taken as media type `application/pdf`, the only type in OpenAI's file inputs guide, with form `bare_file_data`, and is written back bare. |
| `file.file_id` | `Block::Document { source: FileId }` bound to the OpenAI file store ([files](cross-format.md#files)) | With `file_data` too: extras `file.file_id`. |
| `file.filename` | extras `file.filename` | The file name OpenAI requires next to inline `file_data`, not a title shown to the model, so it never becomes `DocumentBlock::title`. On the [extras allowlist](cross-format.md#extras). Inline documents from other dialects get `document.<subtype>`, such as `document.pdf`, as every example of OpenAI's [file inputs guide](https://developers.openai.com/api/docs/guides/file-inputs) sends one with `file_data`. |
| `input_audio` `{data, format}` (user) | `Block::Audio { source: Base64 }` | `wav` ↔ `audio/wav` and `mp3` ↔ `audio/mpeg` (`ChatCompletionRequestMessageContentPartAudio`); `aiff`, `aac`, `ogg`, `flac` and `m4a`, which OpenRouter passes on, ↔ `audio/aiff`, `audio/aac`, `audio/ogg`, `audio/flac`, `audio/m4a`. `prompt_cache_breakpoint` → `cache`. Another format, or Mistral's bare base64 string, → `Block::Unknown`. |
| `input_audio` `{data}` with a base64 data URL of audio (user) | `Block::Audio { source: Base64 }` with the URL's media type | QwenCloud's ASR models take inline audio this way, without `format` ([Qwen-ASR](https://www.alibabacloud.com/help/en/model-studio/qwen-asr-api-reference), `providers/alibaba/requests/doc-asr-data-url`). Written back as it came: the data URL, with a `format` only if one was sent. A link in `data` → `Block::Unknown`. |
| `video_url.url` (user; OpenRouter and Moonshot, not OpenAI) | `Block::Video { source: Url / Base64 }` | Data URLs as for `image_url`. |
| `refusal` (assistant) | `Block::Refusal` + form `part` | |
| other types, and `image_url` and `file` parts outside user messages, `refusal` parts outside assistant messages | `Block::Unknown` | Same dialect only. |

For KPP from other dialects, `check()` refuses:

- text documents, document URLs, and document `title`, `context` and `citations`;
- image file ids, and images, documents, audio and video in system and assistant messages; those in tool results move to the user message after them ([media in tool results](media.md#media-in-tool-results));
- audio that is not base64, or whose media type has no `input_audio.format` (`` audio media type `…` ``), and video, unless the profile takes `video_url` parts;
- audio in assistant messages other than OpenAI's audio ids, unless the block has a transcript, which is sent as the message's text;
- an image or other output modality, audio without a voice, a voice OpenAI doesn't list, and audio settings without audio output;
- refusals and citations outside assistant messages;
- other dialects' citations, through `check_foreign`;
- unknown reasoning modes and reasoning efforts outside the spec enum.

Budgets and `disabled` are converted ([effort and budget](reasoning.md#effort-and-budget)). These hints are dropped instead:

- reasoning blocks ([reasoning](reasoning.md));
- other dialects' cache hints ([cache hints](cross-format.md#cache-hints));
- `ToolResult::is_error`, whose information the error content carries ([tool errors](cross-format.md#tool-errors));
- other dialects' `reasoning.summary` and `reasoning.include_encrypted`, because Chat has no field that asks for them ([readable reasoning and summaries](reasoning.md#readable-reasoning-and-summaries));
- an OpenAI Responses `web_search` tool and `web_search_call` items, because Chat has no hosted web search ([tools left out](cross-format.md#tools-left-out));
- an OpenAI Responses `text.verbosity`, unless the provider profile takes `verbosity` ([conditional entries](cross-format.md#conditional-entries));
- `top_k`, which Chat doesn't have, unless the provider profile takes it (`with_top_k()`); named in `kaeso-left-out` ([top K](sampling.md#top-k)).

OpenAI Responses `custom_tool_call` and `local_shell_call` items and their outputs become tool calls and `tool` messages ([Codex tool history](cross-format.md#codex-tool-history)).

A body the codec can't read is `InvalidRequest` naming the field and what it must be, with `param` set, never a parser position: `` The request body is not a valid OpenAI Chat Completions request: `max_completion_tokens` must be an integer from 0 to 4294967295. ``

### Keys Kaeso can't carry

An unknown key whose name starts with `header:` or contains `.` can't be carried, because KPP spells headers and key paths that way. It is refused wherever the codec reads an object key by key:

- the body, `stream_options`, a `response_format` of type `text`, `json_object` or `json_schema` and its `json_schema`;
- function tools and their `function`, and a named `tool_choice` and its `function`;
- `system`, `developer`, `user`, `assistant` and `tool` messages;
- `text`, `refusal`, `image_url` and `file` parts with their `image_url`, `file` and `prompt_cache_breakpoint` objects;
- function tool calls and their `function`.

The request is then `InvalidRequest`, such as `` The request body is not a valid OpenAI Chat Completions request: the field `header:authorization` has a name Kaeso cannot carry; remove it. `` or, for a message, `` The request contains an invalid OpenAI Chat Completions user message: the field `a.b` has a name Kaeso cannot carry; remove it. `` A name longer than 64 bytes is cut and ends in `…`.

Objects kept whole, such as unknown parts, tools and tool choices, custom tool calls, `function` messages and other `response_format` types, are not looked into. In replies and stream chunks the same rule gives a `ProviderError` (in a stream, an `Error` event).

### Tool calls (`ChatCompletionMessageToolCall`)

| Wire | KPP | Notes |
|---|---|---|
| `id`, `function.name` | `ToolCallBlock.id`, `.name` | Names Kaeso rewrote are mapped back when a reply is decoded. A call in a reply without an `id`, or with `""`, gets `call_kaeso_<response id>_<n>` (the id's letters and digits, `n` its position), so apps in other formats can answer it; form `id` keeps the received spelling (`null` for absent) for Chat apps. Streams do the same with `n` the KPP block index and form `tc`. |
| `function.arguments` | `ToolCallBlock.arguments` raw | The JSON text inside the string, byte for byte. Text that is not valid JSON, or has surrounding whitespace, keeps its literal in form `arguments`; KPP then holds `{}` for blank text and otherwise the text as a JSON string. KPP's convention is that a JSON string in `ToolCallBlock.arguments` means the provider sent text that is not JSON, so for calls from other dialects the string's content is sent as `arguments`; objects, arrays and other JSON values are sent as their JSON text. |
| `index` in a request, a non-negative integer | form `index` | The number a stream delta gives the call (`ChatCompletionMessageToolCallChunk`), which Grok Build (formerly Cursor) and openai-python's streaming helper replay in requests. Finished history pairs calls and results by `id`, so other formats don't get it and `kaeso-left-out` doesn't name it. A Chat provider gets it as sent. `null` is form, like any `null`; any other value, and a number in a reply, is an extra. Fixtures: `requests/cursor-tool-call-replay.json`, `requests/openai-python-stream-replay.json`. |
| unknown keys | extras (`function.<key>` nested) | |
| `type: custom`, other types | `Block::Unknown` | Sent back in `tool_calls`. The message's form `kept_calls` lists the other types it kept, which tells such an entry from a content part kept whole. |
| `type` absent, with a `function` object | `Block::ToolCall`, form `no_type` | `ChatCompletionMessageToolCall` requires `type`, but some OpenAI-compatible providers leave it out; only function calls have a `function` object, so the call reaches every app. Written back without `type`. |

## Response: `CreateChatCompletionResponse`

| Wire field | KPP | Notes |
|---|---|---|
| `id`, `model` | `Response.id`, `.model` | From another format, the provider's id as it is ([reply ids](cross-format.md#reply-ids)). |
| `object` | none | Always `chat.completion`; another value, or none: form `object`. |
| `created`, `service_tier`, `system_fingerprint`, `metadata`, `moderation` | extras | A reply without `created` in its extras, such as one from another dialect, gets `EncodeCtx::created_at`, or `0`. |
| `choices` | `choices[0]` | More than one choice: `ProviderError`, since Kaeso refused any `n` above 1 in the request; none: `ProviderError`; an `index` other than 0: extras `choice.index`. A 200 body with an `error` object and no `choices`, which OpenRouter sends when the provider fails after the 200 ([errors and debugging](https://openrouter.ai/docs/api_reference/errors-and-debugging)), is decoded as that error, like a stream error. |
| `choices[0].logprobs` | extras `choice.logprobs` | `null`: verbatim. |
| `choices[0].finish_reason` | `Response.stop` | `stop` ⇄ `EndTurn`, `length` ⇄ `MaxTokens`, `tool_calls` ⇄ `ToolUse`, `content_filter` ⇄ `ContentFilter`, other values (such as `function_call`) ⇄ `Other`. From other dialects: `StopSequence` and `PauseTurn` become `stop`; `Refusal` becomes `content_filter`, because the answer was withheld. Other dialects' own values become the closest Chat one: `max_tokens`, `max_output_tokens` and `model_context_window_exceeded` become `length`, `tool_use` becomes `tool_calls`, `refusal` becomes `content_filter`, and anything else outside the spec enum becomes `stop`. A non-streaming response without `finish_reason`, which the spec requires: `ProviderError`. |
| `message.content` | `Block::Text` | From other dialects all text blocks are joined without a separator, because Chat has no content parts in responses. There is no separator because Anthropic splits one answer into several text blocks around citations, and the streamed deltas, which carry no separator either, must add up to the same `content`. `content: ""` beside tool calls, as DeepSeek answers a tool turn, is no text block: form `empty_content`, written back as `""` to Chat apps. Other formats get no empty message, which OpenAI never sends before a call and which a Responses app with `store` on would point back to by id (`providers/deepseek/responses/recorded-thinking-tools-auto.json`). |
| `message.content` as an array of parts (Mistral, not in the OpenAI spec) | `Block::Text` for each part that is exactly `{type: "text", text}`; under a profile with `thinking_parts()`, `Block::Reasoning` for a `thinking` part ([Chat providers](openai-chat-providers.md)); `Block::Unknown` for every other part. Without that profile: form `content_parts` | Without `thinking_parts()`, written back as the same array. With it, Chat apps get a string `content` (`null` without text) and `reasoning_content`, never an array. Other dialects get the text and the reasoning; unknown parts reach only Chat apps written back as an array ([replies](cross-format.md#replies)). Source: Mistral's `AssistantMessage.content` (`ContentChunk[]`, https://docs.mistral.ai/openapi.yaml) and the recording `fixtures/openai_chat/providers/mistral/responses/recorded-reasoning-effort-high.json`; what Chat apps get is `fixtures/openai_chat/providers/mistral/for-chat-apps/`. |
| `message.reasoning_content`, `message.reasoning` and other keys a profile names in `reasoning_fields` | `Block::Reasoning` first, form `reasoning_field` | Only under a profile that names the key ([provider profiles](openai-chat-providers.md#provider-profiles)); otherwise extras `choice.message.<key>`. Written back to the same key for Chat apps. |
| `message.annotations` | `TextBlock.citations` (raw, bound to Chat) | Without content: extras `choice.message.annotations`. Citations of other dialects are left out ([replies](cross-format.md#replies)). |
| `message.refusal` | `Block::Refusal` | |
| `message.tool_calls` | `Block::ToolCall` or `Block::Unknown` | As in requests. |
| `message.audio` | `Block::Audio` after the text: base64 `data` with the media type of the request's `audio.format` (`wav` `audio/wav`, `mp3` `audio/mpeg`, `flac`, `opus`, `aac`, `pcm16` `audio/l16; rate=24000; channels=1`), `transcript` typed, `id`, `expires_at` and other keys block extras | From other dialects: the first audio block, Gemini's 16-bit PCM pieces joined; `id` `audio_<reply id>`, `expires_at` the reply's `created`, because nothing is kept for a later turn, and `transcript` `""` when there is none. |
| `message.function_call`, unknown keys | extras `choice.message.<key>` | |
| reasoning, unknown blocks of other dialects | none (or `message.reasoning` for OpenRouter requests, `message.reasoning_content` with `reasoning_effort`) | Left out of a Chat reply ([replies](cross-format.md#replies)), except when the request sent OpenRouter's `reasoning` object without `exclude: true`, in which case readable reasoning is written to `message.reasoning`, or a `reasoning_effort` other than `none`, which writes it to `message.reasoning_content` ([readable reasoning](reasoning.md#readable-reasoning-and-summaries)). With `exclude: true`, reasoning fields are omitted from replies of every dialect while `usage.completion_tokens_details.reasoning_tokens` is kept. The gateway keeps replayable reasoning for the next turn, keyed by the tool calls it came before ([reasoning kept by the gateway](reasoning.md#reasoning-kept-by-the-gateway), `kaeso_codecs::continuity`). |

A reply from another dialect spells empty values as OpenAI does: `content: null`, `refusal: null`, `annotations: []` and `logprobs: null`.

### Usage (`CompletionUsage`)

The KPP fields follow the [usage](cross-format.md#usage) convention.

| Wire | KPP |
|---|---|
| `prompt_tokens − cached_tokens − cache_write_tokens` | `input_tokens` |
| `prompt_tokens_details.cached_tokens` | `cache_read_tokens`, at most `prompt_tokens`; `cache_write_tokens` at most what is left |
| `prompt_tokens_details.cache_write_tokens` | `cache_write_tokens` |
| `completion_tokens` | `output_tokens` (includes reasoning; when `total_tokens` is `prompt_tokens + completion_tokens + reasoning_tokens`, as SpaceX counts, the reasoning tokens are added to it); `null`, as for `prompt_tokens` and `total_tokens`, counts as absent (0) and stays in `raw` |
| `completion_tokens_details.reasoning_tokens` | `reasoning_tokens` |
| `total_tokens` | derived (`prompt_tokens + completion_tokens`); not stored separately, kept in `raw` |
| `prompt_tokens_details.audio_tokens`, `text_tokens`, `image_tokens`, `completion_tokens_details.audio_tokens`, `text_tokens`, `accepted_prediction_tokens`, `rejected_prediction_tokens` | `raw` only (breakdowns of the typed totals) |
| the whole object | `raw`, sent back unchanged while the typed fields still match it; otherwise the typed fields win and the raw object adds the other keys |

From other dialects: `prompt_tokens = input + cache_read + cache_write`, `prompt_tokens_details.cached_tokens = cache_read`, plus `cache_write_tokens` when it is not zero, and `completion_tokens_details.reasoning_tokens` when KPP has a reasoning count.

With a pricer in `EncodeCtx`, the encoder writes the request's cost into `usage` as `cost`, `cost_partial`, `cost_currency`, `cost_in_currency`, and into a stream's last usage event ([cost in usage](cross-format.md#cost-in-usage)).

## Streams: `CreateChatCompletionStreamResponse`

Bare `data:` frames, one JSON chunk each, ending with `data: [DONE]`.

| Wire | KPP event | Notes |
|---|---|---|
| first chunk | `ResponseStart { id, model }` | `created`, `service_tier`, `system_fingerprint`: extras; `object` other than `chat.completion.chunk`, or none: form `object`. When the first chunk has no content and an empty or missing `id` or `model`, the start and the chunks without content after it are held back until both values are known or a chunk carries content (a block or response delta); the start then goes out with the values known by then, each from the first chunk that had it non-empty. |
| `id`, `object`, `created`, `model`, `service_tier`, `system_fingerprint` on every chunk | none | The envelope repeats. Where a chunk's envelope differs from the one the encoder rebuilds from `ResponseStart`, form `chunk.env` keeps the chunk's values and `chunk.env_absent` the keys it lacks, so every chunk, the first included, is written back as it came. Chunks that match follow `ResponseStart`, so a gateway that rewrites `id` or `model` there rewrites them. |
| `choices[0].delta.role` | form `chunk.role` | From other dialects the stream opens with a role chunk as soon as the response starts, `delta: {"role": "assistant", "content": "", "refusal": null}`, OpenAI's own first chunk of a text reply, so the app hears from the stream while the model thinks ([keepalives](cross-format.md#keepalives)). |
| `choices[0].delta.content` | `BlockStart(Text)` once, then `BlockDelta(Text)` | Every piece; a `""` while no text block is open opens none, form `chunk.et`, so other formats get no empty text. That covers OpenAI's opening chunk, OpenRouter's second finish chunk with the usage, and the one DeepSeek ends a tool turn with (`fixtures/openai_chat/providers/openrouter/streams/recorded-free-stream.sse`, `providers/deepseek/streams/recorded-thinking-tools-stream.sse`). |
| `choices[0].delta.content` as an array of parts (Mistral) | `BlockDelta(Text)` for each part that is exactly `{type: "text", text}`; under `thinking_parts()`, `BlockDelta(ReasoningText)` for each text of a `thinking` part, form `rf`, with the part's other keys (`closed`, `signature`) in form `thinking` on its last delta, as a reply's reasoning block keeps them. Every other part (`reference`) and every chunk of a `thinking` array that isn't text becomes a `BlockStart(Unknown)` with form `part` (`content` or `thinking`), followed by its `BlockStop`, as a reply keeps them as `Block::Unknown`; a `thinking` part with other keys but no readable text is kept whole the same way. Without it, the other parts are chunk extras `delta.content` and form `cs` records where each part sat | Without `thinking_parts()`, Chat apps get the same array back. With it, they get a string `content` and `reasoning_content`, and a chunk with nothing readable comes without `content`; the kept parts stay in the logged reply only, as in replies. Other dialects get the text and the reasoning and leave the rest out. Mistral streams its thinking this way, and the first answer token can share an array with it (`fixtures/openai_chat/providers/mistral/streams/recorded-reasoning-effort-high-stream.sse`). References, on their own and inside `thinking`, follow Mistral's OpenAPI document (`ReferenceChunk`, `ThinkChunk`) in the constructed `fixtures/openai_chat/providers/mistral/streams/reference-chunks.sse`. |
| `choices[0].delta.reasoning_content`, `delta.reasoning` and other keys a profile names in `reasoning_fields` | `BlockStart(Reasoning)` once, then `BlockDelta(ReasoningText)`; form `chunk.rf` | Only under a profile that names the key; otherwise chunk extras `delta.<key>`. The reasoning block stops when text, a refusal or a tool call starts. Chat apps get the key back in the same chunk. |
| `choices[0].delta.refusal` | `BlockStart(Refusal)` once, then `BlockDelta(Refusal)` | |
| `choices[0].delta.tool_calls[]` with a new `index` | `BlockStart(ToolCall { id, name })` + `BlockDelta(ToolArguments)` for `arguments` | KPP block indexes follow the order blocks start; the Chat `index` maps to the KPP index. Rewritten names are mapped back. Shape differences (a missing `id`, `type`, `function`, `name` or `arguments`, an unexpected `index`): form `tc`. Unknown keys: extras `tool_call.<key>` and `tool_call.function.<key>`. A `type` other than `function`: `BlockStart(Unknown)`, and its later entries `BlockDelta(Unknown)`. An entry without a non-empty `id` or `name`, which some OpenAI-compatible providers send in a later chunk: the `BlockStart` and every event after it are held until both arrived, the block ends, or the stream ends or breaks; the header then carries the late `id` and `name`, names mapped back. Form `tc` keeps an `id` or `name` the first entry had as `""`. |
| `choices[0].delta.tool_calls[]` with a known `index` | `BlockDelta(ToolArguments)` | A repeated or late `id`, `type` or `name`: form `tc`, the name mapped back, so a Chat app gets the name it defined in every chunk. A different non-empty `id` where the call already has one is a new call that reuses the index: the earlier block stops and a new `BlockStart` begins, with form `tc.index`. |
| `choices[0].finish_reason` | `BlockStop` for every open block, then `ResponseDelta { stop }` | Mapped as for responses. `""`, which is no finish reason, counts like `null`: form `chunk.cv`. A finish chunk's `content: ""` opens no text block, as under `delta.content`. |
| `usage` (chunk with `choices: []`) | `ResponseDelta { usage }` | Usage as in [usage](#usage-completionusage), raw kept. `choices` empty or absent: form `chunk.ch`. |
| `usage` on a chunk before `finish_reason` | held, form `chunk.u` | Running usage, which vLLM-based providers send on every chunk with `stream_options.continuous_usage_stats`, and StepFun and Cloudflare without being asked. KPP reports usage only after the last block stops, so the decoder keeps the latest. Usage on the finish chunk or a later chunk replaces it; otherwise the decoder sends it as a `ResponseDelta { usage }` of its own right before `ResponseStop`, at `[DONE]` or when the stream ends after the finish chunk without one. The finish chunk's own `ResponseDelta` carries only the stop reason then. Form `chunk.u` keeps each chunk's object. A Chat app that asked for usage gets those chunks back with `usage: null` and the newest usage in a last chunk of its own (see below), or every chunk as it came when it asked for `stream_options.continuous_usage_stats`; an app that did not ask gets no usage, and a chunk that held only usage is left out for it. Cloudflare's Workers AI models count only each chunk's own tokens. For the model ids `incremental_usage()` names (`@cf/`), the decoder adds the counts up. Each chunk, form `chunk.u` and an app's chunks included, then carries the sum in place of its own count. After the finish, a count at least as high as the sum in every token is the total and takes the sum's place. Only token counts and `neurons` add up; other values are the newest. The fixture is `fixtures/openai_chat/streams/usage-every-chunk.sse`. |
| `usage: null`, `logprobs: null`, `finish_reason: null`, `content: null`, `refusal: null` | form `chunk.kv`, `cv`, `dv` | |
| `choices[0].logprobs`, unknown choice keys | extras `choice.<key>` on the chunk's first event | |
| `delta.audio` | `BlockStart(Audio)` once (its `id` in the start's extras), then `BlockDelta(Audio { data, transcript })` | `expires_at` and other keys: extras of the delta. From other dialects: `{"id": "audio_<reply id>"}` first, then one chunk per piece. |
| `delta.function_call`, unknown delta keys | extras `delta.<key>` | A chunk after the first with no typed content at all is an `Extra` (`{"event": null, "data": <chunk>}`). |
| `obfuscation` | form `chunk.obf` | Not sent to apps when the events came from another dialect. |
| `moderation`, unknown chunk keys | extras on the chunk's first event | |
| `data: [DONE]` | `ResponseStop` (after the `BlockStop`s of blocks still open) | A stream that ends after `finish_reason` without `[DONE]`: `ResponseStop` with form `no_done`; one that ends earlier, with or without `[DONE]`: `Error`, because the reply was cut off. A `[DONE]` frame with SSE fields is an `Extra`, and the stream then ends as one without `[DONE]`. |
| `data: {"error": {…}}` | `Error`, decoded like an error body without a status | The decoder stops. Encoded as the same frame; no `[DONE]` follows. Also when the chunk carries `choices` as well, as OpenRouter sends mid-stream errors ([errors and debugging](https://openrouter.ai/docs/api/reference/errors-and-debugging)); fixture `fixtures/openai_chat/streams/error-in-chunk.sse`. |
| `choices[0].finish_reason: "error"` without an `error` object | `Error` (`ProviderError`) | Not a finished reply. The chunk is kept in `KppError.raw` and sent back to Chat apps as it came. |
| `event: error` frames with data, which some OpenAI-compatible providers send | `Error` | Decoded like an error body without a status; encoded as a `data:` frame. Without data, such a frame is an `Extra`. |
| a `data:` frame that is not JSON, a chunk Kaeso cannot read | `Error` (`ProviderError`) | The decoder stops. |
| SSE comments, frames without data or with empty data, other named events, frames after `[DONE]` | `Extra` (`{"comment"}` or `{"event", "data", "text", "id", "retry", "other"}`, without `data` for a frame that had none and with `text: true` when the data is not JSON) | Same dialect only; written back as they came. |
| several choices, a choice `index` other than 0 | `Error` with `ProviderError` | |

Chunk grouping: the first event of each chunk carries the form marker `chunk`, and the others carry `in_chunk`, so the encoder writes them back as one frame. The marker holds `n`, the number of events from that chunk, plus the shape markers above.

An open chunk is written as soon as an event arrives that is not part of it: another dialect's event, `[DONE]` or an error. This way a dropped event never puts a chunk after `[DONE]`. No chunk is written after `[DONE]` or an error. Tool arguments for a block Chat cannot show are left out. A tool call from another dialect whose arguments stayed blank, such as Claude's call to a tool without parameters, gets one more chunk with `arguments: "{}"` when its block stops ([tool call arguments](cross-format.md#tool-call-arguments)).

SSE framing follows the spec ([server-sent events](codec-design.md#server-sent-events)): an `id` that contains NUL, or a `retry` that is not ASCII digits fitting a `u64`, counts as an unknown field. OpenAI sends no SSE `id`, `retry` or unknown fields. A chunk that has them keeps them in form `chunk.sse` as `{"id", "retry", "other": [[name, value], …]}`. The chunk is decoded like any other, and the fields are written back to Chat apps.

A frame without a `data:` line, such as `retry: 3000` or `event: ping` alone, is not an event under the spec. It becomes an `Extra` whose raw JSON has no `data` key, and is written back without a data line. Named events and frames after `[DONE]` are kept whole and replayed only to Chat apps.

OpenAI sends a tool call's `id`, `type` and `function.name` in its first chunk, but the schema allows them in a later chunk. Some OpenAI-compatible providers send `id` and `name` there, after a first chunk with `choices: []` and an empty `id` and `model`.

Anthropic and Responses announce both when a block starts, so the decoder holds the start and the call until it knows them, as above. The order of events never changes. Streams that stay in this format replay every chunk exactly. The fixture is `fixtures/openai_chat/streams/late-envelope-and-tool-header.sse`.

Events from other dialects become one chunk each, after the opening role chunk, with `logprobs: null` and `finish_reason`. Tool indexes are assigned in the order tool calls start. Citations, opaque data, unknown blocks and extras of other dialects are left out ([replies](cross-format.md#replies)); reasoning is left out too unless the request sent OpenRouter's `reasoning` object without `exclude: true`, in which case reasoning text and summaries stream as `delta.reasoning`, or a `reasoning_effort` other than `none`, which streams them as `delta.reasoning_content`. With `exclude: true`, reasoning deltas are hidden for every dialect while usage keeps `reasoning_tokens`.

While such left-out content arrives, the encoder writes paced SSE comments (`: keepalive`), which the SSE spec and the SDK parsers ignore. It writes one once 1,024 bytes of hidden text and of extra events from another dialect, such as Anthropic `ping`, have built up ([keepalives](cross-format.md#keepalives)). `StreamEncoder::keepalive` gives the gateway the same frame for silence upstream.

Usage is written only when the app asked for it (`EncodeCtx::stream` with `include_usage`). Every chunk then has `usage: null`, and a final `choices: []` chunk carries the usage. From other dialects this is the latest usage, with the input counts from `ResponseStart` when the later report has none.

A Chat provider's own streams get the same shape, wherever the provider puts the usage: DeepSeek and Mistral on the chunk that finishes, Groq there and in a chunk of its own, Cloudflare on every chunk. A chunk with a choice that carries usage goes with `usage: null`, and chunks without a `usage` key keep their shape. The newest usage goes in a chunk of its own with `choices: []` before `[DONE]`, or the provider's own `choices: []` usage chunk goes there as sent; one that comes before the finish chunk waits for the end as well. So clients that add up every chunk's usage, as LangChain does, count it once. An app that asks for the usage on every chunk with vLLM's `stream_options.continuous_usage_stats` gets those chunks as sent, Cloudflare's with the counts added up. `passthrough::for_stream`, which forwards a stream of the same dialect without decoding it, does the same, and the round trip of such a fixture expects this shape (`test_support::chat_usage_in_its_own_chunk`).

## Errors (`ErrorResponse`)

The error body is `{error: {message, type, param, code}}`.

| Signal | `ErrorKind` | Encoded for KPP errors from elsewhere |
|---|---|---|
| `code: context_length_exceeded` | `ContextTooLong` | 400 `invalid_request_error`, code `context_length_exceeded` |
| `type` or `code` `insufficient_quota`, billing codes | `Billing` | 429 `insufficient_quota`, code `insufficient_quota` |
| `code` `server_is_overloaded` or `service_unavailable_error` | `Overloaded` | see 503 |
| `code` `content_policy_violation`, `content_filter`, `bio_policy`, `cyber_policy`, `misalignment_policy_violation` or `image_content_policy_violation` | `ContentFiltered` | 400 `invalid_request_error`, code `content_policy_violation` |
| `code` `400003`, `400004` or `451001` (Tencent TokenHub) | `ContextTooLong`, `NotFound` or `ContentFiltered` | as for those kinds |
| 400, 409, 422 | `InvalidRequest` (and `Unsupported` when encoding) | 400 `invalid_request_error` |
| 401 | `Authentication` | 401 `invalid_request_error` |
| 402 | `Billing` | 429 `insufficient_quota`, code `insufficient_quota` |
| 403 | `PermissionDenied` | 403 `request_forbidden` |
| 404 | `NotFound` | 404 `invalid_request_error` |
| 413 | `RequestTooLarge` | 413 `invalid_request_error` |
| 429 | `RateLimited` | 429 `rate_limit_error`, code `rate_limit_exceeded`; with `retry: after_reset`, a quota used up until it resets, 429 `insufficient_quota`, code `insufficient_quota` |
| 503 | `Overloaded` | 503 `service_unavailable_error`, code `server_is_overloaded` |
| 408, 504, `code` `vector_store_timeout` | `Timeout` | 504 `server_error`, code `timeout` |
| other | `ProviderError` | its 5xx status (not 503) or 500, `server_error` |
| `error.misalignment` (`MisalignmentErrorDetailsResource` in the `Error` schema), unknown `error` keys | kept in `KppError.raw` (the whole body) | Sent again only when the error came from Chat. |

A code named in the table, in `code` or `type`, wins over the status. The codes of the status-based kinds are `rate_limit_exceeded`, `rate_limit_error`, `slow_down`, `invalid_request_error`, `invalid_prompt`, the image codes and `server_error`. They decide only for an error without an HTTP status: a stream error, or an error in the body of a 200 reply.

For such an error, a numeric `code` between 400 and 599 decides the kind as a status would. OpenRouter sends the HTTP status this way, but the error still has no status.

HTTP 402 is how OpenAI-compatible providers such as DeepSeek report an exhausted balance ([DeepSeek error codes](https://api-docs.deepseek.com/quick_start/error_codes)), so it is `Billing` whatever its `code` says.

The Responses and Embeddings codecs use the same code table (`openai_responses::error`), so an error in the OpenAI shape has the same kind, `type` and `code` in every OpenAI API. The OpenAI SDKs choose their exception class by status, so `type` only adds information.

`retry-after-ms` or `retry-after` becomes `retry_after`. It is written as `retry-after` in whole seconds, rounded up, plus `retry-after-ms`, rounded up, when the delay has a fraction of a second. `param` becomes `KppError.param` when it is a string. An error decoded from Chat is encoded again with its original status, and with its original body when that body has an `error` object.

A body Kaeso cannot read as an `ErrorResponse` takes its kind from the HTTP status alone (table above) and keeps the raw body. Without a status, as in a stream, its kind is `ProviderError`. Such bodies include an HTML 429 from a proxy, a plain-text 503, `{"error": "rate limited"}` and a body with a key Kaeso cannot carry.

A string `error` becomes the message. Three other shapes are read too: `{"object": "error", "message", "type", "param", "code"}` (Mistral, vLLM), also without `object` when `type` is a string (Cerebras), whose string `message` is the message, whose `type` and `code` (a number is a status) count towards the kind, whose `param` becomes `KppError.param`, and whose `raw_status_code` is the status when a stream has none; validation errors under `detail`, a list of `{loc, msg}` at the top or in `message` (Mistral's `HTTPValidationError`), which become one message with `<msg> (`<path>`)` per entry joined by `; `, the path written as the request does (without the union members FastAPI names: `str`, `list[…]`, and a role or chunk type after an index) and in `param` when there is one entry; and a string `detail`, a `detail` object's `message` or a bare string `message` (also next to `error: null`), quoted as `` The provider returned an error (HTTP 404): Not Found. ``. In a stream, a frame with `object: "error"` ends the stream with that error. Otherwise, the message is `` The provider returned an error (HTTP 503) that is not in the OpenAI error format: <body> ``. The body is cut after 500 bytes, and in a stream the message has no HTTP part. A readable body without a message gets `The provider returned an error without a message.`

The codec reads no meaning from the text. A provider whose answer to a wrong key has no authentication status names that message in `refused_key_messages` in `crates/kaeso-core/src/provider.rs`. The gateway then reports such an error as `Authentication` (SpaceX's `Incorrect API key provided` with HTTP 400). In the same way, a provider whose context-window error has no code of its own names a part of its message in `context_window_messages`, and the gateway reports it as `ContextTooLong` (Mistral's `too large for model with`).

## Models

`GET /v1/models` and `GET /v1/models/{model}` are implemented in `crates/kaeso-codecs/src/openai_models.rs`, shared by the Chat, Responses and Embeddings codecs, because all OpenAI APIs list models in one shape. The fixtures are in `fixtures/openai_chat/models/`, and all three codecs round-trip them. Sources: the spec's `Model` and `ListModelsResponse` schemas and the `listModels` and `retrieveModel` operations, whose `x-oaiMeta` examples serve as fixtures. An app's request is OpenAI when it carries no header that names another format (`dispatch::models_dialect`, see [model listings](codec-design.md#model-listings)); the gateway then encodes with `openai_chat`.

### Query parameters

`listModels` documents none. Every parameter, percent-decoded, is kept as an extra `query.<name>` of the decoding dialect: a string, or an array when it is repeated. Malformed escapes are `InvalidRequest`.

OpenAI does not page, so the gateway calls `ModelList::page` without a default limit, and an OpenAI app always gets the whole list. The `{model}` path segment arrives percent-encoded, since fine-tuned ids contain `:`, and the gateway's router decodes it.

### `Model` ⇄ `kaeso_kpp::ModelInfo`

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

The gateway lists models from its catalogue: it sets `owned_by` to the provider id and `created_at` to the model's release date when the catalogue has one. It fills the written-only fields from the catalogue too ([listing models](../../api/model-api.md#listing-models)). They are the fields of OpenRouter's listing (fixture `providers/openrouter/models/list-recorded.json`), which apps that read OpenAI-format listings take a model's name, limits, modalities and prices from. The codec doesn't read them: a listing that sends them, such as OpenRouter's, keeps them as extras and gets them back as sent, and the gateway's provider detection reads `context_length` from there.

A field received absent, or `null` where the default is a value, is recorded in form `none` and written the same way; `shutdown_date` is optional in the spec. `object` is required in the spec, but OpenRouter's listing ([`GET /api/v1/models`](https://openrouter.ai/docs/guides/overview/models)) leaves it out of the list and of every model, so it is read the same way (fixture `providers/openrouter/models/list-recorded.json`). A `shutdown_date` that is not a `full-date` is `ProviderError`. Extras from any of the three OpenAI dialects are honoured by all three encoders.

### `ListModelsResponse` ⇄ `ModelList`

| Wire field | KPP |
|---|---|
| `object` (`"list"`, optional) | form `object`, only when it differs; absent or `null` in form `none` |
| `data` | `models` |
| unknown keys | extras fields |
| a bare array of models instead of the object, as Together AI sends it | `models`, form `bare_list` |
| `models` with a `slug` per model instead of `data`, as `GET /v1/models` answers a ChatGPT plan's access token ([models and inference](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference)) | `models`, each `slug` the `id` and the other fields extras fields; form `plan_list` |

Towards OpenAI apps some data is lost: `lifecycle`, `deprecated_at`, `has_more` and other dialects' extras (Anthropic `capabilities`, `line`) have no field and are left out ([replies](cross-format.md#replies)). A `retires_at` that is not midnight UTC is cut to its UTC date, and one after the year 9999 is written as `shutdown_date: null`. `created` is an integer and is written as stored, so a millisecond value stays one.

`encode_model_request` builds `GET /v1/models/{model}` without headers or body (the spec's `retrieveModel`); the gateway adds the key. `encode_models_request` builds `GET /v1/models` (the spec's `listModels`, which takes no query parameters, so a query with `limit`, `after_id`, `before_id`, `lifecycle` or other parameters is `Unsupported`). In `decode_models` and `decode_model`, a status other than 2xx goes to `decode_error`. The id `.` or `..` is `InvalidRequest`, because URL parsers drop such a segment even when it is percent-encoded.
