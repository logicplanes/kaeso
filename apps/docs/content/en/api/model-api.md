---
title: Model API
description: The endpoints apps call, how they authenticate and how they name models.
order: 1
---

Apps call the model API with the official OpenAI and Anthropic SDKs, or with Google's Gen AI SDK: point the SDK at your install and pass a Kaeso API key. Kaeso translates each request into the format of the model's provider and the reply back, streams included.

With the OpenAI SDK, this Chat Completions request is served by Claude:

```bash tab="curl"
curl https://kaeso.example.com/v1/chat/completions \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{
    "model": "claude-haiku-4-5",
    "messages": [
      {"role": "user", "content": "Write a haiku about gateways."}
    ]
  }'
```

```python tab="Python"
import os
from openai import OpenAI

client = OpenAI(
    base_url="https://kaeso.example.com/v1",
    api_key=os.environ["KAESO_API_KEY"],
)

completion = client.chat.completions.create(
    model="claude-haiku-4-5",
    messages=[{"role": "user", "content": "Write a haiku about gateways."}],
)
print(completion.choices[0].message.content)
```

```ts tab="TypeScript"
import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "https://kaeso.example.com/v1",
  apiKey: process.env.KAESO_API_KEY,
});

const completion = await client.chat.completions.create({
  model: "claude-haiku-4-5",
  messages: [{ role: "user", content: "Write a haiku about gateways." }],
});
console.log(completion.choices[0].message.content);
```

With the Anthropic SDK, the same request in the Messages format:

```bash tab="curl"
curl https://kaeso.example.com/v1/messages \
  -H "x-api-key: $KAESO_API_KEY" \
  -H "anthropic-version: 2023-06-01" \
  -H "content-type: application/json" \
  -d '{
    "model": "claude-haiku-4-5",
    "max_tokens": 200,
    "messages": [
      {"role": "user", "content": "Write a haiku about gateways."}
    ]
  }'
```

```python tab="Python"
import os
from anthropic import Anthropic

client = Anthropic(
    base_url="https://kaeso.example.com",
    api_key=os.environ["KAESO_API_KEY"],
)

message = client.messages.create(
    model="claude-haiku-4-5",
    max_tokens=200,
    messages=[{"role": "user", "content": "Write a haiku about gateways."}],
)
print(message.content[0].text)
```

```ts tab="TypeScript"
import Anthropic from "@anthropic-ai/sdk";

const client = new Anthropic({
  baseURL: "https://kaeso.example.com",
  apiKey: process.env.KAESO_API_KEY,
});

const message = await client.messages.create({
  model: "claude-haiku-4-5",
  max_tokens: 200,
  messages: [{ role: "user", content: "Write a haiku about gateways." }],
});
for (const block of message.content) {
  if (block.type === "text") console.log(block.text);
}
```

With Google's Gen AI SDK (`google-genai`), the same request in the Gemini format:

```bash tab="curl"
curl https://kaeso.example.com/v1beta/models/claude-haiku-4-5:generateContent \
  -H "x-goog-api-key: $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{
    "contents": [
      {"role": "user", "parts": [{"text": "Write a haiku about gateways."}]}
    ]
  }'
```

```python tab="Python"
import os
from google import genai

client = genai.Client(
    api_key=os.environ["KAESO_API_KEY"],
    http_options={"base_url": "https://kaeso.example.com"},
)

response = client.models.generate_content(
    model="claude-haiku-4-5",
    contents="Write a haiku about gateways.",
)
print(response.text)
```

```ts tab="TypeScript"
import { GoogleGenAI } from "@google/genai";

const ai = new GoogleGenAI({
  apiKey: process.env.KAESO_API_KEY,
  httpOptions: { baseUrl: "https://kaeso.example.com" },
});

const response = await ai.models.generateContent({
  model: "claude-haiku-4-5",
  contents: "Write a haiku about gateways.",
});
console.log(response.text);
```

| SDK | Base URL | Sends the key as |
| --- | --- | --- |
| OpenAI | `https://kaeso.example.com/v1` | `Authorization: Bearer` |
| Anthropic | `https://kaeso.example.com` | `x-api-key` |
| Google Gen AI (`google-genai`) | `https://kaeso.example.com` | `x-goog-api-key` |

Any format reaches any generation model in the project's catalogue, so a Gemini app can call Claude and an OpenAI app a Gemini model. [Calling models](../get-started/calling-models.md) shows streaming and more of each SDK.

## Endpoints

