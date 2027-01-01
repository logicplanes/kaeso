---
title: 错误
description: 模型请求失败时在各 API 格式下返回的内容，以及每个状态码的含义。
order: 13
---

模型请求失败时，会返回一个 HTTP 状态码和采用应用所调用格式的错误，因此 SDK 会抛出它惯常的错误。每个响应都带有 `kaeso-request-id` 响应头，[请求日志](../console/request-logs.md)中有同一 ID 的条目。Platform API 的错误见[其页面](platform-api.md#错误)。

下面的请求指定了一个不在项目目录中的模型，因此 Kaeso 返回 404：

```bash tab="curl"
curl -i https://kaeso.example.com/v1/responses \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{"model": "gpt-9", "input": "Write a haiku about gateways."}'
```

```python tab="Python"
import os
from openai import APIStatusError, OpenAI

client = OpenAI(
    base_url="https://kaeso.example.com/v1",
    api_key=os.environ["KAESO_API_KEY"],
)

try:
    client.responses.create(
        model="gpt-9",
        input="Write a haiku about gateways.",
    )
except APIStatusError as error:
    print(error.status_code, error.response.headers["kaeso-request-id"])
    print(error.message)
```

```ts tab="TypeScript"
import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "https://kaeso.example.com/v1",
  apiKey: process.env.KAESO_API_KEY,
});

try {
  await client.responses.create({
    model: "gpt-9",
    input: "Write a haiku about gateways.",
  });
} catch (error) {
  if (!(error instanceof OpenAI.APIError)) throw error;
  console.log(error.status, error.headers?.get("kaeso-request-id"));
  console.log(error.message);
}
```

## OpenAI 格式

Chat Completions、Responses 和 Embeddings 使用同一种错误正文：

```json
{
  "error": {
    "message": "The model `gpt-9` does not exist or this key may not use it.",
    "type": "invalid_request_error",
    "param": "model",
    "code": null
  }
}
```

| 状态码 | `type` | `code` |
| --- | --- | --- |
| 400 | `invalid_request_error` | 适用时为 `context_length_exceeded` 或 `content_policy_violation` |
| 401 | `invalid_request_error` | |
| 403 | `request_forbidden` | |
| 404, 410 | `invalid_request_error` | |
| 405 | `invalid_request_error` | |
| 413 | `invalid_request_error` | |
| 415 | `invalid_request_error` | |
| 429 | `rate_limit_error` | `rate_limit_exceeded` |
| 429 | `insufficient_quota` | `insufficient_quota`，用于在重置前已用尽的预算，或订阅计划的用量上限 |
| 500、502 | `server_error` | |
| 503 | `service_unavailable_error` | `server_is_overloaded` |
| 504 | `server_error` | `timeout` |

该正文没有存放请求 ID 的字段，请从 `kaeso-request-id` 响应头读取。`Retry-After` 以整秒给出等待时间，向上取整。等待时间含不足一秒的部分时，`retry-after-ms` 以毫秒给出。[重试](#重试)说明了何时不应再次发送请求。

## Anthropic 格式

用 Anthropic SDK 发送同一个请求：

```bash tab="curl"
curl -i https://kaeso.example.com/v1/messages \
  -H "x-api-key: $KAESO_API_KEY" \
  -H "anthropic-version: 2023-06-01" \
  -H "content-type: application/json" \
  -d '{
    "model": "gpt-9",
    "max_tokens": 1024,
    "messages": [
      {"role": "user", "content": "Write a haiku about gateways."}
    ]
  }'
```

```python tab="Python"
import os
from anthropic import Anthropic, APIStatusError

client = Anthropic(
    base_url="https://kaeso.example.com",
    api_key=os.environ["KAESO_API_KEY"],
)

try:
    client.messages.create(
        model="gpt-9",
        max_tokens=1024,
        messages=[
            {"role": "user", "content": "Write a haiku about gateways."}
        ],
    )
except APIStatusError as error:
    print(error.status_code, error.response.headers["kaeso-request-id"])
    print(error.message)
```

```ts tab="TypeScript"
import Anthropic from "@anthropic-ai/sdk";

const client = new Anthropic({
  baseURL: "https://kaeso.example.com",
  apiKey: process.env.KAESO_API_KEY,
});

try {
  await client.messages.create({
    model: "gpt-9",
    max_tokens: 1024,
    messages: [{ role: "user", content: "Write a haiku about gateways." }],
  });
} catch (error) {
  if (!(error instanceof Anthropic.APIError)) throw error;
  console.log(error.status, error.headers?.get("kaeso-request-id"));
  console.log(error.message);
}
```

错误正文在 `request_id` 中带有请求 ID，来自服务商的错误也不例外：

```json
{
  "type": "error",
  "error": {
    "type": "not_found_error",
    "message": "The model `gpt-9` does not exist or this key may not use it."
  },
  "request_id": "req_…"
}
```

| 状态码 | `error.type` |
| --- | --- |
| 400 | `invalid_request_error` |
| 401 | `authentication_error` |
| 403 | `permission_error` |
| 404, 410 | `not_found_error` |
| 405, 415 | `invalid_request_error` |
| 413 | `request_too_large` |
| 429 | `rate_limit_error` |
| 504 | `timeout_error` |
| 529 | `overloaded_error` |
| 其他 | `api_error` |

`Retry-After` 以整秒给出等待时间，向上取整。

## Gemini 格式

用 Google Gen AI SDK 发送同一个请求：

```bash tab="curl"
curl -i https://kaeso.example.com/v1beta/models/gpt-9:generateContent \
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
from google.genai import errors

client = genai.Client(
    api_key=os.environ["KAESO_API_KEY"],
    http_options={"base_url": "https://kaeso.example.com"},
)

try:
    client.models.generate_content(
        model="gpt-9",
        contents="Write a haiku about gateways.",
    )
except errors.APIError as error:
    print(error.code, error.response.headers["kaeso-request-id"])
    print(error.message)
```

```ts tab="TypeScript"
import { ApiError, GoogleGenAI } from "@google/genai";

const ai = new GoogleGenAI({
  apiKey: process.env.KAESO_API_KEY,
  httpOptions: { baseUrl: "https://kaeso.example.com" },
});

try {
  await ai.models.generateContent({
    model: "gpt-9",
    contents: "Write a haiku about gateways.",
  });
} catch (error) {
  if (!(error instanceof ApiError)) throw error;
  console.log(error.status, error.message);
}
```

错误正文采用 Google 的形式。它没有存放请求 ID 的字段，请从 `kaeso-request-id` 响应头读取：

```json
{
  "error": {
    "code": 404,
    "message": "The model `gpt-9` does not exist or this key may not use it.",
    "status": "NOT_FOUND"
  }
}
```

| 状态码 | `error.status` |
| --- | --- |
| 400 | `INVALID_ARGUMENT` |
| 401 | `UNAUTHENTICATED` |
| 403 | `PERMISSION_DENIED` |
| 404, 410 | `NOT_FOUND` |
| 405, 413, 415 | `INVALID_ARGUMENT` |
| 429 | `RESOURCE_EXHAUSTED` |
| 500, 502 | `INTERNAL` |
| 503 | `UNAVAILABLE`；Kaeso 无法加载自身数据或正在重启时为 `INTERNAL` |
| 504 | `DEADLINE_EXCEEDED` |

`Retry-After` 以整秒给出等待时间，向上取整。等待时间已知的 429 或 503 还会在 `details` 中以带 `retryDelay` 的 `RetryInfo` 给出它，例如 `"23s"`。

## ElevenLabs 格式

使用官方 ElevenLabs SDK 的同一个错误，该 SDK 在 `xi-api-key` 中发送密钥：

```bash tab="curl"
curl -i "https://kaeso.example.com/v1/text-to-speech/21m00Tcm4TlvDq8ikWAM" \
  -H "xi-api-key: $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{"text": "Write a haiku about gateways.", "model_id": "gpt-9"}'
```

```python tab="Python"
import os
from elevenlabs import ElevenLabs
from elevenlabs.core.api_error import ApiError

client = ElevenLabs(
    base_url="https://kaeso.example.com",
    api_key=os.environ["KAESO_API_KEY"],
)

try:
    audio = client.text_to_speech.convert(
        voice_id="21m00Tcm4TlvDq8ikWAM",
        text="Write a haiku about gateways.",
        model_id="gpt-9",
    )
    b"".join(audio)
except ApiError as error:
    print(error.status_code, error.body)
```

```ts tab="TypeScript"
import { ElevenLabsClient, ElevenLabsError } from "@elevenlabs/elevenlabs-js";

const client = new ElevenLabsClient({
  baseUrl: "https://kaeso.example.com",
  apiKey: process.env.KAESO_API_KEY,
});

try {
  await client.textToSpeech.convert("21m00Tcm4TlvDq8ikWAM", {
    text: "Write a haiku about gateways.",
    modelId: "gpt-9",
  });
} catch (error) {
  if (!(error instanceof ElevenLabsError)) throw error;
  console.log(error.statusCode, error.body);
}
```

错误正文采用 ElevenLabs 文档中的形式，`code` 和 `status` 的值相同。请从 `kaeso-request-id` 响应头读取请求 ID：

```json
{
  "detail": {
    "type": "not_found",
    "code": "not_found",
    "message": "The model `gpt-9` does not exist or this key may not use it.",
    "status": "not_found",
    "param": "model"
  }
}
```

| 状态码 | `detail.type` | `detail.code` |
| --- | --- | --- |
| 400 | `invalid_request` | `invalid_parameters`；模型所属服务商不接受的字段为 `unsupported_parameter` |
| 401 | `authentication_error` | `invalid_api_key` |
| 402 | `payment_required` | `insufficient_credits` |
| 403 | `authorization_error` | `permission_denied` |
| 404, 410 | `not_found` | `not_found` |
| 413 | `invalid_request` | `request_too_large` |
| 429 | `rate_limit_error` | `rate_limit_exceeded` |
| 503 | `service_unavailable` | `system_busy` |
| 500, 502, 504 | `internal_error` | `internal_error` |

ElevenLabs 自己发送的错误按原样连同其状态码传给应用。`Retry-After` 以整秒给出等待时间，向上取整。Kaeso 不提供的路径（例如 `/v1/dubbing`）以这种形式返回 404（[ElevenLabs API](elevenlabs.md#kaeso-拒绝的内容)）。

## System One 格式

`/v1/systemone` 上的应用得到 TypeSafe 形式的错误，与 TypeSafe 的 SDK 读取的方式一致：带消息的 `{"detail": "…"}`，或在请求某个字段有误时，列出带 `loc` 的问题列表。过载的服务商返回 529。`/v1/decisions` 上的错误采用 [OpenAI 格式](#openai-格式)，`/v1beta/decisions` 上的错误以及带 Gemini 密钥的 `/v1/decisions` 上的错误采用 [Gemini 格式](#gemini-格式)；Gemini 的安全拦截保留其 `code`，例如 `safety`。[决策 API](decisions.md#拒绝的内容)列出了 Kaeso 拒绝的内容。

## Cohere 重排序格式

`/v1/rerank` 或 `/v2/rerank` 上的应用得到 Cohere 形式的错误，与 Cohere 的 SDK 读取的方式一致：`{"id": "…", "message": "…"}`，`id` 为 Kaeso 的请求 ID。与 Cohere 一样，被屏蔽的 token 返回 498，过载的服务商返回 503。Cohere 自己发送的错误按 Cohere 发送时的样子和状态码到达应用。[重排序 API](rerank.md#拒绝的内容)列出了 Kaeso 拒绝的内容。

## 重试

OpenAI 和 Anthropic 的 SDK，以及基于它们构建的编程智能体，会自行重试 429、5xx 和其他一些错误。同一请求再试一次也无法解决的失败，在每种格式中都带有 `x-should-retry: false`，这样这些客户端会立即放弃并显示消息，而不是重试好几分钟。Anthropic 在自己的错误上也发送这个响应头。Kaeso 在以下情况发送它：

- 无法按原样接受的请求：所有 400、401、403、404、405、410、413 和 415，以及服务商的 402；
- 在重置前已用尽的预算，或费用可能超过其剩余额度的请求；
- 订阅计划的用量上限（会持续到计划重置），以及服务商的支出上限，例如 Anthropic 的每月支出上限；
- 服务商拒绝了的服务商密钥、没有服务商密钥的项目、已退出登录的账号，以及其他只有组织管理员才能解决的问题，均为 500 或 502；
- 服务商返回多个选项或候选的回复：Kaeso 不会请求也无法承载它们；
- `Retry-After` 超过一分钟的任何错误，这比 SDK 自行等待的时间更长。

在 Kaeso 知道的情况下，`Retry-After` 会说明请求何时能再次通过：速率限制的窗口何时空出、已用尽预算的周期何时重置，以及在[别名路由](../concepts/alias-routes.md#回退)中，订阅计划达到用量上限的账号会被 Kaeso 暂停多久。速率限制、503 或 529 以及服务商的其他失败不带 `x-should-retry`，因此客户端会照常重试。

## 原因

流一旦开始，其状态码就无法再更改。服务商出错或提前结束流时，流会以采用应用所用格式的错误事件结束。

消息会说明原因以及该怎么做。各状态码背后的原因如下。

#### 400

- Kaeso 无法读取请求，或模型不接受请求使用的某项设置或字段。
- 请求中的消息、单条消息的内容块、工具或 embedding 输入超过 Kaeso 接受的数量（[请求](../concepts/request-flow.md#请求)）。
- 请求要求计数 Token，但模型的服务商没有计数 Token 的端点。
- 上下文超出模型的长度上限。
- 项目中有多个服务商提供该模型 ID。请改用 `provider/model`。
- 项目的某条[防护规则](../console/guardrails.md)拦截了请求或模型的回复。消息会写明防护规则及其原因。

#### 401

- 缺少密钥，或密钥未知、已停用、已归档或已过期。
- 密钥所属的成员或服务账号已不再有效，或其项目或组织无法使用。

#### 403

- 密钥仅具有平台访问权限，或者是平台密钥。两者都不能调用模型。
- 密钥所属的成员或服务账号缺少 `api.request` 权限。
- 调用方的地址不在组织、项目或密钥的[允许的网络](../console/api-keys.md#允许的网络)之内。
- 请求适用支出预算，且使用了服务商在 token 之外另行计费的功能，例如服务商运行的工具或 `service_tier: priority`，或使用没有价格的模型（[限额如何运作](../concepts/limits.md#支出预算无法计价的功能)）。

#### 404

- 模型不在项目目录中，密钥或其成员无权使用该模型，或服务商不向项目的服务商密钥提供该模型。密钥无权使用的模型与不存在的模型返回相同的回答，因此密钥无法得知项目还有哪些模型。
- 路径不存在。

#### 405

该路径不接受此方法。

#### 410

服务商已停用该模型。消息会写明停用日期和服务商推荐的替代模型（[模型生命周期](../concepts/model-lifecycle.md#停用之后)）。

#### 413

正文大于其端点的上限，或解压后大于该上限：`KAESO_BODY_LIMITS_MODEL_API`（默认为 32 MiB），或图像、音频和决策的上限（[正文上限](../self-hosting/configuration.md#请求体与响应体)）。

#### 415

正文的 `Content-Encoding` 不是 `gzip`、`x-gzip` 或 `zstd`，或列出了多种编码（[请求体](model-api.md#请求体)）。

#### 429

- 达到了速率限制或预算，或者请求的费用可能超过其剩余额度，消息会指明是哪一个。预算用尽时，消息会说明何时重置，`Retry-After` 也会说明。
- 某个账号的订阅计划达到了用量上限，或 Kaeso 用完了其在该计划中的份额。消息会链接到该计划的用量页面。
- 来自您所在地址、使用未知密钥的请求过多。

#### 500

- Kaeso 无法解密服务商密钥，或模型的服务商在此实例中不可用。
- 模型的服务商是自定义服务商，而实例已关闭自定义服务商。

#### 502

- Kaeso 无法连接服务商，或传输失败。
- 自定义服务商位于实例不允许的地址，或其回复的形式无法按其格式读取。
- 服务商拒绝了项目的服务商密钥，不允许用它发出该请求，或因计费或配额原因拒绝了它。
- 项目没有该模型服务商的服务商密钥。与被拒绝的服务商密钥一样，这是实例的问题，消息会请组织管理员处理。

#### 503

- Kaeso 无法加载目录、密钥、服务商密钥或限额，或正在重启。OpenAI 格式对这些情况返回 500。
- 设为出错时拒绝的防护规则未及时回答、无法连接或没有给出判定，或者 Kaeso 无法加载项目的防护规则。OpenAI 格式对这些情况返回 500。
- 服务商过载，适用于 OpenAI 格式和 Gemini 格式。

#### 504

- 服务商未及时响应。
- 请求发送了 `Cache-Control: only-if-cached`，而没有已存储的回复可以应答（[响应缓存](../console/response-cache.md#控制单个请求)）。

#### 529

服务商过载，适用于 Anthropic 格式。

## 服务商错误

当应用和服务商使用相同格式时，Kaeso 会连同状态码原样转发服务商的错误，除非服务商拒绝了项目的服务商密钥。Anthropic 错误还会在 `request_id` 中带上 Kaeso 的 ID。在每个错误中，Kaeso 都会把看起来像密钥或账户、用户、项目、组织 ID 的内容替换为 `[redacted]`。流式错误和为其他格式改写的错误也是如此。

否则，Kaeso 会以应用所用的格式写出错误，并保持其原意：

| 服务商 | 应用收到 |
| --- | --- |
| 拒绝服务商密钥 | 502，所有格式均如此 |
| 不允许用该密钥发出请求，例如密钥套餐不包含的模型 | 502，所有格式均如此 |
| 因速率限制拒绝请求 | 429 |
| 因计费或配额原因拒绝，例如 Google 在预付额度用尽时返回的 402 | 502，所有格式均如此 |
| 过载 | Anthropic 格式为 529，OpenAI 格式和 Gemini 格式为 503 |
| 返回其他服务器错误 | 其自身的 5xx 状态码。Gemini 应用收到 500，超时则为 504 |

被拒绝的服务商密钥是安装的问题，而不是应用的问题。服务商的 401、402 或 403 会让 SDK 报告 Kaeso 密钥错误。服务商的消息还可能包含服务商密钥的片段或服务商的组织 ID。

因此，应用收到的是一个服务商错误，消息为“The provider refused this project's provider key. Ask an organization admin to check it under Providers.”，或带有“for billing or quota reasons”的同一消息。密钥可用但不能发出此请求时（服务商返回 403；对于缺少所需权限的受限密钥，OpenAI 返回 401），消息为“The provider doesn't allow this request with this project's provider key, for example for this model, plan or region. Ask an organization admin to check it under Providers.”组织管理员可在**服务商**下检查该密钥。

SDK 不会重试此错误，因为它带有 `x-should-retry: false`。Codex 不读取该响应头，遇到任何 5xx 都会重新发送，因此 Codex 0.178 及更高版本会收到同一消息，但状态码为 400，错误码为 `invalid_prompt`；它显示该消息后停止。

请求日志会保存服务商自己的消息，其中看起来像密钥、项目 ID 或组织 ID 的内容会替换为 `[redacted]`。只有在项目或别名的某个步骤设置了重试时，Kaeso 才会把请求再次发给其模型；当某个密钥被拒绝、额度用尽或达到速率限制时，请求会转到项目中该服务商的下一个密钥（[回退](../concepts/alias-routes.md#回退)、[服务商密钥](../console/provider-keys.md#选择项目使用的密钥)）。SDK 会在错误允许时自行重试。

### 自定义服务商

[自定义服务商](../console/custom-providers.md)的错误消息会以 ID 指明它，方便您区分自己服务器的问题和服务商的问题：

| 发生了什么 | 状态码 | 消息 |
| --- | --- | --- |
| Kaeso 无法连接它 | 502 | “Kaeso cannot reach the custom provider `…`; check its base URL.” |
| 它的地址不被允许 | 502 | “The custom provider `…` is at an address this install does not allow; ask its operator.” |
| 它拒绝了项目的密钥 | 502 | “The custom provider `…` refused this project's key; ask an organization admin to check it under Providers.” |
| 它需要密钥，但在 Kaeso 中设为不使用密钥 | 502 | “The custom provider `…` asks for a key; an organization admin sets how it signs in under Providers.” |
| 它不允许用项目的密钥发出该请求 | 502 | “The custom provider `…` doesn't allow this request with this project's key, for example for this model, plan or region; ask an organization admin to check it under Providers.” |
| 它不允许该请求，且在 Kaeso 中设为不使用密钥 | 502 | “The custom provider `…` doesn't allow this request, for example for this model or without a key; an organization admin sets how it signs in under Providers.” |
| 该服务商处的账户已无余额或配额 | 502 | “The custom provider `…` refused this request for billing or quota reasons; ask an organization admin to check the account there.” |
| 它的回复不符合其格式 | 502 | “The custom provider `…` answered in a form `…` cannot read; check its API format.” |

当服务商以其格式返回错误时，您的应用会像对待任何服务商一样收到该错误。请求日志保留服务商的原话。

### 服务商不提供的模型

当服务商对目录中的某个模型返回 404 时，Kaeso 会询问服务商是否仍向项目的服务商密钥提供该模型。如果不再提供，应用会收到 404，消息会指出服务商和模型。服务商对已下线的模型返回的 410 与 404 同样处理。应用使用的格式与服务商不同时，会收到 404。

目录随后会将该模型显示为**不可用**（[可用性](../console/models-and-aliases.md#可用性)），除非项目的服务商密钥在请求期间发生了变更。此后，Kaeso 会直接以同样的 404 答复对该模型的后续请求，而不调用服务商，每五分钟仅放行一个请求。第一次答复和之后的每次答复都带有同一条消息，请求日志中也是如此。

如果服务商仍列出该模型，应用会收到服务商原样发送的 404：它涉及的是其他内容，例如文件 ID。如果服务商无法给出答复，例如没有模型列表或列表请求失败，应用同样会收到服务商原样发送的 404。这两种情况下，目录都保持不变。
