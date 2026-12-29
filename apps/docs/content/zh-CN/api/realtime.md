---
title: 实时会话
description: 通过 Kaeso 以 WebSocket 与 OpenAI 的实时模型对话，并受限额、日志和费用管理。
order: 3
---

Kaeso 通过 WebSocket 提供 OpenAI 的 Realtime API，即 `GET /v1/realtime?model=…`，面向 OpenAI 的实时模型，例如 `gpt-realtime-2.1`。OpenAI SDK 的实时客户端无需改动即可连接 Kaeso：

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

## 会话如何运行

- **密钥。** 以 `Authorization: Bearer` 发送 Kaeso 密钥。浏览器的 WebSocket 无法设置请求头，因此在 `realtime` 之外用子协议 `openai-insecure-api-key.<密钥>` 发送；Kaeso 以 `realtime` 应答，绝不转发该密钥。Kaeso 用项目的 OpenAI API 密钥打开 OpenAI 的 Socket，这个密钥绝不会到达应用。ChatGPT 账户无法打开会话，因此项目需要一个 OpenAI 的 API 密钥。
- **模型。** 在 `model` 中指定模型；没有模型的 Socket 返回 400。与其他请求一样，模型名经过项目的目录和密钥的模型访问权限。别名可以使用：其路由在会话打开期间选择模型并回退，Socket 打开成功的那个模型服务整个会话。会话不参与测量，因此[最优步骤](../concepts/alias-routes.md#最优)按路由中的顺序走各分支。`session.update` 只能指定该模型或打开会话时使用的名称。其他名称会收到 `error` 事件，不会被发送，会话继续进行。
- **限制。** 一个会话按一次请求计入密钥的请求速率，别名回退时也是如此。打开时，Kaeso 按最坏情况预留一次响应：模型的输出上限加上下文窗口的其余部分，按音频价格计算。项目设置了更低的上限时，按 KPMR 的上限计算，因为 OpenAI 不受项目上限约束。余量不足的预算以 429 拒绝会话。
- **运行期间。** 每次响应之后以及每 30 秒，Kaeso 把会话已用的量计入当天的用量和它的预算。同一预算下的其他请求和会话会立即看到。硬性支出预算用尽时，Kaeso 发送带 `insufficient_quota` 的 `error` 事件并关闭会话。会话的密钥被停用、删除或过期时，Kaeso 也会关闭会话。会话在空闲达到 `upstream.stream_idle_timeout`、满一小时或 Kaeso 重启时结束。
- **事件。** 事件按原样在应用和 OpenAI 之间传递。Kaeso 在两个方向上都把每个事件读作带 `type` 的 JSON 对象，最大 16 MiB；不符合的事件会结束会话。二进制消息会被拒绝。
- **错误。** Socket 打开之前被 Kaeso 拒绝的请求，通过 HTTP 以 OpenAI 的错误格式返回。之后，Kaeso 发送 `error` 事件 `{"type": "error", "error": {"type", "code", "message", "param", "event_id"}}`，其 `event_id` 指明它所回应的应用事件。会话因此结束时，对应用可以修复的问题以 1008 关闭，其他情况以 1011 关闭。OpenAI 自己的 `error` 事件到达应用时，其中的密钥片段已被遮盖。
- **日志和费用。** [请求日志](../console/request-logs.md)把一个会话显示为一条 `realtime` 请求，包含其令牌数、发送和接收的音频秒数、时长和费用。费用是每个 `response.done` 的用量（输入的文本、音频和缓存令牌，输出的文本和音频令牌）按 KPMR 价格计算的总和，再加上[输入转写](#输入转写)的费用。按会话时长定价的模型（例如 GPT Live 1）在会话持续期间按每秒价格计费，并与其余用量一起每 30 秒结算一次。开启内容日志时，条目保留会话的指令、应用发送的文本和 OpenAI 生成的转写文本，绝不保留音频。最后一次响应作为条目的回复。与其他请求一样，`kaeso-log-content: off` 让会话的内容不进入日志。

### 随会话中断的响应

即使应用在响应中途关闭会话，OpenAI 也会对已生成的部分计费。会话在 OpenAI 响应期间结束时，无论由谁结束，Kaeso 都会取消该响应，并在关闭应用的套接字后最多等待 3 秒，以取得 OpenAI 的计数。如果没有收到，Kaeso 自行计数：已转发给应用的音频和文本、应用自上一次响应以来添加的内容，以及按缓存读取计算的上一次响应的令牌。此时日志把用量标记为估算。

### 输入转写

OpenAI 按转写模型的价格对输入音频转写（`audio.input.transcription`）计费，不计入 `response.done`。Kaeso 按 KPMR 中该模型的价格，把每段转写的费用计入会话费用，但不把其令牌计入会话的令牌，因为它们属于另一个模型。项目按目录价格支付的百分比同样适用；项目为会话模型设置的自有价格则不适用。如果 KPMR 没有该转写模型的价格，会话的费用为未知。如果密钥或成员设有模型列表，转写模型必须在该列表中，否则指定它的 `session.update` 会得到 `error` 事件；没有列表时，它不必在项目中。

## 不提供的部分

Kaeso 不提供 Realtime API 的以下部分，并以 OpenAI 格式的 400 应答：

| 不提供 | 应用如何请求 |
| --- | --- |
| WebRTC | `POST /v1/realtime/calls` |
| 临时客户端密钥 | `POST /v1/realtime/client_secrets`、`/v1/realtime/sessions`、`/v1/realtime/transcription_sessions`，或把 `ek_…` 密钥用作密钥 |
| SIP | `/v1/realtime/calls/{call_id}/accept`、`reject`、`refer` 和 `hangup`，或 Socket 地址中的 `call_id` |
| 仅转写的会话 | 带 `"type": "transcription"` 的 `session.update`，以 `error` 事件应答 |
| 翻译会话 | `/v1/realtime/translations` |
| Beta 接口 | `OpenAI-Beta: realtime=v1` 或子协议 `openai-beta.realtime-v1` |
