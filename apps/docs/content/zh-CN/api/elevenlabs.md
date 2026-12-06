---
title: ElevenLabs API
description: 通过 Kaeso 使用 ElevenLabs 官方 SDK 调用 ElevenLabs 的语音、音效、音乐、图片和转写。
order: 12
---

使用官方 `elevenlabs` SDK 构建的应用可以通过 Kaeso 调用 ElevenLabs：把 Kaeso 设为基础 URL，把 Kaeso 密钥设为 API 密钥。Kaeso 提供 ElevenLabs 的生成和列表端点，带有密钥、限额、日志和费用，并把每个请求发送给模型所属的服务商，因此 ElevenLabs 应用也能调用其他服务商的语音和转写模型。

```bash tab="curl"
curl "https://kaeso.example.com/v1/text-to-speech/21m00Tcm4TlvDq8ikWAM?output_format=mp3_44100_128" \
  -H "xi-api-key: $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{"text": "Your order shipped today.", "model_id": "eleven_flash_v2_5"}' \
  --output speech.mp3
```

```python tab="Python"
import os
from elevenlabs import ElevenLabs

client = ElevenLabs(base_url="https://kaeso.example.com", api_key=os.environ["KAESO_API_KEY"])

audio = client.text_to_speech.convert(
    voice_id="21m00Tcm4TlvDq8ikWAM",
    text="Your order shipped today.",
    model_id="eleven_flash_v2_5",
    output_format="mp3_44100_128",
)
with open("speech.mp3", "wb") as f:
    for chunk in audio:
        f.write(chunk)
```

```ts tab="TypeScript"
import fs from "node:fs";
import { ElevenLabsClient } from "@elevenlabs/elevenlabs-js";

const client = new ElevenLabsClient({ baseUrl: "https://kaeso.example.com", apiKey: process.env.KAESO_API_KEY });

const audio = await client.textToSpeech.convert("21m00Tcm4TlvDq8ikWAM", {
  text: "Your order shipped today.",
  modelId: "eleven_flash_v2_5",
});
fs.writeFileSync("speech.mp3", Buffer.from(await new Response(audio).arrayBuffer()));
```

SDK 在 `xi-api-key` 中发送密钥；Kaeso 在这里接受 Kaeso 密钥，与在 `Authorization: Bearer` 中相同。在控制台中用 ElevenLabs 密钥添加 ElevenLabs 服务商，或者通过 OpenAI SDK 使用[音频 API](audio.md)。

## 端点

