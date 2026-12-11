---
title: OpenAI-Modelllisten
nav: OpenAI-Modelle
description: Wie die Modellliste von OpenAI, die die Codecs für Chat Completions, Responses und Embeddings teilen, auf KPP abgebildet wird und zurück.
order: 8
---

`GET /v1/models` und `GET /v1/models/{model}` sind in `crates/kaeso-codecs/src/openai_models.rs` umgesetzt, das die Codecs für Chat, Responses und Embeddings gemeinsam nutzen, weil alle OpenAI-APIs Modelle in derselben Gestalt auflisten. Die Fixtures liegen in `fixtures/openai_chat/models/`, und alle drei Codecs prüfen an ihnen den Round Trip. Quellen: die Schemas `Model` und `ListModelsResponse` der Spezifikation und die Operationen `listModels` und `retrieveModel`, deren `x-oaiMeta`-Beispiele als Fixtures dienen. Die Anfrage einer App ist OpenAI, wenn sie keinen Header trägt, der ein anderes Format nennt (`dispatch::models_dialect`, siehe [Modelllisten](codec-design.md#modelllisten)); das Gateway kodiert dann mit `openai_chat`.

## Query-Parameter

`listModels` dokumentiert keine. Jeder Parameter wird prozentdekodiert als Extra `query.<name>` des dekodierenden Dialekts aufbewahrt: als String oder, wenn er sich wiederholt, als Array. Fehlerhafte Escapes sind `InvalidRequest`.

OpenAI blättert nicht, deshalb ruft das Gateway `ModelList::page` ohne Standardlimit auf, und eine OpenAI-App bekommt immer die ganze Liste. Das Pfadsegment `{model}` kommt prozentkodiert an, da IDs feinabgestimmter Modelle `:` enthalten, und der Router des Gateways dekodiert es.

## `Model` ⇄ `kaeso_kpp::ModelInfo`

| Wire-Feld | KPP | Kodiert, wenn KPP keinen Wert hat |
|---|---|---|
| `id` | `id` | (erforderlich) |
| `object` (`"model"`, optional) | Form `object`, nur wenn es abweicht | `"model"` |
| `created` (Unix-Sekunden) | `created_at` | `0` |
| `owned_by` | `owned_by` | `"kaeso"`: Der Eigentümer ist unbekannt, wie bei einem von Anthropic gelisteten Modell, und das Modell wird vom Kaeso-Gateway bereitgestellt. |
| `shutdown_date` (`YYYY-MM-DD` oder `null`) | `retires_at` (dieses Datum um 00:00 UTC) | `null` |
| `name` (nur geschrieben) | `display_name` | weggelassen |
| `context_length`, `top_provider` `{context_length, max_completion_tokens}` (nur geschrieben) | `context_window`, `max_output_tokens` | weggelassen |
| `architecture` `{modality, input_modalities, output_modalities}` (nur geschrieben) | `input_modalities`, `output_modalities`; `modality` verbindet sie als `text+image->text`, wenn beide bekannt und nicht leer sind | weggelassen |
| `pricing` `{prompt, completion, input_cache_read, input_cache_write, internal_reasoning}`, USD pro Token als Dezimal-Strings (nur geschrieben) | `prices` `input`, `output`, `cache_read`, `cache_write`, `reasoning`, USD pro Million Token, exakt durch eine Million geteilt (`"3.00"` wird `"0.000003"`) | weggelassen |
| `supported_parameters` (nur geschrieben) | `features`: `Tools` ist `tools` und `tool_choice`, `Reasoning` ist `reasoning`, `ReasoningEffort` ist `reasoning_effort`, `StructuredOutput` ist `response_format` und `structured_outputs`, `Temperature` ist `temperature` | weggelassen; `[]`, wenn `features` leer ist |
| unbekannte Schlüssel | Extras-Felder | |

Das Gateway listet Modelle aus seinem Katalog: Es setzt `owned_by` auf die ID des Anbieters und `created_at` auf das Veröffentlichungsdatum des Modells, wenn der Katalog eines hat, bei einem Datum, das nur den Monat nennt (`YYYY-MM`), auf den Ersten des Monats. Auch die nur geschriebenen Felder füllt es aus dem Katalog ([Modelle auflisten](../../api/model-api.md#modelle-auflisten)). Es sind die Felder der Liste von OpenRouter (Fixture `providers/openrouter/models/list-recorded.json`), aus denen Apps, die OpenAI-Modelllisten lesen, Name, Grenzen, Modalitäten und Preise eines Modells nehmen. Der Codec liest sie nicht: Eine Liste, die sie sendet, wie die von OpenRouter, behält sie als Extras und bekommt sie so zurück, wie sie kamen; die Anbietererkennung des Gateways liest `context_length` von dort.

Ein Feld, das fehlend ankommt oder als `null`, wo der Standard ein Wert ist, wird in der Form `none` vermerkt und genauso geschrieben; `shutdown_date` ist in der Spezifikation optional. `object` ist in der Spezifikation Pflicht, aber OpenRouters Liste ([`GET /api/v1/models`](https://openrouter.ai/docs/guides/overview/models)) lässt es in der Liste und bei jedem Modell weg, daher wird es genauso gelesen (Fixture `providers/openrouter/models/list-recorded.json`). Ein `shutdown_date`, das kein `full-date` ist, ergibt `ProviderError`. Extras aus jedem der drei OpenAI-Dialekte werden von allen drei Encodern berücksichtigt.

## `ListModelsResponse` ⇄ `ModelList`

| Wire-Feld | KPP |
|---|---|
| `object` (`"list"`, optional) | Form `object`, nur wenn es abweicht; fehlend oder `null` in der Form `none` |
| `data` | `models` |
| unbekannte Schlüssel | Extras-Felder |
| ein bloßes Array von Modellen statt des Objekts, wie Together AI es sendet | `models`, Form `bare_list` |
| `models` mit einem `slug` je Modell statt `data`, wie `GET /v1/models` es dem Zugriffstoken eines ChatGPT-Abos sendet ([Models and inference](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference)) | `models`, jeder `slug` als `id`, die übrigen Felder als Extras-Felder; Form `plan_list` |

Für OpenAI-Apps geht dabei etwas verloren: `lifecycle`, `deprecated_at`, `has_more` und Extras anderer Dialekte (Anthropic `capabilities`, `line`) haben kein Feld und werden weggelassen ([Antworten](cross-format.md#antworten)). Ein `retires_at`, das nicht auf Mitternacht UTC fällt, wird auf sein UTC-Datum gekürzt, und eines nach dem Jahr 9999 wird als `shutdown_date: null` geschrieben. `created` ist eine Ganzzahl und wird so geschrieben, wie es gespeichert ist; ein Wert in Millisekunden bleibt also einer.

`encode_model_request` baut `GET /v1/models/{model}` ohne Header und Body (`retrieveModel` der Spezifikation); den Schlüssel fügt das Gateway hinzu. `encode_models_request` baut `GET /v1/models` (`listModels` der Spezifikation, das keine Query-Parameter kennt; eine Query mit `limit`, `after_id`, `before_id`, `lifecycle` oder anderen Parametern ist daher `Unsupported`). In `decode_models` und `decode_model` geht ein Status außerhalb von 2xx an `decode_error`. Die ID `.` oder `..` ist `InvalidRequest`, weil URL-Parser ein solches Segment auch prozentkodiert entfernen.
