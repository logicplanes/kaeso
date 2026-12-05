---
title: Anthropic-Modelllisten
nav: Anthropic-Modelle
description: Wie die Modellliste von Anthropic auf KPP abgebildet wird und zurück.
order: 4
---

Der Codec für [Anthropic Messages](anthropic-messages.md) bedient `GET /v1/models` und `GET /v1/models/{model_id}` in der Gestalt von Anthropic. Die Anfrage einer App gilt als Anthropic, wenn sie `anthropic-version` trägt (`dispatch::models_dialect`, siehe [Modelllisten](codec-design.md#modelllisten)).

- **Code:** `anthropic_messages/models.rs`
- **Fixtures:** `crates/kaeso-codecs/fixtures/anthropic_messages/models/`
- **Quellen:** die Seiten [list models](https://platform.claude.com/docs/en/api/models/list.md) und [get a model](https://platform.claude.com/docs/en/api/models/retrieve.md), die SDK-Dateien `types/model_info.py`, `model_list_params.py`, `model_capabilities.py` und `model_line.py` sowie `ModelInfo` und `ListResponse_ModelInfo_` der Spezifikation

Die Formen der Spezifikation haben weder `lifecycle`, `deprecated_at`, `retires_at` noch `line` und keinen Query-Parameter `lifecycle`. Dokumentation und SDK haben Vorrang. Jedes Feld, das der Encoder sonst mit einem Standardwert füllen würde, wird als optional dekodiert, wobei sein Fehlen festgehalten wird (form `none`), sodass beide Formen den Round Trip überstehen.

## Query-Parameter

`decode_models_query` macht aus dem Query-String ein `ModelsQuery`.

| Parameter | KPP | Anmerkungen |
|---|---|---|
| `limit` | `limit` | Nur Ziffern (ohne Vorzeichen), 1 bis 1000, einmal; alles andere → `InvalidRequest` (Parameter `limit`). Fehlt er, übergibt das Gateway den dokumentierten Standard von 20 an `ModelList::page`. |
| `after_id`, `before_id` | `after_id`, `before_id` | Nicht leer, jeweils einmal; beide zusammen → `InvalidRequest` (Parameter `before_id`). Eine ID, die nicht in der gefilterten, deduplizierten Liste steht → `InvalidRequest` von `ModelList::page` (Parameter `after_id` oder `before_id`), statt einer leeren Seite, die das Blättern einer App stillschweigend beenden würde; ein Cursor, den `lifecycle` herausfiltert, gilt als unbekannt. |
| `lifecycle[]` (was das SDK sendet: `Querystring(array_format="brackets")`), `lifecycle` (wiederholt) | `lifecycle` | `active`, `deprecated`, `retired`; bis zu 3 Werte (`maxItems: 3`). Jeder andere Wert, auch ein durch Kommas getrenntes `active,deprecated` → `InvalidRequest` (Parameter `lifecycle`). Eine leere Liste → der Standard von `ModelList::page` (`active` und `deprecated`). |
| jeder andere Parameter (etwa `beta=true` von `client.beta.models`) | Extras `query.<name>` | Ein String oder, wenn wiederholt, ein Array von Strings. |

Namen und Werte werden prozentdekodiert (`+` ist ein Leerzeichen); ein fehlerhaftes Escape oder ein Ergebnis, das kein UTF-8 ist → `InvalidRequest`. Das Pfadsegment `{model_id}` kommt ebenfalls prozentkodiert an; der Router des Gateways dekodiert es, weil die Codecs nie Pfade sehen. Header (`anthropic-beta`, `anthropic-workspace-id`) gehören nicht zur Query.

## Modellinfo

`ModelInfo` auf dem Wire und `kaeso_kpp::ModelInfo` in KPP.

| Wire-Feld | KPP | Kodiert, wenn KPP keinen Wert hat |
|---|---|---|
| `id` | `id` | (Pflicht) |
| `type` (`"model"`) | form `type`, nur wenn er abweicht | `"model"` |
| `display_name` | `display_name` | die `id` |
| `created_at` (RFC 3339) | `created_at` (Unix-Sekunden) | `"1970-01-01T00:00:00Z"`: Laut Dokumentation kann `created_at` auf einen Epoch-Wert gesetzt sein, wenn das Veröffentlichungsdatum unbekannt ist |
| `lifecycle` | `lifecycle` (`Other(s)` für undokumentierte Werte) | `"active"` (der dokumentierte Standard) |
| `deprecated_at`, `retires_at` (RFC 3339 oder `null`) | `deprecated_at`, `retires_at` | `null` |
| `max_input_tokens`, `max_tokens` (oder `null`) | `context_window`, `max_output_tokens` | `null` |
| `capabilities` (`ModelCapabilities` oder `null`) | Extras-Feld `capabilities` | `null` |
| `line` (`ModelLine` oder `null`) | Extras-Feld `line` | `null` |
| unbekannte Schlüssel | Extras-Felder | |

`capabilities` und `line` sind Extras, keine typisierten KPP-Felder. `ModelCapabilities` ist ein großer, schnell wachsender Baum von Funktionsnamen bei Anthropic (Batches, Zitate, Aufwandsstufen, Thinking-Typen, Server-Tools, Strategien für das Kontextmanagement) ohne Gegenstück in einem anderen Dialekt. `line` ist eine Produktfamilie von Anthropic (`opus`, `sonnet`, …), die laut Dokumentation nicht aus der `id` abgeleitet werden soll. KPP würde sie nur für Anthropic-Apps durchreichen, und das tun Extras bereits Byte für Byte.

**Datumswerte.** Ein `date-time` nach RFC 3339 wird zu Unix-Sekunden (Offsets angewendet, Sekundenbruchteile abgeschnitten, `T` und `Z` in beliebiger Schreibung) und als `YYYY-MM-DDTHH:MM:SSZ` zurückgeschrieben. Eine empfangene Schreibweise, die so nicht wiederhergestellt würde (`.117Z`, `-07:00`, `t`), wird in form `spelling` aufbewahrt und wieder geschrieben, solange sie noch dieselbe Sekunde bedeutet. Datumswerte, die sich nicht parsen lassen, und Datumswerte vor 1970 → `ProviderError`. Die Sekunde `:60` wird in jeder Minute akzeptiert; sie zählt als erste Sekunde der nächsten Minute, und ihre Schreibweise bleibt erhalten. Eine KPP-Zeit nach `9999-12-31T23:59:59Z` lässt sich in RFC 3339 mit seinen vierstelligen Jahren nicht schreiben; das passiert bei einem OpenAI-kompatiblen `created` in Millisekunden. `created_at` erhält dann die Epoche, den dokumentierten Wert für unbekannt, und `deprecated_at` und `retires_at` erhalten `null`.

**Fehlend oder `null`.** Ein Feld, das fehlend ankam oder als `null`, wo der Standard oben ein Wert ist, wird in form `none` festgehalten und genauso geschrieben. So übersteht die ältere Form der Spezifikation ohne `lifecycle` den Round Trip. `capabilities` und `line`, die bei einem Anthropic-Modell fehlen, bleiben weg.

## Modelllisten

`ListResponse[ModelInfo]` auf dem Wire und `ModelList` in KPP.

| Wire-Feld | KPP | Kodiert |
|---|---|---|
| `data` | `models` | |
| `has_more` | `has_more` | `false`, wenn nicht gesetzt (fehlend oder `null` wird in form `none` festgehalten) |
| `first_id`, `last_id` | aus `models` abgeleitet | Die erste und letzte Modell-ID, `null` bei einer leeren Seite. Ein empfangener Wert, der vom abgeleiteten abweicht (das Beispiel der Dokumentation sendet die Platzhalter `"first_id"` und `"last_id"`), wird zusammen mit der ID, für die er empfangen wurde, in form `first_id` oder `last_id` aufbewahrt und nur wieder geschrieben, solange die Seite noch mit diesem Modell beginnt oder endet. |
| unbekannte Schlüssel | Extras-Felder | |

Verlustbehaftet gegenüber Anthropic-Apps: `owned_by` (OpenAI) hat hier kein Feld, und Extras aus anderen Dialekten werden weggelassen ([Antworten](cross-format.md#antworten)). Ein Modell aus einem anderen Dialekt erhält die Standardwerte oben (`display_name` ist die ID, `lifecycle: "active"`, `capabilities: null`, `line`, `max_*` und Datumswerte `null`).

Auf der Egress-Seite bauen diese Funktionen Anfragen und lesen Antworten:

- `encode_model_request` baut `GET /v1/models/{model_id}` mit `anthropic-version: 2023-06-01` und ohne Body. Diese Anfrage löst auch einen Alias wie `claude-sonnet-4-5` auf (die Seite [get a model](https://platform.claude.com/docs/en/api/models/retrieve.md)).
- `encode_models_request` baut `GET /v1/models` mit demselben Header und `limit`, `after_id`, `before_id` und `lifecycle[]` der Query, jeder Wert prozentkodiert. Jeder andere Parameter ist `Unsupported`.
- `decode_models` und `decode_model` nehmen die Antwort eines Anbieters entgegen. Ein Status außer 2xx geht an `decode_error`.

Dekodierte Extras tragen den Ursprung `anthropic_messages` ohne Anbieter, weil diese Funktionen keinen `EgressCtx` erhalten. Die ID `.` oder `..` ist `InvalidRequest`, weil URL-Parser ein solches Segment auch prozentkodiert entfernen.