| Method and path | Format |
| --- | --- |
| `POST /v1/chat/completions` | OpenAI Chat Completions |
| `POST /v1/responses` | OpenAI Responses |
| `POST /v1/responses/input_tokens` | OpenAI Responses, counting input tokens |
| `GET /v1/responses/{response_id}`, `DELETE /v1/responses/{response_id}` | OpenAI Responses, a response the provider keeps for the project ([stored responses](../console/organizations-and-projects.md#stored-responses)) |
| `POST /v1/embeddings` | OpenAI Embeddings |
| `POST /v1/rerank`, `POST /v2/rerank` | Cohere Rerank ([Rerank API](rerank.md)) |
| `POST /v1/feedback` | Kaeso's own: a feedback score for a logged request ([feedback scores](#feedback-scores)) |
| `POST /v1/images/generations`, `POST /v1/images/edits`, `POST /v1/images/variations` | OpenAI Images ([Images API](images.md)) |
| `POST /v1/audio/speech` | OpenAI Speech ([Audio API](audio.md)) |
| `POST /v1/audio/transcriptions`, `POST /v1/audio/translations` | OpenAI Transcriptions ([Audio API](audio.md)) |
| `GET /v1/realtime`, a WebSocket | OpenAI Realtime ([realtime sessions](#realtime-sessions)) |
| `POST /v1/videos`, `GET /v1/videos`, `GET /v1/videos/{video_id}`, `DELETE /v1/videos/{video_id}`, `GET /v1/videos/{video_id}/content`, `POST /v1/videos/{video_id}/remix` | OpenAI Videos ([Videos API](videos.md)) |
| `POST /v1/files`, `GET /v1/files/{file_id}`, `DELETE /v1/files/{file_id}`, `GET /v1/files/{file_id}/content`, `POST /v1/batches`, `GET /v1/batches`, `GET /v1/batches/{batch_id}`, `POST /v1/batches/{batch_id}/cancel` | OpenAI Batch and Files ([Batches API](batches.md)) |
| `POST /v1/messages/batches`, `GET /v1/messages/batches`, `GET /v1/messages/batches/{message_batch_id}`, `POST /v1/messages/batches/{message_batch_id}/cancel`, `DELETE /v1/messages/batches/{message_batch_id}`, `GET /v1/messages/batches/{message_batch_id}/results` | Anthropic Message Batches ([Message Batches API](message-batches.md)) |
| `POST /v1/decisions` | OpenAI Decisions, or Gemini Decisions with Gemini's key ([Decisions API](decisions.md)) |
| `POST /v1/systemone` | System One ([Decisions API](decisions.md)) |
| `POST /v1/text-to-speech/{voice_id}`, `/v1/text-to-dialogue`, `/v1/sound-generation`, `/v1/music`, `/v1/voice-changer/{voice_id}`, `/v1/speech-to-text`, `/v1/flows/image`, `GET /v1/voices`, `/v2/voices` | ElevenLabs ([ElevenLabs API](elevenlabs.md)) |
| `POST /v1/messages` | Anthropic Messages |
| `POST /v1/messages/count_tokens` | Anthropic Messages, counting tokens |
| `GET /v1/models` | The models the key may call ([listing models](#listing-models)) |
| `GET /v1/models/{model}` | One of them |
| `POST /v1beta/models/{model}:generateContent` | Gemini |
| `POST /v1beta/models/{model}:streamGenerateContent?alt=sse` | Gemini, streamed |
| `POST /v1beta/models/{model}:countTokens` | Gemini, counting tokens |
| `POST /v1beta/models/{model}:embedContent` | Gemini embeddings |
| `POST /v1beta/models/{model}:batchEmbedContents` | Gemini embeddings, several inputs |
| `GET /v1beta/models` | The models the key may call, in the Gemini format |
| `GET /v1beta/models/{model}` | One of them, in the Gemini format |
| `POST /v1beta/decisions` | Gemini Decisions ([Decisions API](decisions.md)) |

Kaeso serves Gemini's paths under `/v1` too, as Google does: `google-genai` 3 and later call `/v1` by default, earlier releases `/v1beta`. `POST /v1/models/{model}:{method}` is always Gemini. `GET /v1/models`, `GET /v1/models/{model}` and `POST /v1/decisions` answer in the Gemini format when the request carries Gemini's key, `x-goog-api-key` or `?key=`, and no `Authorization` header. In a Gemini path, `{model}` is any [model name](#model-names), such as `claude-haiku-4-5`.

`/v1/embeddings`, `:embedContent` and `:batchEmbedContents` serve only embeddings models, which only some [providers](../concepts/provider-apis.md) offer, and embeddings models serve no other endpoint. Kaeso answers 400 to a request that mixes them. Likewise, `/v1/decisions`, `/v1/systemone` and `/v1beta/decisions` serve only decision models, and a model that only makes decisions serves no other endpoint ([Decisions API](decisions.md)). `/v1/rerank` serves only rerank models, and they serve no other endpoint ([Rerank API](rerank.md)). A transcription model serves only the transcription endpoints: `/v1/audio/transcriptions`, `/v1/audio/translations`, and ElevenLabs' `/v1/speech-to-text` and its realtime WebSocket `/v1/speech-to-text/realtime`. A request with audio also reaches some of them when both the app and Kaeso use Chat Completions or Gemini, within the limits the [Audio API](audio.md#transcription-and-translation) names.

Any other path under `/v1` gets 404, and a known path called with the wrong method gets 405. Both errors are in the Anthropic format when the request has an `anthropic-version` header, in ElevenLabs' format when it has an `xi-api-key` header, in the Gemini format when it has Gemini's key, and in the OpenAI format otherwise.

Under `/v1beta`, and for Gemini calls under `/v1`, every error is in the Gemini format. Other methods, such as `batchGenerateContent`, and other paths, such as files or cached contents, get 404. A known path called with the wrong method gets 405. A call takes only the query parameters `key` and `alt`, and any other gets 400.

### Listing models

`GET /v1/models` chooses its format the same way: Anthropic's with an `anthropic-version` header, ElevenLabs' with an `xi-api-key` header ([ElevenLabs API](elevenlabs.md#endpoints)), Gemini's with Gemini's key and no `Authorization` header. `GET /v1beta/models` always answers in the Gemini format and names each model `models/<name>`. The list holds the catalogue's models that the key may call, followed by the project's aliases that point at them. Each model is listed by its own id, or as `provider/model` when its own id doesn't lead to it, for example when another provider serves the same id ([model names](#model-names)). The list leaves out a model that the provider doesn't serve to the project's provider key ([availability](../console/models-and-aliases.md#availability)).

| | OpenAI format | Anthropic format | Gemini format |
| --- | --- | --- | --- |
| Paging | None; one answer holds every model | `limit` (1 to 1000, default 20), `after_id` or `before_id` | `pageSize` (default 50), and `pageToken` with the `nextPageToken` of the page before |
| Deprecated models | Not marked | `lifecycle: "deprecated"`, as KPMR marks them | Not marked |
| What a model is | `name`, `context_length`, `top_provider.max_completion_tokens`, `architecture`, `supported_parameters` and `pricing`, as OpenRouter's list names them | `display_name`, `max_input_tokens`, `max_tokens` | `displayName`, `inputTokenLimit`, `outputTokenLimit` |

In the OpenAI format, each model describes itself in the fields of [OpenRouter's model list](https://openrouter.ai/docs/api-reference/models/get-models), which chat apps and coding tools read to name models, size their context and tell chat models from image or voice models:

```json
{"id": "grok-4.7", "object": "model", "created": 1789948800, "owned_by": "xai", "shutdown_date": null,
 "name": "Grok 4.7", "context_length": 500000,
 "architecture": {"modality": "text+image+pdf->text", "input_modalities": ["text", "image", "pdf"], "output_modalities": ["text"]},
 "pricing": {"prompt": "0.000002", "completion": "0.000006", "input_cache_read": "0.0000005"},
 "top_provider": {"context_length": 500000, "max_completion_tokens": 500000},
 "supported_parameters": ["tools", "tool_choice", "reasoning", "reasoning_effort", "response_format", "structured_outputs", "temperature"]}
```

The values come from the project's catalogue, overrides included; an alias shows those of the model it lists. `pricing` holds the base prices Kaeso costs a request at, in USD per token: `prompt`, `completion`, `input_cache_read`, `input_cache_write` and `internal_reasoning`. Prices for long prompts and prices per image, second or character aren't listed. `supported_parameters` names the request fields the catalogue says the model takes:

- `tools` and `tool_choice`;
- `reasoning` for a model that reasons, and `reasoning_effort` when it has effort levels;
- `response_format` and `structured_outputs` (JSON Schema output);
- `temperature`.

A model that makes no content lists what it makes as its output modality, in OpenRouter's words, as its model list with `?output_modalities=all` writes them: `embeddings`, `rerank` or `decisions`. A field the catalogue doesn't know is left out.

`GET /v1/models/{model}` and `GET /v1beta/models/{model}` take any [model name](#model-names). They answer 404 when the model isn't in the catalogue, the key may not use it, or the provider doesn't serve it.

## Keys

Send an API key with inference access in one of these headers, on any endpoint:

```text
Authorization: Bearer sk-kso-…
x-api-key: sk-kso-…
x-goog-api-key: sk-kso-…
xi-api-key: sk-kso-…
```

When a request sends several, `x-api-key` wins, then `x-goog-api-key`, then `xi-api-key`, then `Authorization`. On Gemini's paths, under `/v1beta` and `/v1`, the key can also come in the query, as `?key=sk-kso-…`, as in Google's REST examples. Kaeso uses it only when no header carries a key, and the query key never reaches the logs or the provider. The key decides the project. It acts with the rights and model access of its member or service account, which needs the right `api.request`.

Kaeso refuses keys with platform access only, and organization platform keys (`sk-kso-org-…`), with 403: they never call models. [API keys](../console/api-keys.md) explains how to create and limit keys.

## Model names

A request names a model in one of three forms. Kaeso looks in the project's catalogue in this order:

| Form | Example |
| --- | --- |
| An alias of the project | `fast` |
| The provider and the model | `anthropic/claude-haiku-4-5` |
| The model's own id | `claude-haiku-4-5` |

A name that matches none of them exactly is spelled out as an alias's name, so `Opus 5.5` reaches the alias `opus-5.5` ([names as apps show them](../console/models-and-aliases.md#names-as-apps-show-them)).

Kaeso answers 404 for a model outside the catalogue and for one the key or its member may not use. Both get the same message, so a key can't learn which other models the project has. When several providers in the project serve the same model id, the plain id gets 400 with a message that names the providers; send `provider/model` instead. A name that two aliases spell alike gets 404 with the aliases it could mean. [Models and aliases](../console/models-and-aliases.md) explains the catalogue.

## Request bodies

Kaeso reads a request body sent with `Content-Encoding: gzip`, `x-gzip` or `zstd`, as some SDKs send larger bodies. It decodes the body before it checks and translates it, so the provider gets the request uncompressed, and a request log that keeps content shows the decoded body. The body limit counts the decoded size, so a body that decodes to more gets 413 ([body limits](../self-hosting/configuration.md#request-and-response-bodies)).

A body takes one encoding. Any other, such as `br`, and two at once, such as `gzip, zstd`, get 415 in the app's format. A body that doesn't decode gets 400.

A body over the limit gets 413 in the app's format. Before it answers, Kaeso reads the rest of a body it refused, such as for a key that isn't valid or a method the path doesn't take, up to 1 GiB and within the body read deadline ([`server.body_read_deadline`](../self-hosting/configuration.md#listening)). A proxy in front of Kaeso, such as Traefik, then passes the answer on instead of answering 502 itself. A body that declares more than 1 GiB isn't read, and a client that sends `Expect: 100-continue` and waits gets a refusal before it sends the body.

## Streaming

Ask for a stream as the format does, with `"stream": true`. The reply is a server-sent event stream in the app's format.

A Gemini app calls `:streamGenerateContent?alt=sse` instead, as `google-genai` does. Kaeso streams Gemini replies only as server-sent events, so a stream without `alt=sse` gets 400.

- **Keepalives.** After 15 seconds without output, Kaeso writes a keepalive that the SDKs ignore: an SSE comment line in the OpenAI formats, a `ping` event in the Anthropic format, and a blank line in the Gemini format, because `google-genai` reads every other line as JSON. `KAESO_STREAMS_KEEPALIVE_INTERVAL` changes the interval or turns these off ([streams to apps](../self-hosting/configuration.md#streams-to-apps)). Kaeso also writes one, whatever the interval, while the provider streams something the app's format can't show, such as Claude's thinking for an OpenAI Chat app, once 1,024 bytes of it have built up.
- **Failures.** Kaeso starts the stream at the provider's first output, or when the first keepalive is due. When the provider's stream fails before that, the app gets the error with its status, such as 429, as for a request that isn't streamed. A stream can't change its status once it has started: when the provider fails later, or ends the stream before the reply is complete, the stream ends with an error event in the app's format.
- **Disconnects.** When the app disconnects before the stream's last event, Kaeso stops the provider's request at once and charges what was used. A request Kaeso hadn't sent yet costs nothing. Once it is sent, the provider may already be reading the prompt, and Anthropic bills a call its client leaves part way. Kaeso then charges the input the provider reported, or an estimate of it. Input that the same key sent the same model within the last five minutes is estimated as a cache read, since the provider reads it from its prompt cache. A stream whose last event reached the app counts as finished, even when the app disconnects right after it.

## Realtime sessions

Kaeso serves OpenAI's Realtime API over WebSocket, `GET /v1/realtime?model=…`, for OpenAI's realtime models such as `gpt-realtime-2.1`. The OpenAI SDKs' realtime clients work against Kaeso as they are:

```python
import os
from openai import OpenAI

client = OpenAI(base_url="https://kaeso.example.com/v1", api_key=os.environ["KAESO_API_KEY"])

with client.realtime.connect(model="gpt-realtime-2.1") as connection:
    connection.session.update(session={"type": "realtime", "output_modalities": ["text"]})
    connection.conversation.item.create(
        item={
            "type": "message",
            "role": "user",
            "content": [{"type": "input_text", "text": "Say hello in one short sentence."}],
        }
    )
    connection.response.create()
    for event in connection:
        if event.type == "response.output_text.delta":
            print(event.delta, end="")
        elif event.type == "response.done":
            break
```

- **Key.** Send the Kaeso key as `Authorization: Bearer`. A browser, whose WebSocket can't set headers, sends it in the `openai-insecure-api-key.<key>` subprotocol next to `realtime`; Kaeso answers with `realtime` and never passes the key on. Kaeso opens OpenAI's socket with the project's OpenAI API key, which never reaches the app. A ChatGPT account can't open sessions, so the project needs an API key for OpenAI.
- **Model.** Name the model in `model`; a socket without one gets 400. The name goes through the project's catalogue and the key's model access, like any request. An alias works: its route chooses a model and falls back while the session opens, and the model whose socket opens serves the whole session. A [best step](../concepts/alias-routes.md#best) takes its branches in the route's order, since sessions aren't measured. A `session.update` may name only that model or the name the session opened with. Any other gets an `error` event, isn't sent, and the session goes on.
- **Limits.** A session counts as one request against the key's request rates, also when its alias falls back. When it opens, Kaeso reserves one response at its worst: the model's output limit and the rest of its context window, at the audio prices. These are KPMR's limits when a project set lower ones, since OpenAI isn't held to them. A budget with less room refuses the session with 429.
- **While it runs.** After every response and every 30 seconds, Kaeso adds what the session used to the day's usage and its budgets. Other requests and sessions under the same budgets see it at once. When a hard spend budget runs out, Kaeso sends an `error` event with `insufficient_quota` and closes the session. It also closes it when its key is disabled, deleted or expires. A session ends after it is idle for `upstream.stream_idle_timeout`, after one hour, or when Kaeso restarts.
- **Events.** Events pass between the app and OpenAI as they are written. Kaeso reads every event, in both directions, as a JSON object with a `type` of at most 16 MiB; one that isn't ends the session. Binary messages are refused.
- **Errors.** What Kaeso refuses before the socket opens comes back over HTTP in OpenAI's error format. Later, Kaeso sends an `error` event, `{"type": "error", "error": {"type", "code", "message", "param", "event_id"}}`, whose `event_id` names the app's event it answers. When the session ends with it, Kaeso closes with 1008 for what the app can fix and 1011 otherwise. OpenAI's own `error` events reach the app with key fragments masked.
- **Logs and costs.** The [request log](../console/request-logs.md) shows a session as one `realtime` request with its tokens, the seconds of audio sent and received, its duration and its cost. The cost is the sum of every `response.done`'s usage at KPMR's prices: text, audio and cached tokens in, text and audio tokens out. A model priced by the length of its session, such as GPT Live 1, costs its price per second for as long as the session lasts, settled with the rest every 30 seconds. With content logging on, the entry keeps the session's instructions, the text the app sent and the transcripts OpenAI made, never audio. The last response is its reply. `kaeso-log-content: off` keeps a session's content out, as for any request.

> [!NOTE]
> OpenAI bills input audio transcription (`audio.input.transcription`) at the transcription model's price, outside `response.done`. Kaeso passes that usage on but doesn't add it to the session's cost.

Kaeso doesn't serve these parts of the Realtime API and answers them with an OpenAI-format 400:

| Not served | How an app asks for it |
| --- | --- |
| WebRTC | `POST /v1/realtime/calls` |
| Ephemeral client secrets | `POST /v1/realtime/client_secrets`, `/v1/realtime/sessions`, `/v1/realtime/transcription_sessions`, or an `ek_…` secret as the key |
| SIP | `/v1/realtime/calls/{call_id}/accept`, `reject`, `refer` and `hangup`, or `call_id` in the socket's address |
| Transcription-only sessions | `session.update` with `"type": "transcription"`, answered with an `error` event |
| Translation sessions | `/v1/realtime/translations` |
| The beta interface | `OpenAI-Beta: realtime=v1` or the `openai-beta.realtime-v1` subprotocol |

## Keeping content out of the log

A project that logs content can keep one request's content out of the [request log](../console/request-logs.md) with the header `kaeso-log-content: off`, such as a prompt with a customer's payment details. The log still holds the request's metadata, such as the model, tokens, cost, status, timing and key, but not what the app sent or got back, nor its media. The header only turns content off, never on, and any other value answers 400. It doesn't keep the reply out of the [response cache](#response-cache); add `Cache-Control: no-store` for that.

## Timeouts

A request can shorten how long Kaeso waits for the provider with the header `kaeso-timeout`, in seconds from 1 to 3600, such as `kaeso-timeout: 20` for an app that waits 20 seconds at most. It lowers the wait for the first byte, and for a reply that isn't streamed the wait for the whole reply, below the install's and the model's, but never raises them; a stream's idle timeout stays. Behind an [alias route](../concepts/alias-routes.md), it applies to every step the request reaches: a step that runs out fails as `unavailable` with 504, so a route that falls back on `unavailable` moves on and answers in time. Another value answers 400. The SDKs' own `timeout` closes the connection instead, so the app never gets the fallback's answer.

An app can tag a request with the header `kaeso-tags`, a comma-separated list such as `kaeso-tags: checkout,eval-42`, to tell its traffic apart below the key: one feature from another, or an evaluation run from production. A request takes up to 10 tags, each 1 to 64 lowercase letters, digits, `.`, `_`, `:` and `-`; anything else is refused with status 400 in the app's format, naming the header, so a tag is never dropped silently. The [request log](../console/request-logs.md) keeps the tags with the request's metadata, its `tag` filter finds the requests with one, and the export has them. Anyone who may see the log's metadata sees the tags, so don't put personal data in them.

An app names a prompt of the project's library with the headers `kaeso-prompt` and `kaeso-prompt-variables`, or in a Responses request's `prompt` field, and Kaeso fills it in ([prompts in requests](prompts.md)).

## Feedback scores

An app tells Kaeso how good a reply was with `POST /v1/feedback`, naming the request by the id in its `kaeso-request-id` header. Any key of the project that may call models can score any request of the project, the Playground's and reported ones included. With the OpenAI SDK:

```bash tab="curl"
curl https://kaeso.example.com/v1/feedback \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{
    "request_id": "req_01m7h88803ep3sk3rt84ynzy2c",
    "name": "helpful",
    "score": true,
    "comment": "Solved it on the first try.",
    "user": "customer-481"
  }'
```

```python tab="Python"
import os
from openai import OpenAI

client = OpenAI(
    base_url="https://kaeso.example.com/v1",
    api_key=os.environ["KAESO_API_KEY"],
)

raw = client.chat.completions.with_raw_response.create(
    model="claude-haiku-4-5",
    messages=[{"role": "user", "content": "Write a haiku about gateways."}],
)
client.post(
    "/feedback",
    body={"request_id": raw.headers["kaeso-request-id"], "name": "helpful", "score": True},
    cast_to=object,
)
```

```ts tab="TypeScript"
import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "https://kaeso.example.com/v1",
  apiKey: process.env.KAESO_API_KEY,
});

const { response } = await client.chat.completions
  .create({
    model: "claude-haiku-4-5",
    messages: [{ role: "user", content: "Write a haiku about gateways." }],
  })
  .withResponse();
await client.post("/feedback", {
  body: { request_id: response.headers.get("kaeso-request-id"), name: "helpful", score: true },
});
```

With the Anthropic SDK, whose base URL has no `/v1`:

```python tab="Python"
import os
from anthropic import Anthropic

client = Anthropic(
    base_url="https://kaeso.example.com",
    api_key=os.environ["KAESO_API_KEY"],
)

raw = client.messages.with_raw_response.create(
    model="claude-haiku-4-5",
    max_tokens=200,
    messages=[{"role": "user", "content": "Write a haiku about gateways."}],
)
client.post(
    "/v1/feedback",
    body={"request_id": raw.headers["kaeso-request-id"], "name": "accuracy", "score": 0.8},
    cast_to=object,
)
```

```ts tab="TypeScript"
import Anthropic from "@anthropic-ai/sdk";

const client = new Anthropic({
  baseURL: "https://kaeso.example.com",
  apiKey: process.env.KAESO_API_KEY,
});

const { response } = await client.messages
  .create({
    model: "claude-haiku-4-5",
    max_tokens: 200,
    messages: [{ role: "user", content: "Write a haiku about gateways." }],
  })
  .withResponse();
await client.post("/v1/feedback", {
  body: { request_id: response.headers.get("kaeso-request-id"), name: "accuracy", score: 0.8 },
});
```

| Field | Value |
| --- | --- |
| `request_id` | The request's id, `req_…`. It must be a request of the key's project |
| `score` | A number from 0 to 1, or `true` or `false`, which count as 1 and 0 |
| `name` | Optional. The score's name: 1 to 64 lowercase letters, digits, `.`, `_`, `:` and `-`; `score` when left out |
| `comment` | Optional. At most 2,000 characters |
| `user` | Optional. Your own name for the person who gave the score, at most 256 characters |

A request holds one score per name, so sending a name again replaces that score, and sending the same score twice changes nothing. Kaeso answers with the stored score: `request_id`, `name`, `score`, `kind` (`number` or `boolean`) and `updated_at`. The call isn't a model request: it costs nothing and counts against no limit.

Errors come in OpenAI's format. A body Kaeso can't take gets status 400, with the field in `param`. A request that isn't in the key's project gets status 404.

Kaeso finds a request once its reply has ended. On an install with several gateways, a request can take a second longer to reach the log. A 404 for a request from the last 10 minutes therefore carries `x-should-retry: true` and `retry-after: 1`, and the OpenAI and Anthropic SDKs try again by themselves.

The [request log](../console/request-logs.md#score-a-request) shows, filters and exports the scores, and keeps them exactly as long as their request. Anyone who may see the log's metadata sees the scores and the `user` label; comments need the right to see content. Kaeso keeps comments even in a project that logs no content, so leave personal data out of them.

## Reasoning across tool calls

Chat Completions has no field for a model's reasoning, and the Gemini format has none for another provider's reasoning. When a Chat Completions or Gemini app calls a model served through another format, Kaeso keeps the model's reasoning before each tool call. It adds the reasoning back on the app's next turn ([format translation](../concepts/format-translation.md#chat-completions)). Gemini's own thought signatures go back and forth unchanged when a Gemini app calls a Gemini model.

## Response cache

A project can answer a repeated identical request from a stored reply ([response cache](../console/response-cache.md)). Send `Cache-Control: no-cache` to ask the provider again and store the new reply, `Cache-Control: no-store` to skip the cache for that request, `Cache-Control: max-age=60` to take only a reply stored in the last minute, or `Cache-Control: only-if-cached` to answer from the cache or with 504, never calling the provider.

## Cost in replies

A reply's usage object says what the request cost, so coding tools, SDKs and evaluation tools show what Kaeso charged instead of pricing the tokens themselves. Chat Completions and Responses carry it as `usage.cost`, as OpenRouter does, the Messages API in `usage` and Gemini's API in `usageMetadata`.

A stream says it once, in the usage it ends with: the Chat Completions chunk that `stream_options.include_usage` asks for, `response.completed`, `message_delta`, or Gemini's last chunk. With `stream_options.continuous_usage_stats`, the usage on each chunk has no cost, and the usage chunk at the end has it.

| Member | Value |
| --- | --- |
| `cost` | The amount in USD as a number, as the request log entry says it; `0` for a response cache hit |
| `cost_partial` | `true` when a part of the request had no price, so `cost` is less than the whole cost; absent otherwise |
| `cost_currency`, `cost_in_currency` | The organization's currency and the amount in it at today's rate, when the currency isn't USD ([currencies](../concepts/currencies.md)) |

Gemini's API spells the last three `costPartial`, `costCurrency` and `costInCurrency`. There is no `cost` when the model has no price at all. When the provider reports no usage, Kaeso estimates the tokens. A reply that isn't streamed then says the estimate's cost; a stream says none, as Kaeso estimates only after it ends. Embeddings, images, audio, reranking and decisions say their cost in the `kaeso-cost` header only. A [Realtime session](#realtime-sessions) says it in neither: its events carry no cost, and its request log entry has it.

The playground and keys whose owner holds `costs.view` in the project get these members; other keys get none. A cost that a provider such as OpenRouter wrote into its own usage never reaches the app. The OpenAI and Anthropic SDKs keep the members as extra fields, such as `usage.cost` in Python. Google's Gen AI SDK leaves out members its types don't define; there, the raw body and the `kaeso-cost` header say the cost.

Every project has these members on. A project whose apps refuse members their provider's API doesn't define turns them off with **Cost in replies** in its settings ([project settings](../console/organizations-and-projects.md#change-project-settings)). The `kaeso-cost` header and the request log stay.

## Response headers

#### `kaeso-request-id`

The request's id, `req_…`, on every answer. The request log shows the same id.

#### `kaeso-upstream-request-id`

The id the provider gave its answer (its `request-id`, `x-request-id`, or Cloudflare AI Gateway's `cf-aig-log-id`), for its support. On replies and on errors the provider answered, from the route step that answered; absent on a response cache hit, before any provider answered, and when the provider sent none. The request log shows it as **Upstream request**.

#### `kaeso-cost`

What a reply that isn't streamed cost, as its request log entry will say: the amount in USD, `0` for a response cache hit, or `unknown` when the model has no price for what it made. Only when the key's owner holds `costs.view` in the project; not on the start of a video job or an image generation, which are billed when they end.

#### `kaeso-provider`

The provider that served the request, such as `anthropic`, once the model is known, errors included.

#### `kaeso-model`

The provider's model id, once the model is known, errors included.

#### `kaeso-left-out`

What Kaeso left out because the model has no equivalent, as the request names it, such as `tools[1], text.verbosity`, `temperature` for a model that takes only its default, and also `top_p` and `top_k` when that model is Claude, such as Claude Opus 4.7 and later, or `messages[4].output_config.effort` for the effort of a system message; `frequency_penalty` at `0` for a model whose format has no penalties; `messages[1].name` for a Chat Completions message's participant name; `seed` for a model served through OpenAI Responses; `top_k` or a Gemini app's `generationConfig.topK` for a model without top-k; an item of the conversation by its type and id, such as `web_search_call ws_67c9…`. Only on answers that left something out ([tools left out](../development/kpp/cross-format.md#tools-left-out), [models without effort levels](../development/kpp/reasoning.md#models-without-effort-levels), [neutral values](../development/kpp/sampling.md#neutral-values), [top K](../development/kpp/sampling.md#top-k)).

#### `kaeso-adapted`

The tools whose parameter schema Kaeso merged into one object because the model takes no union at its root, by their path in the request, such as `tools[0].tools[3]`. The model sees the variants in the tool's description, and its calls reach the app unchanged. Also the tool calls in the conversation whose arguments Kaeso turned into an object for a model that takes only objects, as `tool call` and the call's id, such as `tool call call_abc`.

Also the tool results whose images and files Kaeso moved into the next user message for a Chat Completions model, as `tool result` and the call's id, such as `tool result call_abc`. Also an Anthropic app's `metadata.user_id` that Kaeso sent as its SHA-256 hash because the provider takes a shorter end-user id, such as OpenAI's 128 characters. Also an output limit above the model's own in a request from another format, which Kaeso lowered to the model's maximum, by the app's field, such as `max_tokens`.

Also the output limit of a request to a ChatGPT plan, whose route refuses it: Kaeso ends the reply itself once its estimated output reaches the limit, with the format's stop reason for it, such as `max_tokens`, by the app's field. Also the stop sequences and an output limit below 16 tokens of a request from another format to a model served through OpenAI Responses: Kaeso ends the reply itself at the first stop sequence or at the limit, by the app's field, such as `stop` ([OpenAI Responses in the gateway](../development/kpp/sampling.md#openai-responses-in-the-gateway)). Also thinking turned off for a model that always reasons, which gets its lowest effort level instead, by the app's field, such as `thinking`.

Also an effort the model doesn't list, which becomes the nearest level it lists, by the app's field, such as `output_config.effort`, and adaptive thinking for a Claude model without it, which becomes `enabled` thinking with a budget, as `thinking`. Also a thinking budget for Claude Opus 4.7 and later, which refuse budgets, which becomes adaptive thinking with the budget's effort, as `thinking`, or `generationConfig.thinkingConfig` for a Gemini app. Also the `tool_addition` and `tool_removal` blocks of an Anthropic app's system messages, whose tool changes Kaeso applied to the tool list a model in another format got, by the block's path, such as `messages[4].blocks[1]`.

Also a tool whose parameter schema holds a `pattern` Kaeso rewrote for a provider that compiles patterns, by its path, such as `tools[2]`. Also JSON mode for a model in a format without it, such as Claude, which Kaeso asks for in a sentence at the end of the system prompt, by the app's field, such as `response_format`. Also `count_estimated` on a token count Kaeso estimated because the model's provider can't count ([token counts](../concepts/providers.md)).

Also an output schema Kaeso rewrote into the subset Claude takes, or whose description or `strict: false` it took into the schema for Claude or Gemini, by the app's field, such as `response_format`, and a strict tool whose schema it rewrote for Claude, by its path ([requests from other dialects](../development/kpp/anthropic-messages.md#requests-from-other-dialects)). Only on answers that adapted a tool, a call, a result, a tool change, the end user's id, the output limit, the output format or the effort, or estimated a count ([structured output](../development/kpp/cross-format.md#structured-output), [models that always reason](../development/kpp/reasoning.md#models-that-always-reason), [union tool schemas](../development/kpp/cross-format.md#union-tool-schemas), [tool call arguments](../development/kpp/cross-format.md#tool-call-arguments), [media in tool results](../development/kpp/media.md#media-in-tool-results), [inline tools](../development/kpp/cross-format.md#inline-tools), [provider profiles](../development/kpp/openai-chat-providers.md#provider-profiles)).

#### `kaeso-route`

Every step of an alias's route the request reached, in order, as a structured-field list ([RFC 9651](https://www.rfc-editor.org/rfc/rfc9651)): the step's path, its `model` as `provider/model`, its `status` (the provider's, or the one Kaeso gives a failure of its own: 502 when the provider can't be reached or refuses Kaeso's key, 504 when it doesn't answer in time), and `dur`, its time in milliseconds, when it failed. The answer itself can carry another status in the app's format, such as 503 for Anthropic's 529 to an OpenAI app. `tries` counts how many times the step sent the request, its retries and the project's keys of the provider it tried included, when more than once.

A step the key may not use carries `skipped` and no model; a step skipped because it failed moments ago carries `skipped` and its model. A best step's entry carries `by`, the `branch` it tried first and each branch's number as `b0`, `b1`, … ([best](../concepts/alias-routes.md#best)). Such as `"route";model="anthropic/claude-sonnet-5-5";status=529;dur=1204, "route.fallback";model="openai/gpt-5";status=200`.

Only on answers to an alias ([alias routes](../concepts/alias-routes.md#what-apps-and-logs-see)).

#### `kaeso-limits`

How much of each rate and hard budget that applies is left, as a structured-field list: the limit's level (`org`, `project`, `member` or `key`), what it counts (`requests`, `tokens`, `input_tokens`, `output_tokens`, `cached_tokens`, `spend` or `tool_calls`) and its window (`minute`, `hour`, `day`, `week`, `month`, `total`, or a rolling one's length such as `24h` or `7d`), such as `"key.requests.minute"`, with `model` when the limit names models and `provider` when it names providers, `limit`, `remaining` and `reset` in seconds: until the window resets, or for a rolling one until its oldest use leaves (none for a total budget). Spend is a USD string. `remaining` is before this request, except that a request rate already counts it.

Only when the key's owner may see the project's limits (`limits.view`), spend only with `costs.view`; a 429 from Kaeso carries the limit that refused it with `remaining=0` ([limits and budgets](../console/limits-and-budgets.md#what-an-app-sees)).

#### `kaeso-cache`

`hit` when the [response cache](../console/response-cache.md) answered, `miss` when the request went to the provider, `bypass` when it couldn't be cached or the app sent `Cache-Control: no-store`. Only in projects with the cache on.

#### `age`

The seconds since the cached reply was stored. Only on `kaeso-cache: hit`.

#### `kaeso-guardrails`

One item per [guardrail](../console/guardrails.md#what-apps-see) that checked the request or the reply: its name, `phase`, `action`, `category`, `failure` and `dur` in milliseconds. Only in projects whose requests pass guardrails.

#### `Deprecation`

Sent with `Sunset` and `Link`. The deprecation day, the shutdown day, and links to the replacement and the provider's announcement. Only for a model its provider retires ([model lifecycle](../concepts/model-lifecycle.md#replies-carry-the-dates)).

#### `server-timing`

`upload;dur=…`, the time in milliseconds the app took to send the request body. Then `kaeso;dur=…`, Kaeso's own time in milliseconds before it called the provider, or until it answered when the request didn't reach one, without the upload and without the time an alias's failed steps waited for their providers. Then `upstream;dur=…`, the provider's time to its first byte, once known. A stream sends it with its headers, so the time Kaeso spends translating the stream is only in the [request log](../console/request-logs.md#read-a-request).

## Calling from a browser

A browser lets a web page call another origin only when that origin answers with CORS headers. Kaeso sends none until `KAESO_CORS_ALLOWED_ORIGINS` lists the origins of your web apps, such as `https://app.example.com,http://localhost:5173` ([browser apps](../self-hosting/configuration.md#browser-apps)). The rules then apply to `/v1`, `/v1beta` and `/v2` only:

- **Exact origins.** Scheme, host and port must match: `https://app.example.com` admits neither `http://app.example.com` nor `https://www.app.example.com`. Kaeso refuses `*` at startup, because it would let every website send requests with the keys its visitors hold.
- **Preflights.** An `OPTIONS` request with `Origin` and `Access-Control-Request-Method` from a listed origin gets 204 without a key. The answer carries `Access-Control-Allow-Origin` with that origin, `Access-Control-Allow-Methods: GET, POST, DELETE` and `Access-Control-Max-Age: 7200`. `Access-Control-Allow-Headers` lists those of the requested headers that the official SDKs send: `authorization`, `x-api-key`, `content-type`, `accept`, `user-agent`, `anthropic-version`, `anthropic-beta`, `anthropic-dangerous-direct-browser-access`, `openai-organization`, `openai-project`, `openai-beta`, `idempotency-key`, `x-goog-api-key`, `x-goog-api-client`, `xi-api-key` and `x-stainless-…`, and `cache-control`, which the [response cache](#response-cache) reads, `kaeso-timeout` ([timeouts](#timeouts)), `kaeso-log-content` ([keeping content out of the log](#keeping-content-out-of-the-log)), `kaeso-tags`, `kaeso-prompt` and `kaeso-prompt-variables` ([prompts in requests](prompts.md)), `traceparent` and `tracestate` ([traces](../self-hosting/monitoring.md#traces)), and the names in `KAESO_CORS_ALLOWED_HEADERS` ([configuration](../self-hosting/configuration.md#browser-apps)). A preflight isn't a model request: it isn't logged, charged or counted against limits.
- **Answers.** Every answer to a listed origin, errors included, carries `Access-Control-Allow-Origin` with that origin and `Access-Control-Expose-Headers: kaeso-request-id, kaeso-upstream-request-id, kaeso-cost, kaeso-provider, kaeso-model, kaeso-left-out, kaeso-adapted, kaeso-route, kaeso-limits, kaeso-cache, kaeso-guardrails, server-timing, age, retry-after, retry-after-ms, x-should-retry`, so the app can read those headers.
- **Other origins** get no CORS headers, so the browser blocks the call, and their preflights get an empty 204. Every answer on `/v1`, `/v1beta` and `/v2` carries `Vary: Origin`, so caches keep the answers apart.
- **No cookies.** Kaeso never sends `Access-Control-Allow-Credentials`, since keys travel in headers. The Platform API, the health checks and the metrics never answer cross-origin requests.

The OpenAI and Anthropic SDKs refuse to run in a browser unless the app passes `dangerouslyAllowBrowser: true`.

> [!WARNING]
> Everyone who uses a page can read the key it holds. Give a browser app its own key with inference access only, a short expiry, only the models it needs and tight limits. Or have your own backend hand out short-lived keys ([API keys](../console/api-keys.md)).

## What Kaeso doesn't do

- **Retries.** Kaeso sends a request to its model again only where the project or an alias step asks for it, after a dropped connection, a 5xx or an overloaded provider, and only before any reply has reached the app ([alias routes](../concepts/alias-routes.md#fallbacks)). Otherwise it sends each request once; the SDKs retry on their own where the error allows it.
- **Stored state.** Kaeso keeps no conversations itself, with one exception: what a model writes before a tool call. For a Chat Completions or Gemini app served in another format, that's the reasoning. For an OpenAI Responses app that leaves `store` on, it's the reasoning, and the text right before the call where the project allows responses stored at the provider. The gateway keeps these in Valkey for `continuity.reasoning_ttl`, an hour by default, encrypted under the instance's master key, and gives them back only to requests with the same API key. `0s` turns it all off, and turning off **Allow responses stored at the provider** stops keeping the text ([format translation](../concepts/format-translation.md#responses-apps-that-keep-store-on)). With a guardrail that restores masked values in the reply, the kept text holds those values, which the provider never saw. `store: true` and `previous_response_id` work only where a project allows responses stored at the provider, for models the provider keeps responses of ([stored responses](../console/organizations-and-projects.md#stored-responses)); elsewhere Kaeso refuses them, and it refuses `conversation` and `background: true` everywhere. It refuses Anthropic's message threads (`thread`) too, with the code Anthropic sends for a thread it can't serve, `thread_unsupported_request`. The Anthropic SDKs' tool runners then go on without a thread. Otherwise send the whole conversation each time.
- **Silent changes.** Kaeso refuses a field it can't carry to the model's provider, with an error that names it, and never drops it. In Chat Completions, Messages and Embeddings, a field whose name starts with `header:` or contains a `.` gets 400, because Kaeso can't carry that name; Responses keeps such fields in the body. [Format translation](../concepts/format-translation.md) lists what crosses between formats.
