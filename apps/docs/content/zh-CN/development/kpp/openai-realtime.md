---
title: OpenAI Realtime
description: Kaeso 如何读取 OpenAI Realtime API 通过 WebSocket 传递的事件，以及从每个事件中取用什么。
order: 8
---

在这里查看 Kaeso 如何读取 OpenAI Realtime API 的事件，包括应用发送的事件和 OpenAI 应答的事件。修改实时编解码器或网关的会话代理之前，请先查阅本页。

- **编解码器：** `kaeso_codecs::openai_realtime`（`crates/kaeso-codecs/src/openai_realtime/`）
- **Fixtures：** `crates/kaeso-codecs/fixtures/openai_realtime/`，依据参考文档和 SDK 的类型构建，并非实时录制

**来源。** OpenAI Realtime API 参考文档的[客户端事件](https://platform.openai.com/docs/api-reference/realtime-client-events)和[服务器事件](https://platform.openai.com/docs/api-reference/realtime-server-events)（阅读于 2026-12-02），以及官方 `openai` Python SDK 3.57.0（`types/realtime/`、`resources/realtime/realtime.py`）。

## 决策

- **两个 Socket 之间没有 KPP 类型。** 实时 Socket 只到达 OpenAI，因此事件不做翻译：该模块在不做 I/O 的情况下读取事件，网关按原样转发。它不是 `Codec`，也不新增 `DialectId`；Socket 打开之前的错误使用 OpenAI 的错误格式。
- **四个事件有类型。** `session.update`、`response.create`、`response.done` 和 `error` 携带网关需要处理的内容。另有三个事件为请求日志而计量。其他事件只检查是否为带非空字符串 `type` 的 JSON 对象，并以该 `type` 命名。
- **每个事件都有大小上限。** `MAX_EVENT_BYTES` 为 16 MiB：OpenAI 在一个 `input_audio_buffer.append` 中最多接受 15 MiB 音频，这个上限为包裹音频的事件留出了空间。
- **只支持当前接口。** Beta 接口（`OpenAI-Beta: realtime=v1`）的事件和会话字段名称不同，因此 `Unserved::Beta` 拒绝它，而不是猜测。

## 应用发送的事件

| 事件 | 读取为 | Kaeso 取用的内容 |
| --- | --- | --- |
| `session.update` | `ClientEvent::SessionUpdate` | `session.type`、`session.model`、`session.instructions`、`session.audio.input.format`、`session.audio.output.format`；事件指定了模型时，`with_model` 写入服务商对该模型的名称，`encode` 写出事件，其他字段保持原样 |
| `response.create` | `ClientEvent::ResponseCreate` | `response.instructions`、为数字时的 `response.max_output_tokens`、`response.output_modalities`，以及 `response.input` 添加的内容 |
| `input_audio_buffer.append` | `ClientEvent::AudioAppend` | `audio` 解码后的字节数，用于日志中的音频秒数 |
| `conversation.item.create` | `ClientEvent::ItemCreate` | 消息条目各内容部分的 `text` 和 `transcript` 及其 `role`，用于保留内容的日志；`added` 读取其中的文本、音频和图片，用于在 OpenAI 未计数时为响应计数 |
| 其他事件 | `ClientEvent::Other` | 它的 `type` |

## OpenAI 发送的事件

| 事件 | 读取为 | Kaeso 取用的内容 |
| --- | --- | --- |
| `session.created`、`session.updated` | `ServerEvent::Session` | 会话的类型、模型、指令、工具和转写模型，以及音频格式，音频时长据此计量 |
| `response.done` | `ServerEvent::ResponseDone` | `response.id`、`response.status`、`response.usage`，以及 `response.output` 的文本和转写文本 |
| `error` | `ServerEvent::Error` | `error.type`、`code`、`message`、`param` 和 `event_id` |
| `response.created` | `ServerEvent::ResponseCreated` | `response.id` |
| `response.output_audio.delta` | `ServerEvent::AudioDelta` | `delta` 解码后的字节数；`response_id` 读取它所属的响应 |
| `response.output_text.delta`、`response.output_audio_transcript.delta`、`response.function_call_arguments.delta`、`response.mcp_call_arguments.delta` | `ServerEvent::TextDelta` | `response_id` 和 `delta` |
| `input_audio_buffer.speech_started`、`speech_stopped`、`committed` | `ServerEvent::SpeechStarted`、`SpeechStopped`、`InputCommitted` | `audio_start_ms` 和 `audio_end_ms` |
| `conversation.item.input_audio_transcription.completed` | `ServerEvent::InputTranscript` | `transcript`，即用户所说的内容；`transcribed` 读取 `usage`：转写模型的令牌数或音频秒数 |
| 其他事件 | `ServerEvent::Other` | 它的 `type` |

## 用量

`response.usage`（SDK 的 `RealtimeResponseUsage`）把缓存令牌计入 `input_tokens`，也计入文本、音频和图片各自的数量。KPP 的 `Usage` 把它们分开计数，因此编解码器会将其减去。

| 线路字段 | KPP 的 `Usage` |
| --- | --- |
| `input_tokens` 减去 `input_token_details.cached_tokens` | `input_tokens` |
| `input_token_details.cached_tokens` | `cache_read_tokens` |
| `input_token_details.audio_tokens` 减去 `cached_tokens_details.audio_tokens` | `input_audio_tokens` |
| `input_token_details.image_tokens` 减去 `cached_tokens_details.image_tokens` | `input_image_tokens` |
| `cached_tokens_details.image_tokens` | `cache_read_image_tokens` |
| `cached_tokens_details.audio_tokens` | `cache_read_audio_tokens` |
| `output_tokens` | `output_tokens` |
| `output_token_details.audio_tokens` | `output_audio_tokens` |

文本令牌是每个数量中剩余的部分。缓存的音频令牌按 KPMR 的 `cache_read_audio` 价格计费；模型没有该价格时，按缓存读取价格计费；如果该模型的音频输入价格与文本不同，此时费用标记为未知。

没有 `response.done` 的响应根据其增量计数：模型的音频每秒 20 个令牌，应用的音频每秒 10 个，与 OpenAI 的[费用指南](https://developers.openai.com/api/docs/guides/realtime-costs)一致；文本约每 4 个字符一个令牌。

## 音频格式

`AudioFormat` 读取 SDK 的 `RealtimeAudioFormats`：`audio/pcm` 是单声道 16 位 PCM，采样率为 `rate`，缺省为 24000；`audio/pcmu` 和 `audio/pcma` 是 G.711，每秒 8000 字节。`milliseconds` 把事件解码后的字节数换算为时长，向上取整。

## 打开与关闭

| 函数 | 作用 |
| --- | --- |
| `read_subprotocols` | 读取 `Sec-WebSocket-Protocol`：`openai-insecure-api-key.` 之后的密钥、是否提供了 `realtime`，以及 `openai-beta.` 是否请求 Beta 接口 |
| `is_client_secret` | 区分临时客户端密钥 `ek_…` 与普通密钥 |
| `Unserved::from_path`、`error` | 指出 `/v1/realtime/` 下的路径属于 API 的哪一部分（WebRTC、客户端密钥、SIP、翻译），并给出对应的 `Unsupported` 错误，也用于仅转写的会话和 Beta 接口 |
| `event_id` | 读取应用为其事件设置的 `event_id` |
| `cancel_event` | 写出取消某个响应的 `response.cancel` |
| `error_event` | 按 SDK 的 `RealtimeErrorEvent` 形式写出 `error` 事件，其 `error.event_id` 指明它所回应的应用事件；会话因此结束时给出关闭代码：应用可以修复的问题为 1008，其他为 1011 |

## Azure OpenAI

Azure OpenAI 的实时端点收发相同的事件，因此本模块可以原样读取。只有打开方式不同：地址是 `/openai/v1/realtime?model=…`，带日期的 API 版本则是 `/openai/realtime?api-version=…&deployment=…`，密钥放在 `api-key` 中（SDK 的 `lib/azure.py`，`_configure_realtime`）。Kaeso 目前还不打开 Azure 的 Socket。
