---
title: 音频 API
description: 通过 Kaeso 使用 OpenAI 的音频 API 生成语音、转写或翻译音频，适用于所有提供该功能的服务商。
order: 6
---

应用通过 Kaeso，使用 OpenAI 的音频 API 和 OpenAI 官方 SDK 生成语音和转写音频。Kaeso 按模型所属服务商自己的形式发送每个请求，回复以 OpenAI 的形式返回：音频本身、`speech.audio.*` 事件，或应用所要求形式的转写稿。

```bash tab="curl"
curl https://kaeso.example.com/v1/audio/speech \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{"model": "gpt-4o-mini-tts", "input": "Your order shipped today.", "voice": "coral"}' \
  --output speech.mp3
```

```python tab="Python"
import os
from openai import OpenAI

client = OpenAI(base_url="https://kaeso.example.com/v1", api_key=os.environ["KAESO_API_KEY"])

with client.audio.speech.with_streaming_response.create(
    model="gpt-4o-mini-tts",
    voice="coral",
    input="Your order shipped today.",
) as response:
    response.stream_to_file("speech.mp3")

with open("meeting.mp3", "rb") as audio:
    transcript = client.audio.transcriptions.create(model="whisper-1", file=audio, response_format="srt")
print(transcript)
```

```ts tab="TypeScript"
import fs from "node:fs";
import OpenAI from "openai";

const client = new OpenAI({ baseURL: "https://kaeso.example.com/v1", apiKey: process.env.KAESO_API_KEY });

const speech = await client.audio.speech.create({ model: "gpt-4o-mini-tts", voice: "coral", input: "Your order shipped today." });
fs.writeFileSync("speech.mp3", Buffer.from(await speech.arrayBuffer()));

const transcript = await client.audio.transcriptions.create({ model: "gpt-4o-transcribe", file: fs.createReadStream("meeting.mp3") });
console.log(transcript.text);
```

## 端点

| 端点 | 请求体 | 回复 |
| --- | --- | --- |
| `POST /v1/audio/speech` | JSON：`model`、`input`、`voice`、`instructions`、`response_format`、`speed`、`stream_format` | 所要求格式的音频，边生成边发送；设置 `stream_format: "sse"` 时为 `speech.audio.delta` 事件和带用量的 `speech.audio.done` |
| `POST /v1/audio/transcriptions` | 上传：`file`、`model`、`language`、`prompt`、`response_format`、`temperature`、`timestamp_granularities[]`、`stream`，对 OpenAI 还有 `include[]`、`chunking_strategy` 和已知说话人 | `json`、`text`、`srt`、`verbose_json`、`vtt` 或 `diarized_json`；设置 `stream: true` 时为 `transcript.text.*` 事件 |
| `POST /v1/audio/translations` | 上传：`file`、`model`、`prompt`、`response_format`、`temperature` | 英文转写稿，`json`、`text`、`srt`、`verbose_json` 或 `vtt` |

