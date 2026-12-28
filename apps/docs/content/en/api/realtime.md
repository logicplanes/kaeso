---
title: Realtime sessions
description: Talk to OpenAI's realtime models over a WebSocket through Kaeso, with limits, logs and costs.
order: 3
---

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

## How a session runs

- **Key.** Send the Kaeso key as `Authorization: Bearer`. A browser, whose WebSocket can't set headers, sends it in the `openai-insecure-api-key.<key>` subprotocol next to `realtime`; Kaeso answers with `realtime` and never passes the key on. Kaeso opens OpenAI's socket with the project's OpenAI API key, which never reaches the app. A ChatGPT account can't open sessions, so the project needs an API key for OpenAI.
- **Model.** Name the model in `model`; a socket without one gets 400. The name goes through the project's catalogue and the key's model access, like any request. An alias works: its route chooses a model and falls back while the session opens, and the model whose socket opens serves the whole session. A [best step](../concepts/alias-routes.md#best) takes its branches in the route's order, since sessions aren't measured. A `session.update` may name only that model or the name the session opened with. Any other gets an `error` event, isn't sent, and the session goes on.
- **Limits.** A session counts as one request against the key's request rates, also when its alias falls back. When it opens, Kaeso reserves one response at its worst: the model's output limit and the rest of its context window, at the audio prices. These are KPMR's limits when a project set lower ones, since OpenAI isn't held to them. A budget with less room refuses the session with 429.
- **While it runs.** After every response and every 30 seconds, Kaeso adds what the session used to the day's usage and its budgets. Other requests and sessions under the same budgets see it at once. When a hard spend budget runs out, Kaeso sends an `error` event with `insufficient_quota` and closes the session. It also closes it when its key is disabled, deleted or expires. A session ends after it is idle for `upstream.stream_idle_timeout`, after one hour, or when Kaeso restarts.
- **Events.** Events pass between the app and OpenAI as they are written. Kaeso reads every event, in both directions, as a JSON object with a `type` of at most 16 MiB; one that isn't ends the session. Binary messages are refused.
- **Errors.** What Kaeso refuses before the socket opens comes back over HTTP in OpenAI's error format. Later, Kaeso sends an `error` event, `{"type": "error", "error": {"type", "code", "message", "param", "event_id"}}`, whose `event_id` names the app's event it answers. When the session ends with it, Kaeso closes with 1008 for what the app can fix and 1011 otherwise. OpenAI's own `error` events reach the app with key fragments masked.
- **Logs and costs.** The [request log](../console/request-logs.md) shows a session as one `realtime` request with its tokens, the seconds of audio sent and received, its duration and its cost. The cost is the sum of every `response.done`'s usage at KPMR's prices, text, audio and cached tokens in and text and audio tokens out, and of [input transcription](#input-transcription). A model priced by the length of its session, such as GPT Live 1, costs its price per second for as long as the session lasts, settled with the rest every 30 seconds. With content logging on, the entry keeps the session's instructions, the text the app sent and the transcripts OpenAI made, never audio. The last response is its reply. `kaeso-log-content: off` keeps a session's content out, as for any request.

### A response the session cuts short

OpenAI bills what it made of a response, also when the app closes the session in the middle of it. When a session ends while OpenAI is answering, whoever ends it, Kaeso cancels the response and waits up to 3 seconds for OpenAI's count, after the app's socket is closed. If none comes, Kaeso counts the response itself: the audio and text it passed on to the app, what the app added since the response before, and that response's tokens as read from the cache. The log then marks the usage as estimated.

### Input transcription

OpenAI bills input audio transcription (`audio.input.transcription`) at the transcription model's price, outside `response.done`. Kaeso adds what each transcript cost at KPMR's price for that model to the session's cost, but not its tokens to the session's tokens, which are another model's. A project's percentage of the catalogue price applies to it; the project's own prices for the session's model don't. A session that used a transcription model KPMR has no price for has an unknown cost. For a key or member with a list of models, the transcription model must be in that list, or the `session.update` that names it gets an `error` event; without a list it needn't be in the project.

## What isn't served

Kaeso doesn't serve these parts of the Realtime API and answers them with an OpenAI-format 400:

| Not served | How an app asks for it |
| --- | --- |
| WebRTC | `POST /v1/realtime/calls` |
| Ephemeral client secrets | `POST /v1/realtime/client_secrets`, `/v1/realtime/sessions`, `/v1/realtime/transcription_sessions`, or an `ek_…` secret as the key |
| SIP | `/v1/realtime/calls/{call_id}/accept`, `reject`, `refer` and `hangup`, or `call_id` in the socket's address |
| Transcription-only sessions | `session.update` with `"type": "transcription"`, answered with an `error` event |
| Translation sessions | `/v1/realtime/translations` |
| The beta interface | `OpenAI-Beta: realtime=v1` or the `openai-beta.realtime-v1` subprotocol |
