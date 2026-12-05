# `fixtures/anthropic_messages/batches`

Bodies of Anthropic's Message Batches API: the request of `POST /v1/messages/batches` (`requests[]`, each a `custom_id` and the `params` of a Messages request), the `MessageBatch` object that create, retrieve and cancel answer with, the list of `GET /v1/messages/batches`, the `DeletedMessageBatch` that `DELETE /v1/messages/batches/{message_batch_id}` answers with, and the JSONL of `GET /v1/messages/batches/{message_batch_id}/results`, one `MessageBatchIndividualResponse` a line.

Sources: https://platform.claude.com/docs/en/build-with-claude/batch-processing.md and https://platform.claude.com/docs/en/api/messages/batches/{create,retrieve,list,cancel,delete,results}.md, fetched 2026-12-02. None of these files is a live recording.

| file | what it covers | provenance |
|---|---|---|
| `create-doc.json` | two requests, each with a `custom_id` and Messages `params` | doc: batch-processing.md ("Create a Message Batch", cURL body, verbatim) |
| `batch-in-progress.json` | a batch as it is created: `in_progress`, every request `processing`, `results_url: null` | doc: batch-processing.md (output of the create example, verbatim) |
| `batch-canceling.json` | a batch after cancel: `canceling`, `cancel_initiated_at` set | doc: batch-processing.md (output of the cancel example, verbatim) |
| `batch-ended.json` | an ended batch: `ended`, `ended_at`, `archived_at: null`, one `succeeded` and one `errored` request, a `results_url` | schema: `MessageBatch` per retrieve.md; ids and times are those of the docs' examples |
| `list-doc.json` | one page with `has_more: true`; `first_id`/`last_id` are the docs' placeholders | doc: api/messages/batches/list.md (example response, verbatim) |
| `deleted-doc.json` | a deleted batch: its `id` and `type: "message_batch_deleted"` | doc: api/messages/batches/delete.md (example response, verbatim) |
| `list-empty.json` | an empty page: `data: []`, `first_id: null`, `last_id: null` | schema: list.md (`first_id`/`last_id` are `string or null`) |
| `unknown-fields.json` | made-up `x_future_field` on the batch, `x_future_count` in `request_counts` and an undocumented `processing_status` | invented on purpose (`unknown-*` convention) |
| `results-doc.jsonl` | two `succeeded` results, in another order than the requests | doc: batch-processing.md ("Retrieving batch results", example `.jsonl`, verbatim) |
| `results-outcomes.jsonl` | every result type: `succeeded`, `errored` with an `invalid_request_error` and `request_id: null`, `errored` with an `overloaded_error` and a `request_id`, `canceled`, `expired` | schema: `MessageBatchIndividualResponse` per results.md; the message is cut down from `results-doc.jsonl`, error messages are illustrative |

Round trip: every `.json` file decodes and encodes to an equal JSON value, and every line of a `.jsonl` file does. In `create-doc.json` each `params` decodes to a KPP request and is encoded again as a Messages request.
