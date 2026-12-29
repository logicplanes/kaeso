---
title: Audio API
description: Make speech and transcribe or translate audio through Kaeso with OpenAI's audio API, on every provider that offers it.
order: 6
---

Apps make speech and transcribe audio through Kaeso with OpenAI's audio API and the official OpenAI SDKs. Kaeso sends each request to the model's provider in that provider's own form, and the reply comes back in OpenAI's: the audio itself, `speech.audio.*` events, or a transcript in the form the app asked for.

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

## Endpoints

| Endpoint | Body | Reply |
| --- | --- | --- |
| `POST /v1/audio/speech` | JSON: `model`, `input`, `voice`, `instructions`, `response_format`, `speed`, `stream_format` | the audio in the asked format, sent as it is made; with `stream_format: "sse"`, `speech.audio.delta` events and `speech.audio.done` with the usage |
| `POST /v1/audio/transcriptions` | an upload: `file`, `model`, `language`, `prompt`, `response_format`, `temperature`, `timestamp_granularities[]`, `stream`, and `include[]`, `chunking_strategy` and the known speakers for OpenAI | `json`, `text`, `srt`, `verbose_json`, `vtt` or `diarized_json`; with `stream: true`, `transcript.text.*` events |
| `POST /v1/audio/translations` | an upload: `file`, `model`, `prompt`, `response_format`, `temperature` | the English transcript, `json`, `text`, `srt`, `verbose_json` or `vtt` |