| 端点 | SDK 调用 | Kaeso |
| --- | --- | --- |
| `POST /v1/text-to-speech/{voice_id}` 以及 `/stream`、`/with-timestamps`、`/stream/with-timestamps` | `text_to_speech.convert`、`.stream`、`.convert_with_timestamps`、`.stream_with_timestamps` | 语音，音频边生成边发送；时间戳为 ElevenLabs 的 JSON 或其逐行 JSON |
| `POST /v1/text-to-dialogue` 及其流式和时间戳形式 | `text_to_dialogue.convert` 等 | 对话，每句使用各自的声音 |
| `POST /v1/sound-generation` | `text_to_sound_effects.convert` | 音效，按其时长的分钟计费 |
| `POST /v1/music` 和 `/v1/music/stream` | `music.compose`、`music.stream` | 音乐；不含音乐的套餐会被 ElevenLabs 拒绝 |
| `POST /v1/voice-changer/{voice_id}` 和 `/stream` | `speech_to_speech.convert`、`.stream` | 由上传内容生成换成另一个声音的语音 |
| `POST /v1/speech-to-text` | `speech_to_text.convert` | 带时间的词和说话人的转写稿 |
| `GET /v1/models` | `models.list` | 项目的 ElevenLabs 模型，来自 Kaeso 的目录 |
| `GET /v1/voices`、`GET /v2/voices`、`GET /v1/voices/{voice_id}` | `voices.get_all`、`voices.search`、`voices.get` | 项目所用 ElevenLabs 账户的声音，用项目的 ElevenLabs 密钥向 ElevenLabs 查询；每次列出都计入密钥的请求速率 |
| `POST /v1/flows/image` | `flows.image.create` | 用项目的某个 ElevenLabs 图片模型进行图片生成，立即以 Kaeso 自己的 ID 应答（[图片生成](#图片生成)） |
| `GET /v1/flows/image/{generation_id}`、`GET /v1/flows/image` | `flows.image.get`、`flows.image.list` | 向 ElevenLabs 询问进度后的生成，以及项目的各个生成，最新的在前 |

`output_format`、`enable_logging` 和 `optimize_streaming_latency` 按原样传给 ElevenLabs。上传的请求体受 [`body_limits.audio`](../self-hosting/configuration.md#请求体与响应体) 限制。声音 ID 由字母和数字组成，与 ElevenLabs 列出的一致；其他任何 ID 都会在发送前以 400 拒绝。

## 图片生成

ElevenLabs 应用通过 `flows.image` 使用 ElevenLabs 提供的图片模型生成图片，例如 `gpt-image-1.5`、`gemini-3-pro-image` 或 `bytedance-seedream-5-pro`。Kaeso 用项目的 ElevenLabs 密钥在 ElevenLabs 启动生成，以自己的 ID（例如 `imggen_01k7a3f8m2xq4v9c5r6t8w0yz1`）记录它，并立即应答 `{"id": …, "status": "pending"}`。应用随后查询 `GET /v1/flows/image/{generation_id}`，直到状态为 `completed`（带有图片的 `content_url`）或 `failed`（带有 `failure_reason`）；ElevenLabs 要求两次查询之间等待两秒。

```bash
curl https://kaeso.example.com/v1/flows/image \
  -H "xi-api-key: $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{"model_id": "gpt-image-1.5", "prompt": "A lighthouse at dusk", "aspect_ratio": "3:2"}'
```

- **ID。** 生成属于启动它的密钥所在的项目，项目中每个可使用其模型的密钥都能看到它。其他项目的密钥会得到 404，与不存在的 ID 相同。
- **状态。** 对尚未失败的生成，每次 `GET` 都会向 ElevenLabs 询问进度，并计入密钥的请求速率。已完成的生成每次都会得到新的 `content_url`，因为 ElevenLabs 的链接大约一小时内有效。
- **列表。** `GET /v1/flows/image` 按最新在前列出项目的生成，内容是 Kaeso 最后一次看到的样子，不会询问 ElevenLabs，因此列表中的链接可能已经失效。它接受 `page_size`（1 到 100，默认 30）、`cursor`（上一页的 `next_cursor`）、`status` 和 `model_id`（应用发送的模型名称）。
- **模型。** Kaeso 只用项目的 ElevenLabs 图片模型（按名称或通过别名）提供 `flows.image`：其他服务商直接应答图片本身，没有可供之后查询的生成。其他服务商的模型会在发送任何内容之前以 400 和 `param: model_id` 被拒绝；请通过[图片 API](images.md) 调用它。
- **拒绝的内容。** `webhook` 会以 400 被拒绝，因为 webhook 会带有 ElevenLabs 自己的生成 ID，而 Kaeso 不对外提供该 ID。模型不接受的字段（例如 `gpt-image-1.5` 上的 `aspect_ratio` `16:9`）会在发送前被拒绝，字段放在 `param` 中。
- **密钥。** 生成始终属于启动它的 ElevenLabs 密钥。项目改用另一个 ElevenLabs 密钥后，查询该生成会得到 409。
- **费用和日志。** [请求日志](../console/request-logs.md)把开始显示为不产生费用的 `flows/image`，把完成的图片显示为带有费用以及启动请求的标签、客户端、别名和模型系列的 `flows/image/completed`，无论多少请求看到它结束，都只计费一次。ElevenLabs 以积分计费图片，而 KPMR 不列出积分，因此其费用保持未知。启动一天后仍未结束的生成会以 `failed` 结束，`failure_reason` 为 `timeout`，记录为 `flows/image/expired`，并释放所占用的预算。除非组织和项目都[保留媒体](../console/log-retention.md#请求和回复中的媒体)，否则上传的图片只记录媒体类型和大小。

## 实时会话

Kaeso 提供 ElevenLabs 的实时 WebSocket：文本转语音输入流（`/v1/text-to-speech/{voice_id}/stream-input`）及其多上下文形式（`/multi-stream-input`）、文本转对话 Socket（`/v1/text-to-dialogue/stream-input` 和 `/multi-stream-input`），以及实时语音转文本（`/v1/speech-to-text/realtime`）。SDK 的实时客户端无需修改即可连接 Kaeso，例如把分段到达的文本转换为语音：

```python
import os
from elevenlabs import ElevenLabs

client = ElevenLabs(base_url="https://kaeso.example.com", api_key=os.environ["KAESO_API_KEY"])


def sentences():
    yield "Your order shipped today. "
    yield "It arrives on Friday."


with open("speech.mp3", "wb") as f:
    for chunk in client.text_to_speech.convert_realtime(
        voice_id="21m00Tcm4TlvDq8ikWAM",
        text=sentences(),
        model_id="eleven_flash_v2_5",
    ):
        f.write(chunk)
```

- **密钥。** 在 `xi-api-key` 或 `Authorization: Bearer` 中发送 Kaeso 密钥，或者像 ElevenLabs 那样，在语音 Socket 的第一条消息中以 `xi_api_key` 发送。Kaeso 会把它从消息中取出，并用项目的 ElevenLabs 密钥打开 ElevenLabs 的 Socket。一次性令牌（`token`、`single_use_token`）属于 ElevenLabs，因此 Kaeso 以 401 拒绝。
- **模型。** 在 `model_id` 中写明模型；没有模型的 Socket 会以 400 被拒绝，因为 Kaeso 按模型计价和限额。只有项目的 ElevenLabs 模型提供这些 Socket：其他服务商不接收 ElevenLabs 的消息，因此别名或其他服务商的模型会被拒绝。
- **限额。** 会话在打开时计为一次请求，计入密钥的请求速率。会话运行期间，Kaeso 每 30 秒把它已用的量计入当天的用量和它的预算，同一预算下的其他请求因此能看到。硬性支出预算用尽，或会话的密钥被停用、删除或过期时，Kaeso 关闭会话。会话在空闲达到 `upstream.stream_idle_timeout`、运行满一小时或 Kaeso 重启时结束。一条消息最大 1 MiB。
- **消息。** 消息在应用和 ElevenLabs 之间原样传递；Kaeso 只读取它们来统计所携带的内容并取出密钥。ElevenLabs 自己的消息和关闭代码原样到达应用。
- **错误。** Socket 打开之前被 Kaeso 拒绝的内容，会以 ElevenLabs 的错误格式通过 HTTP 返回。之后，Kaeso 发送该 Socket 自己的错误消息：语音转文本为 `{"message_type": "auth_error", "error": …}`，语音 Socket 为 `{"message", "error", "code", "param"}`；应用可以修正的问题以 1008 关闭，其他以 1011 关闭。
- **日志与费用。**[请求日志](../console/request-logs.md)把一次会话显示为一个请求，例如 `text-to-speech/stream-input`，并记录它发送用于朗读的字符数或用于转写的音频时长，从不记录音频。语音按字符计费，`scribe_v2_realtime` 按 KPMR 每小时音频的价格计费，时长根据会话的 `audio_format`（`pcm_*` 或 `ulaw_8000`，默认 `pcm_16000`）计算。

## 其他服务商

ElevenLabs 应用的请求就是 Kaeso 请求：别名或其他服务商的模型能处理时，就由它们处理。文本转语音可以调用 OpenAI、Google 以及[音频 API](audio.md#服务商)的每个服务商，声音 ID 作为声音；语音转文本可以调用每个转写服务商，服务商提供时间信息时也包括带时间的词；音效也可以调用 QwenCloud 的 Qwen-Audio-TTS-Next，但不能带 `duration_seconds`，因为它没有对应字段（[QwenCloud 映射](../development/kpp/dashscope.md#音频生成)）。只有 ElevenLabs 接受的内容，例如 `speed` 以外的 `voice_settings`、发音词典或 `keyterms`，对其他服务商会被拒绝，`param` 中给出该字段。

## Kaeso 拒绝的内容

账户、声音克隆和设计、配音、工作室项目、历史记录、发音词典、工作区、智能体、一次性令牌以及其他管理端点仍在 ElevenLabs 上使用。Kaeso 以 ElevenLabs 的错误结构返回 404：`{"detail": {"type": "not_found", "message": "Kaeso does not serve `/v1/dubbing`; manage voices, dubbing and your account at ElevenLabs."}}`。`POST /v1/music/detailed` 和 `/v1/music/plan` 也会被拒绝。

不提供智能体（`/v1/convai/…`）：智能体运行在 ElevenLabs 自己的平台上，使用其自己的语言模型、工具和知识库，Kaeso 不会路由这些内容。请直接在 ElevenLabs 调用它们。

## 费用和日志

ElevenLabs 按字符对语音计费，按 KPMR 中每个模型每百万字符的价格计算；Kaeso 记录 ElevenLabs 在 `character-cost` 响应头中报告的字符数。变声器按其听到的音频的分钟计费，使用 KPMR 的语音转语音价格；ElevenLabs 不报告时长，因此 Kaeso 从上传文件的文件头读取时长而不解码音频，并把费用标为测得（[音频](audio.md#费用和日志)）；文件未写明时长时，费用保持未知。转写稿按音频的小时计费，音效和音乐按其时长的分钟计费。[请求日志](../console/request-logs.md)写明端点，例如 `text-to-speech` 或 `speech-to-text`，从不保存音频。