密钥、通过别名和路由解析模型、限额和预算、请求日志以及 OpenAI 格式的错误，都与其他模型请求相同。上传的请求体受 [`body_limits.audio`](../self-hosting/configuration.md#请求体与响应体) 限制，默认 26 MiB；OpenAI 接受最大 25 MB 的文件。

## 语音

- **声音。** 只有服务商列出的声音才会传过去：OpenAI 的声音传给 OpenAI，Gemini 的 30 个预置声音传给 Google 模型，SpaceX 的声音 ID 传给 SpaceX。声音取决于模型的服务商（Groq、Together AI、Mistral、OpenRouter、MiniMax、SiliconFlow）按原样接收名称；SiliconFlow 以模型命名声音，例如 `FunAudioLLM/CosyVoice2-0.5B:alex`。QwenCloud 接收其列表为该模型列出的声音，例如 `qwen3-tts-flash` 的 `Cherry`，或声音 ID，例如克隆声音的 ID。ElevenLabs 按 ID 接收声音，即其 `GET /v1/voices` 列出的 ID：把 ID 作为 `voice` 发送，或发送 `{"id": "…"}`；`alloy` 这样的名称会被拒绝，因为 Kaeso 不猜测它对应 ElevenLabs 的哪个声音。Deepgram 把每个声音命名为一个模型：使用 `aura-2` 或 `aura` 时，把 `thalia`（除非请求指定语言，否则为英语）、`agustina-es` 或完整 ID `aura-2-agustina-es` 作为 `voice` 发送。Cartesia 同样按 ID 接收声音；名称会发给 Cartesia，由它回复没有该声音。
- **格式**从不转换。服务商没有的格式会在发送任何内容之前被拒绝，`param` 中为 `response_format`。应用未指定格式时，OpenAI 返回 mp3，因此 Kaeso 向每个服务商都明确请求 mp3；`qwen3-tts-flash` 只生成 wav 和 pcm，因此应用需指定其中之一。
- **流式。** 音频按服务商发送的样子传给应用。请求 `stream_format: "sse"` 时，Kaeso 为任何服务商写出 `speech.audio.delta` 事件；一次性发送完整音频的服务商会得到一个增量和结束事件。OpenAI 只在事件中报告用量，因此 Kaeso 向 OpenAI 请求事件，再为需要音频的应用还原成音频；`tts-1` 和 `tts-1-hd` 没有事件，按字符计费。音频要等服务商的首批字节到达后才返回状态：服务商在此之前失败时，应用会收到 OpenAI 格式的错误；之后中断时，响应以错误结束，绝不会是一个看似正常结束的残缺文件。
- **设置**：服务商不支持的设置，例如 Gemini 的 `instructions` 或 Together AI 的 `speed`，会被拒绝，`param` 中给出该字段。
- **QwenCloud** 边生成边流式发送语音，Kaeso 总是这样请求。`qwen3-tts-flash` 的完整 wav 回复是一个链接，Kaeso 会像下载 [QwenCloud 的图片](images.md#服务商)一样下载它。它的实时模型只接受 WebSocket 连接，会被拒绝。

## 转写和翻译

- **各种形式。** 服务商不支持应用要求的形式时，Kaeso 向它请求带时间的片段，自己写出字幕或片段：Groq 由 `verbose_json` 生成 `srt` 和 `vtt`，Mistral 由其片段生成，Gemini 和 SpaceX 由其带时间的词生成，ElevenLabs 和 Cartesia 由其词生成，Deepgram 由其话语生成，AssemblyAI 由其带时间的词生成。由带时间的词生成时，`verbose_json` 得到 `segments`，字幕每句一条，换了说话人、停顿超过一秒或将超过 30 秒时另起一条；ElevenLabs 的 `diarized_json` 给出每个片段的 `speaker`。任何服务商的时间信息都无法生成的形式，例如没有说话人的 `diarized_json`，会被拒绝。
- **链接。** 应用的上传内容以上传形式发送。应用在 `url` 或 `file_url` 中发送的链接，或 ElevenLabs 应用在 `source_url` 中发送的链接，会以链接形式发给接受链接的服务商（Groq、SpaceX 和 Deepgram 的 `url`、Together AI 的 `file`、Mistral 的 `file_url`、OpenRouter 和 ElevenLabs 的 `source_url`）；OpenAI 不接受链接。
- **流式。** OpenAI、Mistral、Z.ai 和 MiniMax 以流式返回转写稿；Kaeso 把它们写成 `transcript.text.delta` 和 `transcript.text.done`。其他服务商一次性返回，应用会得到一个增量和结束事件。
- **翻译**只发给有翻译端点的服务商：OpenAI、Groq 和 Together AI。
- **QwenCloud 的**文件转写模型（`*-filetrans`）只回复异步任务，其流式和实时模型只接受 WebSocket 连接，因此会被拒绝。
- **转写模型只做转写。** 这是指 [KPMR](../kpmr/index.md) 将类型标为 `transcription` 的模型，或 KPMR 未列出、接受音频而不接受文本并返回文本的模型。这类模型会在发送任何内容之前拒绝不带音频的 Chat、Responses、Messages 和 Gemini 请求：“The model `grok-voice-transcribe-2.0` is a transcription model; send it to `/v1/audio/transcriptions`.” 只有当应用发出的格式和 Kaeso 发给模型的格式都是 Chat Completions 或 Gemini（可携带音频的格式）时，带音频的请求才会到达服务商。Kaeso 把音频转换为 Chat Completions 时只发送 base64，因此 Gemini 应用的 `fileData` 无法到达以这种方式提供的模型（[音频和视频](../development/kpp/media.md#音频和视频)）。Gemini、QwenCloud 和 Mistral 在那里提供这些模型。对于 Gemini 和 QwenCloud 的模型，以及在 Kaeso 中没有转写端点的服务商，拒绝信息为“The model `gemini-3.5-transcribe` only transcribes; send it audio.” 令牌计数请求会被拒绝，批处理也不接受转写模型。
- **发给转写模型的 Chat 请求按音频计费。** 按音频的秒、分钟或小时计价的模型（例如 QwenCloud 的 `qwen3-asr-flash`），费用是 Chat 请求所发送音频的时长。Kaeso 像处理转写一样从文件中读取该时长（见下文），而不是依据服务商报告的令牌。以链接发送的音频，或 Kaeso 无法读取的部分（例如 QwenCloud 不带 `format` 的 `input_audio`），费用为**未知**，在硬性预算下也无法限定（[限额如何运作](../concepts/limits.md#进行中的请求占用多少)）。

## 服务商

| 服务商 | 语音 | 转写和翻译 | 来源 |
| --- | --- | --- | --- |
| OpenAI | `/v1/audio/speech`：`gpt-4o-mini-tts`、`tts-1`、`tts-1-hd` | `/v1/audio/transcriptions` 和 `/translations`：`gpt-transcribe`、`gpt-4o-transcribe`、`gpt-4o-mini-transcribe`、`gpt-4o-transcribe-diarize`、`whisper-1` | [text to speech](https://developers.openai.com/api/docs/guides/text-to-speech)、[speech to text](https://developers.openai.com/api/docs/guides/speech-to-text) |
| Google AI Studio | 带 `responseModalities: ["AUDIO"]` 的 `generateContent`：`gemini-3.8-flash-tts`、`gemini-3.8-flash-lite-tts` | 带 `audioTranscriptionConfig` 的 `generateContent`：`gemini-3.5-transcribe` | [speech generation](https://aistudio.google.com/docs/speech-generation)、[audio transcription](https://aistudio.google.com/docs/transcribe) |
| Gemini Enterprise Agent Platform | 带 `AUDIO` 的 `generateContent`：`gemini-3.8-flash-tts`、`gemini-3.8-flash-lite-tts`、`gemini-2.5-*-tts` | 带 `audioTranscriptionConfig` 的 `generateContent` | [Gemini-TTS](https://docs.cloud.google.com/text-to-speech/docs/gemini-tts) |
| Groq | Orpheus：`canopylabs/orpheus-v1-english`、`canopylabs/orpheus-arabic-saudi`，仅 wav | `whisper-large-v3`、`whisper-large-v3-turbo`；支持翻译 | [text to speech](https://console.groq.com/docs/text-to-speech/orpheus)、[speech to text](https://console.groq.com/docs/speech-to-text) |
| Together AI | Orpheus、Cartesia Sonic、Kokoro；mp3 或 wav | Whisper、Parakeet、Nemotron ASR；支持翻译 | [text to speech](https://docs.together.ai/docs/inference/text-to-speech/overview)、[transcription](https://docs.together.ai/docs/inference/transcription/overview) |
| Mistral | Voxtral TTS（`voxtral-mini-tts-3-0`） | Voxtral Transcribe 3 | [audio](https://docs.mistral.ai/studio/audio/migrate-from-voxtral-2) |
| OpenRouter | `/api/v1/audio/speech`，mp3 或 pcm | `/api/v1/audio/transcriptions` | [TTS](https://openrouter.ai/docs/guides/overview/multimodal/tts)、[STT](https://openrouter.ai/docs/guides/overview/multimodal/stt) |
| Vercel | `/v4/ai/speech-model`，mp3 | `/v4/ai/transcription-model` | [text to speech](https://vercel.com/docs/ai-gateway/modalities/text-to-speech)、[speech to text](https://vercel.com/docs/ai-gateway/modalities/speech-to-text) |
| SpaceX | `/v1/tts` | `/v1/stt`：`grok-voice-transcribe-2.0` | [voice](https://docs.x.ai/developers/rest-api-reference/inference/voice) |
| MiniMax | `/v1/t2a_v2`：`speech-2.8-*`、`speech-2.6-*`、`speech-02-*` | `/v1/speech_to_text`：`asr-1.0` | [T2A](https://platform.minimax.io/docs/api-reference/speech-t2a-http)、[speech to text](https://platform.minimax.io/docs/api-reference/speech-to-text) |
| ElevenLabs | 文本转语音：`eleven_v4`、`eleven_v3`、`eleven_multilingual_v2`、`eleven_flash_v2_5` 等 | 语音转文本：`scribe_v2`、`scribe_v2_medical` | [ElevenLabs API](elevenlabs.md) |
| Deepgram | `/v1/speak`：`aura-2` 和 `aura`，声音放在 `voice` 中；最多 2,000 个字符 | `/v1/listen`：`nova-3`、`whisper-large`；应用未指定语言时检测语言 | [文本转语音](https://developers.deepgram.com/docs/text-to-speech)、[预录音频](https://developers.deepgram.com/docs/pre-recorded-audio) |
| Z.ai | 不提供 | `/api/paas/v4/audio/transcriptions`：`glm-asr-2512` | [GLM-ASR](https://docs.z.ai/guides/audio/glm-asr-2512) |
| QwenCloud | DashScope：`qwen-audio-3.1-tts-flash`、`qwen-audio-3.1-tts-plus`、`qwen-audio-3.0-tts-flash`、`qwen-audio-3.0-tts-plus`（mp3、wav、opus、pcm），`qwen3-tts-flash`（wav 或 pcm） | 通过 `chat/completions` 调用 `qwen3-asr-flash`；DashScope：`qwen-audio-3.1-asr-flash`、`qwen-audio-3.0-asr-flash`，`json` 和 `text` | [Qwen-ASR](https://www.alibabacloud.com/help/en/model-studio/qwen-asr-api-reference), [Qwen-Audio-TTS](https://docs.qwencloud.com/api-reference/speech-synthesis/qwen-audio-tts/http-api), [Qwen3-TTS](https://docs.qwencloud.com/api-reference/speech-synthesis/qwen-tts), [Qwen-Audio-ASR](https://docs.qwencloud.com/api-reference/speech-recognition/qwen-audio-asr/http-api) |
| Cohere | 不提供 | `/v2/audio/transcriptions`：`cohere-transcribe-03-2026`，必须提供 `language` | [transcribe](https://docs.cohere.com/v2/docs/transcribe) |
| Scaleway | 不提供 | `/v1/audio/transcriptions`：`whisper-large-v3`，仅 `json` | [Generative APIs](https://www.scaleway.com/en/developers/api/generative-apis/) |
| SiliconFlow | `/v1/audio/speech`：CosyVoice 和 Fish Speech，音色写作 `<model>:<voice>`；mp3、opus、wav 或 pcm | `/v1/audio/transcriptions`：SenseVoice 和 TeleSpeech，只返回文本 | [create speech](https://docs.siliconflow.com/en/api-reference/audio/create-speech)、[create transcription](https://docs.siliconflow.com/en/api-reference/audio/create-audio-transcriptions) |
| Cartesia | `/tts/bytes`：`sonic-3.6`、`sonic-3.5`、`sonic-3`，`voice` 为声音 ID；mp3、wav 或 pcm | `/stt`：`ink-whisper`，必须提供 `language` | [TTS](https://docs.cartesia.ai/api-reference/tts/bytes)、[STT](https://docs.cartesia.ai/api-reference/stt/transcribe) |
| AssemblyAI | 不经 Kaeso | Sync API `/v1/transcribe`：`universal-3-6-pro`；最长 20 分钟、最大 256 MB，30 秒期限，不检测语言，不标注说话人 | [Sync API](https://www.assemblyai.com/docs/api-reference/sync-api/transcribe) |
| DigitalOcean | 暂不支持：`qwen3-tts-voicedesign` 需要 `instructions`，并且无论请求什么格式都返回 WAV | 不提供 | [Multimodal inference](https://docs.digitalocean.com/products/inference/how-to/use-multimodal-inference/) |
| Anthropic、DeepSeek、Moonshot、Cerebras、Ollama Cloud、Fireworks AI、Nebius Token Factory、SambaNova、Hugging Face、NVIDIA、Baseten | 不通过 Kaeso 提供 | 不通过 Kaeso 提供 | [支持的服务商](../concepts/supported-providers.md) |

发给没有该 API 的服务商的请求会在发送任何内容之前被拒绝，例如“Anthropic offers no speech API Kaeso can call, so `claude-haiku-4-5` can't speak.”。如果项目的 OpenAI 密钥是 [ChatGPT 账户](../console/provider-keys.md#使用-chatgpt-账户登录)，发往 OpenAI 的请求同样会被拒绝，因为该账户无法生成语音或转写音频；错误会要求使用 API 密钥。

## 费用和日志

- **费用。** 语音按字符计费（`tts-1`、Groq、Together AI、Mistral、MiniMax、ElevenLabs、QwenCloud、Deepgram、Cartesia），或按 Token 以模型的音频输出价格计费（`gpt-4o-mini-tts`、Gemini）。转写稿按音频的分钟或小时计费（Whisper、Scribe、Voxtral、Nova-3、AssemblyAI 的 Universal-3.6 Pro，Groq 最少按 10 秒计费）或按秒计费（QwenCloud），或按 Token 以音频输入价格计费。价格来自 KPMR 的按单位价格和音频 Token 价格；MiniMax、ElevenLabs、QwenCloud 和 Deepgram 会报告其计费的字符数，Kaeso 采用这些数字。
- **音频时长**是转写和变声器的计费依据，按以下顺序取得：先用服务商报告的时长（OpenAI 的 `usage.seconds` 和 `duration`、Mistral 的 `prompt_audio_seconds`、ElevenLabs 的 `audio_duration_secs`、QwenCloud 的 `usage.duration`、Deepgram 的 `metadata.duration` 乘以声道数、Cartesia 的 `duration`、AssemblyAI 的 `audio_duration_ms`、详细转写的 `duration`）；没有时，未压缩的 WAV 文件用其采样的时长；压缩文件用文件头中写明的时长，Kaeso 读取它而不解码音频（FLAC、MP3、Ogg Opus 和 Vorbis、MP4 和 M4A、WebM 和 Matroska），但若该时长按 512 kbit/s 计算短于文件大小所对应的时长则不采用；仍没有时，费用为**未知**。`text`、`srt` 和 `vtt` 等格式不带用量，ElevenLabs 也不报告变声器的时长，因此它们的费用来自文件。请求日志会把这类费用标为由 Kaeso 测得（`cost_basis: measured`）。文件从不会因为读不出时长而被拒绝；原始 PCM 和浏览器录制、未写明时长的文件，时长保持未知。以链接或文件 ID 发送的音频，Kaeso 从不读取，因此只有服务商的回复能给出其时长。Groq 的 `json` 和 `text` 回复不带时长，因此 Kaeso 向 Groq 请求 `verbose_json`（其中有 Groq 计费所依据的 `duration`），再据此写出应用要求的格式。费用仍为未知的上传文件，会按其可能的最长时长计入预算，因为服务商会对其全部计费。请求运行期间，硬性预算会占用上传音频可能的最长时长（[限额如何运作](../concepts/limits.md#进行中的请求占用多少)）。
- **日志。** [请求日志](../console/request-logs.md)显示端点、语音的字符数或所转写音频的时长，以及格式。除非组织和项目都[保留媒体](../console/log-retention.md#请求和回复中的媒体)，否则上传内容只记录其字段，音频只记录媒体类型和大小。开启内容日志后，转写的文本和语音回复属于记录的内容。

## 后续步骤

- [试验场](../console/playground.md)：在编写代码之前，先在控制台中试用语音或转写模型。
- [请求日志](../console/request-logs.md)：查找音频请求及其费用。
- [支持的服务商](../concepts/supported-providers.md)：了解 Kaeso 调用哪些服务商以及如何添加它们的密钥。
