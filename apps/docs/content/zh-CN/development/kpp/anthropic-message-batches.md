---
title: Anthropic Message Batches
description: Anthropic 的 Message Batches API 如何映射到 KPP 的请求、回复和错误并映射回来。
order: 4
---

在这里查阅 Anthropic Message Batches API 的任意字段：它的去向，以及映射的来源。修改编解码器读写批处理的方式之前，先查看这里。批处理中的请求及其结果中的消息都是 [Anthropic Messages](anthropic-messages.md) 格式。

- **代码：**`kaeso_codecs::anthropic_messages::batches`（`crates/kaeso-codecs/src/anthropic_messages/batches.rs`）
- **端点：**`POST /v1/messages/batches`、`GET /v1/messages/batches`、`GET /v1/messages/batches/{message_batch_id}`、`POST …/cancel`、`DELETE /v1/messages/batches/{message_batch_id}`、`GET …/results`（JSONL）
- **Fixture：**`crates/kaeso-codecs/fixtures/anthropic_messages/batches/`
- **来源：**[Claude 文档](https://platform.claude.com/docs/en/)中的 [batch processing](https://platform.claude.com/docs/en/build-with-claude/batch-processing.md) 指南，以及 API 参考页面 `api/messages/batches/create`、`retrieve`、`list`、`cancel`、`delete` 和 `results`

这些 fixture 取自文档中的示例和 schema，目前还没有一个是实时 API 的录制。

## 创建

`decode_create` 把 `POST /v1/messages/batches` 的请求体读成 `requests` 中每一项对应的一个 `BatchRequest`。`encode_create` 用已编码为 Messages 请求的请求（`EncodedLine`）构造同样的请求体。

| 线上字段 | 去向 | 说明 |
|---|---|---|
| `requests` | 每项一个 `BatchRequest` | 必填，1 到 100,000 项（文档规定的上限）；否则为 `InvalidRequest`（param 为 `requests`）。 |
| `requests[].custom_id` | `BatchRequest::custom_id` | 必填，1 到 64 个字符，取自 `a-z`、`A-Z`、`0-9`、`_`、`-`（文档规定的模式），在批处理中只能使用一次；否则为 `InvalidRequest`（param 为 `requests.<i>.custom_id`）。 |
| `requests[].params` | `BatchRequest::request`，即 KPP 的 `Request::Generate` | 由 Messages 编解码器按 `POST /v1/messages` 的请求体解码，并带上批处理调用的请求头。错误保留其类别，其 param 加上前缀 `requests.<i>.params.`。`stream: true`、`max_tokens: 0`、`speed` 或 `fallbacks`（batch processing 指南列为批处理中会被拒绝的参数）→ `InvalidRequest`（param 为 `requests.<i>.params.<field>`）。 |
| 顶层或某一项中的任何其他键 | （无） | `InvalidRequest`，以该键作为 param：批处理格式没有其他字段，Kaeso 不会悄悄丢弃任何内容。 |

`encode_create` 只发送一次 `anthropic-version`，并把所有请求的 `anthropic-beta` 值合并为一个请求头，因为一次批处理调用只有一组请求头。

`params` 中没有任何内容未经解析就透传：网关用 Messages 编解码器重新编码每个解码后的请求，之后 `encode_create` 才把它放入请求体。

## 批处理对象

`decode_batch` 和 `encode_batch` 把线上的 `MessageBatch` 映射为 `batches::MessageBatch`。创建、读取和取消都以它作答。

| 线上字段 | 类型化字段 | 没有值时的编码 |
|---|---|---|
| `id` | `id` | （必填） |
| `type` | （不是 `message_batch` 时记为 form `type`） | `message_batch` |
| `processing_status` | `status`：`InProgress`、`Canceling`、`Ended`，或带原始值的 `Other` | （必填） |
| `request_counts.processing`、`.succeeded`、`.errored`、`.canceled`、`.expired` | `counts` | （必填） |
| `request_counts` 中的任何其他键 | fields `request_counts.<key>` | （不写出） |
| `created_at`、`expires_at` | `created_at`、`expires_at`，保留原样的 RFC 3339 文本 | （必填） |
| `ended_at`、`cancel_initiated_at`、`archived_at` | 同名字段，保留原样的 RFC 3339 文本 | `null`；解码时批处理没有该键则不写出（form `none`） |
| `results_url` | `results_url` | `null`；解码时批处理没有该键则不写出（form `none`） |
| 任何其他键 | fields | （不写出） |

时间保持为文本：其他格式都没有批处理对象，因此无需转换。网关在为应用编码批处理之前，会把 `id` 和 `results_url` 换成 Kaeso 自己的值。

## 列表

`decode_batch_list` 和 `encode_batch_list` 把 `GET /v1/messages/batches` 的一页映射为 `BatchList`。

| 线上字段 | 类型化字段 | 没有值时的编码 |
|---|---|---|
| `data` | `batches` | `[]` |
| `has_more` | `has_more` | `false`；解码时列表没有该键则不写出（form `none`） |
| `first_id`、`last_id` | `first_id`、`last_id` | `null`；解码时列表没有该键则不写出（form `none`） |
| 任何其他键 | fields | （不写出） |

`decode_list_query` 把查询字符串读成 `BatchListQuery`。

| 参数 | 类型化字段 | 说明 |
|---|---|---|
| `limit` | `limit` | 只能是数字，1 到 1000；其他情况 → `InvalidRequest`（param 为 `limit`）。 |
| `after_id`、`before_id` | `after_id`、`before_id` | 不能为空；两者同时出现 → `InvalidRequest`（param 为 `before_id`）。 |
| 任何其他参数 | （无） | `InvalidRequest`，以该参数作为 param。 |

## 删除

`decode_deleted` 和 `encode_deleted` 将 `DELETE /v1/messages/batches/{id}` 返回的 `DeletedMessageBatch` 映射到 `DeletedBatch`。

| 线上字段 | 类型化字段 | 没有值时的编码 |
|---|---|---|
| `id` | `id` | （必填） |
| `type` | （不是 `message_batch_deleted` 时记为 form `type`） | `message_batch_deleted` |
| 任何其他键 | fields | （不写出） |

## 结果

`decode_result` 和 `encode_result` 把 `GET …/results` 的一行（一个 `MessageBatchIndividualResponse`）映射为 `BatchResult`。

| 线上字段 | 类型化字段 | 说明 |
|---|---|---|
| `custom_id` | `custom_id` | 必填。 |
| `result.type` 为 `succeeded`，`result.message` | 带 KPP `Reply::Generate` 的 `BatchOutcome::Succeeded` | 消息由 Messages 编解码器按 `POST /v1/messages` 的回复解码和编码。 |
| `result.type` 为 `errored`，`result.error` | 带 `KppError` 的 `BatchOutcome::Errored` | `ErrorResponse` 按 Messages 的[错误](anthropic-messages.md#错误)解码，不带 HTTP 状态。它自己的响应体（包括 `request_id`）按原样写回。 |
| `result.type` 为 `canceled` | `BatchOutcome::Canceled` | |
| `result.type` 为 `expired` | `BatchOutcome::Expired` | |
| 其他任何 `type` 的 `result` | `BatchOutcome::Other`，整个对象原样保留 | 按原样写回。 |
| `result` 中的任何其他键 | fields `result.<key>` | |
| 该行中的任何其他键 | fields | |

如果一行不是带有 `custom_id` 和含 `type` 的 `result` 的对象，则为 `ProviderError`。

## 发给服务商的请求

| 函数 | 请求 |
|---|---|
| `encode_create` | `POST /v1/messages/batches` |
| `retrieve_request` | `GET /v1/messages/batches/{id}` |
| `cancel_request` | `POST /v1/messages/batches/{id}/cancel`，不带请求体 |
| `results_request` | `GET /v1/messages/batches/{id}/results` |
| `delete_request` | `DELETE /v1/messages/batches/{id}`，不带请求体 |

每个请求都带有 `anthropic-version: 2023-06-01`，ID 在路径中经过百分号编码。

## 往返

每个 `.json` fixture 解码再编码后得到相等的 JSON 值，`.jsonl` fixture 的每一行也是如此。在 `create-doc.json` 中，每个 `params` 先解码为 KPP 请求，再重新编码为 Messages 请求，然后才比较请求体。
