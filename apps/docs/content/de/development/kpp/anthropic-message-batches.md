---
title: Anthropic Message Batches
description: Wie Anthropics Message-Batches-API auf KPP-Anfragen, -Antworten und -Fehler abgebildet wird und zurück.
order: 4
---

Schlagen Sie hier jedes Feld von Anthropics Message-Batches-API nach: wohin es gehört und woher seine Abbildung stammt. Prüfen Sie es, bevor Sie ändern, wie der Codec einen Batch liest oder schreibt. Die Anfragen in einem Batch und die Nachrichten in seinen Ergebnissen sind das Format [Anthropic Messages](anthropic-messages.md).

- **Code:** `kaeso_codecs::anthropic_messages::batches` (`crates/kaeso-codecs/src/anthropic_messages/batches.rs`)
- **Endpunkte:** `POST /v1/messages/batches`, `GET /v1/messages/batches`, `GET /v1/messages/batches/{message_batch_id}`, `POST …/cancel`, `DELETE /v1/messages/batches/{message_batch_id}`, `GET …/results` (JSONL)
- **Fixtures:** `crates/kaeso-codecs/fixtures/anthropic_messages/batches/`
- **Quellen:** der Leitfaden [Batch Processing](https://platform.claude.com/docs/en/build-with-claude/batch-processing.md) und die API-Referenzseiten `api/messages/batches/create`, `retrieve`, `list`, `cancel`, `delete` und `results` der [Claude-Dokumentation](https://platform.claude.com/docs/en/)

Die Fixtures stammen aus den Beispielen und Schemas der Dokumentation. Noch ist keine eine Aufzeichnung der Live-API.

## Anlegen

`decode_create` liest den Body von `POST /v1/messages/batches` in je eine `BatchRequest` pro Eintrag von `requests`. `encode_create` baut denselben Body aus Anfragen, die schon als Messages-Anfragen kodiert sind (`EncodedLine`).

| Wire-Feld | Geht nach | Hinweise |
|---|---|---|
| `requests` | je eine `BatchRequest` | Pflicht, 1 bis 100.000 Einträge (das dokumentierte Limit); sonst `InvalidRequest` (param `requests`). |
| `requests[].custom_id` | `BatchRequest::custom_id` | Pflicht, 1 bis 64 Zeichen aus `a-z`, `A-Z`, `0-9`, `_`, `-` (das dokumentierte Muster), im Batch nur einmal verwendet; sonst `InvalidRequest` (param `requests.<i>.custom_id`). |
| `requests[].params` | `BatchRequest::request`, ein KPP-`Request::Generate` | Vom Messages-Codec dekodiert wie der Body von `POST /v1/messages`, mit den Headern des Batch-Aufrufs. Ein Fehler behält seine Art, und sein param bekommt das Präfix `requests.<i>.params.`. `stream: true`, `max_tokens: 0`, `speed` oder `fallbacks`, die der Leitfaden Batch Processing in einem Batch als abgelehnt nennt → `InvalidRequest` (param `requests.<i>.params.<field>`). |
| jeder andere Schlüssel, auf oberster Ebene oder in einem Eintrag | (keins) | `InvalidRequest`, mit dem Schlüssel als param: Das Batch-Format hat kein anderes Feld, und Kaeso lässt nichts stillschweigend weg. |

`encode_create` sendet `anthropic-version` einmal und fügt die `anthropic-beta`-Werte aller Anfragen zu einem Header zusammen, weil ein Batch-Aufruf nur einen Satz Header hat.

Nichts in `params` wird ungeparst durchgereicht: Das Gateway kodiert jede dekodierte Anfrage mit dem Messages-Codec neu, bevor `encode_create` sie in den Body setzt.

## Das Batch-Objekt

`decode_batch` und `encode_batch` bilden `MessageBatch` auf dem Wire auf `batches::MessageBatch` ab. Anlegen, Lesen und Abbrechen antworten damit.

| Wire-Feld | Typisiertes Feld | Kodiert, wenn es keinen Wert gibt |
|---|---|---|
| `id` | `id` | (Pflicht) |
| `type` | (form `type`, wenn nicht `message_batch`) | `message_batch` |
| `processing_status` | `status`: `InProgress`, `Canceling`, `Ended` oder `Other` mit dem Wert wie geschrieben | (Pflicht) |
| `request_counts.processing`, `.succeeded`, `.errored`, `.canceled`, `.expired` | `counts` | (Pflicht) |
| jeder andere Schlüssel in `request_counts` | fields `request_counts.<key>` | (fehlt) |
| `created_at`, `expires_at` | `created_at`, `expires_at`, der RFC-3339-Text wie geschrieben | (Pflicht) |
| `ended_at`, `cancel_initiated_at`, `archived_at` | dieselben Namen, der RFC-3339-Text wie geschrieben | `null`; fehlt, wenn der dekodierte Batch den Schlüssel nicht hatte (form `none`) |
| `results_url` | `results_url` | `null`; fehlt, wenn der dekodierte Batch den Schlüssel nicht hatte (form `none`) |
| jeder andere Schlüssel | fields | (fehlt) |

Zeiten bleiben Text: Kein anderes Format hat ein Batch-Objekt, also rechnet nichts sie um. Das Gateway ersetzt `id` und `results_url` durch Kaesos eigene, bevor es einen Batch für eine App kodiert.

## Die Liste

`decode_batch_list` und `encode_batch_list` bilden die Seite von `GET /v1/messages/batches` auf `BatchList` ab.

| Wire-Feld | Typisiertes Feld | Kodiert, wenn es keinen Wert gibt |
|---|---|---|
| `data` | `batches` | `[]` |
| `has_more` | `has_more` | `false`; fehlt, wenn die dekodierte Liste den Schlüssel nicht hatte (form `none`) |
| `first_id`, `last_id` | `first_id`, `last_id` | `null`; fehlt, wenn die dekodierte Liste den Schlüssel nicht hatte (form `none`) |
| jeder andere Schlüssel | fields | (fehlt) |

`decode_list_query` liest den Query-String in `BatchListQuery`.

| Parameter | Typisiertes Feld | Hinweise |
|---|---|---|
| `limit` | `limit` | Nur Ziffern, 1 bis 1000; alles andere → `InvalidRequest` (param `limit`). |
| `after_id`, `before_id` | `after_id`, `before_id` | Nicht leer; beide zusammen → `InvalidRequest` (param `before_id`). |
| jeder andere Parameter | (keins) | `InvalidRequest`, mit dem Parameter als param. |

## Löschen

`decode_deleted` und `encode_deleted` bilden das `DeletedMessageBatch`, mit dem `DELETE /v1/messages/batches/{id}` antwortet, auf `DeletedBatch` ab.

| Wire-Feld | Typisiertes Feld | Kodiert, wenn es keinen Wert gibt |
|---|---|---|
| `id` | `id` | (Pflicht) |
| `type` | (form `type`, wenn nicht `message_batch_deleted`) | `message_batch_deleted` |
| jeder andere Schlüssel | fields | (fehlt) |

## Ergebnisse

`decode_result` und `encode_result` bilden eine Zeile von `GET …/results`, eine `MessageBatchIndividualResponse`, auf `BatchResult` ab.

| Wire-Feld | Typisiertes Feld | Hinweise |
|---|---|---|
| `custom_id` | `custom_id` | Pflicht. |
| `result.type` `succeeded`, `result.message` | `BatchOutcome::Succeeded` mit einem KPP-`Reply::Generate` | Die Nachricht wird vom Messages-Codec dekodiert und kodiert wie die Antwort von `POST /v1/messages`. |
| `result.type` `errored`, `result.error` | `BatchOutcome::Errored` mit einem `KppError` | Die `ErrorResponse` wird als Messages-[Fehler](anthropic-messages.md#fehler) dekodiert, ohne HTTP-Status. Ihr eigener Body, samt `request_id`, wird so zurückgeschrieben, wie er ankam. |
| `result.type` `canceled` | `BatchOutcome::Canceled` | |
| `result.type` `expired` | `BatchOutcome::Expired` | |
| `result` mit jedem anderen `type` | `BatchOutcome::Other`, das Objekt als Ganzes behalten | Wird so zurückgeschrieben, wie es ankam. |
| jeder andere Schlüssel in `result` | fields `result.<key>` | |
| jeder andere Schlüssel in der Zeile | fields | |

Eine Zeile, die kein Objekt mit `custom_id` und einem `result` mit `type` ist, ist ein `ProviderError`.

## Anfragen an den Anbieter

| Funktion | Anfrage |
|---|---|
| `encode_create` | `POST /v1/messages/batches` |
| `retrieve_request` | `GET /v1/messages/batches/{id}` |
| `cancel_request` | `POST /v1/messages/batches/{id}/cancel`, ohne Body |
| `results_request` | `GET /v1/messages/batches/{id}/results` |
| `delete_request` | `DELETE /v1/messages/batches/{id}`, ohne Body |

Jede trägt `anthropic-version: 2023-06-01`, und die ID steht prozentkodiert im Pfad.

## Round Trips

Jede `.json`-Fixture ergibt nach Dekodieren und Kodieren einen gleichen JSON-Wert, ebenso jede Zeile einer `.jsonl`-Fixture. In `create-doc.json` wird jedes `params` zu einer KPP-Anfrage dekodiert und wieder als Messages-Anfrage kodiert, bevor die Bodys verglichen werden.