Keys, model resolution with aliases and routes, limits and budgets, request logs and errors in OpenAI's format work as for every other model request. The upload's body is bounded by [`body_limits.audio`](../self-hosting/configuration.md#request-and-response-bodies), 26 MiB by default; OpenAI takes files of up to 25 MB.

## Speech

- **Voices.** A voice crosses only where the provider lists it: OpenAI's voices for OpenAI, Gemini's 30 prebuilt voices for Google models, SpaceX's voice ids for SpaceX. Providers whose voices depend on the model (Groq, Together AI, Mistral, OpenRouter, MiniMax, SiliconFlow) take the name as it is; SiliconFlow names them after their model, such as `FunAudioLLM/CosyVoice2-0.5B:alex`. QwenCloud takes a voice its lists name for the model, such as `Cherry` for `qwen3-tts-flash`, or a voice id such as a cloned voice's. ElevenLabs takes a voice by its id, as its `GET /v1/voices` lists it: send the id as `voice`, or `{"id": "…"}`; a name such as `alloy` is refused, since Kaeso doesn't guess which ElevenLabs voice it means. Deepgram names each voice as a model: with `aura-2` or `aura`, send `thalia` (English unless the request names a language), `agustina-es` or the whole id `aura-2-agustina-es` as `voice`. Cartesia takes a voice by its id too; a name reaches Cartesia, which answers that it has no such voice.
- **Formats** are never converted. A format the provider lacks is refused before anything is sent, with `response_format` in `param`. When the app names no format, OpenAI answers mp3, so Kaeso asks every provider for mp3 by name; `qwen3-tts-flash` makes only wav and pcm, so an app names one of them.
- **Streaming.** The audio goes to the app as the provider sends it. Asked for `stream_format: "sse"`, Kaeso writes `speech.audio.delta` events from any provider; a provider that sends its audio whole gets one delta and the end. OpenAI reports usage only in its events, so Kaeso asks OpenAI for events and turns them back into audio for an app that wants the audio; `tts-1` and `tts-1-hd` have no events and are billed per character. Audio answers its status with the provider's first bytes: a provider that fails before them gets the app an error in OpenAI's format, and one that breaks off later ends the response with an error, never a clean, short file.
- **Settings** a provider lacks, such as `instructions` for Gemini or `speed` for Together AI, are refused with the field in `param`.
- **QwenCloud** streams its speech as it makes it, and Kaeso always asks for that. A whole `qwen3-tts-flash` reply in wav is a link, which Kaeso downloads as it does [QwenCloud's images](images.md#providers). Its real-time models take only WebSocket connections and are refused.

## Transcription and translation

- **Every form.** When the provider lacks the app's form, Kaeso asks it for timed segments and writes the subtitles or the segments itself: `srt` and `vtt` from `verbose_json` on Groq, from Mistral's segments, from Gemini's and SpaceX's timed words, from ElevenLabs' words, from Deepgram's utterances, from Cartesia's words, and from AssemblyAI's timed words. From timed words, `verbose_json` gets `segments` and subtitles get one cue per sentence, with a new one for another speaker, after a pause of more than a second and before 30 seconds; `diarized_json` from ElevenLabs names each segment's `speaker`. A form no provider timing can make, such as `diarized_json` without speakers, is refused.
- **Links.** An app's upload goes as an upload. A link an app sends in `url` or `file_url`, or an ElevenLabs app in `source_url`, goes as a link to the providers that take one (`url` at Groq, SpaceX and Deepgram, `file` at Together AI, `file_url` at Mistral, `source_url` at OpenRouter and ElevenLabs); OpenAI takes none.
- **Streaming.** OpenAI, Mistral, Z.ai and MiniMax stream their transcripts; Kaeso writes them as `transcript.text.delta` and `transcript.text.done`. Other providers answer whole, and the app gets one delta and the end.
- **Translations** go only to providers with a translations endpoint: OpenAI, Groq and Together AI.
- **QwenCloud's** file transcription models (`*-filetrans`) answer only asynchronous tasks, and its streaming and real-time models only WebSocket connections, so they are refused.
- **Transcription models only transcribe.** That is a model whose [KPMR](../kpmr/index.md) kind is `transcription`, or a model KPMR doesn't list that takes audio and no text and returns text. Such a model refuses chat, Responses, Messages and Gemini requests without audio before anything is sent: "The model `grok-voice-transcribe-2.0` is a transcription model; send it to `/v1/audio/transcriptions`." A request with audio reaches the provider only in Chat Completions or Gemini, the formats that carry audio, both from the app and to the model. When Kaeso translates audio to Chat Completions, it sends base64 only, so a Gemini app's `fileData` doesn't reach a model served that way ([audio and video](../development/kpp/media.md#audio-and-video)). Gemini, QwenCloud and Mistral serve these models there. For Gemini's and QwenCloud's, and at providers without a transcription endpoint in Kaeso, the refusal reads "The model `gemini-3.5-transcribe` only transcribes; send it audio." Token counts are refused, and batches take no transcription models.
- **Chat requests to transcription models are billed by their audio.** A model priced by the second, minute or hour of audio, such as QwenCloud's `qwen3-asr-flash`, costs the length of the audio a chat request sends. Kaeso reads it from the files as for a transcription (see below), not from the tokens the provider reports. Audio sent as a link, or a part Kaeso can't read, such as QwenCloud's `input_audio` without `format`, leaves the cost **Unknown** and has no bound under a hard budget ([how limits work](../concepts/limits.md#what-a-running-request-holds)).

## Providers

| Provider | Speech | Transcription and translation | Source |
| --- | --- | --- | --- |
| OpenAI | `/v1/audio/speech`: `gpt-4o-mini-tts`, `tts-1`, `tts-1-hd` | `/v1/audio/transcriptions` and `/translations`: `gpt-transcribe`, `gpt-4o-transcribe`, `gpt-4o-mini-transcribe`, `gpt-4o-transcribe-diarize`, `whisper-1` | [text to speech](https://developers.openai.com/api/docs/guides/text-to-speech), [speech to text](https://developers.openai.com/api/docs/guides/speech-to-text) |
| Google AI Studio | `generateContent` with `responseModalities: ["AUDIO"]`: `gemini-3.8-flash-tts`, `gemini-3.8-flash-lite-tts` | `generateContent` with `audioTranscriptionConfig`: `gemini-3.5-transcribe` | [speech generation](https://aistudio.google.com/docs/speech-generation), [audio transcription](https://aistudio.google.com/docs/transcribe) |
| Gemini Enterprise Agent Platform | `generateContent` with `AUDIO`: `gemini-3.8-flash-tts`, `gemini-3.8-flash-lite-tts`, `gemini-2.5-*-tts` | `generateContent` with `audioTranscriptionConfig` | [Gemini-TTS](https://docs.cloud.google.com/text-to-speech/docs/gemini-tts) |
| Groq | Orpheus: `canopylabs/orpheus-v1-english`, `canopylabs/orpheus-arabic-saudi`, wav only | `whisper-large-v3`, `whisper-large-v3-turbo`; translations | [text to speech](https://console.groq.com/docs/text-to-speech/orpheus), [speech to text](https://console.groq.com/docs/speech-to-text) |
| Together AI | Orpheus, Cartesia Sonic, Kokoro; mp3 or wav | Whisper, Parakeet, Nemotron ASR; translations | [text to speech](https://docs.together.ai/docs/inference/text-to-speech/overview), [transcription](https://docs.together.ai/docs/inference/transcription/overview) |
| Mistral | Voxtral TTS (`voxtral-mini-tts-3-0`) | Voxtral Transcribe 3 | [audio](https://docs.mistral.ai/studio/audio/migrate-from-voxtral-2) |
| OpenRouter | `/api/v1/audio/speech`, mp3 or pcm | `/api/v1/audio/transcriptions` | [TTS](https://openrouter.ai/docs/guides/overview/multimodal/tts), [STT](https://openrouter.ai/docs/guides/overview/multimodal/stt) |
| Vercel | `/v4/ai/speech-model`, mp3 | `/v4/ai/transcription-model` | [text to speech](https://vercel.com/docs/ai-gateway/modalities/text-to-speech), [speech to text](https://vercel.com/docs/ai-gateway/modalities/speech-to-text) |
| SpaceX | `/v1/tts` | `/v1/stt`: `grok-voice-transcribe-2.0` | [voice](https://docs.x.ai/developers/rest-api-reference/inference/voice) |
| MiniMax | `/v1/t2a_v2`: `speech-2.8-*`, `speech-2.6-*`, `speech-02-*` | `/v1/speech_to_text`: `asr-1.0` | [T2A](https://platform.minimax.io/docs/api-reference/speech-t2a-http), [speech to text](https://platform.minimax.io/docs/api-reference/speech-to-text) |
| ElevenLabs | text to speech: `eleven_v4`, `eleven_v3`, `eleven_multilingual_v2`, `eleven_flash_v2_5` and the rest | speech to text: `scribe_v2`, `scribe_v2_medical` | [ElevenLabs API](elevenlabs.md) |
| Deepgram | `/v1/speak`: `aura-2` and `aura`, the voice in `voice`; at most 2,000 characters | `/v1/listen`: `nova-3`, `whisper-large`; the language detected when the app names none | [text to speech](https://developers.deepgram.com/docs/text-to-speech), [pre-recorded audio](https://developers.deepgram.com/docs/pre-recorded-audio) |
| Z.ai | not offered | `/api/paas/v4/audio/transcriptions`: `glm-asr-2512` | [GLM-ASR](https://docs.z.ai/guides/audio/glm-asr-2512) |
| QwenCloud | DashScope: `qwen-audio-3.1-tts-flash`, `qwen-audio-3.1-tts-plus`, `qwen-audio-3.0-tts-flash`, `qwen-audio-3.0-tts-plus` (mp3, wav, opus, pcm), `qwen3-tts-flash` (wav or pcm) | `qwen3-asr-flash` through `chat/completions`; DashScope: `qwen-audio-3.1-asr-flash`, `qwen-audio-3.0-asr-flash`, `json` and `text` | [Qwen-ASR](https://www.alibabacloud.com/help/en/model-studio/qwen-asr-api-reference), [Qwen-Audio-TTS](https://docs.qwencloud.com/api-reference/speech-synthesis/qwen-audio-tts/http-api), [Qwen3-TTS](https://docs.qwencloud.com/api-reference/speech-synthesis/qwen-tts), [Qwen-Audio-ASR](https://docs.qwencloud.com/api-reference/speech-recognition/qwen-audio-asr/http-api) |
| Cohere | not offered | `/v2/audio/transcriptions`: `cohere-transcribe-03-2026`, `language` required | [transcribe](https://docs.cohere.com/v2/docs/transcribe) |
| Scaleway | not offered | `/v1/audio/transcriptions`: `whisper-large-v3`, `json` only | [Generative APIs](https://www.scaleway.com/en/developers/api/generative-apis/) |
| SiliconFlow | `/v1/audio/speech`: CosyVoice and Fish Speech, voices as `<model>:<voice>`; mp3, opus, wav or pcm | `/v1/audio/transcriptions`: SenseVoice and TeleSpeech, the text alone | [create speech](https://docs.siliconflow.com/en/api-reference/audio/create-speech), [create transcription](https://docs.siliconflow.com/en/api-reference/audio/create-audio-transcriptions) |
| Cartesia | `/tts/bytes`: `sonic-3.6`, `sonic-3.5`, `sonic-3`, the voice id in `voice`; mp3, wav or pcm | `/stt`: `ink-whisper`, `language` required | [TTS](https://docs.cartesia.ai/api-reference/tts/bytes), [STT](https://docs.cartesia.ai/api-reference/stt/transcribe) |
| AssemblyAI | not through Kaeso | Sync API `/v1/transcribe`: `universal-3-6-pro`; up to 20 minutes and 256 MB, a 30-second deadline, no language detection, no speakers | [Sync API](https://www.assemblyai.com/docs/api-reference/sync-api/transcribe) |
| DigitalOcean | not yet: `qwen3-tts-voicedesign` needs `instructions` and answers WAV whatever format is asked | not offered | [multimodal inference](https://docs.digitalocean.com/products/inference/how-to/use-multimodal-inference/) |
| Anthropic, DeepSeek, Moonshot, Cerebras, Ollama Cloud, Fireworks AI, Nebius Token Factory, SambaNova, Hugging Face, NVIDIA, Baseten | not through Kaeso | not through Kaeso | [supported providers](../concepts/supported-providers.md) |

A request to a provider without the API is refused before anything is sent, for example "Anthropic offers no speech API Kaeso can call, so `claude-haiku-4-5` can't speak.". So is a request to OpenAI in a project whose OpenAI key is a [ChatGPT account](../console/provider-keys.md#sign-in-with-a-chatgpt-account), which can't create speech or transcribe audio; the error asks for an API key.

## Costs and logs

- **Costs.** Speech is billed per character (`tts-1`, Groq, Together AI, Mistral, MiniMax, ElevenLabs, QwenCloud, Deepgram, Cartesia) or by tokens with the model's audio output price (`gpt-4o-mini-tts`, Gemini). Transcripts are billed by the minute or the hour of audio (Whisper, Scribe, Voxtral, Nova-3, AssemblyAI's Universal-3.6 Pro, Groq with its 10-second minimum) or by the second (QwenCloud) or by tokens with the audio input price. Prices come from KPMR's prices per unit and audio token prices; MiniMax, ElevenLabs, QwenCloud and Deepgram report the characters they billed, which Kaeso uses.
- **The length of the audio** a transcript or a voice changer is billed by comes from, in this order: what the provider reports (OpenAI's `usage.seconds` and `duration`, Mistral's `prompt_audio_seconds`, ElevenLabs' `audio_duration_secs`, QwenCloud's `usage.duration`, Deepgram's `metadata.duration` times its channels, Cartesia's `duration`, AssemblyAI's `audio_duration_ms`, a verbose transcript's `duration`); else, for an uncompressed WAV file, the length of its samples; else the length a compressed file states in its headers, which Kaeso reads without decoding the audio (FLAC, MP3, Ogg Opus and Vorbis, MP4 and M4A, WebM and Matroska), unless it is too short for the file's size at 512 kbit/s; else none, and the cost is **Unknown**. Formats such as `text`, `srt` and `vtt` carry no usage, and ElevenLabs reports no length for its voice changer, so their cost comes from the file. The request log marks such a cost as measured by Kaeso (`cost_basis: measured`). A file is never refused for its length being unreadable, and raw PCM and files recorded in a browser without a stated length leave it unknown. Audio sent as a link or a file id is never read, so only the provider's reply can give its length. Groq's `json` and `text` replies carry no length, so Kaeso asks Groq for `verbose_json`, which has the `duration` Groq bills by, and writes the form the app asked for from it. An uploaded file whose cost stays Unknown counts against budgets as the longest it can last, since the provider bills all of it. While a request runs, a hard budget holds the longest the upload can last ([how limits work](../concepts/limits.md#what-a-running-request-holds)).
- **Logs.** The [request log](../console/request-logs.md) shows the endpoint, the characters of speech or the length of the transcribed audio, and the format. Unless the organization and the project [keep media](../console/log-retention.md#media-in-requests-and-replies), an upload is logged as its fields and audio as its media type and size. With content logging on, a transcript's text and a speech reply are part of the logged content.

## Next steps

- [Playground](../console/playground.md): Try a speech or transcription model from the console before writing code.
- [Request logs](../console/request-logs.md): Find an audio request and what it cost.
- [Supported providers](../concepts/supported-providers.md): See which providers Kaeso calls and how to add their keys.
