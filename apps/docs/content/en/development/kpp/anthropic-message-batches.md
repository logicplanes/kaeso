---
title: Anthropic Message Batches
description: How Anthropic's Message Batches API maps to KPP requests, replies and errors, and back.
order: 4
---

Look up any field of Anthropic's Message Batches API here: where it goes and the source of its mapping. Check it before you change how the codec reads or writes a batch. The requests inside a batch and the messages in its results are the [Anthropic Messages](anthropic-messages.md) format.

- **Code:** `kaeso_codecs::anthropic_messages::batches` (`crates/kaeso-codecs/src/anthropic_messages/batches.rs`)
- **Endpoints:** `POST /v1/messages/batches`, `GET /v1/messages/batches`, `GET /v1/messages/batches/{message_batch_id}`, `POST …/cancel`, `DELETE /v1/messages/batches/{message_batch_id}`, `GET …/results` (JSONL)
- **Fixtures:** `crates/kaeso-codecs/fixtures/anthropic_messages/batches/`
- **Sources:** the [batch processing](https://platform.claude.com/docs/en/build-with-claude/batch-processing.md) guide and the API reference pages `api/messages/batches/create`, `retrieve`, `list`, `cancel`, `delete` and `results` of the [Claude documentation](https://platform.claude.com/docs/en/)

The fixtures come from the documentation's examples and schemas. None is a recording of the live API yet.

## Create

`decode_create` reads the body of `POST /v1/messages/batches` into one `BatchRequest` per entry of `requests`. `encode_create` builds the same body from requests already encoded as Messages requests (`EncodedLine`).

| Wire field | Goes to | Notes |
|---|---|---|
| `requests` | one `BatchRequest` each | Required, 1 to 100,000 entries (the documented limit); otherwise `InvalidRequest` (param `requests`). |
| `requests[].custom_id` | `BatchRequest::custom_id` | Required, 1 to 64 characters of `a-z`, `A-Z`, `0-9`, `_`, `-` (the documented pattern), used once in the batch; otherwise `InvalidRequest` (param `requests.<i>.custom_id`). |
| `requests[].params` | `BatchRequest::request`, a KPP `Request::Generate` | Decoded by the Messages codec as the body of `POST /v1/messages`, with the batch call's headers. An error keeps its kind, and its param gets the prefix `requests.<i>.params.`. `stream: true`, `max_tokens: 0`, `speed` or `fallbacks`, which the batch processing guide names as refused in a batch → `InvalidRequest` (param `requests.<i>.params.<field>`). |
| any other key, at the top level or in an entry | (none) | `InvalidRequest`, with the key as param: the batch format has no other field, and Kaeso drops nothing silently. |

`encode_create` sends `anthropic-version` once and joins the `anthropic-beta` values of all requests into one header, since a batch call has one set of headers.

Nothing in `params` passes through unparsed: the gateway encodes each decoded request again with the Messages codec before `encode_create` puts it into the body.

## The batch object

`decode_batch` and `encode_batch` map `MessageBatch` on the wire to `batches::MessageBatch`. Create, retrieve and cancel answer with it.

| Wire field | Typed field | Encoded when there is no value |
|---|---|---|
| `id` | `id` | (required) |
| `type` | (form `type` when not `message_batch`) | `message_batch` |
| `processing_status` | `status`: `InProgress`, `Canceling`, `Ended`, or `Other` with the value as written | (required) |
| `request_counts.processing`, `.succeeded`, `.errored`, `.canceled`, `.expired` | `counts` | (required) |
| any other key in `request_counts` | fields `request_counts.<key>` | (absent) |
| `created_at`, `expires_at` | `created_at`, `expires_at`, the RFC 3339 text as written | (required) |
| `ended_at`, `cancel_initiated_at`, `archived_at` | the same names, the RFC 3339 text as written | `null`; absent when the decoded batch had no such key (form `none`) |
| `results_url` | `results_url` | `null`; absent when the decoded batch had no such key (form `none`) |
| any other key | fields | (absent) |

Times stay text: no other format has a batch object, so nothing converts them. The gateway replaces `id` and `results_url` with Kaeso's own before it encodes a batch for an app.

## The list

`decode_batch_list` and `encode_batch_list` map the page of `GET /v1/messages/batches` to `BatchList`.

| Wire field | Typed field | Encoded when there is no value |
|---|---|---|
| `data` | `batches` | `[]` |
| `has_more` | `has_more` | `false`; absent when the decoded list had no such key (form `none`) |
| `first_id`, `last_id` | `first_id`, `last_id` | `null`; absent when the decoded list had no such key (form `none`) |
| any other key | fields | (absent) |

`decode_list_query` reads the query string into `BatchListQuery`.

| Parameter | Typed field | Notes |
|---|---|---|
| `limit` | `limit` | Digits only, 1 to 1000; anything else → `InvalidRequest` (param `limit`). |
| `after_id`, `before_id` | `after_id`, `before_id` | Non-empty; both together → `InvalidRequest` (param `before_id`). |
| any other parameter | (none) | `InvalidRequest`, with the parameter as param. |

## Delete

`decode_deleted` and `encode_deleted` map the `DeletedMessageBatch` that `DELETE /v1/messages/batches/{id}` answers with to `DeletedBatch`.

| Wire field | Typed field | Encoded when there is no value |
|---|---|---|
| `id` | `id` | (required) |
| `type` | (form `type` when not `message_batch_deleted`) | `message_batch_deleted` |
| any other key | fields | (absent) |

## Results

`decode_result` and `encode_result` map one line of `GET …/results`, a `MessageBatchIndividualResponse`, to `BatchResult`.

| Wire field | Typed field | Notes |
|---|---|---|
| `custom_id` | `custom_id` | Required. |
| `result.type` `succeeded`, `result.message` | `BatchOutcome::Succeeded` with a KPP `Reply::Generate` | The message is decoded and encoded by the Messages codec as the reply of `POST /v1/messages`. |
| `result.type` `errored`, `result.error` | `BatchOutcome::Errored` with a `KppError` | The `ErrorResponse` is decoded as a Messages [error](anthropic-messages.md#errors), without an HTTP status. Its own body, `request_id` included, is written back as it came. |
| `result.type` `canceled` | `BatchOutcome::Canceled` | |
| `result.type` `expired` | `BatchOutcome::Expired` | |
| `result` of any other `type` | `BatchOutcome::Other`, the object kept whole | Written back as it came. |
| any other key in `result` | fields `result.<key>` | |
| any other key in the line | fields | |

A line that is not an object with `custom_id` and a typed `result` is a `ProviderError`.

## Requests to the provider

| Function | Request |
|---|---|
| `encode_create` | `POST /v1/messages/batches` |
| `retrieve_request` | `GET /v1/messages/batches/{id}` |
| `cancel_request` | `POST /v1/messages/batches/{id}/cancel`, without a body |
| `results_request` | `GET /v1/messages/batches/{id}/results` |
| `delete_request` | `DELETE /v1/messages/batches/{id}`, without a body |

Each carries `anthropic-version: 2023-06-01`, and the id is percent-encoded in the path.

## Round trips

Every `.json` fixture decodes and encodes to an equal JSON value, and so does every line of a `.jsonl` fixture. In `create-doc.json`, each `params` decodes to a KPP request and is encoded again as a Messages request before the bodies are compared.
